// SPDX-License-Identifier: GPL-3.0-or-later
// Arena terrain adapted from Shattered Pixel Dungeon CavesBossLevel.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Complete seeded Caves boss arena. Geometry, patch generation, mirrored
//! variants, independent decoration RNG and the pylon route mask are native.

use crate::{
    cave_decoration::CavePass,
    patch::PatchBuffers,
    rng::{scramble_seed, JavaRandom},
};
pub const WIDTH: usize = 33;
pub const HEIGHT: usize = 42;
pub const CELLS: usize = WIDTH * HEIGHT;
pub const ENTRANCE: usize = 16 + 25 * WIDTH;
pub const EXIT: usize = 16 + 2 * WIDTH;
const N: i32 = -1;
const W: i32 = 4;
const E: i32 = 1;
const S: i32 = 14;

const ENTRANCE_VARIANTS: [[i32; 64]; 4] = [
    [
        N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, W, E, W, W, N, N, N, W, W, E,
        W, W, N, N, W, W, E, E, E, E, N, N, E, E, E, W, W, E, N, N, W, W, E, W, E, E, N, N, W, W,
        E, E, E, E,
    ],
    [
        N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, E, E, E, N, N, N, W, E, W,
        W, E, N, N, N, E, E, E, E, E, N, N, E, W, E, W, W, E, N, N, E, W, E, W, E, E, N, N, E, E,
        E, E, E, E,
    ],
    [
        N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, W, W, E,
        W, W, N, N, N, W, W, E, W, W, N, N, N, E, E, E, E, E, N, N, N, W, W, E, W, E, N, N, N, W,
        W, E, E, E,
    ],
    [
        N, N, N, N, N, N, N, N, N, N, N, N, N, N, N, E, N, N, N, N, N, N, W, E, N, N, N, N, N, W,
        W, E, N, N, N, N, W, W, W, E, N, N, N, W, W, W, W, E, N, N, W, W, W, W, E, E, N, E, E, E,
        E, E, E, E,
    ],
];

const CORNER_VARIANTS: [[i32; 100]; 4] = [
    [
        W, W, W, W, W, W, W, W, W, W, W, S, S, S, E, E, E, W, W, W, W, S, S, S, W, W, E, E, W, W,
        W, S, S, S, W, W, W, E, E, W, W, E, W, W, W, W, W, W, E, N, W, E, W, W, W, W, W, N, N, N,
        W, E, E, W, W, W, N, N, N, N, W, W, E, E, W, N, N, N, N, N, W, W, W, E, E, N, N, N, N, N,
        W, W, W, W, N, N, N, N, N, N,
    ],
    [
        W, W, W, W, W, W, W, W, W, W, W, S, S, S, W, W, W, W, W, W, W, S, S, S, E, E, E, E, E, W,
        W, S, S, S, W, W, W, W, E, E, W, W, E, W, W, W, W, W, W, E, W, W, E, W, W, W, W, N, N, N,
        W, W, E, W, W, W, N, N, N, N, W, W, E, W, W, N, N, N, N, N, W, W, E, E, W, N, N, N, N, N,
        W, W, W, E, E, N, N, N, N, N,
    ],
    [
        W, W, W, W, W, W, W, W, W, W, W, S, S, S, W, W, W, W, W, W, W, S, S, S, E, E, E, E, W, W,
        W, S, S, S, W, W, W, E, W, W, W, W, E, W, W, W, W, E, W, N, W, W, E, W, W, W, W, E, E, N,
        W, W, E, W, W, W, N, N, N, N, W, W, E, E, E, E, N, N, N, N, W, W, W, W, W, E, N, N, N, N,
        W, W, W, W, N, N, N, N, N, N,
    ],
    [
        W, W, W, W, W, W, W, W, W, W, W, S, S, S, W, W, W, W, W, W, W, S, S, S, E, E, E, W, W, W,
        W, S, S, S, W, W, E, W, W, W, W, W, E, W, W, W, E, W, W, N, W, W, E, W, W, W, E, E, N, N,
        W, W, E, E, E, E, E, N, N, N, W, W, W, W, W, E, N, N, N, N, W, W, W, W, W, N, N, N, N, N,
        W, W, W, W, N, N, N, N, N, N,
    ],
];

fn fill(map: &mut [i32], x: usize, y: usize, w: usize, h: usize, tile: i32) {
    for row in map.chunks_exact_mut(WIDTH).skip(y).take(h) {
        row[x..x + w].fill(tile);
    }
}

/// The original mirror coordinates overlap at their central axes. Keep the
/// original row-major assignment order, including writes on those axes.
fn mirror(
    map: &mut [i32],
    variant: &[i32],
    size: usize,
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
) {
    for (i, &tile) in variant.iter().enumerate() {
        if tile == N {
            continue;
        }
        let x = i % size;
        let y = i / size;
        for (px, py) in [
            (left + x, top + y),
            (right - x, top + y),
            (right - x, bottom - y),
            (left + x, bottom - y),
        ] {
            map[px + py * WIDTH] = tile;
        }
    }
}

#[derive(Clone, Copy)]
pub struct ArenaConfig<'a> {
    pub flags: &'a [i32],
    pub floors: u64,
    pub chasm: bool,
    pub stronger: bool,
}

