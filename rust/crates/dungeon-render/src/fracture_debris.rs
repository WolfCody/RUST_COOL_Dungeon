// SPDX-License-Identifier: GPL-3.0-or-later
//! Exact detached Voronoi prisms with bounded cosmetic motion and one batch.

use crate::{
    door_fracture_mesh::write_detached_piece_vertices, door_fracture_world::PanelPose,
    world_mesh::WORLD_VERTEX_STRIDE,
};
use dungeon_core::{
    door_fracture::{DoorFracture, Piece},
    fracture_motion::ShardMotion,
};

pub const SHARD_CAPACITY: usize = 16;
pub const MAX_SHARD_FLOATS: usize = SHARD_CAPACITY * 1200 * WORLD_VERTEX_STRIDE;

struct Shard {
    motion: ShardMotion,
    vertices: Vec<f32>,
}

#[derive(Default)]
pub struct FractureDebris {
    shards: Vec<Shard>,
    free: Vec<Vec<f32>>,
}

impl FractureDebris {
    pub fn emit(
        &mut self,
        source: usize,
        pose: PanelPose,
        door: &DoorFracture,
        pieces: &[Piece],
        direction: [f32; 3],
    ) {
        // Earlier pieces would be evicted before the first rendered frame.
        // Find the suffix containing at most SHARD_CAPACITY valid pieces.
        let mut start = pieces.len();
        let mut valid = 0;
        while start > 0 && valid < SHARD_CAPACITY {
            start -= 1;
            if door.cell(pieces[start]).is_some() {
                valid += 1;
            }
        }
        for &piece in &pieces[start..] {
            let Some(cell) = door.cell(piece) else {
                continue;
            };
            let [x, z] = cell.site;
            let center = pose.point_to_world([x as f32, 0.0, z as f32]);
            let mut vertices = if self.shards.len() == SHARD_CAPACITY {
                self.shards.remove(0).vertices
            } else {
                self.free.pop().unwrap_or_default()
            };
            write_detached_piece_vertices(door, piece, &mut vertices);
            let mut radius = 0.0_f32;
            for v in vertices.chunks_exact_mut(WORLD_VERTEX_STRIDE) {
                let point = pose.point_to_world([v[0], v[1], v[2]]);
                for i in 0..3 {
                    v[i] = point[i] - center[i];
                }
                radius = radius.max(v[0].hypot(v[1]).hypot(v[2]));
                // Inverse transpose of the non-uniform panel scale.
                let normal = pose.normal_to_world([v[3], v[4], v[5]]);
                v[3..6].copy_from_slice(&normal);
            }
            if vertices.is_empty() {
                self.free.push(vertices);
                continue;
            }
            self.shards.push(Shard {
                motion: ShardMotion::new(
                    source,
                    center,
                    direction,
                    radius,
                    piece.col + piece.row * 8,
                ),
                vertices,
            });
        }
    }

    /// Restoring an authoritative snapshot discards transient debris while
    /// retaining the pool's backing allocations.
    pub fn clear(&mut self) {
        self.free
            .extend(self.shards.drain(..).map(|shard| shard.vertices));
    }

    pub fn tick(&mut self, floor: impl Fn(f32, f32, usize) -> Option<f32>) {
        for shard in &mut self.shards {
            shard.motion.tick(&floor);
        }
        let free = &mut self.free;
        self.shards.retain_mut(|shard| {
            if shard.motion.alive() {
                true
            } else {
                free.push(std::mem::take(&mut shard.vertices));
                false
            }
        });
    }

    /// Length of the exact live prefix, without transforming any vertices.
    pub fn float_count(&self) -> usize {
        let mut count = 0;
        for shard in &self.shards {
            if count + shard.vertices.len() > MAX_SHARD_FLOATS {
                break;
            }
            count += shard.vertices.len();
        }
        count
    }

