// SPDX-License-Identifier: GPL-3.0-or-later
//! Static, non-interactive furniture and trim for the Wolf Haven upper storey.

use super::{append_quad, append_solid_box, append_tavern_lantern, WorldMeshError, PROP_MATERIAL};
use dungeon_core::surface_town::{
    INN_GROUND_STAIR, INN_GUEST_BED, INN_GUEST_STOOL, INN_UPPER_STAIR, INN_WIDOW_BED,
    INN_WIDOW_CHEST, WIDTH,
};
use dungeon_core::terrain_height::StairProfile;

const WOOD: [f32; 4] = [0.33, 0.21, 0.11, PROP_MATERIAL];
const TRIM: [f32; 4] = [0.20, 0.12, 0.065, PROP_MATERIAL];
const IRON: [f32; 4] = [0.13, 0.11, 0.095, PROP_MATERIAL];
const BRASS: [f32; 4] = [0.65, 0.45, 0.23, PROP_MATERIAL];
const IVORY: [f32; 4] = [0.62, 0.59, 0.46, PROP_MATERIAL];
const GUEST_CLOTH: [f32; 4] = [0.22, 0.39, 0.32, PROP_MATERIAL];
const WIDOW_CLOTH: [f32; 4] = [0.36, 0.22, 0.32, PROP_MATERIAL];

type Part<'a> = &'a mut dyn FnMut([f32; 3], [f32; 3], [f32; 4]) -> Result<(), WorldMeshError>;

