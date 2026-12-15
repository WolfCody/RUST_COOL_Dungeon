// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Fracture Engine: extrude the same convex cells used for collision.

use crate::world_mesh::WORLD_VERTEX_STRIDE;
use dungeon_core::{
    destruction::Stage,
    door_fracture::{Cell, DoorFracture, Piece, HALF_THICKNESS},
};

pub fn fractured_panel_vertices(door: &DoorFracture) -> Vec<f32> {
    let mut out = Vec::new();
    write_fractured_panel_vertices(door, &mut out);
    out
}

pub fn write_fractured_panel_vertices(door: &DoorFracture, out: &mut Vec<f32>) {
    out.clear();
    for (piece, cell) in door.cells() {
        let Some(stage) = door.stage(piece) else {
            continue;
        };
        if stage == Stage::Gone || cell.polygon.len() < 3 {
            continue;
        }
        let dented = stage == Stage::Dented;
        let color = if dented {
            [0.21, 0.105, 0.052, 0.83]
        } else {
            [0.235, 0.125, 0.064, 0.83]
        };
        append_cell(out, cell, color, dented, |p| door.occupied(p));
    }
    debug_assert_eq!(out.len() % WORLD_VERTEX_STRIDE, 0);
}

/// Closed prism for a detached piece, including every internal fracture face.
pub fn detached_piece_vertices(door: &DoorFracture, piece: Piece) -> Vec<f32> {
    let mut out = Vec::new();
    write_detached_piece_vertices(door, piece, &mut out);
    out
}

pub fn write_detached_piece_vertices(door: &DoorFracture, piece: Piece, out: &mut Vec<f32>) {
    out.clear();
    if let Some(cell) = door.cell(piece) {
        if cell.polygon.len() >= 3 {
            append_cell(out, cell, [0.235, 0.125, 0.064, 0.83], false, |_| false);
        }
    }
}

fn append_cell(
    out: &mut Vec<f32>,
    cell: &Cell,
    color: [f32; 4],
    cracked: bool,
    occupied: impl Fn(Piece) -> bool,
) {
    let point = |i: usize, y: f32| {
        let [x, z] = cell.polygon[i];
        [x as f32, y, z as f32]
    };
    let lo = -HALF_THICKNESS;
    let hi = HALF_THICKNESS;
    if cracked {
        // Narrow, coloured fracture seams follow the actual cell boundary.
        // Keep both faces coplanar: no extra holes or collision changes.
        let dark = [0.065, 0.028, 0.012, color[3]];
        for (y, normal_y) in [(lo, -1.0), (hi, 1.0)] {
            let center = [cell.site[0] as f32, y, cell.site[1] as f32];
            let inset = |p: [f32; 3]| {
                [
                    p[0] * 0.92 + center[0] * 0.08,
                    y,
                    p[2] * 0.92 + center[2] * 0.08,
                ]
            };
            for i in 0..cell.polygon.len() {
                let j = (i + 1) % cell.polygon.len();
                let a = point(i, y);
                let b = point(j, y);
                let ai = inset(a);
                let bi = inset(b);
                let mut triangles = [
                    [(a, dark), (b, dark), (bi, color)],
                    [(a, dark), (bi, color), (ai, color)],
                    [(ai, color), (bi, color), (center, color)],
                ];
                for triangle in &mut triangles {
                    if normal_y > 0.0 {
                        triangle.swap(1, 2);
                    }
                    for &(p, c) in triangle.iter() {
                        vertex(out, p, [0.0, normal_y, 0.0], c);
                    }
                }
            }
        }
    } else {
        for i in 1..cell.polygon.len() - 1 {
            for p in [point(0, lo), point(i, lo), point(i + 1, lo)] {
                vertex(out, p, [0.0, -1.0, 0.0], color);
            }
            for p in [point(0, hi), point(i + 1, hi), point(i, hi)] {
                vertex(out, p, [0.0, 1.0, 0.0], color);
            }
        }
    }
    for (i, neighbour) in cell.neighbours.iter().enumerate() {
        if neighbour.is_some_and(&occupied) {
            continue;
        }
        let j = (i + 1) % cell.polygon.len();
        let [ax, az] = cell.polygon[i];
        let [bx, bz] = cell.polygon[j];
        let (dx, dz) = (bx - ax, bz - az);
        let length = dx.hypot(dz);
        if length <= 1e-10 {
            continue;
        }
        let normal = [(dz / length) as f32, 0.0, (-dx / length) as f32];
        // Original outer edges keep their dark finish. Fresh cut faces
        // reveal brighter end grain across the vertical fibres, with
        // darker longitudinal splits. No changes to geometry or collision.
        let edge = if neighbour.is_none() {
            [0.22, 0.105, 0.046, 0.84]
        } else {
            let end_grain = normal[2].abs();
            [
                0.30 + 0.12 * end_grain,
                0.145 + 0.08 * end_grain,
                0.062 + 0.045 * end_grain,
                0.84,
            ]
        };
        for p in [
            point(i, lo),
            point(i, hi),
            point(j, hi),
            point(i, lo),
            point(j, hi),
            point(j, lo),
        ] {
            vertex(out, p, normal, edge);
        }
    }
}

