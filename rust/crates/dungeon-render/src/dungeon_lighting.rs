// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic, visual-only dungeon wall fixtures and baked light pools.
//! The tile map, RNG stream, collision and save format are never modified.

const SAMPLES: usize = 4;
const MAX_DIM: usize = 256;
const MAX_TORCHES: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torch {
    pub cell: usize,
    pub wall: [i32; 2],
    pub position: [f32; 3],
}

fn valid(width: usize, height: usize, tiles: &[i32]) -> bool {
    (1..=MAX_DIM).contains(&width)
        && (1..=MAX_DIM).contains(&height)
        && tiles.len() == width * height
}

fn hash(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

pub fn torches(
    depth: i32,
    seed: i64,
    width: usize,
    height: usize,
    tiles: &[i32],
    floors: &[f32],
    ceilings: &[f32],
) -> Vec<Torch> {
    if depth <= 0
        || !valid(width, height, tiles)
        || floors.len() != tiles.len()
        || ceilings.len() != tiles.len()
    {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    let mut walkable = 0;
    for (cell, &tile) in tiles.iter().enumerate() {
        if !matches!(tile, 1 | 14 | 20) {
            continue;
        }
        walkable += 1;
        let floor = floors[cell];
        let ceiling = ceilings[cell];
        if !floor.is_finite() || !ceiling.is_finite() || ceiling - floor < 2.15 {
            continue;
        }
        let (x, y) = (cell % width, cell / width);
        let rank = hash(seed as u64 ^ (depth as u64).rotate_left(32) ^ cell as u64);
        let directions = [[1, 0], [0, 1], [-1, 0], [0, -1]];
        for offset in 0..4 {
            let wall = directions[(rank as usize).wrapping_add(offset) & 3];
            let nx = x as i32 + wall[0];
            let ny = y as i32 + wall[1];
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                continue;
            }
            if matches!(tiles[ny as usize * width + nx as usize], 4 | 12) {
                candidates.push((
                    rank,
                    Torch {
                        cell,
                        wall,
                        position: [
                            x as f32 + 0.5 + wall[0] as f32 * 0.30,
                            y as f32 + 0.5 + wall[1] as f32 * 0.30,
                            floor + 1.65,
                        ],
                    },
                ));
                break;
            }
        }
    }
    candidates.sort_unstable_by_key(|(rank, torch)| (*rank, torch.cell));
    let limit = (walkable / 36).clamp(1, MAX_TORCHES);
    let mut result: Vec<Torch> = Vec::new();
    for (_, candidate) in candidates {
        if result.iter().all(|other| {
            let dx = candidate.position[0] - other.position[0];
            let dy = candidate.position[1] - other.position[1];
            dx * dx + dy * dy >= 16.0
        }) {
            result.push(candidate);
            if result.len() == limit {
                break;
            }
        }
    }
    result
}

fn blocked(tile: i32) -> bool {
    // Treat both door states as opaque for the immutable bake. A closed door
    // cannot leak light after a terrain update; open-door spill is future work.
    matches!(tile, 4 | 5 | 6 | 10 | 12 | 13 | 16 | 21 | 27 | 31 | 38)
}

/// Supercover grid traversal. Unlike fixed-distance samples, this visits
/// every crossed cell and checks both flanks of an exact corner crossing.
fn visible(tiles: &[i32], width: usize, start: [f32; 3], dx: f32, dy: f32) -> bool {
    let clear = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && (x as usize) < width
            && tiles
                .get(y as usize * width + x as usize)
                .is_some_and(|tile| !blocked(*tile))
    };
    let mut x = start[0].floor() as i32;
    let mut y = start[1].floor() as i32;
    let end_x = (start[0] + dx).floor() as i32;
    let end_y = (start[1] + dy).floor() as i32;
    if !clear(x, y) {
        return false;
    }
    let axis = |position: f32, cell: i32, delta: f32| {
        if delta > 0.0 {
            (1, (cell as f32 + 1.0 - position) / delta, 1.0 / delta)
        } else if delta < 0.0 {
            (-1, (position - cell as f32) / -delta, 1.0 / -delta)
        } else {
            (0, f32::INFINITY, f32::INFINITY)
        }
    };
    let (sx, mut tx, step_x) = axis(start[0], x, dx);
    let (sy, mut ty, step_y) = axis(start[1], y, dy);
    while x != end_x || y != end_y {
        if x == end_x {
            y += sy;
            ty += step_y;
        } else if y == end_y {
            x += sx;
            tx += step_x;
        } else if (tx - ty).abs() <= 0.000001 {
            if !clear(x + sx, y) || !clear(x, y + sy) {
                return false;
            }
            x += sx;
            y += sy;
            tx += step_x;
            ty += step_y;
        } else if tx < ty {
            x += sx;
            tx += step_x;
        } else {
            y += sy;
            ty += step_y;
        }
        if !clear(x, y) {
            return false;
        }
    }
    true
}

