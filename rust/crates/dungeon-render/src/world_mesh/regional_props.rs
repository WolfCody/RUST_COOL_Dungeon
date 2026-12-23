// SPDX-License-Identifier: GPL-3.0-or-later
//! Original region-specific props. Replace only the old solid decorative
//! proxy, retaining every terrain ID, floor height and collision cell.
use super::{
    append_profile, append_solid_box, append_vertex, cross, ring, subtract, WorldMeshError,
    PROP_MATERIAL,
};

const IRON: [f32; 4] = [0.17, 0.19, 0.20, PROP_MATERIAL];
const RUST: [f32; 4] = [0.24, 0.14, 0.09, PROP_MATERIAL];
const EDGE: [f32; 4] = [0.31, 0.33, 0.32, PROP_MATERIAL];
// Existing GLES torch deformation/material, also supported in static uploads.
pub(super) const FLAME: f32 = 0.77;

struct Prop<'a> {
    mesh: &'a mut Vec<f32>,
    x: f32,
    y: f32,
    floor: f32,
    turn: bool,
}

impl Prop<'_> {
    fn part(
        &mut self,
        mut min: [f32; 3],
        mut max: [f32; 3],
        color: [f32; 4],
    ) -> Result<(), WorldMeshError> {
        if self.turn {
            min.swap(0, 1);
            max.swap(0, 1);
        }
        let place = |p: [f32; 3]| [self.x + p[0], self.y + p[1], self.floor + p[2]];
        append_solid_box(self.mesh, place(min), place(max), color)
    }
}

pub(super) fn cage(
    mesh: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    hanging: bool,
) -> Result<(), WorldMeshError> {
    let mut p = Prop {
        mesh,
        x: x as f32,
        y: y as f32,
        floor,
        turn: false,
    };
    let (bottom, top) = if hanging { (0.16, 1.05) } else { (0.0, 1.35) };
    p.part([0.18, 0.18, bottom], [0.82, 0.82, bottom + 0.08], RUST)?;
    p.part([0.18, 0.18, top - 0.08], [0.82, 0.82, top], IRON)?;
    for u in [0.19, 0.76] {
        for v in [0.19, 0.76] {
            p.part(
                [u, v, bottom + 0.08],
                [u + 0.05, v + 0.05, top - 0.08],
                EDGE,
            )?;
        }
    }
    for bar in [0.38, 0.60] {
        for edge in [0.20, 0.76] {
            p.part(
                [bar, edge, bottom + 0.08],
                [bar + 0.035, edge + 0.035, top - 0.08],
                IRON,
            )?;
            p.part(
                [edge, bar, bottom + 0.08],
                [edge + 0.035, bar + 0.035, top - 0.08],
                IRON,
            )?;
        }
    }
    if hanging {
        // Two interleaved square links are actual hollow loops, not a
        // painted chain texture. Keep within the original 1.35-unit envelope.
        for (z, turn) in [(1.05, false), (1.18, true)] {
            p.turn = turn;
            let (lo, hi) = (0.445, 0.555);
            for u in [lo, hi - 0.025] {
                p.part([u, 0.485, z], [u + 0.025, 0.515, z + 0.17], EDGE)?;
            }
            p.part([lo + 0.025, 0.485, z], [hi - 0.025, 0.515, z + 0.025], EDGE)?;
            p.part(
                [lo + 0.025, 0.485, z + 0.145],
                [hi - 0.025, 0.515, z + 0.17],
                EDGE,
            )?;
        }
    }
    Ok(())
}

pub(super) fn rail_frame(
    mesh: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    turn: bool,
) -> Result<(), WorldMeshError> {
    let mut p = Prop {
        mesh,
        x: x as f32,
        y: y as f32,
        floor,
        turn,
    };
    p.part([0.18, 0.18, 0.0], [0.82, 0.82, 0.12], RUST)?;
    for u in [0.22, 0.70] {
        for v in [0.22, 0.70] {
            p.part([u, v, 0.12], [u + 0.08, v + 0.08, 1.13], IRON)?;
        }
        // Two upper steel rails, parallel with the selected orientation.
        p.part([u, 0.18, 1.23], [u + 0.08, 0.82, 1.35], EDGE)?;
    }
    for v in [0.21, 0.46, 0.71] {
        p.part([0.18, v, 1.13], [0.82, v + 0.08, 1.23], RUST)?;
    }
    // A broad web stiffens the old mine equipment without adding a tile.
    p.part([0.25, 0.47, 0.12], [0.75, 0.53, 1.13], IRON)?;
    Ok(())
}

