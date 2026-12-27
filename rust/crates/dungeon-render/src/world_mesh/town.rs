// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven fixtures. Ground props replace known solid tiles only.
//! The light baker and the static mesh use the same world-space layout.

use super::{
    append_profile, append_quad, append_solid_box, append_vertex, ring, WorldMeshError,
    PROP_MATERIAL, WORLD_VERTEX_STRIDE,
};
use dungeon_core::{
    surface_town::{surface_car_row, GROCERY_SHELVES, WIDTH},
    town_jukebox::Speaker,
};

type Color = [f32; 4];
type Point = [f32; 3];
type Mesh = Vec<f32>;
type Draw = Result<(), WorldMeshError>;

pub(super) const GLOW: f32 = 0.76;
const BRASS: Color = [0.50, 0.31, 0.12, PROP_MATERIAL];
const BLACK: Color = [0.058, 0.064, 0.071, PROP_MATERIAL];
const OAK: Color = [0.29, 0.15, 0.067, PROP_MATERIAL];
const BONE: Color = [0.77, 0.69, 0.54, PROP_MATERIAL];
const AMBER: Color = [1.0, 0.58, 0.16, GLOW];
const UV: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
const LAMP_ROWS: [usize; 6] = [68, 82, 96, 110, 124, 138];
const FIRE_ROWS: [usize; 3] = [35, 96, 124];

/// [world X, world Y, absolute Z, fireplace flag]. The width and depth
/// checks belong to the caller, as with surface_car_row.
pub fn town_lights(height: usize) -> impl Iterator<Item = [f32; 4]> {
    const WALL_LIGHTS: [[f32; 4]; 18] = [
        [3.5, 8.17, 2.03, 0.0],
        [17.5, 8.17, 2.03, 0.0],
        [3.5, 10.83, 2.03, 0.0],
        [17.5, 10.83, 2.03, 0.0],
        [3.17, 3.5, 2.12, 0.0],
        [17.17, 4.5, 2.12, 0.0],
        [6.5, 15.83, 2.12, 0.0],
        [17.23, 13.5, 1.74, 0.0],
        [17.23, 15.5, 1.74, 0.0],
        [14.23, 55.5, 4.74, 0.0],
        [19.23, 55.5, 4.74, 0.0],
        [1.17, 28.5, 2.12, 0.0],
        [23.83, 28.5, 2.12, 0.0],
        [1.17, 42.5, 2.12, 0.0],
        [23.83, 42.5, 2.12, 0.0],
        [10.5, 67.83, 2.03, 0.0],
        [14.5, 67.83, 2.03, 0.0],
        [11.17, 73.5, 2.12, 0.0],
    ];
    let curb_lamps = LAMP_ROWS
        .into_iter()
        .flat_map(|y| [2.5, 22.5].map(|x| [x, y as f32 + 0.5, 2.13, 0.0]));
    let cottage = [[6.17, 168.5, 2.12, 0.0], [6.5, 166.79, 0.55, 1.0]]
        .into_iter()
        .filter(move |_| height == dungeon_core::surface_town::HEIGHT);
    let fires = FIRE_ROWS
        .into_iter()
        .map(|y| [12.5, y as f32 + 0.5, 0.55, 1.0]);
    WALL_LIGHTS
        .into_iter()
        .chain([[10.5, 3.5, 0.55, 1.0], [14.5, 3.5, 0.55, 1.0]])
        .chain(curb_lamps)
        .chain(fires)
        .chain(cottage)
        .filter(move |p| {
            surface_car_row(WIDTH, height).is_some()
                && p[1] < height as f32 - 1.0
                && (p[2] < 3.0 || height > 51)
        })
}

fn arcade(v: &mut Mesh, floor: f32) -> Draw {
    let x = dungeon_core::town_arcade::X as f32 + 0.5;
    let y = dungeon_core::town_arcade::WALL_Y as f32 + 1.;
    append_solid_box(
        v,
        [x - 0.44, y, floor],
        [x + 0.44, y + 0.20, floor + 1.83],
        BLACK,
    )?;
    append_solid_box(
        v,
        [x - 0.43, y + 0.2, floor + 0.66],
        [x + 0.43, y + 0.34, floor + 0.79],
        BRASS,
    )?;
    let marquee = Sign {
        center: [x, y + 0.20, floor + 1.62],
        outward: 1.,
    };
    marquee.panel(v, [-0.39, -0.12, 0.39, 0.12], 0.015, OAK)?;
    marquee.write(v, "ЛУНА", 0.027, 0., AMBER)?;
    let glass = Sign {
        center: [x, y + 0.20, floor + 1.19],
        outward: 1.,
    };
    for (shift, mark) in [(-0.24, "X"), (0., "O"), (0.24, "+")] {
        glass.panel(v, [shift - 0.105, -0.14, shift + 0.105, 0.14], 0.016, BRASS)?;
        glass.panel(
            v,
            [shift - 0.083, -0.107, shift + 0.083, 0.107],
            0.019,
            BLACK,
        )?;
        glass.write(v, mark, 0.025, shift, AMBER)?;
    }
    append_solid_box(
        v,
        [x + 0.30, y + 0.28, floor + 0.79],
        [x + 0.37, y + 0.35, floor + 0.85],
        AMBER,
    )
}

