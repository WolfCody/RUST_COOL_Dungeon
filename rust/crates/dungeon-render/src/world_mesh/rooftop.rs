// SPDX-License-Identifier: GPL-3.0-or-later
//! Exterior freight lift. The GLES vertex shader animates the moving
//! materials. Fixed landing lights mark the footprint even when the lift is up.

use super::{append_quad, append_solid_box, town, WorldMeshError, PROP_MATERIAL};
use dungeon_core::surface_town::WIDTH;

pub(super) const PLATFORM: f32 = 0.79;
pub(super) const RAILS: f32 = 0.80;
pub(super) const GATE: f32 = 0.81;
pub(super) const TRAVEL: f32 = 3.60;

type Draw = Result<(), WorldMeshError>;
const UV: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];

pub(super) fn append(v: &mut Vec<f32>, height: usize) -> Draw {
    let start = v.len();
    let (w, h) = (WIDTH as f32, height as f32);
    append_quad(
        v,
        [[0., 0., 10.], [0., h, 10.], [w, h, 10.], [w, 0., 10.]],
        [0., 0., -1.],
        [1.; 4],
        UV,
    )?;
    // Use the same finish as an outdoor ceiling.
    crate::surface_lighting::paint_cell(&mut v[start..], 0, 0, 1, false);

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
    east_gate(v)?;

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

// The two leaves telescope from Y=73.10 and 74.90. Keep all vertices on
// their own half of the centre line so the shader can select the hinge.
// The rear guard remains in place upstairs, above the street drop.
fn east_gate(v: &mut Vec<f32>) -> Draw {
    let yellow = [1., 0.64, 0.04, GATE];
    let graphite = [0.09, 0.11, 0.13, GATE];
    for sign in [-1., 1.] {
        let bar = |v: &mut Vec<f32>, a: f32, b: f32, z: f32, top: f32, paint| {
            let y1 = 74. + sign * a;
            let y2 = 74. + sign * b;
            append_solid_box(v, [16.94, y1.min(y2), z], [16.99, y1.max(y2), top], paint)
        };
        // Stanchions pass through the three rails. Offset their faces to
        // avoid coplanar surfaces and keep all bars above the deck markings.
        for d in [0.04, 0.33, 0.62, 0.86] {
            let y = 74. + sign * d;
            append_solid_box(
                v,
                [16.932, y - 0.024, 0.08],
                [16.998, y + 0.024, 1.31],
                graphite,
            )?;
        }
        for z in [0.10, 0.56, 1.24] {
            bar(v, 0.016, 0.89, z, z + 0.06, yellow)?;
        }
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
        append(&mut vertices, dungeon_core::surface_town::HEIGHT).unwrap();
        let all = vertices.chunks_exact(WORLD_VERTEX_STRIDE);
        assert!(all.clone().take(6).all(|v| v[2] == 10. && v[5] == -1.));
        assert!(all
            .clone()
            .any(|v| v[11] == PLATFORM && v[..3] == [15., 73., 0.025]));
        assert!(all
            .clone()
            .any(|v| v[11] == PROP_MATERIAL && v[..3] == [15., 73., TRAVEL]));
        let mut halves = [false; 2];
        for v in all.clone().filter(|v| v[11] == GATE) {
            halves[usize::from(v[1] > 74.)] = true;
            assert!((16.93..17.).contains(&v[0]));
            assert!((0.015..0.9).contains(&(v[1] - 74.).abs()));
            assert!(v[2] > 0.028 && v[2] + TRAVEL < 5.);
        }
        assert!(halves.into_iter().all(|b| b));
        for v in all.filter(|v| v[11] == RAILS) {
            assert!(v[0] >= 16.92 || v[1] <= 73.08 || v[1] >= 74.92);
            assert!(v[2] + TRAVEL < 5.);
        }
    }
}
