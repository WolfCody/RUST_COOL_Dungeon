// SPDX-License-Identifier: GPL-3.0-or-later
//! Mesh projection of the same occupied pieces used by fracture collision.
//! Emits the two panel faces and exposed edges, never hidden internal faces.

use crate::world_mesh::WORLD_VERTEX_STRIDE;
use dungeon_core::{
    destruction::Stage,
    door_fracture::{DoorFracture, Piece, COLS, ROWS},
};

pub fn fractured_panel_vertices(door: &DoorFracture) -> Vec<f32> {
    let mut out = Vec::with_capacity(COLS * ROWS * 12 * WORLD_VERTEX_STRIDE);
    for row in 0..ROWS {
        for col in 0..COLS {
            let piece = Piece { col, row };
            let Some(stage) = door.stage(piece) else {
                continue;
            };
            if stage == Stage::Gone {
                continue;
            }
            let Some(([x0, y0, z0], [x1, y1, z1])) = piece.bounds() else {
                continue;
            };
            let color = if stage == Stage::Dented {
                [0.16, 0.075, 0.035, 1.0]
            } else {
                [0.235, 0.125, 0.064, 1.0]
            };
            let edge = [0.32, 0.17, 0.075, 1.0];
            quad(
                &mut out,
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
                [0.0, -1.0, 0.0],
                color,
            );
            quad(
                &mut out,
                [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
                [0.0, 1.0, 0.0],
                color,
            );
            if !door.occupied(col.wrapping_sub(1), row) {
                quad(
                    &mut out,
                    [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
                    [-1.0, 0.0, 0.0],
                    edge,
                );
            }
            if !door.occupied(col + 1, row) {
                quad(
                    &mut out,
                    [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
                    [1.0, 0.0, 0.0],
                    edge,
                );
            }
            if !door.occupied(col, row.wrapping_sub(1)) {
                quad(
                    &mut out,
                    [[x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]],
                    [0.0, 0.0, -1.0],
                    edge,
                );
            }
            if !door.occupied(col, row + 1) {
                quad(
                    &mut out,
                    [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
                    [0.0, 0.0, 1.0],
                    edge,
                );
            }
        }
    }
    out
}

fn quad(out: &mut Vec<f32>, corners: [[f32; 3]; 4], normal: [f32; 3], color: [f32; 4]) {
    for i in [0, 1, 2, 0, 2, 3] {
        let p = corners[i];
        out.extend_from_slice(&[
            p[0], p[1], p[2], normal[0], normal[1], normal[2], p[0] + 0.5, p[2], color[0],
            color[1], color[2], color[3],
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_panel_only_has_outer_faces() {
        let door = DoorFracture::default();
        let mesh = fractured_panel_vertices(&door);
        assert_eq!(
            mesh.len() / WORLD_VERTEX_STRIDE,
            COLS * ROWS * 12 + 2 * (COLS + ROWS) * 6
        );
    }

    #[test]
    fn removed_piece_emits_only_new_inner_edges_and_no_panel_faces() {
        let mut door = DoorFracture::default();
        let piece = Piece { col: 3, row: 5 };
        door.apply_contact(piece);
        let mesh = fractured_panel_vertices(&door);
        assert_eq!(
            mesh.len() / WORLD_VERTEX_STRIDE,
            (COLS * ROWS - 1) * 12 + (2 * (COLS + ROWS) + 4) * 6
        );
        let (min, max) = piece.bounds().unwrap();
        for triangle in mesh.chunks_exact(3 * WORLD_VERTEX_STRIDE) {
            if triangle[4].abs() < 0.5 {
                continue;
            }
            let mut center = [0.0; 3];
            for vertex in triangle.chunks_exact(WORLD_VERTEX_STRIDE) {
                for i in 0..3 {
                    center[i] += vertex[i] / 3.0;
                }
            }
            assert!(
                center[0] <= min[0] || center[0] >= max[0]
                    || center[2] <= min[2] || center[2] >= max[2]
            );
        }
    }
}