fn vertex(out: &mut Vec<f32>, p: [f32; 3], n: [f32; 3], c: [f32; 4]) {
    out.extend_from_slice(&[
        p[0],
        p[1],
        p[2],
        n[0],
        n[1],
        n[2],
        p[0] + 0.5,
        p[2],
        c[0],
        c[1],
        c[2],
        c[3],
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeon_core::door_fracture::Piece;

    fn front_area(mesh: &[f32]) -> f64 {
        mesh.chunks_exact(3 * WORLD_VERTEX_STRIDE)
            .filter(|tri| tri[4] < -0.5)
            .map(|tri| {
                let a = &tri[..WORLD_VERTEX_STRIDE];
                let b = &tri[WORLD_VERTEX_STRIDE..2 * WORLD_VERTEX_STRIDE];
                let c = &tri[2 * WORLD_VERTEX_STRIDE..];
                f64::from(((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs())
                    * 0.5
            })
            .sum()
    }

    #[test]
    fn heavily_damaged_mesh_retains_only_live_polygon_area() {
        let mut door = DoorFracture::new(99);
        for step in 0..12 {
            door.apply_area([(step % 4) as f32 * 0.19 - 0.3, 0.5], 0.16);
            let mesh = fractured_panel_vertices(&door);
            let expected: f64 = door
                .cells()
                .filter(|(piece, _)| door.occupied(*piece))
                .flat_map(|(_, cell)| {
                    cell.polygon
                        .iter()
                        .zip(cell.polygon.iter().cycle().skip(1))
                        .take(cell.polygon.len())
                })
                .map(|(a, b)| (a[0] * b[1] - a[1] * b[0]) * 0.5)
                .sum();
            assert!((front_area(&mesh) - expected).abs() < 1e-6);
            assert!(mesh.iter().all(|v| v.is_finite()));
            assert_eq!(mesh.len() % (3 * WORLD_VERTEX_STRIDE), 0);
        }
    }

    #[test]
    fn mesh_area_and_exposed_edges_match_the_fracture_state() {
        let mut door = DoorFracture::new(42);
        let intact = fractured_panel_vertices(&door);
        assert!((front_area(&intact) - 1.0).abs() < 1e-6);
        let center = Piece { col: 3, row: 5 };
        let edges = door.cell(center).unwrap().polygon.len();
        let side_vertices = |mesh: &[f32]| {
            mesh.chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[4].abs() < 0.5)
                .count()
        };
        door.apply_contact(center);
        let broken = fractured_panel_vertices(&door);
        assert!(front_area(&broken) < 1.0);
        assert_eq!(side_vertices(&broken), side_vertices(&intact) + edges * 6);
        assert!(broken.iter().all(|v| v.is_finite()));
        assert!(broken
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| v[4].abs() < 0.5 && v[8] >= 0.30));
        assert!(!intact
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| v[4].abs() < 0.5 && v[8] >= 0.30));
        // Dented cells retain their entire surface. Only the gone polygon
        // accounts for the difference in projected area.
        let cell = door.cell(center).unwrap();
        let removed_area: f64 = cell
            .polygon
            .iter()
            .zip(cell.polygon.iter().cycle().skip(1))
            .take(cell.polygon.len())
            .map(|(a, b)| (a[0] * b[1] - a[1] * b[0]) * 0.5)
            .sum();
        assert!((front_area(&broken) + removed_area - 1.0).abs() < 1e-6);
        assert!(broken
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| v[8] < 0.07 && (v[11] - 0.83).abs() < 0.001));
        assert!(!intact
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| v[8] < 0.07));
    }
}
