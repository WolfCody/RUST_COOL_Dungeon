// SPDX-License-Identifier: GPL-3.0-or-later
//! World-space adapter for Wolf Fracture Engine. Uses exactly the existing
//! animated door renderer's translation, rotation, scale and slide offset.

use crate::{
    door_fracture_mesh::write_fractured_panel_vertices,
    world_mesh::{DoorPanel, WORLD_VERTEX_STRIDE},
};
use dungeon_core::door_fracture::{DoorFracture, PanelHit, Piece, HALF_THICKNESS};

const WIDTH: f32 = 0.85;
const THICKNESS_SCALE: f32 = 0.14;
const SLIDE: f32 = 0.88;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelPose {
    origin: [f32; 3],
    height: f32,
    along_y: bool,
}

impl PanelPose {
    pub fn new(panel: &DoorPanel, progress: f32) -> Option<Self> {
        if ![panel.x, panel.y, panel.floor, panel.top, progress]
            .iter()
            .all(|v| v.is_finite())
        {
            return None;
        }
        let bottom = panel.floor + 0.035;
        let shift = SLIDE * progress.clamp(0.0, 1.0);
        Some(Self {
            origin: [
                panel.x + 0.5 + if panel.along_y { 0.0 } else { shift },
                panel.y + 0.5 + if panel.along_y { shift } else { 0.0 },
                bottom,
            ],
            height: (panel.top - bottom).max(0.1),
            along_y: panel.along_y,
        })
    }

    pub fn point_to_world(self, local: [f32; 3]) -> [f32; 3] {
        let v = [
            local[0] * WIDTH,
            local[1] * THICKNESS_SCALE,
            local[2] * self.height,
        ];
        let v = if self.along_y { [-v[1], v[0], v[2]] } else { v };
        [
            self.origin[0] + v[0],
            self.origin[1] + v[1],
            self.origin[2] + v[2],
        ]
    }

    pub fn normal_to_world(self, local: [f32; 3]) -> [f32; 3] {
        let v = [
            local[0] / WIDTH,
            local[1] / THICKNESS_SCALE,
            local[2] / self.height,
        ];
        let v = if self.along_y { [-v[1], v[0], v[2]] } else { v };
        let length = v[0].hypot(v[1]).hypot(v[2]).max(0.00001);
        v.map(|component| component / length)
    }

    fn vector_to_local(self, world: [f32; 3]) -> [f32; 3] {
        let v = if self.along_y {
            [world[1], -world[0], world[2]]
        } else {
            world
        };
        [v[0] / WIDTH, v[1] / THICKNESS_SCALE, v[2] / self.height]
    }

    pub fn point_to_local(self, world: [f32; 3]) -> [f32; 3] {
        self.vector_to_local([
            world[0] - self.origin[0],
            world[1] - self.origin[1],
            world[2] - self.origin[2],
        ])
    }

    /// Cheap intact leaf broad phase; no Voronoi allocation for frame-only hits.
    pub fn bounds_distance(self, origin: [f32; 3], direction: [f32; 3], max_t: f32) -> Option<f32> {
        box_distance(
            [-0.5, -HALF_THICKNESS, 0.0],
            [0.5, HALF_THICKNESS, 1.0],
            self.point_to_local(origin),
            self.vector_to_local(direction),
            max_t,
        )
    }

    /// Preserve the ray parameter by inverse transforming the direction
    /// without renormalizing it after the non-uniform scale.
    pub fn first_hit(
        self,
        fracture: &DoorFracture,
        origin: [f32; 3],
        direction: [f32; 3],
        max_t: f32,
    ) -> Option<PanelHit> {
        fracture.first_hit(
            self.point_to_local(origin),
            self.vector_to_local(direction),
            max_t,
        )
    }
}

/// Static jamb and lintel contact, in the same unscaled frame coordinates
/// as world_mesh::append_door_frame (the movable leaf has a different pose).
pub fn frame_distance(
    panel: &DoorPanel,
    origin: [f32; 3],
    direction: [f32; 3],
    max_t: f32,
) -> Option<f32> {
    let bottom = panel.floor + 0.035;
    let top = panel.top;
    let boxes = [
        ([0.035, 0.36, bottom], [0.135, 0.64, top + 0.025]),
        ([0.865, 0.36, bottom], [0.965, 0.64, top + 0.025]),
        ([0.035, 0.34, top - 0.075], [0.965, 0.66, top + 0.025]),
    ];
    boxes
        .into_iter()
        .filter_map(|(mut min, mut max)| {
            if panel.along_y {
                min.swap(0, 1);
                max.swap(0, 1);
            }
            min[0] += panel.x;
            max[0] += panel.x;
            min[1] += panel.y;
            max[1] += panel.y;
            box_distance(min, max, origin, direction, max_t)
        })
        .min_by(f32::total_cmp)
}