    pub fn write_vertices(&self, out: &mut Vec<f32>, alpha: f32) {
        out.clear();
        out.reserve(self.float_count());
        for shard in &self.shards {
            if out.len() + shard.vertices.len() > MAX_SHARD_FLOATS {
                break;
            }
            let (position, angles) = shard.motion.sample(alpha);
            let (sa, ca) = angles[0].sin_cos();
            let (sb, cb) = angles[1].sin_cos();
            let rotate = |x: f32, y: f32, z: f32| {
                let y1 = ca * y - sa * z;
                let z1 = sa * y + ca * z;
                [cb * x - sb * y1, sb * x + cb * y1, z1]
            };
            for v in shard.vertices.chunks_exact(WORLD_VERTEX_STRIDE) {
                let p = rotate(v[0], v[1], v[2]);
                let n = rotate(v[3], v[4], v[5]);
                out.extend_from_slice(&[
                    p[0] + position[0],
                    p[1] + position[1],
                    p[2] + position[2],
                    n[0],
                    n[1],
                    n[2],
                    v[6],
                    v[7],
                    v[8],
                    v[9],
                    v[10],
                    v[11],
                ]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{door_fracture_mesh::detached_piece_vertices, world_mesh::DoorPanel};

    #[test]
    fn clearing_transient_debris_preserves_reusable_buffers() {
        let panel = DoorPanel {
            cell: 1,
            x: 2.0,
            y: 2.0,
            floor: 0.0,
            top: 2.8,
            along_y: false,
            initially_open: false,
        };
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let mut door = DoorFracture::new(42);
        let pieces = door.apply_area([0.0, 0.5], 2.0);
        let mut debris = FractureDebris::default();
        debris.emit(1, pose, &door, &pieces, [0.0, 1.0, 0.0]);
        assert!(debris.float_count() > 0);
        debris.clear();
        assert_eq!(debris.float_count(), 0);
        assert_eq!(debris.free.len(), SHARD_CAPACITY);
        debris.clear();
        assert_eq!(debris.free.len(), SHARD_CAPACITY);
        debris.emit(1, pose, &door, &pieces, [0.0, 1.0, 0.0]);
        assert!(debris.free.is_empty());
        assert_eq!(debris.shards.len(), SHARD_CAPACITY);
    }

    #[test]
    fn batch_emission_matches_sequential_eviction() {
        let panel = DoorPanel {
            cell: 1,
            x: 2.0,
            y: 2.0,
            floor: 0.0,
            top: 2.8,
            along_y: true,
            initially_open: false,
        };
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let mut door = DoorFracture::new(42);
        let mut pieces = door.apply_area([0.0, 0.5], 2.0);
        pieces.push(Piece { col: 99, row: 0 });
        let mut batch = FractureDebris::default();
        let mut sequential = FractureDebris::default();
        batch.emit(1, pose, &door, &pieces, [1.0, 0.0, 0.0]);
        for &piece in &pieces {
            sequential.emit(1, pose, &door, &[piece], [1.0, 0.0, 0.0]);
        }
        let mut actual = Vec::new();
        let mut expected = Vec::new();
        batch.write_vertices(&mut actual, 0.5);
        sequential.write_vertices(&mut expected, 0.5);
        assert_eq!(actual, expected);
        assert_eq!(batch.shards.len(), SHARD_CAPACITY);
    }

    #[test]
    fn repeated_full_panel_breakage_recycles_the_bounded_shard_pool() {
        let panel = DoorPanel {
            cell: 1,
            x: 2.0,
            y: 2.0,
            floor: 0.0,
            top: 2.8,
            along_y: false,
            initially_open: false,
        };
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let mut debris = FractureDebris::default();
        let mut vertices = Vec::new();
        for seed in 0..8 {
            let mut door = DoorFracture::new(seed);
            let pieces = door.apply_area([0.0, 0.5], 2.0);
            assert!(door.cleared());
            debris.emit(1, pose, &door, &pieces, [0.0, 1.0, 0.0]);
            assert_eq!(debris.shards.len(), SHARD_CAPACITY);
            for _ in 0..30 {
                debris.tick(|_, _, _| Some(0.0));
                debris.write_vertices(&mut vertices, 0.5);
                assert_eq!(vertices.len(), debris.float_count());
                assert!(vertices.len() <= MAX_SHARD_FLOATS);
                assert_eq!(vertices.len() % (3 * WORLD_VERTEX_STRIDE), 0);
                assert!(vertices.iter().all(|v| v.is_finite()));
            }
        }
        for _ in 0..300 {
            debris.tick(|_, _, _| Some(0.0));
        }
        assert_eq!(debris.free.len(), SHARD_CAPACITY);
        assert!(debris.shards.is_empty());
    }

    #[test]
    fn exact_shard_mesh_moves_and_pool_is_bounded() {
        let mut door = DoorFracture::new(42);
        let panel = DoorPanel {
            cell: 1,
            x: 2.0,
            y: 2.0,
            floor: 0.6,
            top: 2.8,
            along_y: true,
            initially_open: false,
        };
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let pieces = door.apply_contact(Piece { col: 3, row: 5 });
        let mut debris = FractureDebris::default();
        debris.emit(1, pose, &door, &pieces, [1.0, 0.0, 0.0]);
        let mut vertices = Vec::new();
        debris.write_vertices(&mut vertices, 1.0);
        assert_eq!(
            vertices.len(),
            detached_piece_vertices(&door, pieces[0]).len()
        );
        let before = vertices.clone();
        debris.tick(|_, _, _| Some(0.6));
        debris.write_vertices(&mut vertices, 1.0);
        assert_ne!(vertices, before);
        for _ in 0..30 {
            debris.emit(1, pose, &door, &pieces, [1.0, 0.0, 0.0]);
        }
        assert_eq!(debris.shards.len(), SHARD_CAPACITY);
        for _ in 0..300 {
            debris.tick(|_, _, _| Some(0.6));
        }
        debris.write_vertices(&mut vertices, 1.0);
        assert!(vertices.is_empty());
        assert_eq!(debris.free.len(), SHARD_CAPACITY);
        assert!(debris.shards.is_empty());
    }
}