pub fn generate(
    map: &mut [i32],
    route: &mut [u8],
    config: ArenaConfig<'_>,
    patch: &mut PatchBuffers,
    rng: &mut JavaRandom,
) -> Option<()> {
    let ArenaConfig {
        flags,
        floors,
        chasm,
        stronger,
    } = config;
    if map.len() != CELLS || route.len() != CELLS || flags.len() < 40 {
        return None;
    }
    patch.reserve(CELLS).ok()?;
    map.fill(if chasm { 0 } else { W });
    fill(map, 14, 13, 5, 1, 23);
    // Painter.fillEllipse: odd width uses floor(continuous_width / 2) * 2 + 1,
    // evaluating the ellipse at the vertical centre of each tile.
    let size = 23;
    let radius = 11.5_f64;
    for y in 0..size {
        let row_y = -radius + 0.5 + y as f64;
        let row_width =
            2.0 * ((radius * radius) * (1.0 - row_y * row_y / (radius * radius))).sqrt();
        let row_width = ((row_width / 2.0).floor() * 2.0 + 1.0) as usize;
        fill(map, 5 + (size - row_width) / 2, 14 + y, row_width, 1, E);
    }
    let mask = patch
        .generate(WIDTH, HEIGHT - 14, 0.15, 2, true, rng)
        .ok()?;
    for (tile, &wet) in map[14 * WIDTH..].iter_mut().zip(mask.iter()) {
        if *tile == E {
            if wet != 0 {
                *tile = 29;
            } else if rng.next_i32_bound(if stronger { 4 } else { 8 }) == 0 {
                *tile = 19;
            }
        }
    }
    let entrance = rng.next_i32_bound(4) as usize;
    mirror(map, &ENTRANCE_VARIANTS[entrance], 8, 9, 18, 23, 32);
    map[ENTRANCE] = 7;
    let corner = rng.next_i32_bound(4) as usize;
    mirror(map, &CORNER_VARIANTS[corner], 10, 2, 11, 30, 39);
    // RegularPainter creates a separate seed via Random.Long then pushes a
    // scrambled stream. Decoration must never advance the outer stream.
    let mut decorations = JavaRandom::new(scramble_seed(rng.next_i64()));
    CavePass {
        width: WIDTH,
        rooms: &[],
        flags,
        floors: Some(floors),
    }
    .decorate(map, &mut decorations, &mut Vec::new())?;
    fill(map, 0, 3, WIDTH, 4, 0);
    fill(map, 6, 7, 21, 1, 0);
    fill(map, 9, 3, 1, 6, 34);
    fill(map, 23, 3, 1, 6, 34);
    fill(map, 10, 8, 13, 1, 0);
    fill(map, 12, 9, 9, 1, 0);
    fill(map, 13, 10, 7, 1, 0);
    fill(map, 14, 3, 5, 10, E);
    fill(map, 15, 2, 3, 3, S);
    fill(map, 15, 5, 3, 1, 25);
    fill(map, 15, 7, 3, 1, 25);
    fill(map, 15, 9, 3, 1, 25);
    fill(map, 16, 5, 1, 6, S);
    fill(map, 15, 0, 3, 3, 8);
    for (&tile, pass) in map.iter().zip(route) {
        *pass = u8::from(matches!(tile, E | S | 20));
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_anchors_and_route_mask() {
        let mut map = [0; CELLS];
        let mut route = [0; CELLS];
        let mut patch = PatchBuffers::default();
        for seed in 0..128 {
            let mut rng = JavaRandom::new(seed);
            generate(
                &mut map,
                &mut route,
                ArenaConfig {
                    flags: &[0; 40],
                    floors: (1 << 1) | (1 << 14) | (1 << 20) | (1 << 29),
                    chasm: seed % 2 == 0,
                    stronger: seed % 3 == 0,
                },
                &mut patch,
                &mut rng,
            )
            .unwrap();
            assert_eq!(map[ENTRANCE], 7);
            assert_eq!(map[EXIT], 8);
            assert_eq!(map[14 + 13 * WIDTH], 23);
            assert!(map
                .iter()
                .zip(route)
                .all(|(&tile, p)| p == u8::from(matches!(tile, E | S | 20))));
            let expected = map;
            let tail = rng.next_i64();
            let mut replay = JavaRandom::new(seed);
            generate(
                &mut map,
                &mut route,
                ArenaConfig {
                    flags: &[0; 40],
                    floors: (1 << 1) | (1 << 14) | (1 << 20) | (1 << 29),
                    chasm: seed % 2 == 0,
                    stronger: seed % 3 == 0,
                },
                &mut patch,
                &mut replay,
            )
            .unwrap();
            assert_eq!(map, expected);
            assert_eq!(replay.next_i64(), tail);
        }
    }
    #[test]
    fn malformed_input_rejected_unchanged() {
        let mut map = [93; CELLS];
        let mut route = [5; CELLS];
        let mut rng = JavaRandom::new(1);
        assert!(generate(
            &mut map,
            &mut route,
            ArenaConfig {
                flags: &[0; 39],
                floors: 0,
                chasm: false,
                stronger: false
            },
            &mut PatchBuffers::default(),
            &mut rng
        )
        .is_none());
        assert_eq!(map, [93; CELLS]);
        assert_eq!(route, [5; CELLS]);
        assert_eq!(rng, JavaRandom::new(1));
    }
}