fn box_distance(
    min: [f32; 3],
    max: [f32; 3],
    origin: [f32; 3],
    direction: [f32; 3],
    max_t: f32,
) -> Option<f32> {
    if !origin.iter().chain(&direction).all(|v| v.is_finite())
        || !max_t.is_finite()
        || max_t < 0.0
        || direction.iter().all(|&v| v == 0.0)
    {
        return None;
    }
    let mut enter = 0.0_f32;
    let mut exit = max_t;
    for i in 0..3 {
        if direction[i] == 0.0 {
            if origin[i] < min[i] || origin[i] > max[i] {
                return None;
            }
        } else {
            let a = (min[i] - origin[i]) / direction[i];
            let b = (max[i] - origin[i]) / direction[i];
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
            if enter > exit {
                return None;
            }
        }
    }
    Some(enter)
}

/// Owns the authoritative local fracture state and cached local vertices.
/// Pose changes (opening, closing) do not rebuild the mesh.
pub struct FracturedPanel {
    fracture: DoorFracture,
    vertices: Vec<f32>,
    mesh_revision: Option<u64>,
}

impl FracturedPanel {
    pub fn new(seed: u64) -> Self {
        Self {
            fracture: DoorFracture::new(seed),
            vertices: Vec::new(),
            mesh_revision: None,
        }
    }

    pub fn fracture(&self) -> &DoorFracture {
        &self.fracture
    }

    pub fn apply_contact(&mut self, piece: Piece) -> Vec<Piece> {
        self.fracture.apply_contact(piece)
    }

    pub fn restore_stages(&mut self, bytes: &[u8]) -> bool {
        self.fracture.restore_stages(bytes)
    }

    pub fn vertices(&mut self) -> &[f32] {
        let revision = self.fracture.revision();
        if self.mesh_revision != Some(revision) {
            write_fractured_panel_vertices(&self.fracture, &mut self.vertices);
            self.mesh_revision = Some(revision);
        }
        debug_assert_eq!(self.vertices.len() % WORLD_VERTEX_STRIDE, 0);
        &self.vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(along_y: bool) -> DoorPanel {
        DoorPanel {
            cell: 31,
            x: 4.0,
            y: 7.0,
            floor: 0.6,
            top: 2.7,
            along_y,
            initially_open: false,
        }
    }

    #[test]
    fn world_contact_matches_panel_at_both_axes_and_slide_positions() {
        let center = Piece { col: 3, row: 5 };
        for along_y in [false, true] {
            for progress in [0.0, 0.4, 1.0] {
                let pose = PanelPose::new(&panel(along_y), progress).unwrap();
                let mut fracture = DoorFracture::new(42);
                let [x, z] = fracture.cell(center).unwrap().site.map(|v| v as f32);
                let p = pose.point_to_world([x, 0.0, z]);
                let normal = if along_y {
                    [-1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                let origin = [p[0] - normal[0], p[1] - normal[1], p[2]];
                let hit = pose.first_hit(&fracture, origin, normal, 2.0).unwrap();
                assert!((pose.bounds_distance(origin, normal, 2.0).unwrap() - hit.t).abs() < 1e-5);
                let outside = pose.point_to_world([0.6, 0.0, 0.5]);
                let outside = std::array::from_fn(|i| outside[i] - normal[i]);
                assert!(pose.bounds_distance(outside, normal, 2.0).is_none());
                assert!(pose.bounds_distance(origin, [0.0; 3], 2.0).is_none());
                assert_eq!(hit.piece, center);
                assert!((hit.t - (1.0 - 0.08 * THICKNESS_SCALE)).abs() < 1e-5);
                fracture.apply_contact(center);
                assert!(pose.first_hit(&fracture, origin, normal, 2.0).is_none());
                let back = pose.point_to_local(p);
                assert!((back[0] - x).abs() < 1e-5);
                assert!((back[2] - z).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn intact_bounds_match_full_layout_on_both_axes_at_multiple_slide_positions() {
        for along_y in [false, true] {
            for progress in [0.0, 0.4, 1.0] {
                let pose = PanelPose::new(&panel(along_y), progress).unwrap();
                for seed in [0, 42, u64::MAX] {
                    let layout = DoorFracture::new(seed);
                    let direction = if along_y {
                        [-1.0, 0.04, 0.02]
                    } else {
                        [0.04, 1.0, 0.02]
                    };
                    for x in [-0.54, -0.46, -0.15, 0.0, 0.16, 0.46, 0.54] {
                        let origin = pose.point_to_world([x, -0.9, 0.44]);
                        let coarse = pose.bounds_distance(origin, direction, 2.0);
                        let precise = pose
                            .first_hit(&layout, origin, direction, 2.0)
                            .map(|hit| hit.t);
                        match (coarse, precise) {
                            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-5),
                            (None, None) => {}
                            other => panic!("intact panel mismatch: {other:?}"),
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cached_mesh_is_invalidated_only_by_damage_or_restore() {
        let mut panel = FracturedPanel::new(42);
        let before = panel.vertices().to_vec();
        let ptr = panel.vertices().as_ptr();
        assert_eq!(ptr, panel.vertices().as_ptr());
        let piece = Piece { col: 3, row: 5 };
        panel.apply_contact(piece);
        let after = panel.vertices().to_vec();
        assert_ne!(before, after);
        assert!(panel.apply_contact(piece).is_empty());
        let ptr = panel.vertices().as_ptr();
        assert_eq!(ptr, panel.vertices().as_ptr());
        assert!(panel.restore_stages(&[0; dungeon_core::door_fracture::STATE_BYTES]));
        assert_eq!(panel.vertices(), before);
    }
}
