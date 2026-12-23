// SPDX-License-Identifier: GPL-3.0-or-later
//! Conservative static draw ranges in the existing row-major triangle order.
//! The bounds include every vertex, including props protruding from their cell.
use super::rooftop::{GATE, PLATFORM, RAILS, TRAVEL};
use super::{WorldMesh, MAX_WORLD_VERTICES, WORLD_VERTEX_STRIDE};

pub(super) const CHUNK_VERTICES: usize = 8190; // Whole triangles; at most 62 ranges per level.
const RECORD: usize = 7;
pub const DRAW_BOUNDS_FLOATS: usize = 64 * RECORD;
const _: () = assert!(64 * CHUNK_VERTICES >= MAX_WORLD_VERTICES);
pub(super) const CAR: f32 = 0.74;

impl WorldMesh {
    /// Exclusive end vertex and min/max XYZ in the static VBO, zero-padded.
    /// The GLES upload sends the trailing car vertices to a separate VBO.
    /// A zero first record requests the original single draw.
    pub fn draw_bounds(&self) -> [f32; DRAW_BOUNDS_FLOATS] {
        let mut out = [0.0; DRAW_BOUNDS_FLOATS];
        if self.vertex_count() <= CHUNK_VERTICES || self.vertex_count() > MAX_WORLD_VERTICES {
            return out;
        }
        // Match GLES compaction before splitting the stream. Accumulate each
        // AABB locally so only complete records are written to the JNI array.
        let mut vertices = self
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] != CAR);
        let mut end = 0;
        for record in out.chunks_exact_mut(RECORD) {
            let start = end;
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for v in vertices.by_ref().take(CHUNK_VERTICES) {
                for axis in 0..3 {
                    if !v[axis].is_finite() {
                        return [0.0; DRAW_BOUNDS_FLOATS];
                    }
                    lo[axis] = lo[axis].min(v[axis]);
                    hi[axis] = hi[axis].max(v[axis]);
                }
                // Include both stops of the shader-driven lift and the gate's
                // retracted endpoints even if a range splits a leaf.
                if matches!(v[11], PLATFORM | RAILS | GATE) {
                    hi[2] = hi[2].max(v[2] + TRAVEL);
                }
                if v[11] == super::regional_props::FLAME {
                    // Existing vertex shader moves flames by these amplitudes.
                    // Include both extrema even if a range splits a flame.
                    for (axis, amplitude) in [0.045, 0.032, 0.055].into_iter().enumerate() {
                        let displacement = v[6].abs() * amplitude;
                        lo[axis] = lo[axis].min(v[axis] - displacement);
                        hi[axis] = hi[axis].max(v[axis] + displacement);
                    }
                }
                if v[11] == GATE {
                    lo[1] = lo[1].min(73.1);
                    hi[1] = hi[1].max(74.9);
                }
                end += 1;
            }
            if end == start {
                break;
            }
            record[0] = end as f32;
            record[1..4].copy_from_slice(&lo);
            record[4..7].copy_from_slice(&hi);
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
    fn static_flame_bounds_cover_shader_displacement() {
        let mut mesh = WorldMesh {
            vertices: vec![0.; (CHUNK_VERTICES + 3) * WORLD_VERTEX_STRIDE],
            door_panels: Vec::new(),
        };
        let v = &mut mesh.vertices[..WORLD_VERTEX_STRIDE];
        v[6] = 1.;
        v[11] = super::super::regional_props::FLAME;
        let b = mesh.draw_bounds();
        assert_eq!(&b[1..7], &[-0.045, -0.032, -0.055, 0.045, 0.032, 0.055]);
        assert_eq!(&b[8..14], &[0.; 6]);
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

    // Pre-integration algorithm, kept test-only for comparison on host and ARM.
    fn reference_bounds(mesh: &WorldMesh) -> [f32; DRAW_BOUNDS_FLOATS] {
        let mut out = [0.0; DRAW_BOUNDS_FLOATS];
        if mesh.vertex_count() <= CHUNK_VERTICES || mesh.vertex_count() > MAX_WORLD_VERTICES {
            return out;
        }
        let mut count = 0;
        for v in mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE) {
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

    fn mixed_mesh(count: usize) -> WorldMesh {
        let mut mesh = WorldMesh {
            vertices: vec![0.; count * WORLD_VERTEX_STRIDE],
            door_panels: Vec::new(),
        };
        for (i, v) in mesh
            .vertices
            .chunks_exact_mut(WORLD_VERTEX_STRIDE)
            .enumerate()
        {
            v[0] = (i % 127) as f32 - 50.;
            v[1] = (i / 127 % 101) as f32;
            v[2] = (i % 13) as f32 * 0.25;
            v[11] = match i / 3 % 251 {
                0 => CAR,
                1 => GATE,
                2 => RAILS,
                3 => PLATFORM,
                _ => 1.,
            };
        }
        mesh
    }

    #[test]
    fn compacted_ranges_match_reference_through_last_record() {
        let mut mesh = mixed_mesh(MAX_WORLD_VERTICES / 3 * 3);
        assert_eq!(mesh.draw_bounds(), reference_bounds(&mesh));
        mesh.vertices
            .truncate((CHUNK_VERTICES + 3) * WORLD_VERTEX_STRIDE);
        for v in mesh.vertices.chunks_exact_mut(WORLD_VERTEX_STRIDE).skip(3) {
            v[11] = 1.;
        }
        // Exactly one full range after removing the first triangle.
        mesh.vertices[0] = f32::NAN;
        let bounds = mesh.draw_bounds();
        assert_eq!(bounds, reference_bounds(&mesh));
        assert_eq!(bounds[RECORD], 0.);
        mesh.vertices[CHUNK_VERTICES * WORLD_VERTEX_STRIDE] = f32::INFINITY;
        assert_eq!(mesh.draw_bounds(), [0.; DRAW_BOUNDS_FLOATS]);
    }

    #[test]
    #[ignore = "run in release mode with --ignored --nocapture"]
    fn bench_draw_bounds() {
        use std::hint::black_box;
        use std::time::Instant;

        let mesh = mixed_mesh(90_000);
        assert_eq!(mesh.draw_bounds(), reference_bounds(&mesh));
        let measure = |build: fn(&WorldMesh) -> [f32; DRAW_BOUNDS_FLOATS]| {
            let start = Instant::now();
            for _ in 0..50 {
                black_box(build(black_box(&mesh)));
            }
            start.elapsed() / 50
        };
        for _ in 0..3 {
            let old = measure(reference_bounds);
            let new = measure(WorldMesh::draw_bounds);
            eprintln!("CPU per 90k-vertex bounds rebuild: reference={old:?}, local={new:?}");
        }
    }
}
