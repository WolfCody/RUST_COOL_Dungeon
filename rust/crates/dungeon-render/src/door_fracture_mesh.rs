// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Fracture Engine: extrude the same convex cells used for collision.

use crate::world_mesh::WORLD_VERTEX_STRIDE;
use dungeon_core::{
    destruction::Stage,
    door_fracture::{Cell, DoorFracture, Piece, HALF_THICKNESS},
};

pub fn fractured_panel_vertices(door: &DoorFracture) -> Vec<f32> {
    let mut out = Vec::new();
    for (piece, cell) in door.cells() {
        let Some(stage) = door.stage(piece) else {
            continue;
        };
        if stage == Stage::Gone || cell.polygon.len() < 3 {
            continue;
        }
        let color = if stage == Stage::Dented {
            [0.16, 0.075, 0.035, 1.0]
        } else {
            [0.235, 0.125, 0.064, 1.0]
        };
        append_cell(&mut out, cell, color, |p| door.occupied(p));
    }
    debug_assert_eq!(out.len() % WORLD_VERTEX_STRIDE, 0);
    out
}

/// Closed prism for a detached piece, including every internal fracture face.
pub fn detached_piece_vertices(door: &DoorFracture, piece: Piece) -> Vec<f32> {
    let mut out = Vec::new();
    if let Some(cell) = door.cell(piece) {
        if cell.polygon.len() >= 3 {
            append_cell(&mut out, cell, [0.235, 0.125, 0.064, 1.0], |_| false);
        }
    }
    out
}

fn append_cell(
    out: &mut Vec<f32>,
    cell: &Cell,
    color: [f32; 4],
    occupied: impl Fn(Piece) -> bool,
) {
    let point = |i: usize, y: f32| {
        let [x, z] = cell.polygon[i];
        [x as f32, y, z as f32]
    };
    let lo = -HALF_THICKNESS;
    let hi = HALF_THICKNESS;
    for i in 1..cell.polygon.len() - 1 {
        for p in [point(0, lo), point(i, lo), point(i + 1, lo)] {
            vertex(out, p, [0.0, -1.0, 0.0], color);
        }
        for p in [point(0, hi), point(i + 1, hi), point(i, hi)] {
            vertex(out, p, [0.0, 1.0, 0.0], color);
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
        let edge = [0.32, 0.17, 0.075, 1.0];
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
    }
}
