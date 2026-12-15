//! Animated creature geometry in world space. IDs follow FpsEnemySpriteCatalog.
use super::{append_solid_box, WorldMeshError, WORLD_VERTEX_STRIDE};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Idle,
    Run,
    Attack,
    Death,
}

pub struct Creature {
    pub kind: i32,
    pub origin: [f32; 3],
    pub facing: [f32; 2],
    pub motion: Motion,
    pub seconds: f32,
}

const EYE: [f32; 4] = [1., 0.33, 0.08, 1.];
const BONE: [f32; 4] = [0.67, 0.60, 0.46, 1.];
const IRON: [f32; 4] = [0.16, 0.19, 0.21, 1.];
const HIDE: [f32; 4] = [0.32, 0.19, 0.13, 1.];

fn pigment(k: i32) -> [f32; 4] {
    match k {
        2 | 15 | 54 | 75 => BONE,
        3 | 4 | 21 | 22 | 38 | 68 | 70 | 72 | 78 | 79 => [0.21, 0.45, 0.16, 1.],
        10 | 26 | 29 | 53 | 61 | 69 | 71 | 73 | 74 => [0.62, 0.16, 0.08, 1.],
        11 | 16 | 27 | 35 | 47 | 59 | 64 | 66 | 82 => [0.30, 0.16, 0.37, 1.],
        12 | 45 | 49 | 57 | 63 | 81 => [0.78, 0.48, 0.08, 1.],
        23 | 25 | 39..=41 | 58 | 62 | 65 => [0.12, 0.49, 0.56, 1.],
        14 | 18..=20 | 42 | 51 | 55 | 56 | 60 => IRON,
        _ => HIDE,
    }
}

