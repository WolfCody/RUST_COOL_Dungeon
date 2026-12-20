// SPDX-License-Identifier: GPL-3.0-or-later
//! Owner-authored Red Moon cape, using a fixed mantle and three 3-joint
//! cloth chains. Its independent render palette does not alter the boss ABI.
use std::f32::consts::PI;
use std::sync::OnceLock;

const STRIDE: usize = 12;
const JOINTS: usize = 10;
const TRIANGLES: usize = 208;
const RECORD: usize = 26;
const HEADER: usize = 4 + 9 * 12;
const PACKED: &[u8; HEADER + TRIANGLES * 3 * RECORD] =
    include_bytes!("../assets/models/red_moon_cape/mesh.bin");
pub const PALETTE_FLOATS: usize = JOINTS * 16;

type Point = [f32; 3];
const ZERO: Point = [0.; 3];
const X: Point = [1., 0., 0.];
const Z: Point = [0., 0., 1.];

#[derive(Clone, Copy)]
struct Frame([Point; 4]);

impl Frame {
    fn rotate(self, p: Point) -> Point {
        std::array::from_fn(|i| self.0[0][i] * p[0] + self.0[1][i] * p[1] + self.0[2][i] * p[2])
    }

    fn point(self, p: Point) -> Point {
        let v = self.rotate(p);
        std::array::from_fn(|i| v[i] + self.0[3][i])
    }

    fn then(self, local: Self) -> Self {
        Self([
            self.rotate(local.0[0]),
            self.rotate(local.0[1]),
            self.rotate(local.0[2]),
            self.point(local.0[3]),
        ])
    }

    /// Rotate around the authored bind-pose joint. Parent deformation is
    /// composed separately so each downstream pivot follows its chain.
    fn hinged(pivot: Point, pitch: f32, yaw: f32) -> Self {
        let (p, c) = pitch.sin_cos();
        let (s, y) = yaw.sin_cos();
        let mut f =
            Self([X, [0., c, p], [0., -p, c], ZERO]).then(Self([[y, s, 0.], [-s, y, 0.], Z, ZERO]));
        let moved = f.rotate(pivot);
        f.0[3] = std::array::from_fn(|i| pivot[i] - moved[i]);
        f
    }

    fn read(a: &[f32]) -> Self {
        Self(std::array::from_fn(|i| {
            [a[i * 4], a[i * 4 + 1], a[i * 4 + 2]]
        }))
    }

    fn write(self, a: &mut [f32]) {
        for (v, col) in self.0.into_iter().zip(a.chunks_exact_mut(4)) {
            col[..3].copy_from_slice(&v);
            col[3] = 0.;
        }
        a[15] = 1.;
    }
}

fn float(a: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(a[i..i + 4].try_into().unwrap())
}

fn pivot(joint: usize) -> Point {
    let begin = 4 + (joint - 1) * 12;
    std::array::from_fn(|i| float(PACKED, begin + i * 4))
}

/// Immutable world-render mesh. The Jack vertex layout packs two bone IDs
/// and the second influence in the normal slots. Original UVs are routed
/// through the Dzek sampler, bound to the cape atlas only for this draw.
pub fn vertices() -> &'static [f32] {
    static VERTICES: OnceLock<Vec<f32>> = OnceLock::new();
    VERTICES.get_or_init(|| {
        let mut out = Vec::with_capacity(TRIANGLES * 3 * STRIDE);
        for row in PACKED[HEADER..].chunks_exact(RECORD) {
            out.extend_from_slice(&[
                float(row, 0),
                float(row, 4),
                float(row, 8),
                f32::from(row[20]),
                f32::from(row[21]),
                float(row, 22),
                -1. - float(row, 12),
                float(row, 16),
                1.,
                1.,
                1.,
                1.,
            ]);
        }
        out
    })
}

fn gesture(action: i32, progress: f32) -> (f32, f32) {
    let pulse = (progress.clamp(0., 1.) * PI).sin().max(0.);
    // Directional inertia from existing Red Moon actions, eased to calm
    // at either boundary so interrupted attacks do not tear the mantle.
    let (lift, side) = match action {
        2 => (0.11, 0.),
        3 | 6 => (0.15, 0.07),
        4 | 7 => (0.15, -0.07),
        18 | 19 | 53..=56 => (0.24, 0.065),
        29 | 30 | 34 | 35 | 43..=46 | 50..=52 => (0.22, -0.025),
        31 | 57 => (0.22, 0.),
        8..=13 | 23..=28 | 32 | 33 => (0.16, 0.025),
        _ => (0., 0.),
    };
    (lift * pulse, side * pulse)
}