/// RGBA: light strength, unused, intensity-weighted fixture height / 8, opaque alpha.
/// Baked once per scene; the shader animates the warm pool without CPU work.
pub fn lightmap(width: usize, height: usize, tiles: &[i32], fixtures: &[Torch]) -> Option<Vec<u8>> {
    bake::<true>(width, height, tiles, fixtures)
}

fn bake<const SKIP_WEAKER: bool>(
    width: usize,
    height: usize,
    tiles: &[i32],
    fixtures: &[Torch],
) -> Option<Vec<u8>> {
    if !valid(width, height, tiles) {
        return None;
    }
    let (w, h) = (width * SAMPLES, height * SAMPLES);
    let scale = SAMPLES as f32;
    let mut rgba = vec![0; w * h * 4];
    for fixture in fixtures.iter().take(MAX_TORCHES) {
        let [x, y, z] = fixture.position;
        if !x.is_finite()
            || !y.is_finite()
            || !z.is_finite()
            || x < 0.0
            || y < 0.0
            || x >= width as f32
            || y >= height as f32
        {
            continue;
        }
        let radius = 3.8;
        for py in ((y - radius) * scale) as usize..h.min(((y + radius) * scale).ceil() as usize) {
            for px in ((x - radius) * scale) as usize..w.min(((x + radius) * scale).ceil() as usize)
            {
                let dx = (px as f32 + 0.5) / scale - x;
                let dy = (py as f32 + 0.5) / scale - y;
                let fade = 1.0 - (dx * dx + dy * dy) / (radius * radius);
                if fade <= 0.0 || (!SKIP_WEAKER && !visible(tiles, width, fixture.position, dx, dy))
                {
                    continue;
                }
                let i = (py * w + px) * 4;
                let brightness = (fade * fade * 255.0) as u8;
                // Only a strictly brighter sample can replace the encoded
                // RGB/height. Do not traverse the grid for losing samples;
                // ties must keep the first fixture just as before.
                if SKIP_WEAKER
                    && (brightness <= rgba[i] || !visible(tiles, width, fixture.position, dx, dy))
                {
                    continue;
                }
                if brightness > rgba[i] {
                    rgba[i] = brightness;
                    rgba[i + 2] = (z.clamp(0.0, 8.0) * (f32::from(brightness) / 8.0)).round() as u8;
                }
            }
        }
    }
    for pixel in rgba.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weaker_samples_are_skipped_without_changing_any_lightmap_bytes() {
        // Fixed pseudo-random room mixes, walls, doors, varying heights,
        // overlapping and identical fixtures, and map edges.
        let mut state = 0x1234_5678_u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state >> 16
        };
        for case in 0..32 {
            let (w, h) = (8 + case % 9, 9 + case % 6);
            let tiles: Vec<i32> = (0..w * h)
                .map(|_| [1, 1, 1, 1, 4, 5, 6, 27][next() as usize % 8])
                .collect();
            let mut fixtures: Vec<Torch> = (0..20)
                .map(|_| Torch {
                    cell: 0,
                    wall: [0, 1],
                    position: [
                        (next() as usize % (w * 4)) as f32 / 4.0,
                        (next() as usize % (h * 4)) as f32 / 4.0,
                        next() as f32 % 80.0 / 10.0,
                    ],
                })
                .collect();
            let mut tie = fixtures[0];
            tie.position[2] = 7.5;
            fixtures.push(tie);
            tie.position[0] = f32::NAN;
            fixtures.push(tie);
            assert_eq!(
                lightmap(w, h, &tiles, &fixtures),
                bake::<false>(w, h, &tiles, &fixtures)
            );
            fixtures.reverse();
            assert_eq!(
                lightmap(w, h, &tiles, &fixtures),
                bake::<false>(w, h, &tiles, &fixtures)
            );
        }
    }

    #[test]
    #[ignore = "host release-mode benchmark; no Android FPS claim"]
    fn lightmap_overlap_bench() {
        use std::hint::black_box;
        use std::time::Instant;
        let (w, h) = (40, 40);
        let tiles = vec![1; w * h];
        // Real placement keeps fixtures at least four cells apart.
        let fixtures: Vec<_> = (0..24)
            .map(|i| Torch {
                cell: 0,
                wall: [0, 1],
                position: [4.5 + (i % 6) as f32 * 4.0, 4.5 + (i / 6) as f32 * 4.0, 1.65],
            })
            .collect();
        assert_eq!(
            lightmap(w, h, &tiles, &fixtures),
            bake::<false>(w, h, &tiles, &fixtures)
        );
        for _ in 0..3 {
            let start = Instant::now();
            for _ in 0..100 {
                black_box(bake::<false>(
                    black_box(w),
                    h,
                    black_box(&tiles),
                    black_box(&fixtures),
                ));
            }
            let old = start.elapsed() / 100;
            let start = Instant::now();
            for _ in 0..100 {
                black_box(lightmap(
                    black_box(w),
                    h,
                    black_box(&tiles),
                    black_box(&fixtures),
                ));
            }
            eprintln!(
                "lightmap 24 fixtures: old {:?}, new {:?}",
                old,
                start.elapsed() / 100
            );
        }
    }

    #[test]
    fn placement_is_stable_sparse_and_wall_mounted() {
        let mut tiles = vec![1; 12 * 12];
        for y in 0..12 {
            tiles[y * 12] = 4;
            tiles[y * 12 + 11] = 4;
        }
        let floors = vec![0.0; tiles.len()];
        let ceilings = vec![2.8; tiles.len()];
        let a = torches(1, 42, 12, 12, &tiles, &floors, &ceilings);
        assert!(!a.is_empty());
        assert_eq!(a, torches(1, 42, 12, 12, &tiles, &floors, &ceilings));
        assert!(a.len() <= 3);
        assert!(a.iter().all(|t| {
            let x = (t.cell % 12) as i32 + t.wall[0];
            let y = (t.cell / 12) as i32 + t.wall[1];
            tiles[y as usize * 12 + x as usize] == 4
        }));
        assert!(torches(0, 42, 12, 12, &tiles, &floors, &ceilings).is_empty());
        assert!(torches(1, 42, 12, 12, &tiles, &[], &ceilings).is_empty());
    }

    #[test]
    fn encoded_height_stays_stable_across_light_falloff() {
        let fixture = Torch {
            cell: 12,
            wall: [0, 1],
            position: [2.5, 2.5, 2.0],
        };
        let map = lightmap(5, 5, &[1; 25], &[fixture]).unwrap();
        for pixel in map.chunks_exact(4).filter(|p| p[0] > 64) {
            let decoded = f32::from(pixel[2]) * 8.0 / f32::from(pixel[0]);
            assert!((decoded - 2.0).abs() < 0.07);
        }
    }

    #[test]
    fn diagonal_corner_cannot_leak_light_through_touching_walls() {
        let mut tiles = [1; 16];
        let start = [1.5, 1.5, 1.65];
        assert!(visible(&tiles, 4, start, 1.0, 1.0));
        tiles[6] = 4;
        tiles[9] = 4;
        assert!(!visible(&tiles, 4, start, 1.0, 1.0));
        assert!(!visible(&tiles, 4, [2.5, 2.5, 1.65], -1.0, -1.0));
        // Horizontal and vertical rays still work in their own clear cells.
        assert!(visible(&tiles, 4, start, -1.0, 0.0));
        assert!(visible(&tiles, 4, start, 0.0, -1.0));
    }

    #[test]
    fn grazing_ray_visits_short_crossings_that_distance_sampling_can_skip() {
        let mut tiles = [1; 25];
        let start = [1.5, 1.49, 1.65];
        tiles[7] = 4;
        assert!(!visible(&tiles, 5, start, 2.0, 2.0));
        tiles[7] = 1;
        assert!(visible(&tiles, 5, start, 2.0, 2.0));
    }

    #[test]
    fn solid_wall_and_both_door_states_block_the_bake() {
        let mut tiles = vec![1; 7 * 5];
        let fixture = Torch {
            cell: 16,
            wall: [0, 1],
            position: [2.5, 2.5, 1.65],
        };
        for wall in [4, 5, 6, 16] {
            for y in 0..5 {
                tiles[y * 7 + 3] = wall;
            }
            let rgba = lightmap(7, 5, &tiles, &[fixture]).unwrap();
            let sample = |x: usize, y: usize| rgba[((y * 4 + 2) * 28 + x * 4 + 2) * 4];
            assert!(sample(2, 2) > 200);
            assert_eq!(sample(4, 2), 0);
        }
        assert!(lightmap(usize::MAX, 5, &tiles, &[]).is_none());
    }
}