/// Attach facade signs to actual doorways and sconces to surviving walls.
/// The upper inn already mounts two of these lanterns in its own mesh pass.
pub(super) fn append_details(
    v: &mut Mesh,
    height: usize,
    tiles: &[i32],
    floors: &[f32],
    walls: &[bool],
    show_upper_inn: bool,
) -> Draw {
    if dungeon_core::surface_town::festive() && tiles[9 * WIDTH + 12] == 25 {
        for (x, kind) in [(11, 1), (13, 2)] {
            let cell = 10 * WIDTH + x;
            if !walls[cell] && tiles[cell] == 29 {
                super::holiday::launcher(v, x as f32 + 0.5, floors[cell], kind)?;
            }
        }
    }
    for [x, y, z, fire] in town_lights(height) {
        if fire > 0.0 || z > 3.0 {
            continue;
        }
        let cell = y as usize * WIDTH + x as usize;
        if walls[cell] || tiles[cell] == 25 {
            continue;
        }
        let anchor = if x.fract() < 0.3 {
            cell - 1
        } else if x.fract() > 0.7 {
            cell + 1
        } else if y.fract() < 0.3 {
            cell - WIDTH
        } else if y.fract() > 0.7 {
            cell + WIDTH
        } else {
            continue;
        };
        if walls[anchor] {
            if x as usize == 17 && matches!(y as usize, 13 | 15) {
                super::append_tavern_lantern(v, x as usize, y as usize, floors[cell])?;
            } else {
                lantern(v, [x, y, z + floors[cell]])?;
            }
        }
    }
    for (x, y, title, tint) in [
        (5, 7, "ЛАВКА", [0.25, 0.13, 0.04, PROP_MATERIAL]),
        (19, 7, "АРХИВ", [0.04, 0.13, 0.18, PROP_MATERIAL]),
        (5, 11, "МЕД + СКЛАД", [0.035, 0.17, 0.11, PROP_MATERIAL]),
        (19, 11, "ВОЮЩИЙ ВОЛК", [0.22, 0.052, 0.031, PROP_MATERIAL]),
        (20, 162, "КОСТИ", [0.02, 0.14, 0.11, PROP_MATERIAL]),
        (12, 68, "ПЯТЁРОЧКА", [0.36, 0.021, 0.017, PROP_MATERIAL]),
    ] {
        let cell = x + y * WIDTH;
        if !matches!(tiles.get(cell), Some(5 | 6)) || !walls[cell - 1] || !walls[cell + 1] {
            continue;
        }
        facade(v, x, y, title, tint)?;
    }
    if show_upper_inn
        && tiles.get(59 * WIDTH + 18) == Some(&14)
        && walls[58 * WIDTH + 18]
        && floors[59 * WIDTH + 18] == dungeon_core::surface_town::INN_FLOOR
    {
        let hall = Sign {
            center: [18.5, 59., 4.77],
            outward: 1.,
        };
        hall.panel(v, [-0.84, -0.23, 0.84, 0.23], 0.022, OAK)?;
        hall.write(v, "НОМЕРА", 0.042, 0., AMBER)?;
    }
    if height == dungeon_core::surface_town::HEIGHT {
        let cell = dungeon_core::town_arcade::CELL;
        if walls[cell] && !walls[cell + WIDTH] {
            arcade(v, floors[cell + WIDTH])?;
        }
    }
    // Direct drivers down the western bypass at the end of the original loop.
    if matches!(tiles.get(68 * WIDTH + 12), Some(5 | 6))
        && walls[50 * WIDTH + 12..50 * WIDTH + 19]
            .iter()
            .all(|wall| *wall)
    {
        let guide = Sign {
            center: [15.5, 50., 1.56],
            outward: -1.,
        };
        guide.panel(v, [-2.91, -0.51, 2.91, 0.51], 0.025, BONE)?;
        guide.panel(
            v,
            [-2.84, -0.44, 2.84, 0.44],
            0.037,
            [0.04, 0.19, 0.09, PROP_MATERIAL],
        )?;
        guide.write(v, "← ПЯТЁРОЧКА", 0.080, 0., [0.9, 0.83, 0.65, GLOW])?;
    }
    if let Some(speaker) = Speaker::new(WIDTH, height) {
        if !walls[speaker.cell] && walls[speaker.wall()] {
            append_jukebox(v, speaker, floors[speaker.cell])?;
        }
    }
    Ok(())
}

fn append_jukebox(v: &mut Mesh, speaker: Speaker, floor: f32) -> Draw {
    // Reuse the existing sign primitives in an outward +Y local frame,
    // then turn the whole prop (including its normals) toward the spawn.
    let first = v.len();
    let outward = 1.;
    let shell = Sign {
        center: [0., 0., floor + 0.99],
        outward,
    };
    let a = shell.point(-0.36, -0.37, 0.018);
    let b = shell.point(0.36, 0.37, 0.36);
    append_solid_box(
        v,
        [a[0].min(b[0]), a[1].min(b[1]), a[2]],
        [a[0].max(b[0]), a[1].max(b[1]), b[2]],
        OAK,
    )?;
    shell.panel(v, [-0.31, -0.32, 0.31, 0.32], 0.363, BLACK)?;
    let grille = Sign {
        center: [0., 0., floor + 0.95],
        outward,
    };
    for (radius, offset, tint) in [
        (0.247, 0.366, BRASS),
        (0.217, 0.369, [0.14, 0.15, 0.16, PROP_MATERIAL]),
        (0.075, 0.372, [0.25, 0.24, 0.22, PROP_MATERIAL]),
    ] {
        // Chord strips retain the same winding as ordinary facade signs.
        for i in 0..12 {
            let bottom = (i as f32 / 6. - 1.) * radius;
            let top = bottom + radius / 6.;
            let middle = (top + bottom) * 0.5;
            let chord = (radius * radius - middle * middle).sqrt();
            grille.panel(v, [-chord, bottom, chord, top], offset, tint)?;
        }
    }
    // A visible little control plate identifies the fascia as usable.
    shell.panel(v, [-0.29, 0.20, 0.29, 0.32], 0.370, BRASS)?;
    shell.panel(v, [-0.275, 0.212, 0.275, 0.307], 0.371, BLACK)?;
    shell.panel(
        v,
        [-0.215, 0.230, -0.139, 0.289],
        0.374,
        [0.21, 0.62, 0.29, PROP_MATERIAL],
    )?;
    shell.panel(v, [-0.103, 0.230, -0.027, 0.289], 0.374, AMBER)?;
    shell.panel(v, [0.080, 0.247, 0.224, 0.273], 0.375, BONE)?;
    let heading = Sign {
        center: [0., 0., floor + 1.79],
        outward,
    };
    heading.panel(v, [-0.749, -0.325, 0.749, 0.325], 0.057, BRASS)?;
    heading.panel(v, [-0.721, -0.297, 0.721, 0.297], 0.068, BLACK)?;
    for (text, z, pitch, color) in [
        ("МУЗЫКАЛЬНАЯ", 0.171, 0.021, AMBER),
        ("ШАРМАНКА", -0.005, 0.021, AMBER),
        ("MUSIC JUKEBOX", -0.197, 0.017, [0.88, 0.84, 0.68, GLOW]),
    ] {
        Sign {
            center: [heading.center[0], heading.center[1], heading.center[2] + z],
            outward,
        }
        .write(v, text, pitch, 0., color)?;
    }
    let [wall_x, wall_y] = speaker.mount_point();
    for vertex in v[first..].chunks_exact_mut(WORLD_VERTEX_STRIDE) {
        let (local_x, local_y) = (vertex[0], vertex[1]);
        let (normal_x, normal_y) = (vertex[3], vertex[4]);
        vertex[0] = wall_x - local_y;
        vertex[1] = wall_y + local_x;
        vertex[3] = -normal_y;
        vertex[4] = normal_x;
    }
    Ok(())
}