pub(super) fn append_furniture(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    tile: i32,
) -> Result<bool, WorldMeshError> {
    // The 2D barricade ID reserves the bed/chest footprint in both modes.
    if tile != 13 {
        return Ok(false);
    }
    let cell = x + y * WIDTH;
    let part = &mut |min: [f32; 3], max: [f32; 3], color| {
        let pos = |p: [f32; 3]| [x as f32 + p[0], y as f32 + p[1], floor + p[2]];
        append_solid_box(vertices, pos(min), pos(max), color)
    };
    match cell {
        INN_GUEST_BED => append_bed(part, GUEST_CLOTH)?,
        INN_WIDOW_BED => append_bed(part, WIDOW_CLOTH)?,
        INN_GUEST_STOOL => {
            part([0.20, 0.20, 0.48], [0.80, 0.80, 0.56], WOOD)?;
            for x in [0.24, 0.66] {
                for y in [0.24, 0.66] {
                    part([x, y, 0.0], [x + 0.10, y + 0.10, 0.48], TRIM)?;
                }
            }
        }
        INN_WIDOW_CHEST => {
            part([0.13, 0.20, 0.07], [0.87, 0.80, 0.44], WOOD)?;
            part([0.11, 0.18, 0.44], [0.89, 0.82, 0.54], TRIM)?;
            part([0.17, 0.20, 0.0], [0.29, 0.80, 0.07], TRIM)?;
            part([0.71, 0.20, 0.0], [0.83, 0.80, 0.07], TRIM)?;
            for x in [0.23, 0.70] {
                part([x, 0.17, 0.13], [x + 0.07, 0.20, 0.41], IRON)?;
            }
            part([0.44, 0.16, 0.36], [0.56, 0.20, 0.45], BRASS)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn append_bed(part: Part<'_>, fabric: [f32; 4]) -> Result<(), WorldMeshError> {
    part([0.10, 0.05, 0.20], [0.90, 0.96, 0.32], WOOD)?;
    part([0.13, 0.12, 0.32], [0.87, 0.93, 0.46], IVORY)?;
    part([0.12, 0.37, 0.46], [0.88, 0.94, 0.52], fabric)?;
    part([0.25, 0.14, 0.46], [0.75, 0.31, 0.56], IVORY)?;
    part([0.10, 0.05, 0.32], [0.90, 0.11, 0.68], TRIM)?;
    for x in [0.13, 0.77] {
        for y in [0.12, 0.79] {
            part([x, y, 0.0], [x + 0.10, y + 0.10, 0.20], TRIM)?;
        }
    }
    Ok(())
}

/// Decorations occupy only the edge of a live cell; gameplay collision still
/// comes from the authored floor and actual treads. All trim is part of the
/// cached world mesh, with no separate lights, animations or draw calls.
pub(super) fn append_details(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    stair: Option<StairProfile>,
    full_walls: &[bool],
) -> Result<(), WorldMeshError> {
    let cell = x + y * WIDTH;
    if matches!(cell, INN_GROUND_STAIR | INN_UPPER_STAIR) {
        if let Some(stair) = stair {
            append_stair_trim(vertices, x as f32, y as f32, floor, stair)?;
        }
    }
    if y == 55 && matches!(x, 14 | 19) && full_walls[cell - 1] {
        append_tavern_lantern(vertices, x, y, floor)?;
    }
    if y == 59 && (15..=21).contains(&x) {
        append_runner(vertices, x, y, floor)?;
        if matches!(x, 15 | 21) && full_walls[cell - WIDTH] {
            append_room_number(vertices, x, y, floor)?;
        }
    }
    Ok(())
}

fn append_stair_trim(
    vertices: &mut Vec<f32>,
    x: f32,
    y: f32,
    floor: f32,
    stair: StairProfile,
) -> Result<(), WorldMeshError> {
    let rise = stair.total_rise();
    for rail in [0.045, 0.905] {
        // Thin solid stringers mark the route, leaving over 80% of the cell
        // open; do not obstruct the linked-stair landing or adjacent NPCs.
        append_solid_box(
            vertices,
            [x + rail, y + 0.13, floor + rise * 0.55],
            [x + rail + 0.05, y + 0.87, floor + rise + 0.10],
            TRIM,
        )?;
        for post in [0.16, 0.77] {
            append_solid_box(
                vertices,
                [x + rail, y + post, floor + rise * 0.6],
                [x + rail + 0.05, y + post + 0.05, floor + rise + 0.68],
                WOOD,
            )?;
        }
        append_solid_box(
            vertices,
            [x + rail - 0.01, y + 0.13, floor + rise + 0.68],
            [x + rail + 0.06, y + 0.87, floor + rise + 0.73],
            BRASS,
        )?;
    }
    Ok(())
}

fn append_runner(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let y = y as f32;
    let x0 = x as f32 + if x == 15 { 0.13 } else { 0.0 };
    let x1 = x as f32 + if x == 21 { 0.87 } else { 1.0 };
    let z = floor + 0.015;
    for (bottom, top, color) in [
        (0.23, 0.28, BRASS),
        (0.28, 0.72, [0.32, 0.16, 0.14, PROP_MATERIAL]),
        (0.72, 0.77, BRASS),
    ] {
        append_quad(
            vertices,
            [
                [x0, y + bottom, z],
                [x1, y + bottom, z],
                [x1, y + top, z],
                [x0, y + top, z],
            ],
            [0.0, 0.0, 1.0],
            color,
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        )?;
    }
    Ok(())
}

fn append_room_number(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let marks: &[f32] = if x == 15 { &[0.48] } else { &[0.41, 0.55] };
    let x = x as f32;
    let y = y as f32;
    append_solid_box(
        vertices,
        [x + 0.25, y + 0.01, floor + 1.52],
        [x + 0.75, y + 0.045, floor + 1.92],
        TRIM,
    )?;
    for &mark in marks {
        append_solid_box(
            vertices,
            [x + mark, y + 0.045, floor + 1.61],
            [x + mark + 0.04, y + 0.06, floor + 1.83],
            BRASS,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::{
        build_campaign_grid_mesh, build_campaign_grid_mesh_for_storey, cross, dot, subtract,
        WORLD_VERTEX_STRIDE,
    };
    use dungeon_core::{
        surface_town::{
            new_town, upper_inn_cells, TownTiles, HEIGHT, INN_CEILING, INN_FIRST_ROW, INN_FLOOR,
            INN_GUEST_DOOR, INN_LAST_ROW, INN_STAIR_RISE, INN_WIDOW_DOOR,
        },
        terrain_height::StairDirection,
    };

    #[test]
    fn real_surface_inn_has_two_elevated_doors_and_bounded_ccw_furniture() {
        let tiles = TownTiles {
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
        };
        let mut map = new_town(tiles);
        // The live Java snapshot reserves the entire parked car footprint.
        for y in 22..=23 {
            map[y * WIDTH + 10..y * WIDTH + 14].fill(23);
        }
        let solid: Vec<_> = map
            .iter()
            .map(|&tile| matches!(tile, 4 | 5 | 13 | 23 | 25 | 27))
            .collect();
        let mut floor = vec![0.0; map.len()];
        let mut ceiling = vec![2.8; map.len()];
        for cell in upper_inn_cells() {
            floor[cell] = INN_FLOOR;
            ceiling[cell] = INN_CEILING;
        }
        floor[INN_UPPER_STAIR] -= 4.0 * INN_STAIR_RISE;
        let mut stairs = vec![None; map.len()];
        for (cell, direction) in [
            (INN_GROUND_STAIR, StairDirection::PositiveY),
            (INN_UPPER_STAIR, StairDirection::NegativeY),
        ] {
            stairs[cell] = Some(StairProfile {
                direction,
                step_count: 4,
                rise_per_step: INN_STAIR_RISE,
            });
        }

        let mesh =
            build_campaign_grid_mesh(WIDTH, HEIGHT, &solid, &map, &floor, &ceiling, &stairs, 0)
                .unwrap();
        let exterior = build_campaign_grid_mesh_for_storey(
            WIDTH, HEIGHT, &solid, &map, &floor, &ceiling, &stairs, 0, false, false,
        )
        .unwrap();
        assert!(exterior.vertex_count() < mesh.vertex_count());
        let has_floating_inn = |vertices: &[f32]| {
            vertices.chunks_exact(WORLD_VERTEX_STRIDE).any(|v| {
                (13.0..=24.0).contains(&v[0])
                    && (52.0..=62.0).contains(&v[1])
                    && v[2] >= INN_FLOOR - 0.31
            })
        };
        assert!(has_floating_inn(&mesh.vertices));
        assert!(
            !has_floating_inn(&exterior.vertices),
            "offstage inn leaked into exterior"
        );
        assert!(exterior
            .door_panels
            .iter()
            .all(|door| !upper_inn_cells().any(|cell| cell == door.cell)));
        // The last original car suffix, entrance facade, and downstairs stairs
        // are still in the outdoor draw, with no extra session geometry.
        assert!(exterior
            .door_panels
            .iter()
            .any(|door| door.cell == 19 + 11 * WIDTH));
        assert!(exterior
            .door_panels
            .iter()
            .any(|door| door.cell == 20 + 162 * WIDTH));
        let car_vertices = |mesh: &[f32]| {
            mesh.chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[11] == 0.74)
                .count()
        };
        assert!(car_vertices(&exterior.vertices) > 0);
        assert_eq!(
            car_vertices(&exterior.vertices),
            car_vertices(&mesh.vertices)
        );
        // Budget covers the entire 155-row city, its streetlights, car and store.
        assert!(mesh.vertex_count() < 120_000, "{}", mesh.vertex_count());
        let upper_doors: Vec<_> = mesh
            .door_panels
            .iter()
            .filter(|door| upper_inn_cells().any(|cell| cell == door.cell))
            .collect();
        assert_eq!(upper_doors.len(), 2);
        for (&door, cell) in upper_doors.iter().zip([INN_GUEST_DOOR, INN_WIDOW_DOOR]) {
            assert_eq!(door.cell, cell);
            assert_eq!(door.floor, INN_FLOOR);
            assert!(door.top < INN_CEILING);
            assert!(!door.along_y);
        }
        let mut car = Vec::new();
        crate::world_mesh::append_surface_car(&mut car, 0.).unwrap();
        assert_eq!(
            mesh.vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[11] == 0.74)
                .count(),
            car.len() / WORLD_VERTEX_STRIDE
        );

        let mut triangles = 0;
        let mut both_cloth_colors = [false; 2];
        for tri in mesh.vertices.chunks_exact(3 * WORLD_VERTEX_STRIDE) {
            let (a, b, c) = (&tri[..12], &tri[12..24], &tri[24..36]);
            if a[1] < INN_FIRST_ROW as f32 || a[1] > INN_LAST_ROW as f32 || a[11] != PROP_MATERIAL {
                continue;
            }
            for v in [a, b, c] {
                assert!((14.0..23.0).contains(&v[0]));
                assert!((53.0..=61.0).contains(&v[1]), "{v:?}");
                assert!((2.69..INN_CEILING).contains(&v[2]), "{v:?}");
                assert!(v.iter().all(|f| f.is_finite()));
                both_cloth_colors[0] |= v[8..12] == GUEST_CLOTH;
                both_cloth_colors[1] |= v[8..12] == WIDOW_CLOTH;
            }
            let edge_b = subtract([b[0], b[1], b[2]], [a[0], a[1], a[2]]);
            let edge_c = subtract([c[0], c[1], c[2]], [a[0], a[1], a[2]]);
            assert!(dot(cross(edge_b, edge_c), [a[3], a[4], a[5]]) > 0.00001);
            triangles += 1;
        }
        assert!((400..1_000).contains(&triangles));
        assert_eq!(both_cloth_colors, [true, true]);
    }
}
