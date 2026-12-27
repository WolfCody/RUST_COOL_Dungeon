// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven only. Bake static illumination and a small repeating material
//! atlas on level load. No extra light geometry or per-frame scene queries.
use crate::world_mesh::{town_lights, WORLD_VERTEX_STRIDE};
use dungeon_core::surface_town::surface_car_row;

const MATERIAL: f32 = 0.60;
const SKY: f32 = 0.62;
const SAMPLES: usize = 4;
const TILE: usize = 32;
const ATLAS: usize = TILE * 4;

#[derive(Copy, Clone)]
#[repr(u8)]
enum Finish {
    Brick,
    Boards,
    Setts,
    Clinic,
    Asphalt,
    Divider,
    Zebra,
    Curb,
    Grass,
    Plaster,
    Slate,
    Market,
    Carpet,
    Oak,
    Grocery,
    Gravel,
}

fn noise(x: usize, y: usize) -> i16 {
    let mut v = (x as u32).wrapping_mul(0x517c_c1b7) ^ (y as u32).wrapping_mul(0x9e37_79b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    ((v ^ (v >> 15)) & 31) as i16 - 16
}

/// One square metre per swatch. Mortar and grain repeat at tile boundaries.
fn texel(finish: Finish, x: usize, y: usize, winter: bool) -> [u8; 4] {
    use Finish::*;
    let grain = noise(x, y);
    let patch = noise(x / 4, y / 4);
    let (base, light): ([i16; 3], i16) = match finish {
        Brick | Setts | Slate => {
            let (w, h, base) = match finish {
                Brick => (16, 8, [159, 79, 53]),
                Slate => (16, 16, [99, 109, 125]),
                _ if winter => (8, 8, [153, 172, 191]),
                _ => (8, 8, [137, 136, 125]),
            };
            let u = (x + w / 2 * (y / h % 2)) % TILE;
            let bevel = match (u % w, y % h) {
                (0, _) | (_, 0) => -46,
                (1, _) | (_, 1) => 22,
                (i, j) if i == w - 1 || j == h - 1 => -14,
                _ => 0,
            };
            (base, bevel + grain / 2 + noise(u / w, y / h))
        }
        Boards | Oak => {
            let u = (x + 16 * (y / 8 % 2)) % TILE;
            let grain_line = noise(u / 8, y) + noise(u / 4, y) / 2;
            let nail = matches!(u, 2 | 30) && matches!(y % 8, 2 | 6);
            let edge = if u == 0 || y % 8 == 0 || nail {
                -55
            } else if y % 8 == 1 {
                16
            } else {
                0
            };
            let base = if matches!(finish, Oak) {
                [104, 57, 39]
            } else {
                [159, 99, 57]
            };
            (base, edge + grain_line + grain / 3)
        }
        Asphalt | Divider | Zebra | Curb => {
            let paint = match finish {
                Divider => (14..18).contains(&x),
                Zebra => (6..26).contains(&x),
                Curb => matches!(x, 11..=13 | 18..=20),
                _ => false,
            };
            if paint && grain > -14 {
                let base = if matches!(finish, Zebra) {
                    [213, 212, 197]
                } else {
                    [223, 168, 64]
                };
                (base, grain + patch)
            } else {
                ([67, 72, 83], grain + patch / 3)
            }
        }
        Grass if !winter => {
            let blade = noise((x + y / 2) % TILE, y / 3) > 8;
            ([66, 105, 64], grain + patch + if blade { 26 } else { 0 })
        }
        Grass => {
            // Wind-packed snow with scattered ice crystals on the verges.
            let crystal = grain > 10 && patch > 5;
            (
                [196, 216, 231],
                grain / 2 + patch + if crystal { 24 } else { 0 },
            )
        }
        Clinic | Market | Grocery => {
            let dark = (x / 16 + y / 16) % 2 == 1;
            let base = match finish {
                Clinic if dark => [109, 166, 160],
                Market if dark => [159, 91, 57],
                Grocery if dark => [163, 170, 162],
                _ => [207, 201, 177],
            };
            let seam = if x % 16 == 0 || y % 16 == 0 { -58 } else { 0 };
            (base, seam + grain / 3)
        }
        Plaster => ([196, 176, 136], grain / 2 + patch / 2),
        Carpet => {
            let edge = x.min(31 - x).min(y.min(31 - y));
            let base = if edge == 2 || x.abs_diff(16) + y.abs_diff(16) == 9 {
                [191, 140, 74]
            } else {
                [118, 41, 50]
            };
            (base, grain + patch / 3)
        }
        Gravel if !winter => ([125, 113, 95], grain + patch),
        Gravel => ([169, 191, 211], grain + patch),
    };
    let [r, g, b] = base.map(|v| (v + light).clamp(0, 255) as u8);
    [r, g, b, 255]
}

pub fn material_atlas() -> Vec<u8> {
    use Finish::*;
    let winter = dungeon_core::surface_town::festive();
    let mut rgba = vec![0; ATLAS * ATLAS * 4];
    for swatch in [
        Brick, Boards, Setts, Clinic, Asphalt, Divider, Zebra, Curb, Grass, Plaster, Slate, Market,
        Carpet, Oak, Grocery, Gravel,
    ] {
        let slot = swatch as usize;
        for y in 0..TILE {
            for x in 0..TILE {
                let i = ((slot / 4 * TILE + y) * ATLAS + slot % 4 * TILE + x) * 4;
                rgba[i..i + 4].copy_from_slice(&texel(swatch, x, y, winter));
            }
        }
    }
    rgba
}

fn room_finishes(x: usize, y: usize, dice_house: bool) -> Option<(Finish, Finish)> {
    use Finish::*;
    match (x, y) {
        (2..=8, 2..=7) => Some((Market, Plaster)),
        (16..=22, 2..=7) => Some((Boards, Oak)),
        (2..=8, 11..=16) => Some((Clinic, Clinic)),
        (16..=22, 11..=17) => Some((Boards, Brick)),
        (13..=23, 52..=61) => Some((Carpet, Oak)),
        (10..=14, 68..=79) => Some((Grocery, Plaster)),
        (17..=23, 156..=162) if dice_house => Some((Carpet, Oak)),
        (5..=10, 165..=171) => Some((Boards, Oak)),
        _ => None,
    }
}

pub(crate) fn has_open_sky(x: usize, y: usize, dice_house: bool) -> bool {
    room_finishes(x, y, dice_house).is_none()
}

/// Called only for floor/ceiling and wall sections, before adding props and signs.
/// UV stores the material ID and brightness. The GPU projects world-space UVs
/// to keep wood and brick courses level on walls split by a landing or doorway.
pub(crate) fn paint_cell(vertices: &mut [f32], x: usize, y: usize, tile: i32, dice_house: bool) {
    use Finish::*;
    let room = room_finishes(x, y, dice_house);
    let brightness = 0.96 + f32::from(noise(x, y)) * 0.003;
    for v in vertices.chunks_exact_mut(WORLD_VERTEX_STRIDE) {
        if v[11] != 1.0 {
            continue;
        }
        let finish = if v[5] < -0.8 {
            match room {
                None => {
                    v[11] = SKY;
                    continue;
                }
                Some((Boards | Carpet, _)) => Oak,
                _ => Plaster,
            }
        } else if v[5] > 0.8 {
            match tile {
                2 | 15 | 30 => Grass,
                // The removable shelf has a real floor beneath its static mesh.
                27 if matches!(room, Some((Grocery, _))) => Grocery,
                1 | 5 | 6 | 14 | 20 | 23 | 25 => match room {
                    Some((floor, _)) => floor,
                    None if (19..155).contains(&y) && matches!(tile, 20 | 23 | 25) => {
                        match (x, y) {
                            (2 | 22, _) => Curb,
                            (_, 21..=22 | 66..=67 | 80..=81) => Zebra,
                            (6 | 18, _) if y % 4 < 2 => Divider,
                            _ => Asphalt,
                        }
                    }
                    None if tile == 20 => Setts,
                    None => Gravel,
                },
                // Keep the real animated water, gate and other gameplay tiles.
                _ => continue,
            }
        } else {
            room.map(|(_, wall)| wall)
                .unwrap_or(if y >= 19 { Slate } else { Brick })
        };
        v[6] = finish as u8 as f32;
        v[7] = brightness;
        v[11] = MATERIAL;
    }
}

fn occluded(tiles: &[i32], width: usize, x: f32, y: f32, dx: f32, dy: f32) -> bool {
    let steps = (dx.abs().max(dy.abs()) * SAMPLES as f32).ceil() as usize;
    (1..=steps).any(|i| {
        let t = i as f32 / steps as f32;
        let cell = (y + t * dy) as usize * width + (x + t * dx) as usize;
        matches!(tiles[cell], 4 | 12)
    })
}

/// R/G are steady and flickering light, B is the nearest lantern height in
/// metres divided by eight. Fires are all at 0.55 m above ground.
pub fn lightmap(width: usize, height: usize, tiles: &[i32]) -> Option<Vec<u8>> {
    surface_car_row(width, height)?;
    if tiles.len() != width * height {
        return None;
    }
    let (w, h) = (width * SAMPLES, height * SAMPLES);
    let mut rgba = vec![0u8; w * h * 4];
    let scale = SAMPLES as f32;
    for [x, y, z, fire] in town_lights(height) {
        let radius = if fire > 0.0 { 4.0 } else { 5.0 };
        for py in ((y - radius) * scale) as usize..h.min(((y + radius) * scale).ceil() as usize) {
            for px in ((x - radius) * scale) as usize..w.min(((x + radius) * scale).ceil() as usize)
            {
                let dx = (px as f32 + 0.5) / scale - x;
                let dy = (py as f32 + 0.5) / scale - y;
                let fade = 1.0 - (dx * dx + dy * dy) / (radius * radius);
                if fade <= 0.0 || occluded(tiles, width, x, y, dx, dy) {
                    continue;
                }
                let i = (py * w + px) * 4;
                let brightness = (fade * fade * 255.0) as u8;
                if fire > 0.0 {
                    rgba[i + 1] = rgba[i + 1].saturating_add(brightness);
                } else {
                    if brightness > rgba[i] {
                        rgba[i + 2] = (z * 255.0 / 8.0).round() as u8;
                    }
                    rgba[i] = rgba[i].saturating_add(brightness);
                }
                rgba[i + 3] = 255;
            }
        }
    }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::build_campaign_grid_mesh;
    use dungeon_core::surface_town::{new_town, TownTiles, HEIGHT, WIDTH};

    fn town() -> Vec<i32> {
        new_town(TownTiles {
            wall: 4,
            ground: 1,
            grass: 2,
            paving: 20,
            indoors: 14,
            door: 5,
            statue: 25,
            shelf: 27,
            barricade: 13,
            water: 29,
            exit: 8,
        })
    }

    fn pixel(map: &[u8], x: usize, y: usize) -> &[u8] {
        let i = ((y * SAMPLES + 2) * WIDTH * SAMPLES + x * SAMPLES + 2) * 4;
        &map[i..i + 4]
    }

    #[test]
    fn atlas_has_distinct_opaque_materials() {
        let atlas = material_atlas();
        assert_eq!(atlas.len(), 128 * 128 * 4);
        assert!(atlas.chunks_exact(4).all(|texel| texel[3] == 255));
        let swatches = (0..16)
            .map(|slot| {
                let mut samples = Vec::new();
                for y in 0..TILE {
                    let offset = ((slot / 4 * TILE + y) * ATLAS + slot % 4 * TILE) * 4;
                    samples.extend_from_slice(&atlas[offset..offset + TILE * 4]);
                }
                samples
            })
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(swatches.len(), 16);
    }

    #[test]
    fn mesh_only_paints_town_and_keeps_gate_and_water() {
        let tiles = town();
        let solid: Vec<_> = tiles
            .iter()
            .map(|t| matches!(t, 4 | 5 | 25 | 27 | 13))
            .collect();
        let count = tiles.len();
        let mesh = |depth| {
            build_campaign_grid_mesh(
                WIDTH,
                HEIGHT,
                &solid,
                &tiles,
                &vec![0.0; count],
                &vec![2.8; count],
                &vec![None; count],
                depth,
            )
            .expect("valid level")
        };
        assert!(mesh(1)
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .all(|v| !matches!(v[11], MATERIAL | SKY)));
        let surface = mesh(0);
        let floor = |x: f32, y: f32| {
            surface
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE * 3)
                .find(|v| {
                    let (cx, cy) = v
                        .chunks_exact(WORLD_VERTEX_STRIDE)
                        .fold((0.0, 0.0), |(x, y), v| (x + v[0] / 3.0, y + v[1] / 3.0));
                    v[2] == 0.0 && v[5] > 0.9 && cx.floor() == x && cy.floor() == y
                })
                .map(|v| (v[11], v[6]))
        };
        for cell in dungeon_core::surface_town::GROCERY_SHELVES {
            assert_eq!(
                floor((cell % WIDTH) as f32, (cell / WIDTH) as f32),
                Some((MATERIAL, Finish::Grocery as u8 as f32))
            );
        }
        assert_eq!(
            floor(12., 72.),
            Some((MATERIAL, Finish::Grocery as u8 as f32))
        );
        assert_eq!(
            floor(13., 66.),
            Some((MATERIAL, Finish::Zebra as u8 as f32))
        );
        assert_eq!(
            floor(19., 14.),
            Some((MATERIAL, Finish::Boards as u8 as f32))
        );
        for (x, y) in [(11., 8.), (12., 17.)] {
            assert_eq!(floor(x, y).map(|p| p.0), Some(1.0));
        }
        let sky_vertices = surface
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] == SKY)
            .count();
        // The open motorway keeps the full town below two sky quads per row on average.
        assert!((6..=HEIGHT * 2 * 6).contains(&sky_vertices));
    }

    #[test]
    fn sky_strips_stop_at_walls_pits_height_changes_and_indoor_ceilings() {
        use dungeon_core::surface_town::LEGACY_HEIGHT;

        let area = WIDTH * LEGACY_HEIGHT;
        let mut tiles = vec![4; area];
        for y in [1, 3] {
            tiles[y * WIDTH..(y + 1) * WIDTH].fill(1);
        }
        tiles[WIDTH + 4] = 0;
        tiles[WIDTH + 6] = 4;
        let solid: Vec<_> = tiles.iter().map(|&tile| tile == 4).collect();
        let mut ceilings = vec![2.8; area];
        ceilings[WIDTH + 9..WIDTH + 11].fill(3.0);
        let mesh = build_campaign_grid_mesh(
            WIDTH,
            LEGACY_HEIGHT,
            &solid,
            &tiles,
            &vec![0.; area],
            &ceilings,
            &vec![None; area],
            0,
        )
        .unwrap();
        let mut sky = mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] == SKY);
        for (row, x0, x1, z) in [
            (1, 0, 4, 2.8),
            (1, 5, 6, 2.8),
            (1, 7, 9, 2.8),
            (1, 9, 11, 3.0),
            (1, 11, WIDTH, 2.8),
            (3, 0, 2, 2.8),
            (3, 9, 16, 2.8),
            (3, 23, WIDTH, 2.8),
        ] {
            // Inward-facing triangles retain world XY as UV at both ends.
            for (x, y) in [
                (x0, row),
                (x0, row + 1),
                (x1, row + 1),
                (x0, row),
                (x1, row + 1),
                (x1, row),
            ] {
                let v = sky.next().expect("missing sky vertex");
                assert_eq!(v[..6], [x as f32, y as f32, z, 0., 0., -1.]);
                assert_eq!(v[6..8], v[..2]);
            }
        }
        assert!(sky.next().is_none());
    }

    #[test]
    fn lightmap_separates_campfires_and_upper_lanterns_and_respects_walls() {
        let mut tiles = town();
        assert!(lightmap(WIDTH, HEIGHT, &tiles[..15]).is_none());
        assert!(lightmap(usize::MAX, HEIGHT, &tiles).is_none());
        let rgba = lightmap(WIDTH, HEIGHT, &tiles).expect("town");
        assert_eq!(rgba.len(), WIDTH * HEIGHT * 4 * 4 * 4);
        assert!(pixel(&rgba, 12, 35)[1] > 230);
        assert!(pixel(&rgba, 14, 55)[0] > 220);
        assert!(pixel(&rgba, 14, 55)[2].abs_diff(151) <= 1);
        assert!(pixel(&rgba, 4, 96)[0] > 100);
        tiles[96 * WIDTH + 3] = 4;
        let blocked = lightmap(WIDTH, HEIGHT, &tiles).expect("town");
        assert_eq!(pixel(&blocked, 4, 96)[0], 0);
    }
}