pub(super) fn append_furniture(
    v: &mut Mesh,
    x: usize,
    y: usize,
    floor: f32,
    tile: i32,
) -> Result<bool, WorldMeshError> {
    match (x, y, tile) {
        (10 | 14, 3, 25) => campfire(v, x, y, floor)?,
        (12, 9, 25) if dungeon_core::surface_town::festive() => new_year_tree(v, x, y, floor)?,
        (12, 9, 25) => fountain(v, x, y, floor)?,
        (12, _, 25) if FIRE_ROWS.contains(&y) => campfire(v, x, y, floor)?,
        (12, 40 | 87 | 112, 25) => pine(v, x, y, floor)?,
        (2 | 22, _, 25) if LAMP_ROWS.contains(&y) => {
            let brass = [0.48, 0.31, 0.13];
            let iron = [0.08, 0.083, 0.095];
            append_profile(
                v,
                x,
                y,
                floor,
                &[
                    ring(0., 0.24, iron),
                    ring(0.17, 0.21, brass),
                    ring(0.20, 0.21, iron),
                    ring(0.32, 0.094, iron),
                    ring(1.80, 0.064, brass),
                    ring(1.95, 0.13, brass),
                ],
                6,
            )?;
            lantern(v, [x as f32 + 0.5, y as f32 + 0.5, floor + 2.13])?;
        }
        (_, _, 27) => {
            let Some(id) = GROCERY_SHELVES
                .iter()
                .position(|&cell| cell == y * WIDTH + x)
            else {
                return Ok(false);
            };
            groceries(v, x, y, floor, id)?;
        }
        (13, 70, 13) => register(v, x, y, floor)?,
        (18 | 22, 159, 13) => {
            let x = x as f32;
            let y = y as f32;
            let mut piece = |a: Point, b: Point, c| {
                append_solid_box(
                    v,
                    [x + a[0], y + a[1], floor + a[2]],
                    [x + b[0], y + b[1], floor + b[2]],
                    c,
                )
            };
            piece([0.32, 0.32, 0.], [0.68, 0.68, 0.78], OAK)?;
            piece([0.04, 0.04, 0.78], [0.96, 0.96, 0.86], BRASS)?;
            piece(
                [0.08, 0.08, 0.86],
                [0.92, 0.92, 0.88],
                [0.015, 0.22, 0.13, PROP_MATERIAL],
            )?;
            for u in [0.27, 0.54] {
                piece([u, 0.41, 0.88], [u + 0.15, 0.56, 1.03], BONE)?;
                for d in [0.03, 0.10] {
                    piece(
                        [u + d, 0.41 + d, 1.03],
                        [u + d + 0.025, 0.435 + d, 1.036],
                        BLACK,
                    )?;
                }
            }
            piece([0.16, 0.18, 0.88], [0.27, 0.29, 1.12], AMBER)?;
        }
        (18, 160 | 165, 25) | (20, 170, 25) | (19, 176, 25) => pine(v, x, y, floor)?,
        (6, 166, 13) => {
            // Fireplace in the cottage's actual blocked furniture cell.
            append_solid_box(
                v,
                [6.10, 166.10, floor],
                [6.90, 166.90, floor + 0.25],
                BLACK,
            )?;
            append_solid_box(
                v,
                [6.16, 166.17, floor + 0.25],
                [6.84, 166.83, floor + 0.82],
                OAK,
            )?;
            append_solid_box(
                v,
                [6.25, 166.83, floor + 0.32],
                [6.75, 166.86, floor + 0.65],
                AMBER,
            )?;
            append_solid_box(
                v,
                [6.10, 166.10, floor + 0.82],
                [6.90, 166.90, floor + 0.91],
                BRASS,
            )?;
        }
        (7, 170, 13) => {
            append_solid_box(v, [7.12, 170.12, floor], [7.88, 170.88, floor + 0.40], OAK)?;
            append_solid_box(
                v,
                [7.16, 170.16, floor + 0.40],
                [7.84, 170.84, floor + 0.51],
                BONE,
            )?;
            append_solid_box(
                v,
                [7.16, 170.69, floor + 0.51],
                [7.84, 170.84, floor + 0.62],
                OAK,
            )?;
        }
        (3, 174, 13) => {
            // A west-facing bench on an existing collision cell.
            for y in [174.13, 174.79] {
                append_solid_box(v, [3.16, y, floor], [3.84, y + 0.10, floor + 0.45], BLACK)?;
            }
            append_solid_box(
                v,
                [3.12, 174.08, floor + 0.43],
                [3.88, 174.92, floor + 0.51],
                OAK,
            )?;
            append_solid_box(
                v,
                [3.76, 174.08, floor + 0.51],
                [3.88, 174.92, floor + 0.94],
                OAK,
            )?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn lantern(v: &mut Mesh, [x, y, z]: Point) -> Draw {
    let mut part = |r: f32, low: f32, high: f32, color| {
        append_solid_box(v, [x - r, y - r, z + low], [x + r, y + r, z + high], color)
    };
    part(0.117, -0.14, 0.14, AMBER)?;
    part(0.165, -0.20, -0.14, BLACK)?;
    part(0.137, -0.14, -0.123, BRASS)?;
    part(0.174, 0.135, 0.19, BLACK)?;
    part(0.109, 0.19, 0.239, BRASS)?;
    part(0.042, 0.239, 0.287, BLACK)?;
    for dx in [-0.12, 0.12] {
        for dy in [-0.12, 0.12] {
            append_solid_box(
                v,
                [x + dx - 0.014, y + dy - 0.014, z - 0.135],
                [x + dx + 0.014, y + dy + 0.014, z + 0.14],
                BLACK,
            )?;
        }
    }
    Ok(())
}

fn pine(v: &mut Mesh, x: usize, y: usize, z: f32) -> Draw {
    let bark = [0.19, 0.10, 0.04];
    append_profile(
        v,
        x,
        y,
        z,
        &[ring(0., 0.12, bark), ring(0.84, 0.09, bark)],
        6,
    )?;
    for (h, r, top, color) in [
        (0.41, 0.48, 1.56, [0.053, 0.16, 0.118]),
        (0.93, 0.44, 2.01, [0.08, 0.22, 0.14]),
        (1.46, 0.36, 2.40, [0.105, 0.24, 0.175]),
        (1.94, 0.26, 2.68, [0.13, 0.31, 0.195]),
    ] {
        append_profile(
            v,
            x,
            y,
            z,
            &[
                ring(h, 0., [0.033, 0.085, 0.05]),
                ring(h, r, color),
                ring(top, 0., color),
            ],
            7,
        )?;
    }
    Ok(())
}

fn campfire(v: &mut Mesh, x: usize, y: usize, z: f32) -> Draw {
    let rock = [0.245, 0.21, 0.173];
    let ash = [0.07, 0.054, 0.033];
    append_profile(
        v,
        x,
        y,
        z,
        &[
            ring(0., 0.44, rock),
            ring(0.18, 0.46, rock),
            ring(0.235, 0.37, ash),
            ring(0.15, 0.32, [0.59, 0.1, 0.015]),
            ring(0.15, 0., ash),
        ],
        9,
    )?;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    for shift in [-0.14, 0.14] {
        append_solid_box(
            v,
            [cx - 0.26, cy + shift - 0.05, z + 0.15],
            [cx + 0.26, cy + shift + 0.05, z + 0.26],
            BLACK,
        )?;
        append_solid_box(
            v,
            [cx + shift - 0.05, cy - 0.26, z + 0.26],
            [cx + shift + 0.05, cy + 0.26, z + 0.35],
            OAK,
        )?;
    }
    let orange = [0.99, 0.18, 0.027];
    let gold = [1., 0.69, 0.16];
    let begin = v.len();
    for (a, b, r, h) in [
        (0., 0., 0.175, 0.97),
        (-0.18, 0.06, 0.11, 0.70),
        (0.16, 0.02, 0.10, 0.62),
        (0.03, -0.18, 0.105, 0.54),
    ] {
        let from = v.len();
        append_profile(
            v,
            x,
            y,
            z,
            &[
                ring(0.23, r * 0.8, orange),
                ring(0.38, r, gold),
                ring(h, 0., gold),
            ],
            5,
        )?;
        for vertex in v[from..].chunks_exact_mut(WORLD_VERTEX_STRIDE) {
            vertex[0] += a;
            vertex[1] += b;
        }
    }
    for [dx, dy, h] in [
        [0.17, 0.11, 0.83],
        [-0.16, 0.06, 0.95],
        [0.09, -0.05, 1.1],
        [-0.05, -0.08, 1.24],
    ] {
        append_solid_box(
            v,
            [cx + dx, cy + dy, z + h],
            [cx + dx + 0.022, cy + dy + 0.022, z + h + 0.038],
            AMBER,
        )?;
    }
    for vertex in v[begin..].chunks_exact_mut(WORLD_VERTEX_STRIDE) {
        vertex[11] = GLOW;
    }
    Ok(())
}

fn fountain(v: &mut Mesh, x: usize, y: usize, z: f32) -> Draw {
    let stone = [0.35, 0.34, 0.30];
    let rim = [0.50, 0.42, 0.28];
    let pool = [0.085, 0.285, 0.33];
    append_profile(
        v,
        x,
        y,
        z,
        &[
            ring(0., 0.40, stone),
            ring(0.31, 0.48, rim),
            ring(0.37, 0.48, rim),
            ring(0.37, 0.41, stone),
            ring(0.31, 0.41, pool),
            ring(0.31, 0.086, stone),
            ring(0.87, 0.105, stone),
            ring(1.07, 0.30, rim),
            ring(1.12, 0.30, pool),
            ring(1.12, 0.055, pool),
            ring(1.50, 0., pool),
        ],
        12,
    )?;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let foam = [0.32, 0.61, 0.62, PROP_MATERIAL];
    for d in [-1.0, 1.0] {
        let edge = 0.308 * d;
        append_solid_box(
            v,
            [cx - 0.041, cy + edge - 0.015, z + 0.31],
            [cx + 0.041, cy + edge + 0.015, z + 1.12],
            foam,
        )?;
        append_solid_box(
            v,
            [cx + edge - 0.015, cy - 0.041, z + 0.31],
            [cx + edge + 0.015, cy + 0.041, z + 1.12],
            foam,
        )?;
    }
    Ok(())
}

const BULBS: [Color; 4] = [
    [1.0, 0.055, 0.045, GLOW],
    AMBER,
    [0.25, 0.74, 1.0, GLOW],
    [1.0, 0.88, 0.52, GLOW],
];

/// Keep the stone basin and the original statue footprint, including on old saves.
fn new_year_tree(v: &mut Mesh, x: usize, y: usize, z: f32) -> Draw {
    let stone = [0.35, 0.34, 0.30];
    let snow = [0.81, 0.91, 0.99];
    let bark = [0.27, 0.13, 0.06];
    append_profile(
        v,
        x,
        y,
        z,
        &[
            ring(0., 0.40, stone),
            ring(0.24, 0.48, stone),
            ring(0.30, 0.48, snow),
            ring(0.34, 0.11, bark),
            ring(0.68, 0.10, bark),
        ],
        12,
    )?;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    for (tier, (h, r)) in [(0.55, 0.48), (0.97, 0.42), (1.39, 0.34), (1.81, 0.25)]
        .into_iter()
        .enumerate()
    {
        let needles = [0.035, 0.22 + tier as f32 * 0.035, 0.155];
        append_profile(
            v,
            x,
            y,
            z,
            &[
                ring(h, 0., [0.02, 0.09, 0.06]),
                ring(h, r, snow),
                ring(h + 0.055, r * 0.93, needles),
                ring(h + 0.73, 0., needles),
            ],
            12,
        )?;
        for i in 0..8 {
            let angle = (i as f32 + tier as f32 * 0.5) * core::f32::consts::FRAC_PI_4;
            let rise = if i % 2 == 0 { 0.12 } else { 0.21 };
            let radius = r * (1. - rise / 0.73);
            let a = cx + radius * angle.cos();
            let b = cy + radius * angle.sin();
            let c = z + h + rise;
            append_solid_box(
                v,
                [a - 0.035, b - 0.035, c - 0.035],
                [a + 0.035, b + 0.035, c + 0.035],
                BULBS[(tier + i) % 4],
            )?;
        }
    }
    // A faceted gold star, visible from both approaches to the square.
    let tip = |i: usize| {
        let angle = i as f32 * core::f32::consts::TAU / 10.;
        let r = if i % 2 == 0 { 0.19 } else { 0.084 };
        [cx + r * angle.sin(), cy, z + 2.59 + r * angle.cos()]
    };
    for side in [-1., 1.] {
        for i in 0..10 {
            let (a, b) = if side > 0. {
                (tip(i), tip(i + 1))
            } else {
                (tip(i + 1), tip(i))
            };
            for point in [[cx, cy + side * 0.065, z + 2.59], a, b] {
                append_vertex(
                    v,
                    point,
                    [0., side, 0.],
                    [0., 0.],
                    if i % 2 == 0 { AMBER } else { BULBS[3] },
                )?;
            }
        }
    }
    super::holiday::gifts(v, z)
}

// The window-facing checkout and aisle-facing packages stay inside their
// blocked footprints even if the saved terrain in an adjacent cell changes.
fn register(v: &mut Mesh, x: usize, y: usize, z: f32) -> Draw {
    let (x, y) = (x as f32, y as f32);
    let red = [0.43, 0.035, 0.02, PROP_MATERIAL];
    append_solid_box(
        v,
        [x + 0.09, y + 0.07, z],
        [x + 0.92, y + 0.93, z + 0.86],
        red,
    )?;
    append_solid_box(
        v,
        [x + 0.05, y + 0.03, z + 0.86],
        [x + 0.97, y + 0.97, z + 0.92],
        BLACK,
    )?;
    append_solid_box(
        v,
        [x + 0.06, y + 0.07, z + 0.66],
        [x + 0.09, y + 0.93, z + 0.71],
        BONE,
    )?;
    append_solid_box(
        v,
        [x + 0.23, y + 0.51, z + 0.92],
        [x + 0.65, y + 0.84, z + 1.04],
        BONE,
    )?;
    append_solid_box(
        v,
        [x + 0.40, y + 0.65, z + 1.04],
        [x + 0.46, y + 0.72, z + 1.25],
        BLACK,
    )?;
    append_solid_box(
        v,
        [x + 0.37, y + 0.48, z + 1.22],
        [x + 0.49, y + 0.87, z + 1.42],
        BLACK,
    )?;
    append_solid_box(
        v,
        [x + 0.363, y + 0.52, z + 1.255],
        [x + 0.37, y + 0.83, z + 1.385],
        [0.07, 0.7, 0.41, GLOW],
    )?;
    append_solid_box(
        v,
        [x + 0.13, y + 0.18, z + 0.92],
        [x + 0.43, y + 0.35, z + 0.97],
        red,
    )
}

/// LAB reuses the final two authored shelf footprints. The shop keeps
/// its original eight IDs, geometry tags and legacy navigation when disabled.
pub(super) fn lab_stock(v: &mut Mesh, x: usize, y: usize, z: f32) -> Result<bool, WorldMeshError> {
    let Some(id) = GROCERY_SHELVES
        .iter()
        .position(|&cell| cell == y * WIDTH + x)
    else {
        return Ok(false);
    };
    if id < 6 {
        return Ok(false);
    }
    let mut part = |a: Point, b: Point, mut color: Color, loose: bool| {
        color[3] = (2 + id + 8 * usize::from(loose)) as f32;
        let world = |p: Point| [x as f32 + p[0], y as f32 + p[1], z + p[2]];
        append_solid_box(v, world(a), world(b), color)
    };
    if id == 6 {
        // Slatted empty crates. Only the top crate breaks away on a dent.
        for i in 0..3 {
            let base = i as f32 * 0.59;
            let loose = i == 2;
            part([0.06, 0.06, base], [0.94, 0.94, base + 0.05], BLACK, loose)?;
            for a in [0.06, 0.87] {
                part(
                    [a, 0.06, base],
                    [a + 0.07, 0.94, base + 0.58],
                    [0.38, 0.21, 0.09, 1.],
                    loose,
                )?;
                part(
                    [0.13, a, base],
                    [0.87, a + 0.07, base + 0.58],
                    [0.29, 0.15, 0.08, 1.],
                    loose,
                )?;
            }
            for h in [0.06, 0.46] {
                part(
                    [0.94, 0.06, base + h],
                    [0.97, 0.94, base + h + 0.06],
                    BRASS,
                    loose,
                )?;
            }
        }
    } else {
        // Illuminated counter with a detachable product display.
        part(
            [0.07, 0.04, 0.],
            [0.94, 0.96, 0.91],
            [0.10, 0.25, 0.28, 1.],
            false,
        )?;
        part(
            [0.02, 0.02, 0.91],
            [0.97, 0.98, 1.],
            [0.55, 0.65, 0.63, 1.],
            false,
        )?;
        for a in [0.08, 0.86] {
            part([0.78, a, 1.], [0.85, a + 0.06, 1.78], BLACK, true)?;
        }
        part(
            [0.09, 0.04, 1.7],
            [0.92, 0.96, 1.82],
            [0.95, 0.46, 0.09, 1.],
            true,
        )?;
        for i in 0..4 {
            let a = 0.1 + 0.2 * i as f32;
            part(
                [0.22, a, 1.],
                [0.58, a + 0.16, 1.38],
                [0.62, 0.12, 0.08, 1.],
                true,
            )?;
            part(
                [0.2, a, 1.14],
                [0.22, a + 0.16, 1.24],
                [0.98, 0.8, 0.42, 1.],
                true,
            )?;
        }
    }
    Ok(true)
}

// ColorUnpacked is a float attribute. Material IDs 2..=9 are structural
// parts; 10..=17 break away on the first hit. The shader restores opaque
// alpha. Original RGB, UV, positions and bounds survive reset unchanged.
fn groceries(v: &mut Mesh, x: usize, y: usize, z: f32, id: usize) -> Draw {
    let (u, w) = (x as f32, y as f32);
    // Reflect the shelf depth on the east side of the aisle.
    let mut part = |lo: Point, hi: Point, mut color: Color| {
        // Tag whole boxes so no surviving triangle can span a missing part.
        color[3] = (2 + id + if lo[2] >= 1.18 { 8 } else { 0 }) as f32;
        let (a, b) = if x == 11 {
            (lo[0], hi[0])
        } else {
            (1. - hi[0], 1. - lo[0])
        };
        append_solid_box(
            v,
            [u + a, w + lo[1], z + lo[2]],
            [u + b, w + hi[1], z + hi[2]],
            color,
        )
    };
    let enamel = [0.41, 0.43, 0.37, PROP_MATERIAL];
    part([0.05, 0.01, 0.], [0.18, 0.99, 1.86], enamel)?;
    part([0.18, 0.01, 0.], [0.88, 0.99, 0.12], BLACK)?;
    part(
        [0.18, 0.01, 1.72],
        [0.91, 0.99, 1.86],
        [0.46, 0.025, 0.016, PROP_MATERIAL],
    )?;
    let flavors = [
        [0.78, 0.24, 0.046, PROP_MATERIAL],
        [0.41, 0.045, 0.025, PROP_MATERIAL],
        [0.08, 0.32, 0.17, PROP_MATERIAL],
        [0.17, 0.28, 0.42, PROP_MATERIAL],
    ];
    for (i, h) in [0.12, 0.65, 1.18].into_iter().enumerate() {
        part([0.18, 0.01, h], [0.92, 0.99, h + 0.05], enamel)?;
        part([0.92, 0.16, h], [0.925, 0.45, h + 0.05], BRASS)?;
        for (j, side) in [0.1, 0.40, 0.70].into_iter().enumerate() {
            let index = (y + i + x) % 4;
            let top = h + 0.35 + 0.035 * ((j + y) % 3) as f32;
            part(
                [0.40, side, h + 0.05],
                [0.79, side + 0.20, top],
                flavors[index],
            )?;
            part([0.79, side, h + 0.16], [0.80, side + 0.20, h + 0.26], BONE)?;
            if index == 2 {
                part(
                    [0.53, side + 0.045, top],
                    [0.66, side + 0.155, top + 0.085],
                    BRASS,
                )?;
            }
        }
    }
    Ok(())
}

/// A horizontal sign is authored in viewer space. Looking north reverses
/// world X, so reverse the glyph advance as well as the quad winding.
struct Sign {
    center: Point,
    outward: f32,
}

impl Sign {
    fn point(&self, u: f32, v: f32, offset: f32) -> Point {
        [
            self.center[0] - u * self.outward,
            self.center[1] + offset * self.outward,
            self.center[2] + v,
        ]
    }
    fn panel(&self, v: &mut Mesh, rect: [f32; 4], offset: f32, color: Color) -> Draw {
        let [left, bottom, right, top] = rect;
        append_quad(
            v,
            [
                self.point(left, bottom, offset),
                self.point(right, bottom, offset),
                self.point(right, top, offset),
                self.point(left, top, offset),
            ],
            [0., self.outward, 0.],
            color,
            UV,
        )
    }
    fn write(&self, v: &mut Mesh, title: &str, pitch: f32, shift: f32, color: Color) -> Draw {
        let start = shift - (title.chars().count() as f32 * 6. - 1.) * pitch * 0.5;
        for (index, c) in title.chars().enumerate() {
            let start = start + index as f32 * 6. * pitch;
            for (y, bits) in glyph(c).iter().enumerate() {
                let top = (3.5 - y as f32) * pitch;
                let mut x = 0;
                while x < 5 {
                    if bits & (16 >> x) == 0 {
                        x += 1;
                        continue;
                    }
                    let begin = x;
                    while x < 5 && bits & (16 >> x) != 0 {
                        x += 1;
                    }
                    self.panel(
                        v,
                        [
                            start + begin as f32 * pitch,
                            top - pitch,
                            start + x as f32 * pitch,
                            top,
                        ],
                        0.088,
                        color,
                    )?;
                }
            }
        }
        Ok(())
    }
}

fn facade(v: &mut Mesh, x: usize, y: usize, title: &str, tint: Color) -> Draw {
    if y == 162 {
        // Stepped slate eaves and a brass ridge above the gaming hall.
        for i in 0..5 {
            let inset = i as f32 * 0.68;
            let z = 2.76 + i as f32 * 0.24;
            append_solid_box(
                v,
                [16.85 + inset, 155.85 + inset, z],
                [24.15 - inset, 163.15 - inset, z + 0.24],
                if i == 4 { BRASS } else { BLACK },
            )?;
        }
        for x in [18.5, 22.5] {
            lantern(v, [x, 163.17, 2.05])?;
        }
    }
    let south = matches!(y, 7 | 162);
    let wall = if south { y as f32 + 1. } else { y as f32 };
    let sign = Sign {
        center: [x as f32 + 0.5, wall, 2.46],
        outward: if south { 1. } else { -1. },
    };
    let shop = y == 68;
    let half = if shop { 1.88 } else { 1.81 };
    let a = sign.point(-half, -0.261, 0.002);
    let b = sign.point(half, 0.261, 0.073);
    append_solid_box(
        v,
        [a[0].min(b[0]), a[1].min(b[1]), a[2]],
        [a[0].max(b[0]), a[1].max(b[1]), b[2]],
        BLACK,
    )?;
    sign.panel(v, [-half + 0.04, -0.238, half - 0.04, 0.238], 0.076, tint)?;
    if dungeon_core::surface_town::festive() {
        // Hang a shallow arc of lights below the lettering, clear of the doorway.
        for i in 0..17 {
            let u = (i as f32 - 8.) * 0.21;
            let h = -0.37 + 0.04 * u * u;
            sign.panel(
                v,
                [u - 0.038, h - 0.044, u + 0.038, h + 0.044],
                0.09,
                BULBS[i % 4],
            )?;
        }
    }
    let trim = if shop {
        [0.18, 0.62, 0.24, GLOW]
    } else {
        BRASS
    };
    for h in [-0.236, 0.211] {
        sign.panel(v, [-half + 0.04, h, half - 0.04, h + 0.025], 0.081, trim)?;
    }
    let letters = if shop {
        [0.98, 0.97, 0.82, GLOW]
    } else {
        [0.95, 0.73, 0.36, GLOW]
    };
    sign.write(
        v,
        title,
        if shop { 0.054 } else { 0.051 },
        if shop { 0.22 } else { 0. },
        letters,
    )?;
    if shop {
        // Red roundel, curled white five and a green leaf. The badge hangs
        // to the left of the entrance, away from the sliding player volume.
        let badge = Sign {
            center: [x as f32 - 0.62, wall, 1.49],
            outward: -1.,
        };
        for (r, offset, color) in [
            (0.51, 0.031, BONE),
            (0.466, 0.041, [0.78, 0.036, 0.02, GLOW]),
        ] {
            for i in 0..20 {
                let angle = i as f32 * core::f32::consts::TAU / 20.;
                let end = (i + 1) as f32 * core::f32::consts::TAU / 20.;
                for p in [
                    badge.point(0., 0., offset),
                    badge.point(r * angle.cos(), r * angle.sin(), offset),
                    badge.point(r * end.cos(), r * end.sin(), offset),
                ] {
                    append_vertex(v, p, [0., -1., 0.], [0., 0.], color)?;
                }
            }
        }
        badge.write(v, "5", 0.089, 0., letters)?;
        append_quad(
            v,
            [
                badge.point(0.05, 0.36, 0.096),
                badge.point(0.22, 0.37, 0.096),
                badge.point(0.41, 0.62, 0.096),
                badge.point(0.18, 0.565, 0.096),
            ],
            [0., -1., 0.],
            trim,
            UV,
        )?;
        sign.panel(v, [-1.66, -0.14, -1.34, 0.14], 0.086, trim)?;
        sign.write(v, "5", 0.032, -1.50, letters)?;
    } else {
        // A recessed glowing louvered window on the far side of the door.
        let window = Sign {
            center: [x as f32 + 2.42, wall, 1.52],
            outward: sign.outward,
        };
        window.panel(v, [-0.71, -0.58, 0.71, 0.58], 0.012, BLACK)?;
        for left in [-0.64, 0.03] {
            for h in [-0.50, 0.03] {
                window.panel(
                    v,
                    [left, h, left + 0.61, h + 0.47],
                    0.026,
                    [0.51, 0.33, 0.16, GLOW],
                )?;
            }
        }
        for h in [0.29, 0.42, 0.55] {
            window.panel(v, [-0.69, h, 0.69, h + 0.065], 0.045, OAK)?;
        }
        if x == 19 && y == 11 {
            // Brass wolf crest with two pinpoints of amber in the eyes.
            let crest = Sign {
                center: [18.45, wall, 1.52],
                outward: -1.,
            };
            crest.panel(v, [-0.45, -0.48, 0.45, 0.48], 0.03, BLACK)?;
            for side in [-1., 1.] {
                for [a, b, c, d] in [
                    [0.02, 0.16, 0.27, 0.06],
                    [0.27, 0.06, 0.38, 0.40],
                    [0.27, 0.06, 0.39, -0.07],
                    [0.39, -0.07, 0.07, -0.36],
                    [0.07, -0.36, 0.0, -0.15],
                ] {
                    append_quad(
                        v,
                        [
                            crest.point(side * a, b, 0.045),
                            crest.point(side * c, d, 0.045),
                            crest.point(side * c * 0.65, d * 0.65, 0.045),
                            crest.point(side * a * 0.65, b * 0.65, 0.045),
                        ],
                        [0., -1., 0.],
                        BRASS,
                        UV,
                    )?;
                }
                crest.panel(
                    v,
                    [0.084 * side, -0.047, 0.185 * side, -0.006],
                    0.052,
                    AMBER,
                )?;
            }
        }
    }
    Ok(())
}

// Five-bit Cyrillic capitals for these fixed, diegetic shop signs.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'А' => [14, 17, 17, 31, 17, 17, 17],
        'В' => [30, 17, 17, 30, 17, 17, 30],
        'Д' => [14, 10, 10, 10, 10, 31, 17],
        'Е' => [31, 16, 16, 30, 16, 16, 31],
        'Ё' => [10, 0, 31, 16, 30, 16, 31],
        'И' => [17, 17, 19, 21, 25, 17, 17],
        'Й' => [10, 4, 17, 19, 21, 25, 17],
        'К' => [17, 18, 20, 24, 20, 18, 17],
        'Л' => [15, 9, 9, 9, 9, 9, 17],
        'М' => [17, 27, 21, 21, 17, 17, 17],
        'Н' => [17, 17, 17, 31, 17, 17, 17],
        'О' => [14, 17, 17, 17, 17, 17, 14],
        'П' => [31, 17, 17, 17, 17, 17, 17],
        'Р' => [30, 17, 17, 30, 16, 16, 16],
        'С' => [15, 16, 16, 16, 16, 16, 15],
        'Т' => [31, 4, 4, 4, 4, 4, 4],
        'Х' => [17, 17, 10, 4, 10, 17, 17],
        'Ч' => [17, 17, 17, 15, 1, 1, 1],
        'Щ' => [21, 21, 21, 21, 21, 31, 1],
        'Ю' => [18, 21, 21, 29, 21, 21, 18],
        'Я' => [15, 17, 17, 15, 5, 9, 17],
        'З' => [30, 1, 1, 14, 1, 1, 30],
        'У' => [17, 17, 17, 15, 1, 1, 14],
        'Ш' => [21, 21, 21, 21, 21, 21, 31],
        'Ы' => [17, 17, 17, 29, 21, 21, 29],
        'Ь' => [16, 16, 16, 30, 17, 17, 30],
        'B' => glyph('В'),
        'C' => glyph('С'),
        'E' => glyph('Е'),
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => glyph('К'),
        'M' => glyph('М'),
        'O' => glyph('О'),
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'X' => glyph('Х'),
        '5' => [31, 16, 16, 30, 1, 17, 14],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '←' => [0, 4, 8, 31, 8, 4, 0],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::{build_campaign_grid_mesh, cross, dot, subtract};
    use dungeon_core::surface_town::{new_town, upper_inn_cells, TownTiles, HEIGHT, INN_FLOOR};

    #[test]
    fn arcade_is_wall_mounted_and_has_three_readable_reel_windows() {
        let mut verts = Vec::new();
        arcade(&mut verts, 0.).unwrap();
        assert!(verts.len() > 100 * WORLD_VERTEX_STRIDE);
        for vertex in verts.chunks_exact(WORLD_VERTEX_STRIDE) {
            assert!(vertex.iter().all(|value| value.is_finite()));
            assert!((20.0..=21.0).contains(&vertex[0]));
            assert!((157.0..=157.36).contains(&vertex[1]));
            assert!((0.0..=1.83).contains(&vertex[2]));
        }
    }

    #[test]
    fn tavern_jukebox_has_readable_spawn_facing_panels_and_correct_winding() {
        for c in "МУЗЫКАЛЬНАЯ ШАРМАНКА MUSIC JUKEBOX"
            .chars()
            .filter(|c| *c != ' ')
        {
            assert_ne!(glyph(c), [0; 7], "missing {c}");
        }
        for height in [HEIGHT, 19] {
            let speaker = Speaker::new(WIDTH, height).unwrap();
            let mut mesh = Vec::new();
            append_jukebox(&mut mesh, speaker, 0.).unwrap();
            let [wall_x, wall_y] = speaker.mount_point();
            assert!(mesh.len() > 1000);
            let p = |v: &[f32]| [v[0], v[1], v[2]];
            let mut heading_quads = 0;
            for tri in mesh.chunks_exact(3 * WORLD_VERTEX_STRIDE) {
                let a = &tri[..WORLD_VERTEX_STRIDE];
                let b = &tri[WORLD_VERTEX_STRIDE..2 * WORLD_VERTEX_STRIDE];
                let c = &tri[2 * WORLD_VERTEX_STRIDE..];
                let normal = [a[3], a[4], a[5]];
                assert!(dot(cross(subtract(p(b), p(a)), subtract(p(c), p(a))), normal) > 0.);
                for v in [a, b, c] {
                    assert!(v[0] < wall_x && v[0] > wall_x - 0.40);
                    assert!((v[1] - wall_y).abs() < 0.75);
                    assert!(v[2] > 0.);
                }
                if a[2].min(b[2]).min(c[2]) > 1.4 {
                    assert_eq!(normal, [-1., 0., 0.]);
                    heading_quads += 1;
                }
            }
            assert!(heading_quads > 20, "bilingual sign is not facing the spawn");
        }
    }

    fn layout() -> Vec<i32> {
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

    #[test]
    fn new_year_tree_has_lights_and_a_star_above_the_branches() {
        let mut v = Vec::new();
        new_year_tree(&mut v, 12, 9, 0.).unwrap();
        for color in BULBS {
            assert!(v
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .any(|p| p[8..12] == color));
        }
        assert!(v
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|p| p[2] > 2.75 && p[11] == GLOW));
    }

    #[test]
    fn street_and_shop_fixtures_fit_their_solid_tiles() {
        let mut v = Vec::new();
        let mut count = 0;
        for (cell, tile) in layout().into_iter().enumerate() {
            let (x, y) = (cell % WIDTH, cell / WIDTH);
            v.clear();
            // A changed save with the original obstacle removed stays open.
            assert!(!append_furniture(&mut v, x, y, 0., 1).unwrap());
            assert!(v.is_empty());
            if !append_furniture(&mut v, x, y, 0., tile).unwrap() {
                continue;
            }
            count += 1;
            assert!(matches!(tile, 13 | 25 | 27));
            assert!(!v.is_empty());
            for p in v.chunks_exact(WORLD_VERTEX_STRIDE) {
                assert_eq!((p[0] as usize, p[1] as usize), (x, y));
                assert!((0.0..2.8).contains(&p[2]));
                if tile == 27 {
                    let id = GROCERY_SHELVES.iter().position(|&c| c == cell).unwrap() as f32;
                    assert!(p[11] == 2. + id || p[11] == 10. + id);
                } else {
                    assert!(p[11] == PROP_MATERIAL || p[11] == GLOW);
                }
            }
        }
        // 5 fires, 12 lamps, 3 pines, a festive tree, 8 shelves, a till.
        assert_eq!(count, 38);
    }

    #[test]
    fn alternate_stock_shares_the_same_damage_mask() {
        for (id, cell) in GROCERY_SHELVES.into_iter().enumerate() {
            let mut v = Vec::new();
            assert_eq!(
                lab_stock(&mut v, cell % WIDTH, cell / WIDTH, 0.).unwrap(),
                id >= 6
            );
            if id >= 6 {
                let tags = v
                    .chunks_exact(WORLD_VERTEX_STRIDE)
                    .map(|p| p[11] as usize)
                    .collect::<Vec<_>>();
                assert!(tags.contains(&(id + 2)) && tags.contains(&(id + 10)));
                assert!(tags.iter().all(|&tag| tag == id + 2 || tag == id + 10));
            }
        }
    }

    #[test]
    fn each_shelf_loses_whole_boxes_then_disappears_without_affecting_others() {
        let mut vertices = Vec::new();
        for (id, cell) in GROCERY_SHELVES.into_iter().enumerate() {
            let x = cell % WIDTH;
            let y = cell / WIDTH;
            vertices.clear();
            assert!(append_furniture(&mut vertices, x, y, 0., 27).unwrap());
            let mut remaining = [0; 3];
            for part in vertices.chunks_exact(36 * WORLD_VERTEX_STRIDE) {
                let tag = part[11];
                assert!(part.chunks_exact(WORLD_VERTEX_STRIDE).all(|v| v[11] == tag));
                let code = tag as usize - 2;
                assert_eq!(code & 7, id);
                for (stage, count) in remaining.iter_mut().enumerate() {
                    let mask = stage << (2 * id);
                    let damage = (mask >> (2 * (code & 7))) & 3;
                    if damage == 0 || (damage == 1 && code < 8) {
                        *count += 1;
                    }
                }
            }
            assert!(remaining[0] > remaining[1] && remaining[1] > 0);
            assert_eq!(remaining[2], 0);
        }
        assert!(!append_furniture(&mut vertices, 17, 3, 0., 27).unwrap());
    }

    fn verify_static_ranges(city: &crate::world_mesh::WorldMesh) {
        let mut vertices = city
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] != super::super::chunks::CAR);
        let mut start = 0;
        let mut beyond_far = 0;
        for row in city
            .draw_bounds()
            .chunks_exact(7)
            .take_while(|r| r[0] > 0.0)
        {
            let end = row[0] as usize;
            assert!(end > start && end % 3 == 0);
            for _ in start..end {
                let v = vertices.next().unwrap();
                for axis in 0..3 {
                    assert!((row[axis + 1]..=row[axis + 4]).contains(&v[axis]));
                }
            }
            // Looking along +Y from y=12 with the renderer's 48-unit far plane.
            if row[2] > 60.02 {
                beyond_far += end - start;
            }
            start = end;
        }
        assert!(vertices.next().is_none());
        eprintln!("Surface: {beyond_far}/{start} static vertices beyond far plane");
        assert!(beyond_far > 0);
    }

    #[test]
    fn every_town_light_has_a_visible_source_and_dungeons_have_none() {
        let map = layout();
        let solid: Vec<_> = map
            .iter()
            .map(|&tile| matches!(tile, 4 | 5 | 13 | 25 | 27))
            .collect();
        let mut floors = vec![0.; map.len()];
        for cell in upper_inn_cells() {
            floors[cell] = INN_FLOOR;
        }
        let ceilings: Vec<_> = floors.iter().map(|z| z + 2.8).collect();
        let mesh = |depth| {
            build_campaign_grid_mesh(
                WIDTH,
                HEIGHT,
                &solid,
                &map,
                &floors,
                &ceilings,
                &vec![None; map.len()],
                depth,
            )
            .unwrap()
        };
        let city = mesh(0);
        verify_static_ranges(&city);
        let glows: Vec<_> = city
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] == GLOW)
            .collect();
        assert_eq!(town_lights(HEIGHT).count(), 37);
        assert_eq!(town_lights(HEIGHT).filter(|l| l[3] > 0.).count(), 6);
        for [x, y, z, _] in town_lights(HEIGHT) {
            assert!(
                glows.iter().any(|p| {
                    let delta = subtract([p[0], p[1], p[2]], [x, y, z]);
                    dot(delta, delta) < 0.3 * 0.3
                }),
                "no source at {x}, {y}, {z}"
            );
        }
        for tri in city.vertices.chunks_exact(3 * WORLD_VERTEX_STRIDE) {
            let (a, b, c) = (&tri[..12], &tri[12..24], &tri[24..]);
            if a[11] != GLOW && a[11] != PROP_MATERIAL {
                continue;
            }
            let edge = |p: &[f32]| subtract([p[0], p[1], p[2]], [a[0], a[1], a[2]]);
            assert!(
                dot(cross(edge(b), edge(c)), [a[3], a[4], a[5]]) > 1e-6,
                "invalid winding {a:?}"
            );
        }
        assert!(!mesh(1)
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|p| p[11] == GLOW));
    }
}
