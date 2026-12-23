// SPDX-License-Identifier: GPL-3.0-or-later
//! Owner-authored Hati and Skoll. Separate rigid sickles, source UVs and all
//! 34 links; the chain is a four-anchor visual skin, not a gameplay constraint.
//! Reuse the existing ten-joint/JNI frame and the Wolf's melee event clock.
use super::{
    add, cross, dot, scale, sleeve_matrix, sub, unit, wrist, Smith, ViewmodelError, Wolf, DARK,
    IRON, META, P, SILVER,
};
const SOURCE: &[u8; 138856] = include_bytes!("../../../assets/models/klyki/parts.bin");
const S: usize = 12;
const HANDS: [usize; 2] = [0, 4];
const WRISTS: [usize; 2] = [1, 2];
const ELBOWS: [usize; 2] = [9, 3];
const LINKS: usize = 34;
const GRIP: P = [0.08, -0.39, 0.0];
// Transform the source scene’s first/last link centers into each hilt space.
const POMMEL: P = [0.029299, -0.136960, 0.0];
type Matrix = [f32; 16];

pub(super) fn paw_bind([s, w, h]: P) -> P {
    [w * 0.62, s * 0.62, -h * 0.62]
}
fn transform(m: &Matrix, p: P) -> P {
    std::array::from_fn(|i| m[i] * p[0] + m[i + 4] * p[1] + m[i + 8] * p[2] + m[i + 12])
}
fn lerp(a: P, b: P, t: f32) -> P {
    add(a, scale(sub(b, a), t))
}
fn pulse(key: f32, at: f32, radius: f32) -> f32 {
    let t = (1. - (key - at).abs() / radius).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn blade_pose(i: usize, key: f32, rising: bool) -> Matrix {
    let side = if i == 0 { -1. } else { 1. };
    let active = i == usize::from(rising);
    let sweep = pulse(key, 171., 19.);
    let wind = pulse(key, 159., 7.);
    let heavy = pulse(key, 124., 27.);
    let guard = pulse(key, 206., 12.);
    let clash = pulse(key, 225., 7.);
    let counter = pulse(key, 252., 9.);
    let cut = if active { sweep } else { 0.23 * sweep };
    let inward = 0.23 * cut + 0.10 * guard + 0.08 * clash + 0.10 * counter;
    let center = [
        0.57 + 0.22 * cut + 0.20 * heavy + 0.13 * counter - 0.10 * wind,
        -0.25 + 0.17 * guard + 0.12 * clash + 0.14 * cut - 0.11 * heavy + 0.07 * counter,
        -0.20 + side * (0.36 - inward + 0.06 * wind),
    ];
    // +Y is the model's hilt-to-tip axis. Turn Skoll around this
    // axis so the two crescent blades face outward in the neutral pose.
    let along = unit([
        0.54 + 0.30 * cut + 0.30 * heavy + 0.23 * counter,
        0.79 - 0.40 * cut - 0.51 * heavy + 0.15 * guard,
        side * (0.15 - 0.45 * guard - 0.46 * cut - 0.21 * counter),
    ]);
    let across0 = [0.12 * wind, 0.08 * heavy, -side];
    let across = unit(sub(across0, scale(along, dot(across0, along))));
    let normal = cross(across, along);
    let mut m = [0.; 16];
    sleeve_matrix(&mut m, across, along, normal, center);
    m
}

fn chain_point(ends: [P; 2], t: f32, sway: f32) -> P {
    let sag = (std::f32::consts::PI * t).sin();
    add(
        lerp(ends[0], ends[1], t),
        [0.12 * sag, (-0.10 + sway) * sag, 0.],
    )
}
fn endpoints(poses: &[Matrix; 2]) -> [P; 2] {
    [transform(&poses[0], POMMEL), transform(&poses[1], POMMEL)]
}
fn rest_ends() -> [P; 2] {
    endpoints(&[blade_pose(0, 0., false), blade_pose(1, 0., false)])
}
fn write_vertex(
    out: &mut [f32],
    used: &mut usize,
    p: P,
    uv: [f32; 2],
    j: [f32; 3],
) -> Result<(), ViewmodelError> {
    let v = out
        .get_mut(*used..*used + S)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    v.copy_from_slice(&[
        p[0], p[1], p[2], j[0], j[1], j[2], uv[0], uv[1], 1., 1., 1., 1.,
    ]);
    *used += S;
    Ok(())
}
fn source_vertex(v: &[u8]) -> (P, [f32; 2]) {
    let f = |i| f32::from_le_bytes([v[i], v[i + 1], v[i + 2], v[i + 3]]);
    ([f(0), f(4), f(8)], [f(12), f(16)])
}
pub(super) fn render(out: &mut [f32]) -> Result<usize, ViewmodelError> {
    let end = out
        .len()
        .checked_sub(META)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if &SOURCE[..16] != b"KLY1\x8f\x04\0\0\x43\x04\0\0\x38\0\0\0" {
        return Err(ViewmodelError::InvalidObjAsset);
    }
    out.fill(0.);
    let mut used = 0;
    let split = 16 + 1167 * 60;
    let link_start = split + 1091 * 60;
    for (i, part) in [&SOURCE[16..split], &SOURCE[split..link_start]]
        .into_iter()
        .enumerate()
    {
        for v in part.chunks_exact(20) {
            let (p, uv) = source_vertex(v);
            write_vertex(
                &mut out[..end],
                &mut used,
                sub(p, GRIP),
                uv,
                [HANDS[i] as f32, 0., 0.],
            )?;
        }
    }
    let rest = rest_ends();
    for i in 0..LINKS {
        let t = i as f32 / (LINKS - 1) as f32;
        let center = chain_point(rest, t, 0.);
        let axis = unit(sub(
            chain_point(rest, t + 0.004, 0.),
            chain_point(rest, t - 0.004, 0.),
        ));
        let across = unit(cross(axis, [1., 0., 0.]));
        let normal = cross(axis, across);
        let (across, normal) = if i % 2 == 0 {
            (across, normal)
        } else {
            (normal, scale(across, -1.))
        };
        let q = t * 3.;
        let a = (q.floor() as usize).min(2);
        let joints = [(5 + a) as f32, (6 + a) as f32, q - a as f32];
        for v in SOURCE[link_start..].chunks_exact(20) {
            let (p, uv) = source_vertex(v);
            let world = add(
                center,
                add(
                    scale(axis, p[0] * 0.68),
                    add(scale(across, p[1] * 0.68), scale(normal, p[2] * 0.68)),
                ),
            );
            write_vertex(&mut out[..end], &mut used, world, uv, joints)?;
        }
    }
    let mut smith = Smith {
        buf: &mut out[..end],
        used,
        pair_joint: None,
    };
    let coat = Wolf.coat();
    for i in 0..2 {
        smith.pair_joint = Some(HANDS[i] as f32);
        let side = if i == 0 { 1. } else { -1. };
        smith.paw(Wolf, 0., side);
        smith.pair_joint = None;
        let sleeve = [
            (0., 0.035, coat.fur),
            (0.10, 0.047, coat.plate),
            (0.17, 0.052, coat.cloth),
            (0.21, 0.052, SILVER),
            (0.35, 0.061, IRON),
            (0.63, 0.071, coat.plate),
            (1., 0.078, DARK),
        ];
        for row in sleeve.windows(2) {
            let (t, r, _) = row[0];
            let (u, q, ink) = row[1];
            for j in 0..12 {
                for (k, a, h) in [
                    (j, r, t),
                    (j, q, u),
                    (j + 1, q, u),
                    (j, r, t),
                    (j + 1, q, u),
                    (j + 1, r, t),
                ] {
                    let (sn, cs) = (std::f32::consts::TAU * k as f32 / 12.).sin_cos();
                    smith.vertex(
                        [a * cs, a * sn, 0.],
                        ink,
                        [WRISTS[i] as f32, ELBOWS[i] as f32, h],
                    );
                }
            }
        }
    }
    let used = smith.used;
    if used > end {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    palette(0., false, out)?;
    Ok(used / 36)
}

pub(super) fn palette(key: f32, rising: bool, out: &mut [f32]) -> Result<(), ViewmodelError> {
    if !key.is_finite() {
        return Err(ViewmodelError::NonFinitePose);
    }
    let start = out
        .len()
        .checked_sub(META)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let tail = &mut out[start..];
    tail.fill(0.);
    let m = &mut tail[3..];
    let poses = [blade_pose(0, key, rising), blade_pose(1, key, rising)];
    for i in 0..2 {
        let blade = poses[i];
        m[HANDS[i] * 16..HANDS[i] * 16 + 16].copy_from_slice(&blade);
        let side = if i == 0 { 1. } else { -1. };
        let palm = transform(&blade, paw_bind(wrist(0., side)));
        let elbow = [0.045, -0.52, -0.20 + if i == 0 { -0.41 } else { 0.40 }];
        let along = unit(sub(palm, elbow));
        let lateral = unit(cross(along, [0., 0., 1.]));
        let across = cross(lateral, along);
        sleeve_matrix(
            &mut m[WRISTS[i] * 16..WRISTS[i] * 16 + 16],
            across,
            lateral,
            along,
            palm,
        );
        sleeve_matrix(
            &mut m[ELBOWS[i] * 16..ELBOWS[i] * 16 + 16],
            across,
            lateral,
            along,
            elbow,
        );
    }
    let ends = endpoints(&poses);
    let rest = rest_ends();
    let sway = 0.07 * pulse(key, 171., 19.) - 0.04 * pulse(key, 124., 26.);
    for i in 0..4 {
        let t = i as f32 / 3.;
        let shift = sub(chain_point(ends, t, sway), chain_point(rest, t, 0.));
        sleeve_matrix(
            &mut m[(5 + i) * 16..(6 + i) * 16],
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            shift,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neutral_pair_frames_the_reticle_and_chain_is_visible() {
        let poses = [blade_pose(0, 0., false), blade_pose(1, 0., false)];
        let project = |p: P| {
            let depth = 0.24 + 1.35 * p[0];
            ((0.265 + 1.35 * p[2]) / depth, (-0.10 + 1.35 * p[1]) / depth)
        };
        let left = project(transform(&poses[0], [0.; 3]));
        let right = project(transform(&poses[1], [0.; 3]));
        assert!(left.0 < -0.2 && right.0 > 0.2);
        for hand in [left, right] {
            assert!(hand.0.abs() < 1.5 && hand.1.abs() < 0.7266);
        }
        let mid = project(chain_point(endpoints(&poses), 0.5, 0.));
        assert!(mid.1 < 0. && mid.1 > -0.7266);
    }

    #[test]
    fn original_pair_chain_and_independent_paws_fit_existing_gpu_budget() {
        let mut out = vec![0.; 7208 * 36 + META];
        let n = render(&mut out).unwrap();
        assert!((4162..7208).contains(&n));
        assert!(out[n * 36..7208 * 36].iter().all(|x| *x == 0.));
        let v = &out[..n * 36];
        assert!(v.iter().all(|x| x.is_finite()));
        for joint in HANDS {
            assert!(v
                .chunks_exact(S)
                .any(|v| v[3] == joint as f32 && v[6] >= 0.));
            assert!(v
                .chunks_exact(S)
                .any(|v| v[3] == joint as f32 && v[6] == -3.));
        }
        assert_eq!(
            v.chunks_exact(S)
                .filter(|v| (5. ..=8.).contains(&v[3]))
                .count(),
            LINKS * 56 * 3
        );
        let geometry = v.to_vec();
        for k in 0..=542 {
            palette(k as f32 * 0.5, k % 2 == 0, &mut out).unwrap();
            assert_eq!(&out[..n * 36], &geometry);
            let m = &out[7208 * 36 + 3..];
            assert!(m.iter().all(|x| x.is_finite()));
            for joint in 0..10 {
                assert_eq!(m[joint * 16 + 15], 1.);
            }
            let blades: [Matrix; 2] =
                std::array::from_fn(|i| m[HANDS[i] * 16..(HANDS[i] + 1) * 16].try_into().unwrap());
            assert_ne!(blades[0], blades[1]);
            let ends = endpoints(&blades);
            let rest = rest_ends();
            for (i, joint) in [(0, 5), (1, 8)] {
                let chain: Matrix = m[joint * 16..(joint + 1) * 16].try_into().unwrap();
                let a = transform(&chain, rest[i]);
                assert!(dot(sub(a, ends[i]), sub(a, ends[i])) < 1e-7);
            }
        }
        assert!(render(&mut [0.; 64]).is_err());
    }
}
