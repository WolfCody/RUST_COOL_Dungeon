// SPDX-License-Identifier: GPL-3.0-or-later
//! Opaque stepped geometry for the renderer's view of a HeightField.

use super::{append_quad, WorldMeshError};
use dungeon_core::terrain_height::{StairDirection, StairProfile};

// 0.75 is the Rust-authored opaque material marker. Avoid pulling an entire
// 2D wall or stair sprite over a narrow riser or a long exposed side.
pub(super) const TREAD_STONE: [f32; 4] = [0.25, 0.26, 0.27, 0.75];
pub(super) const RISER_STONE: [f32; 4] = [0.20, 0.21, 0.22, 0.75];
pub(super) const PIT_STONE: [f32; 4] = [0.052, 0.057, 0.062, 0.75];

#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub cell: (usize, usize),
    pub offset: (i32, i32),
}

impl Edge {
    pub(super) fn append_stair_join(
        self,
        vertices: &mut Vec<f32>,
        current: (f32, Option<StairProfile>),
        neighbour: (f32, Option<StairProfile>),
        material: [f32; 4],
    ) -> Result<(), WorldMeshError> {
        let (dx, dy) = self.offset;
        let inside = EdgeHeights::new(current, (dx, dy));
        let outside = EdgeHeights::new(neighbour, (-dx, -dy));
        let normal = [dx as f32, dy as f32, 0.0];
        let mut i = 0;
        let mut j = 0;
        let mut start = 0.0;
        let point = |side, z| {
            let (x, y) = (self.cell.0 as f32, self.cell.1 as f32);
            if dx != 0 {
                [x + (dx > 0) as u8 as f32, y + side, z]
            } else {
                [x + side, y + (dy > 0) as u8 as f32, z]
            }
        };
        // Merge the two sets of tread boundaries. Equal heights need no
        // quad, so a wide staircase has no internal walls or seams.
        while i < inside.bands && j < outside.bands {
            let a_end = (i + 1) as f32 / inside.bands as f32;
            let b_end = (j + 1) as f32 / outside.bands as f32;
            let end = a_end.min(b_end);
            let a = inside.at(i);
            let b = outside.at(j);
            if (a - b).abs() > 0.0001 {
                let (bottom, top, normal) = if a > b {
                    (b, a, normal)
                } else {
                    (a, b, [-normal[0], -normal[1], 0.0])
                };
                append_quad(
                    vertices,
                    [
                        point(start, bottom),
                        point(end, bottom),
                        point(end, top),
                        point(start, top),
                    ],
                    normal,
                    material,
                    [[start, bottom], [end, bottom], [end, top], [start, top]],
                )?;
            }
            i += usize::from(a_end <= b_end);
            j += usize::from(b_end <= a_end);
            start = end;
        }
        Ok(())
    }
}

struct EdgeHeights {
    first: f32,
    rise: f32,
    bands: usize,
}

impl EdgeHeights {
    fn new((floor, profile): (f32, Option<StairProfile>), edge: (i32, i32)) -> Self {
        let Some(profile) = profile else {
            return Self {
                first: floor,
                rise: 0.0,
                bands: 1,
            };
        };
        let rise = profile.rise_per_step;
        let up = uphill(profile.direction);
        if edge == up || edge == (-up.0, -up.1) {
            // The lower/upper ends are each one full-width, level tread.
            return Self {
                first: floor
                    + if edge == up {
                        profile.total_rise()
                    } else {
                        rise
                    },
                rise: 0.0,
                bands: 1,
            };
        }
        let forward = up.0 + up.1 > 0;
        Self {
            first: floor + if forward { rise } else { profile.total_rise() },
            rise: if forward { rise } else { -rise },
            bands: profile.step_count as usize,
        }
    }

    fn at(&self, band: usize) -> f32 {
        self.first + band as f32 * self.rise
    }
}

fn uphill(direction: StairDirection) -> (i32, i32) {
    match direction {
        StairDirection::PositiveX => (1, 0),
        StairDirection::NegativeX => (-1, 0),
        StairDirection::PositiveY => (0, 1),
        StairDirection::NegativeY => (0, -1),
    }
}

pub(super) fn append_treads(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    profile: StairProfile,
) -> Result<(), WorldMeshError> {
    let (x, y) = (x as f32, y as f32);
    let (dx, dy) = uphill(profile.direction);
    let point = |progress, side, z| match profile.direction {
        StairDirection::PositiveX => [x + progress, y + side, z],
        StairDirection::NegativeX => [x + 1.0 - progress, y + side, z],
        StairDirection::PositiveY => [x + side, y + progress, z],
        StairDirection::NegativeY => [x + side, y + 1.0 - progress, z],
    };
    let steps = profile.step_count as usize;
    for step in 0..steps {
        let start = step as f32 / steps as f32;
        let end = (step + 1) as f32 / steps as f32;
        let top = floor + (step + 1) as f32 * profile.rise_per_step;
        append_quad(
            vertices,
            [
                point(start, 0.0, top),
                point(start, 1.0, top),
                point(end, 1.0, top),
                point(end, 0.0, top),
            ],
            [0.0, 0.0, 1.0],
            TREAD_STONE,
            [[0.0, start], [1.0, start], [1.0, end], [0.0, end]],
        )?;
        if step > 0 {
            let bottom = floor + step as f32 * profile.rise_per_step;
            append_quad(
                vertices,
                [
                    point(start, 0.0, bottom),
                    point(start, 1.0, bottom),
                    point(start, 1.0, top),
                    point(start, 0.0, top),
                ],
                [-dx as f32, -dy as f32, 0.0],
                RISER_STONE,
                [[0.0, bottom], [1.0, bottom], [1.0, top], [0.0, top]],
            )?;
        }
    }
    // All four outer edges are treated by the shared-edge / chasm mesh
    // pass, not by guessing the adjacent floor in this tile-local pass.
    Ok(())
}