pub(super) fn brazier(
    mesh: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let stone = [0.24, 0.25, 0.23];
    let trim = [0.36, 0.34, 0.24];
    append_profile(
        mesh,
        x,
        y,
        floor,
        &[
            ring(0.0, 0.32, stone),
            ring(0.12, 0.32, trim),
            ring(0.17, 0.20, stone),
            ring(0.71, 0.20, stone),
            ring(0.78, 0.31, trim),
            ring(0.92, 0.32, stone),
            ring(0.92, 0.23, trim),
            ring(0.83, 0.20, stone),
            ring(0.83, 0.0, stone),
        ],
        6,
    )?;
    let x = x as f32 + 0.5;
    let y = y as f32 + 0.5;
    let phase = x * 0.71 + y * 0.43;
    let point = |i: usize, radius: f32, height: f32| {
        let angle = i as f32 * core::f32::consts::TAU / 6.0;
        [
            x + radius * angle.cos(),
            y + radius * angle.sin(),
            floor + height,
        ]
    };
    let base = [0.08, 0.59, 0.19, FLAME];
    let middle = [0.30, 0.94, 0.26, FLAME];
    let tip = [0.79, 1.0, 0.44, FLAME];
    for i in 0..6 {
        let a = point(i, 0.10, 0.84);
        let b = point(i + 1, 0.10, 0.84);
        let c = point(i + 1, 0.15, 1.04);
        let d = point(i, 0.15, 1.04);
        let t = [x + 0.025, y, floor + 1.29];
        for triangle in [
            [(a, 0.0, base), (b, 0.0, base), (c, 0.35, middle)],
            [(a, 0.0, base), (c, 0.35, middle), (d, 0.35, middle)],
            [(d, 0.35, middle), (c, 0.35, middle), (t, 1.0, tip)],
        ] {
            let normal = cross(
                subtract(triangle[1].0, triangle[0].0),
                subtract(triangle[2].0, triangle[0].0),
            );
            for (position, weight, color) in triangle {
                append_vertex(mesh, position, normal, [weight, phase], color)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::{dot, WORLD_VERTEX_STRIDE as S};
    #[test]
    fn original_proxy_envelope_and_geometry_budget_for_every_variant() {
        for variant in 0..5 {
            let mut v = Vec::new();
            match variant {
                0 | 1 => cage(&mut v, 2, 3, 0.5, variant == 1).unwrap(),
                2 | 3 => rail_frame(&mut v, 2, 3, 0.5, variant == 3).unwrap(),
                _ => brazier(&mut v, 2, 3, 0.5).unwrap(),
            }
            assert!(v.len() / S <= 800 && v.len() / S > 100);
            for vert in v.chunks_exact(S) {
                assert!(vert.iter().all(|f| f.is_finite()));
                assert!((2.179..=2.821).contains(&vert[0]) && (3.179..=3.821).contains(&vert[1]));
                assert!((0.5..=1.851).contains(&vert[2]));
                assert!(matches!(vert[11], PROP_MATERIAL | FLAME));
                if vert[11] == FLAME {
                    assert!(vert[9] > vert[8] && vert[9] > vert[10]);
                    assert!((0.0..=1.0).contains(&vert[6]));
                    assert!(vert[2] + 0.055 * vert[6] <= 1.851);
                }
            }
            for t in v.chunks_exact(3 * S) {
                let p = |i| [t[i * S], t[i * S + 1], t[i * S + 2]];
                assert!(
                    dot(
                        cross(subtract(p(1), p(0)), subtract(p(2), p(0))),
                        [t[3], t[4], t[5]]
                    ) > 0.0
                );
            }
        }
    }
}