/// Local +Y is forward. Collapse along local Z before applying yaw.
pub fn append(out: &mut Vec<f32>, actor: Creature) -> Result<(), WorldMeshError> {
    let Creature {
        kind: k,
        origin,
        facing: [fx, fy],
        motion,
        seconds: t,
    } = actor;
    if !origin.iter().all(|v| v.is_finite())
        || !t.is_finite()
        || (motion == Motion::Death && t >= 0.4)
    {
        return Ok(());
    }
    let start = out.len();
    let len = fx.hypot(fy);
    let (s, c) = if len.is_finite() && len > 0.001 {
        (fx / len, fy / len)
    } else {
        (0., 1.)
    };
    let step = if motion == Motion::Run {
        (t * 15.).sin()
    } else {
        0.
    };
    let reach = if motion == Motion::Attack {
        (t * 9.42).clamp(0., std::f32::consts::PI).sin()
    } else {
        0.
    };
    let collapse = if motion == Motion::Death {
        1. - 2.3 * t.max(0.)
    } else {
        1.
    };
    let breath = (t * 4.).sin() * 0.012 + step.abs() * 0.035;
    let skin = pigment(k);
    // Components are specified by centre and half extents in local space.
    let mut part = |x: f32, y: f32, z: f32, w: f32, d: f32, h: f32, color| {
        append_solid_box(out, [x - w, y - d, z - h], [x + w, y + d, z + h], color)
    };
    match k {
        1..=3 => {
            part(0., -0.04, 0.16, 0.135, 0.18, 0.10 + breath, skin)?;
            let y = 0.145 + reach * 0.08;
            part(0., y, 0.19, 0.105, 0.10, 0.09, skin)?;
            part(0., y + 0.12, 0.16, 0.05, 0.04, 0.035, HIDE)?;
            part(0.055 * step, -0.31, 0.09, 0.018, 0.12, 0.018, HIDE)?;
            for a in [-1., 1.] {
                part(a * 0.08, y - 0.04, 0.29, 0.036, 0.025, 0.05, HIDE)?;
                part(a * 0.067, y + 0.10, 0.21, 0.016, 0.01, 0.016, EYE)?;
                for b in [-1., 1.] {
                    part(
                        a * 0.09,
                        b * 0.12 + a * b * step * 0.045,
                        0.05,
                        0.037,
                        0.055,
                        0.05,
                        IRON,
                    )?;
                }
            }
        }
        4 => {
            for i in 0..6 {
                let n = i as f32;
                part(
                    (t * 6. + n).sin() * 0.075,
                    0.23 - n * 0.10,
                    0.08 + (5. - n).powi(2) * 0.009,
                    0.08,
                    0.075,
                    0.08,
                    skin,
                )?;
            }
            part((t * 6.).sin() * 0.075, 0.30, 0.33, 0.06, 0.02, 0.016, EYE)?;
        }
        10 | 26 | 37 | 50 | 52 | 53 => {
            part(0., 0., 0.25, 0.22, 0.20, 0.14, skin)?;
            for a in [-1., 1.] {
                for b in [-1., 0., 1.] {
                    part(
                        a * 0.235,
                        b * 0.15 + a * step * 0.04,
                        0.10,
                        0.09,
                        0.035,
                        0.10,
                        IRON,
                    )?;
                }
                part(a * 0.18, 0.23 + reach * 0.08, 0.21, 0.07, 0.13, 0.075, skin)?;
                part(a * 0.09, 0.20, 0.32, 0.03, 0.02, 0.024, EYE)?;
            }
            if k == 26 {
                part(0., -0.21, 0.42, 0.05, 0.05, 0.26, skin)?;
            }
        }
        11 | 12 | 25 | 49 | 54 => {
            let z = if matches!(k, 25 | 54) { 0.26 } else { 0.92 } + (t * 6.).sin() * 0.06;
            part(0., 0., z, 0.12, 0.20, 0.125, skin)?;
            for a in [-1., 1.] {
                part(a * 0.065, 0.20, z + 0.035, 0.025, 0.015, 0.025, EYE)?;
                part(a * 0.205, 0., z, 0.10, 0.085, 0.025, IRON)?;
                if !matches!(k, 25 | 54) {
                    part(
                        a * 0.36,
                        0.,
                        z + (t * 20.).sin() * 0.09,
                        0.08,
                        0.055,
                        0.09,
                        skin,
                    )?;
                }
            }
        }
        21..=23 | 27 | 41 | 47 | 70 | 71 => {
            let z = if matches!(k, 27 | 41 | 47 | 70 | 71) {
                0.84 + breath
            } else {
                0.
            };
            part(0., 0., z + 0.18, 0.30, 0.28, 0.18, skin)?;
            part(0., 0., z + 0.41, 0.22, 0.21, 0.10 + breath, skin)?;
            part(0., 0.28, z + 0.25, 0.10, 0.025, 0.08, EYE)?;
            part(0., 0.31, z + 0.25, 0.026, 0.01, 0.07, IRON)?;
        }
        24 | 57..=59 => {
            part(0., 0., 0.15, 0.33, 0.23, 0.15, skin)?;
            part(0., -0.18, 0.36, 0.32, 0.04, 0.12, IRON)?;
            part(0., 0., 0.42 + reach * 0.10, 0.34, 0.24, 0.07, skin)?;
            for i in -3..=3 {
                part(i as f32 * 0.082, 0.20, 0.33, 0.023, 0.025, 0.05, BONE)?;
            }
        }
        36 | 38 | 40 | 42 | 44 | 72 | 73 | 76 | 77 => {
            part(0., 0., 0.10, 0.33, 0.33, 0.10, IRON)?;
            part(0., 0., 0.62, 0.15, 0.15, 0.44, skin)?;
            part(0., 0., 1.08, 0.24, 0.24, 0.13 + breath, skin)?;
            part(0., 0., 1.09, 0.25, 0.25, 0.035, EYE)?;
        }
        // Tracked machines with a recessed optic and split tread housings.
        18..=20 | 55 | 56 | 74 => {
            part(0., 0., 0.52, 0.28, 0.24, 0.25, skin)?;
            part(0., 0., 0.91, 0.20, 0.17, 0.16, IRON)?;
            part(0., 0.17, 0.92, 0.145, 0.03, 0.045, EYE)?;
            for a in [-1., 1.] {
                part(a * 0.24, 0., 0.17, 0.10, 0.29, 0.17, IRON)?;
                part(a * 0.32, 0., 0.67, 0.075, 0.19, 0.17, skin)?;
                for b in [-1., 1.] {
                    part(
                        a * 0.34,
                        b * 0.15 + step * 0.035,
                        0.16,
                        0.012,
                        0.065,
                        0.065,
                        HIDE,
                    )?;
                }
            }
        }
        // Floating gauntlets.
        48 | 78..=82 => {
            let z = 0.82 + breath;
            part(0., 0., z, 0.25, 0.18, 0.22, skin)?;
            part(0., -0.20, z, 0.27, 0.07, 0.24, IRON)?;
            for i in 0..4 {
                part(
                    i as f32 * 0.13 - 0.195,
                    0.20,
                    z + 0.045,
                    0.057,
                    0.105,
                    0.16,
                    skin,
                )?;
            }
            part(-0.20, 0.22, z - 0.16, 0.11, 0.09, 0.065, skin)?;
        }
        16 | 29 | 61..=64 => {
            let z = 0.92 + breath * 2.;
            part(0., 0., z, 0.23, 0.15, 0.25, skin)?;
            part(0., 0., z + 0.36, 0.155, 0.155, 0.155, skin)?;
            for a in [-1., 1.] {
                part(a * 0.06, 0.16, z + 0.38, 0.034, 0.015, 0.019, EYE)?;
                part(a * 0.26, reach * 0.16, z, 0.06, 0.10, 0.20, skin)?;
                part(a * 0.10, 0., z - 0.33 + a * breath, 0.07, 0.08, 0.16, skin)?;
            }
        }
        _ => {
            let bulk = matches!(k, 13 | 14 | 39 | 68 | 69);
            let w = if bulk { 0.27 } else { 0.19 };
            let z = 1.29 + breath;
            part(0., 0., 0.82, w, 0.14, 0.31, skin)?;
            part(0., 0., 0.61, w + 0.01, 0.15, 0.045, IRON)?;
            part(0., 0.035, z, 0.145, 0.14, 0.17, skin)?;
            if matches!(k, 5..=9 | 60) {
                part(0., 0.205, z - 0.07, 0.095, 0.065, 0.065, HIDE)?;
            }
            for a in [-1., 1.] {
                part(a * 0.07, 0.18, z + 0.02, 0.034, 0.012, 0.016, EYE)?;
                part(a * 0.105, a * step * 0.11, 0.29, 0.078, 0.095, 0.29, IRON)?;
                part(
                    a * (w + 0.06),
                    reach * 0.19 - a * step * 0.09,
                    0.89 + reach * 0.105,
                    0.075,
                    0.10 + reach * 0.11,
                    0.25,
                    skin,
                )?;
                if bulk {
                    part(a * w, 0., 1.13, 0.12, 0.18, 0.105, IRON)?;
                }
                if matches!(k, 5..=9 | 45 | 60) {
                    part(a * 0.11, 0., z + 0.18, 0.034, 0.045, 0.075, skin)?;
                }
            }
        }
    }
    let scale = match k {
        20 | 23 | 47 | 74 => 1.55,
        13 | 14 | 19 | 45 | 53 | 55 | 56 => 1.2,
        _ => 1.,
    };
    for v in out[start..].chunks_exact_mut(WORLD_VERTEX_STRIDE) {
        let (x, y) = (v[0] * scale, (v[1] + reach * 0.065) * scale);
        v[0] = origin[0] + c * x + s * y;
        v[1] = origin[1] - s * x + c * y;
        v[2] = origin[2] + v[2] * scale * collapse;
        // Axis-aligned box normals remain unit length after normalized scaling.
        (v[3], v[4]) = (c * v[3] + s * v[4], -s * v[3] + c * v[4]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(kind: i32, motion: Motion, facing: [f32; 2]) -> Vec<f32> {
        let mut out = Vec::new();
        append(
            &mut out,
            Creature {
                kind,
                motion,
                origin: [0., 0., 2.],
                facing,
                seconds: 0.12,
            },
        )
        .unwrap();
        out
    }

    #[test]
    fn catalog_fits_android_batch_with_debris_and_has_valid_normals() {
        for k in 0..=82 {
            for m in [Motion::Idle, Motion::Run, Motion::Attack, Motion::Death] {
                let data = model(k, m, [3., 4.]);
                assert!(!data.is_empty());
                assert_eq!(data.len() % (3 * WORLD_VERTEX_STRIDE), 0);
                assert!(32 * data.len() / WORLD_VERTEX_STRIDE + 24 * 36 <= 16384);
                for v in data.chunks_exact(WORLD_VERTEX_STRIDE) {
                    assert!(v.iter().all(|f| f.is_finite()));
                    assert!(v[2] >= 2. - 1e-5, "kind {k} penetrates floor");
                    assert!((v[3] * v[3] + v[4] * v[4] + v[5] * v[5] - 1.).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn facing_rotates_geometry_and_normals_together() {
        let north = model(1, Motion::Idle, [0., 1.]);
        let east = model(1, Motion::Idle, [1., 0.]);
        assert_ne!(north, model(1, Motion::Run, [0., 1.]));
        for (n, e) in north.chunks_exact(12).zip(east.chunks_exact(12)) {
            assert_eq!(
                [e[0], e[1], e[2], e[3], e[4]],
                [n[1], -n[0], n[2], n[4], -n[3]]
            );
        }
    }
}
