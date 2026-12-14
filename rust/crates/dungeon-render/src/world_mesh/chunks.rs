// SPDX-License-Identifier: GPL-3.0-or-later
//! Conservative static draw ranges in the existing row-major triangle order.
//! The bounds include every vertex, including props protruding from their cell.
use super::rooftop::{GATE, PLATFORM, RAILS, TRAVEL};
use super::{WorldMesh, MAX_WORLD_VERTICES, WORLD_VERTEX_STRIDE};

const CHUNK_VERTICES: usize = 8190; // Whole triangles; at most 62 ranges per level.
const RECORD: usize = 7;
pub const DRAW_BOUNDS_FLOATS: usize = 64 * RECORD;
const _: () = assert!(64 * CHUNK_VERTICES >= MAX_WORLD_VERTICES);
pub(super) const CAR: f32 = 0.74;

impl WorldMesh {
    /// Exclusive end vertex and min/max XYZ in the static VBO, zero-padded.
    /// The GLES upload extracts the movable car into its own buffer.
    /// A zero first record requests the original single draw.
    pub fn draw_bounds(&self) -> [f32; DRAW_BOUNDS_FLOATS] {
        let mut out = [0.0; DRAW_BOUNDS_FLOATS];
        if self.vertex_count() <= CHUNK_VERTICES || self.vertex_count() > MAX_WORLD_VERTICES {
            return out;
        }
        let mut count = 0;
        for v in self.vertices.chunks_exact(WORLD_VERTEX_STRIDE) {
            if v[11] == CAR {
                continue;
            }
            let i = count / CHUNK_VERTICES * RECORD;
            if count % CHUNK_VERTICES == 0 {
                out[i + 1..i + 4].copy_from_slice(&v[..3]);
                out[i + 4..i + 7].copy_from_slice(&v[..3]);
            }
            for axis in 0..3 {
                if !v[axis].is_finite() {
                    return [0.0; DRAW_BOUNDS_FLOATS];
                }
                out[i + 1 + axis] = out[i + 1 + axis].min(v[axis]);
                out[i + 4 + axis] = out[i + 4 + axis].max(v[axis]);
            }
            // The lift moves in the vertex shader. Its range must include both
            // stops without forcing a new upload as the platform travels.
            if matches!(v[11], PLATFORM | RAILS | GATE) {
                out[i + 6] = out[i + 6].max(v[2] + TRAVEL);
            }
            if v[11] == GATE {
                // A range can split a leaf. Include the retracted endpoints
                // even when only its innermost bars occur in this range.
                out[i + 2] = out[i + 2].min(73.1);
                out[i + 5] = out[i + 5].max(74.9);
            }
            count += 1;
            out[i] = count as f32;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_include_lift_at_both_stops_without_inflating_other_ranges() {
        let mut mesh = WorldMesh {
            vertices: vec![0.; (CHUNK_VERTICES + 3) * WORLD_VERTEX_STRIDE],
            door_panels: Vec::new(),
        };
        for material in [PLATFORM, RAILS, GATE] {
            for vertex in mesh.vertices.chunks_exact_mut(WORLD_VERTEX_STRIDE).take(3) {
                vertex[11] = material;
                vertex[1] = 74.;
                vertex[2] = 0.9;
            }
            let bounds = mesh.draw_bounds();
            assert_eq!(bounds[3], 0.);
            assert_eq!(bounds[6], 0.9 + TRAVEL);
            assert_eq!(bounds[13], 0.);
            if material == GATE {
                assert_eq!(bounds[5], 74.9);
            } else {
                assert_eq!(bounds[5], 74.);
            }
        }
    }

    #[test]
    fn static_bounds_cover_every_vertex_and_skip_movable_car() {
        let mut mesh = WorldMesh {
            vertices: Vec::new(),
            door_panels: Vec::new(),
        };
        for i in 0..CHUNK_VERTICES + 6 {
            let mut v = [0.0; WORLD_VERTEX_STRIDE];
            v[0] = i as f32;
            v[1] = -v[0];
            v[2] = 2.0;
            if (3..6).contains(&i) {
                v[11] = CAR;
                v[2] = 100.0;
            }
            mesh.vertices.extend_from_slice(&v);
        }
        let bounds = mesh.draw_bounds();
        let n = CHUNK_VERTICES as f32;
        assert_eq!(&bounds[..7], &[n, 0.0, -n - 2.0, 2.0, n + 2.0, 0.0, 2.0]);
        assert_eq!(
            &bounds[7..14],
            &[n + 3.0, n + 3.0, -n - 5.0, 2.0, n + 5.0, -n - 3.0, 2.0]
        );
        assert_eq!(bounds[14], 0.0);
        mesh.vertices[0] = f32::NAN;
        assert_eq!(mesh.draw_bounds()[0], 0.0);
        mesh.vertices.truncate(3 * WORLD_VERTEX_STRIDE);
        assert_eq!(mesh.draw_bounds()[0], 0.0);
    }
}