/// Use the already-skinned torso frame and saved encounter clock. No
/// accumulator, random seed, wall-clock dependency or per-frame allocation.
pub fn write_palette(
    torso: &[f32],
    action: i32,
    progress: f32,
    time: f32,
    out: &mut [f32],
) -> bool {
    if torso.len() != 16
        || out.len() != PALETTE_FLOATS
        || !torso
            .iter()
            .copied()
            .chain([progress, time])
            .all(f32::is_finite)
    {
        return false;
    }

    let torso = Frame::read(torso);
    torso.write(&mut out[..16]);
    let t = time.rem_euclid(240.) * (2. * PI / 240.);

    for chain in 0..3 {
        let crosswind = (chain as f32 - 1.) * 0.50;
        let mut parent = torso;
        for section in 0..3 {
            let id = 1 + chain * 3 + section;
            let s = section as f32;
            // Delay the hem relative to the shoulders without retaining frame history.
            let (lift, side) = gesture(
                action,
                progress - 0.065 * s * (PI * progress.clamp(0., 1.)).sin(),
            );
            let wave = (t * 81. - 0.62 * s + crosswind).sin();
            let flutter = (t * 151. - 1.21 * s - crosswind).sin();
            // Pitch is always back from the body bind; less leverage at
            // the shoulder, more at the hem. Lateral flutter stays small.
            let pitch = -((0.055 + 0.021 * wave + 0.015 * flutter + lift * 0.48)
                * (0.66 + 0.17 * s))
                .clamp(0., 0.19);
            let yaw = ((0.014 * wave + side) * (0.54 + 0.18 * s)).clamp(-0.077, 0.077);
            parent = parent.then(Frame::hinged(pivot(id), pitch, yaw));
            parent.write(&mut out[id * 16..(id + 1) * 16]);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(palette: &[f32], vertex: &[f32]) -> Point {
        let frame = |idx: usize| Frame::read(&palette[idx * 16..(idx + 1) * 16]);
        let p = [vertex[0], vertex[1], vertex[2]];
        let a = frame(vertex[3] as usize).point(p);
        let b = frame(vertex[4] as usize).point(p);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * vertex[5])
    }

    #[test]
    fn imported_geometry_uses_real_uvs_and_all_authored_chains() {
        assert_eq!(&PACKED[..4], b"CAP1");
        let v = vertices();
        assert_eq!(v.len(), 208 * 3 * STRIDE);
        assert!(v.iter().all(|f| f.is_finite()));
        let mut ids = [false; JOINTS];
        for row in v.chunks_exact(STRIDE) {
            assert!((-2. ..=-1.).contains(&row[6]) && (0. ..=1.).contains(&row[7]));
            assert!((0. ..=0.5).contains(&row[5]));
            for x in &row[3..5] {
                assert_eq!(*x, x.trunc());
                ids[*x as usize] = true;
            }
        }
        assert!(ids.into_iter().all(|seen| seen));
    }

    #[test]
    fn skipped_legacy_range_is_only_the_old_plaid_cloak() {
        const FIRST: usize = 7152 * 3;
        const LAST: usize = 7318 * 3;
        let body = crate::dzek_inspector::body_vertices();
        assert_eq!(body.len(), LAST * STRIDE);
        for v in body[FIRST * STRIDE..].chunks_exact(STRIDE) {
            let u = -v[6] - 1.;
            assert!([0.219, 0.281, 0.344, 0.406]
                .into_iter()
                .any(|swatch| (u - swatch).abs() < 0.006));
            assert!((0.900..0.913).contains(&v[7]));
            assert!(v[1] > 0.110, "old fabric must be entirely on back");
        }
    }

    #[test]
    fn mantle_is_pinned_and_chain_inertia_is_deterministic() {
        let torso = [
            0.85, 0., 0., 0., 0., 0.85, 0., 0., 0., 0., 0.85, 0., 16., 15., 0., 1.,
        ];
        let mut calm = [0.; PALETTE_FLOATS];
        let mut action = calm;
        assert!(write_palette(&torso, 31, 0., 2., &mut calm));
        assert!(write_palette(&torso, 31, 0.5, 2., &mut action));
        assert_eq!(calm[..16], torso);
        assert_eq!(action[..16], torso);
        let mut repeated = calm;
        assert!(write_palette(&torso, 31, 0.5, 2., &mut repeated));
        assert_eq!(action, repeated);
        let mut max: f32 = 0.;
        for row in vertices().chunks_exact(STRIDE) {
            let a = transform(&calm, row);
            let b = transform(&action, row);
            let delta = a
                .into_iter()
                .zip(b)
                .map(|(v, w)| (v - w).abs())
                .sum::<f32>();
            if row[3] == 0. && row[5] == 0. {
                assert_eq!(a, b);
            }
            max = max.max(delta);
        }
        assert!((0.08..0.36).contains(&max), "hem response {max}");
        assert!(!write_palette(&torso, 31, f32::NAN, 2., &mut repeated));
    }

    #[test]
    fn real_boss_palette_keeps_cape_finite_and_out_of_the_floor() {
        for action in 1..=57 {
            for i in 0..=10 {
                let t = i as f32 * 0.1;
                let mut boss = [0.; 160];
                assert!(crate::moon_avatar::write_palette(
                    [16., 15., 0.],
                    1.,
                    action,
                    t,
                    2.,
                    &mut boss
                ));
                let mut cape = [0.; PALETTE_FLOATS];
                assert!(write_palette(
                    &boss[8 * 16..9 * 16],
                    action,
                    t,
                    2.,
                    &mut cape
                ));
                for vertex in vertices().chunks_exact(STRIDE) {
                    let p = transform(&cape, vertex);
                    assert!(p.into_iter().all(f32::is_finite));
                    assert!(
                        p[2] > -0.06 && p[2] < 3.,
                        "action {action} progress {t}, point {p:?}"
                    );
                }
            }
        }
    }
}
