// SPDX-License-Identifier: GPL-3.0-or-later
//! Exterior freight lift. The GLES vertex shader translates the two moving
//! materials. Fixed landing lights mark the footprint even when the lift is up.

use super::{append_quad, append_solid_box, town, WorldMeshError, PROP_MATERIAL};
use dungeon_core::surface_town::{HEIGHT, WIDTH};

pub(super) const PLATFORM: f32 = 0.79;
pub(super) const RAILS: f32 = 0.80;
pub(super) const TRAVEL: f32 = 3.60;

type Draw = Result<(), WorldMeshError>;
const UV: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];

pub(super) fn append(v: &mut Vec<f32>) -> Draw {
    let start = v.len();
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    append_quad(
        v,
        [[0., 0., 10.], [0., h, 10.], [w, h, 10.], [w, 0., 10.]],
        [0., 0., -1.],
        [1.; 4],
        UV,
    )?;
    // Use the same finish as an outdoor ceiling.
    crate::surface_lighting::paint_cell(&mut v[start..], 0, 0, 1);

    append_solid_box(
        v,
        [11., 73., 3.34],
        [15., 75., TRAVEL],
        [0.23, 0.26, 0.28, PROP_MATERIAL],
    )?;
    guard(v, 11., 15., TRAVEL, PROP_MATERIAL, true)?;
    append_solid_box(
        v,
        [15., 73., -0.14],
        [17., 75., 0.025],
        [0.10, 0.14, 0.16, PLATFORM],
    )?;
    guard(v, 15., 17., 0.025, RAILS, false)?;

    let amber = [1., 0.63, 0.06, PLATFORM];
    for y in [73.06, 74.76] {
        for i in 0..8 {
            let x = 15.04 + i as f32 * 0.24;
            append_quad(
                v,
                [
                    [x, y, 0.028],
                    [x + 0.12, y, 0.028],
                    [x + 0.22, y + 0.18, 0.028],
                    [x + 0.10, y + 0.18, 0.028],
                ],
                [0., 0., 1.],
                amber,
                UV,
            )?;
        }
    }
    // Twin chevrons point toward the roof exit.
    for x in [15.52, 16.08] {
        for dy in [-0.43, 0.43] {
            append_quad(
                v,
                [
                    [x, 74., 0.028],
                    [x + 0.18, 74., 0.028],
                    [x + 0.56, 74. + dy, 0.028],
                    [x + 0.38, 74. + dy, 0.028],
                ],
                [0., 0., 1.],
                amber,
                UV,
            )?;
        }
    }
    for y in [72.91, 75.03] {
        append_solid_box(
            v,
            [15.04, y, 0.],
            [16.96, y + 0.06, 0.018],
            [0.18, 0.96, 1., town::GLOW],
        )?;
    }
    Ok(())
}

fn guard(v: &mut Vec<f32>, left: f32, right: f32, z: f32, tag: f32, west: bool) -> Draw {
    let paint = [0.96, 0.49, 0.05, tag];
    let steel = [0.16, 0.20, 0.23, tag];
    for y in [73., 74.93] {
        for x in [left, right - 0.07] {
            append_solid_box(v, [x, y, z], [x + 0.07, y + 0.07, z + 0.96], steel)?;
        }
        append_solid_box(v, [left, y, z + 0.96], [right, y + 0.07, z + 1.03], paint)?;
    }
    let x = if west { left } else { right - 0.07 };
    append_solid_box(v, [x, 73.07, z + 0.96], [x + 0.07, 74.93, z + 1.03], paint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::WORLD_VERTEX_STRIDE;

    #[test]
    fn lift_alignment_and_exit() {
        let mut vertices = Vec::new();
        append(&mut vertices).unwrap();
        let all = vertices.chunks_exact(WORLD_VERTEX_STRIDE);
        assert!(all.clone().take(6).all(|v| v[2] == 10. && v[5] == -1.));
        assert!(all
            .clone()
            .any(|v| v[11] == PLATFORM && v[..3] == [15., 73., 0.025]));
        assert!(all
            .clone()
            .any(|v| v[11] == PROP_MATERIAL && v[..3] == [15., 73., TRAVEL]));
        for v in all.filter(|v| v[11] == RAILS) {
            assert!(v[0] >= 16.92 || v[1] <= 73.08 || v[1] >= 74.92);
            assert!(v[2] + TRAVEL < 5.);
        }
    }
}
