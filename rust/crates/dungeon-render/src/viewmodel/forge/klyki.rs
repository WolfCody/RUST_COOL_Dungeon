// SPDX-License-Identifier: GPL-3.0-or-later
//! Owner-authored Hati and Skoll. Separate rigid sickles, source UVs and all
//! 34 source links follow a moving curve on the GPU. Jaw and hilt matrices are
//! independent; the owner’s blood_moon clip is sampled on the gameplay clock.
//! Reuse the existing ten-joint/JNI frame and the Wolf's melee event clock.
use super::{
    add, cross, dot, scale, sleeve_matrix, sub, unit, wrist, Smith, ViewmodelError, Wolf, DARK,
    IRON, META, P, SILVER,
};
use dungeon_core::klyki_cast::{at_key, TWIN};
const SOURCE: &[u8; 138856] = include_bytes!("../../../assets/models/klyki/parts.bin");
const MOON: &[u8; 24584] = include_bytes!("../../../assets/models/klyki/moon.bin");
const MOON_MESH_END: usize = 12 + 270 * 60;
const S: usize = 12;
const BLADES: [usize; 2] = [5, 6];
const JAWS: [usize; 2] = [7, 8];
const ORIGIN: P = [0.92, 0.02, -0.20];
const JAW_PIVOT: P = [0.0378 - GRIP[0], -0.222 - GRIP[1], 0.];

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
    let inward = 0.39 * cut + 0.18 * guard + 0.12 * clash + 0.21 * counter;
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
    // Turn the cutting plane into the diagonal cross-cut and roll a riposte.
    let spin = if (243. ..271.).contains(&key) {
        let t = ((key - 243.) / 28.).clamp(0., 1.);
        std::f32::consts::TAU * t * t * (3. - 2. * t)
    } else {
        side * (0.92 * cut + 0.32 * guard - 0.36 * wind)
    };
    let (sn, cs) = spin.sin_cos();
    let across = add(scale(across, cs), scale(normal, sn));
    let normal = cross(across, along);
    let mut m = [0.; 16];
    sleeve_matrix(&mut m, across, along, normal, center);
    m
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn qrot(q: [f32; 4], v: P) -> P {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.);
    add(v, add(scale(t, q[3]), cross(u, t)))
}
fn normq(mut q: [f32; 4]) -> [f32; 4] {
    let len = q.iter().map(|a| a * a).sum::<f32>().sqrt().max(1e-6);
    q.iter_mut().for_each(|a| *a /= len);
    q
}
fn moon_value(frame: usize, field: usize) -> f32 {
    let i = MOON_MESH_END + (frame * 23 + field) * 4;
    f32::from_le_bytes([MOON[i], MOON[i + 1], MOON[i + 2], MOON[i + 3]])
}
fn moon_sample(frame: f32, field: usize) -> f32 {
    let f = frame.clamp(0., 90.);
    let a = f.floor() as usize;
    let b = (a + 1).min(90);
    let x = moon_value(a, field);
    x + (moon_value(b, field) - x) * f.fract()
}
fn moon_quat(frame: f32, field: usize) -> [f32; 4] {
    let f = frame.clamp(0., 90.);
    let a = f.floor() as usize;
    let b = (a + 1).min(90);
    let q: [f32; 4] = std::array::from_fn(|i| moon_value(a, field + i));
    let r: [f32; 4] = std::array::from_fn(|i| moon_value(b, field + i));
    let sign = if q.iter().zip(r).map(|(x, y)| x * y).sum::<f32>() < 0. {
        -1.
    } else {
        1.
    };
    normq(std::array::from_fn(|i| {
        q[i] + (r[i] * sign - q[i]) * f.fract()
    }))
}
fn source_basis([x, y, z]: P) -> P {
    [-z, y, x]
}
fn counter_pose(i: usize, key: f32, rising: bool) -> Option<Matrix> {
    if !(243. ..=271.).contains(&key) {
        return None;
    }
    let t = key - 243.;
    let side = if i == 0 { -1. } else { 1. };
    let base = blade_pose(i, 0., rising);
    // A two-hand flourish: wind, cross on the authoritative contact frame,
    // then follow through outward and recover. Mirror the two blade rolls.
    let strike = pulse(t, 9., 8.);
    let follow = pulse(t, 16., 9.);
    let wind = pulse(t, 3., 3.);
    let center = [
        0.57 + 0.31 * strike + 0.08 * follow - 0.09 * wind,
        -0.25 + 0.23 * strike + 0.055 * wind - 0.075 * follow + side * 0.035 * strike,
        -0.20 + side * (0.36 - 0.24 * strike + 0.15 * follow + 0.08 * wind),
    ];
    let y = unit([
        0.54 + 0.36 * strike,
        0.79 - 0.36 * strike - 0.15 * follow,
        side * (0.15 - 0.79 * strike + 0.37 * follow),
    ]);
    let raw = [0., 0., -side];
    let x = unit(sub(raw, scale(y, dot(raw, y))));
    let z = cross(x, y);
    let roll = side * (1.55 * strike - 1.2 * follow);
    let (sn, cs) = roll.sin_cos();
    let x = add(scale(x, cs), scale(z, sn));
    let mut m = [0.; 16];
    sleeve_matrix(&mut m, x, y, cross(x, y), center);
    let amount = smooth(t / 4.) * smooth((28. - t) / 5.);
    Some(blend_pose(base, m, amount))
}

fn guard_pose(i: usize, key: f32, rising: bool) -> Option<Matrix> {
    let side = if i == 0 { -1. } else { 1. };
    let base = blade_pose(i, 0., rising);
    let (amount, impact) = if (195. ..=221.).contains(&key) {
        (smooth((key - 195.) / 5.) * smooth((221. - key) / 3.), 0.)
    } else if (222. ..=242.).contains(&key) {
        (1. - smooth((key - 231.) / 11.), pulse(key, 224., 4.))
    } else {
        return None;
    };
    let center = [
        0.75 + side * 0.045 - 0.14 * impact,
        -0.12 + side * 0.055 - 0.035 * impact,
        -0.20 + side * (0.22 + 0.11 * impact),
    ];
    let y = unit([0.36, 0.54, -side * 0.76]);
    let raw = [0., 0.24, -side];
    let x = unit(sub(raw, scale(y, dot(raw, y))));
    let z = cross(x, y);
    let mut locked = [0.; 16];
    sleeve_matrix(&mut locked, x, y, z, center);
    Some(blend_pose(base, locked, amount))
}

fn authored_pose(i: usize, frame: f32) -> Matrix {
    let base = i * 11;
    let translation = std::array::from_fn(|j| moon_sample(frame, base + j));
    let q = moon_quat(frame, base + 3);
    let mut m = [0.; 16];
    sleeve_matrix(
        &mut m,
        source_basis(qrot(q, [1., 0., 0.])),
        source_basis(qrot(q, [0., 1., 0.])),
        source_basis(qrot(q, [0., 0., 1.])),
        add(ORIGIN, source_basis(add(translation, qrot(q, GRIP)))),
    );
    m
}
fn blend_pose(a: Matrix, b: Matrix, t: f32) -> Matrix {
    // Keep an orthonormal blade during entry/exit rather than scaling the hilt.
    let col = |m: &Matrix, i: usize| [m[i], m[i + 1], m[i + 2]];
    let y = unit(lerp(col(&a, 4), col(&b, 4), t));
    let raw = lerp(col(&a, 0), col(&b, 0), t);
    let x = unit(sub(raw, scale(y, dot(raw, y))));
    let z = cross(x, y);
    let mut m = [0.; 16];
    sleeve_matrix(&mut m, x, y, z, lerp(col(&a, 12), col(&b, 12), t));
    m
}
fn jaw_matrix(blade: &Matrix, q: [f32; 4]) -> Matrix {
    let r = qrot(q, JAW_PIVOT);
    let center = transform(blade, sub(JAW_PIVOT, r));
    let dir = |v| sub(transform(blade, qrot(q, v)), transform(blade, [0.; 3]));
    let mut m = [0.; 16];
    sleeve_matrix(
        &mut m,
        dir([1., 0., 0.]),
        dir([0., 1., 0.]),
        dir([0., 0., 1.]),
        center,
    );
    m
}
fn chain_cast(i: usize, key: f32, rising: bool) -> (Matrix, Matrix) {
    let mut hand = blade_pose(i, 0., rising);
    let side = if i == 0 { -1. } else { 1. };
    let Some(clip) = at_key(key) else {
        return (hand, hand);
    };
    let twin = clip == TWIN;
    if !twin && i != usize::from(rising) {
        return (hand, hand);
    }
    let t = key - clip.key as f32;
    let release = clip.extension(t);
    let wind = pulse(t, clip.launch * 0.5, clip.launch * 0.5);
    // A brief wrist flick, followed by an opposing catch motion. The
    // reach/timing curve remains shared with the simulation.
    let outbound = t <= clip.apex;
    let sweep = (std::f32::consts::PI * release).sin() * if outbound { 1. } else { -0.65 };
    let catch = pulse(t, clip.catch, (clip.frames - clip.catch).min(2.5));
    hand[12] += 0.19 * release - 0.11 * wind - 0.065 * catch;
    hand[13] += 0.10 * release + 0.055 * sweep - 0.035 * catch;
    hand[14] -= side * (0.17 * release + 0.08 * sweep);
    let mut blade = hand;
    blade[12] += clip.travel * release;
    blade[13] += 0.10 * release + 0.16 * sweep;
    blade[14] -= side * (0.36 * release + 0.24 * sweep);
    if twin {
        // Two mirrored arcs around the view center, not overlapping blades.
        blade[14] += side * (0.83 * release + 0.40 * sweep);
        hand[14] += side * (0.20 * release);
        blade[13] += side * 0.04 * release;
    }
    // One fast full rotation for the short cast; two on the distant cast.
    // A complete number of rotations makes the catching pose exact.
    let turns = if clip.frames > 20. { 2. } else { 1. };
    let phase = if outbound {
        0.57 * smooth((t - clip.launch) / (clip.apex - clip.launch))
    } else {
        0.57 + 0.43 * smooth((t - clip.apex) / (clip.catch - clip.apex))
    };
    let theta = std::f32::consts::TAU * turns * phase * if twin { side } else { 1. };
    let (sn, cs) = theta.sin_cos();
    let x = [blade[0], blade[1], blade[2]];
    let y = [blade[4], blade[5], blade[6]];
    let rx = add(scale(x, cs), scale(y, sn));
    let ry = add(scale(y, cs), scale(x, -sn));
    blade[..3].copy_from_slice(&rx);
    blade[4..7].copy_from_slice(&ry);
    (hand, blade)
}
fn endpoints(poses: &[Matrix; 2]) -> [P; 2] {
    [transform(&poses[0], POMMEL), transform(&poses[1], POMMEL)]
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
        let body = if i == 0 { 1099 * 3 } else { 1023 * 3 };
        for (j, v) in part.chunks_exact(20).enumerate() {
            let (p, uv) = source_vertex(v);
            let joint = if j < body { BLADES[i] } else { JAWS[i] };
            write_vertex(
                &mut out[..end],
                &mut used,
                sub(p, GRIP),
                uv,
                [joint as f32, 0., 0.],
            )?;
        }
    }
    for i in 0..LINKS {
        let t = i as f32 / (LINKS - 1) as f32;
        for v in SOURCE[link_start..].chunks_exact(20) {
            let (p, uv) = source_vertex(v);
            // Negative joint index is an explicit procedural-link marker;
            // GPU places every rigid link on the current pommel-to-pommel curve.
            write_vertex(&mut out[..end], &mut used, p, uv, [-1., t, (i % 2) as f32])?;
        }
    }
    if &MOON[..4] != b"KLM1" {
        return Err(ViewmodelError::InvalidObjAsset);
    }
    for v in MOON[12..MOON_MESH_END].chunks_exact(20) {
        let (p, uv) = source_vertex(v);
        write_vertex(&mut out[..end], &mut used, p, uv, [-2., 0., 0.])?;
    }
    let mut smith = Smith {
        buf: &mut out[..end],
        used,
        pair_joint: None,
        pair_digit: 0.,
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
    let moon = (360. ..=450.).contains(&key);
    let cast = at_key(key);
    let frame = (key - 360.).clamp(0., 90.);
    let entry = smooth(frame / 9.) * smooth((90. - frame) / 9.);
    let moon_scale = if moon {
        moon_sample(frame, 22) * entry
    } else {
        0.
    };
    let mut blades = [[0.; 16]; 2];
    for i in 0..2 {
        let (hand, blade, jaw) = if moon {
            let base = blade_pose(i, 0., rising);
            let pose = blend_pose(base, authored_pose(i, frame), entry);
            let q = moon_quat(frame, i * 11 + 7);
            let sign = if q[3] < 0. { -1. } else { 1. };
            let jaw = normq([
                q[0] * entry * sign,
                q[1] * entry * sign,
                q[2] * entry * sign,
                1. + (q[3] * sign - 1.) * entry,
            ]);
            (pose, pose, jaw)
        } else if let Some(clip) = cast {
            let (hand, blade) = chain_cast(i, key, rising);
            let angle = 0.26 * clip.extension(key - clip.key as f32);
            (hand, blade, [0., 0., angle.sin(), angle.cos()])
        } else {
            let pose = guard_pose(i, key, rising)
                .or_else(|| counter_pose(i, key, rising))
                .unwrap_or_else(|| blade_pose(i, key, rising));
            let angle = 0.18 * pulse(key, 171., 12.) + 0.24 * pulse(key, 225., 3.);
            (pose, pose, [0., 0., angle.sin(), angle.cos()])
        };
        blades[i] = blade;
        let m = &mut tail[3..];
        m[HANDS[i] * 16..(HANDS[i] + 1) * 16].copy_from_slice(&hand);
        m[BLADES[i] * 16..(BLADES[i] + 1) * 16].copy_from_slice(&blade);
        m[JAWS[i] * 16..(JAWS[i] + 1) * 16].copy_from_slice(&jaw_matrix(&blade, jaw));
        let side = if i == 0 { 1. } else { -1. };
        let palm = transform(&hand, paw_bind(wrist(0., side)));
        let mut elbow = [0.045, -0.52, -0.20 + if i == 0 { -0.41 } else { 0.40 }];
        // The upper Skoll hand approaches from the outside as the circle
        // closes. Do not drag the forearm across the authored red moon.
        if i == 1 && moon {
            elbow = lerp(elbow, [0.42, 0.29, 0.95], moon_scale.clamp(0., 1.));
        }
        let along = unit(sub(palm, elbow));
        let lateral = unit(cross(along, [0., 0., 1.]));
        let across = cross(lateral, along);
        sleeve_matrix(
            &mut m[WRISTS[i] * 16..(WRISTS[i] + 1) * 16],
            across,
            lateral,
            along,
            palm,
        );
        sleeve_matrix(
            &mut m[ELBOWS[i] * 16..(ELBOWS[i] + 1) * 16],
            across,
            lateral,
            along,
            elbow,
        );
    }
    let ends = endpoints(&blades);
    let separation = dot(sub(ends[1], ends[0]), sub(ends[1], ends[0])).sqrt();
    // Existing three-float presentation tail, only consumed by the Klyki shader.
    // Positive values remain the authored moon scale. Negative values
    // request a brief visual-only trail for blade 5 (-1) or blade 6 (-2).
    tail[0] = if let Some(clip) = cast {
        let t = key - clip.key as f32;
        if t >= clip.launch && t < clip.catch {
            if clip == TWIN {
                -3.
            } else if rising {
                -2.
            } else {
                -1.
            }
        } else {
            0.
        }
    } else {
        moon_scale
    };
    tail[1] = -0.10 * (1. - smooth((separation - 0.72) / 0.8)) + 0.09 * pulse(key, 171., 19.);
    tail[2] = 0.49 * moon_scale;
    if let Some(clip) = cast {
        let t = key - clip.key as f32;
        // A subtle wave follows the deployed chain; zero at release/catch.
        let phase = ((t - clip.launch) / (clip.catch - clip.launch)).clamp(0., 1.);
        tail[2] = 0.09 * clip.extension(t) * (phase * std::f32::consts::TAU).sin();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_pair_moon_links_and_grips_fit_existing_gpu_budget() {
        let mut out = vec![0.; 7208 * 36 + META];
        let n = render(&mut out).unwrap();
        assert_eq!(n, 6480);
        assert!(out[n * 36..7208 * 36].iter().all(|x| *x == 0.));
        let v = &out[..n * 36];
        assert!(v.iter().all(|x| x.is_finite()));
        for joint in HANDS {
            for digit in [-1., -2.] {
                assert!(v
                    .chunks_exact(S)
                    .any(|v| v[3] == joint as f32 && v[4] == digit && v[6] == -3.));
            }
            assert!(v
                .chunks_exact(S)
                .any(|v| v[3] == joint as f32 && v[6] == -3.));
        }
        for joint in BLADES.into_iter().chain(JAWS) {
            assert!(v
                .chunks_exact(S)
                .any(|v| v[3] == joint as f32 && v[6] >= 0.));
        }
        assert_eq!(
            v.chunks_exact(S).filter(|v| v[3] == -1.).count(),
            LINKS * 56 * 3
        );
        assert_eq!(v.chunks_exact(S).filter(|v| v[3] == -2.).count(), 270 * 3);
        let geometry = v.to_vec();
        for k in 0..=1004 {
            palette(k as f32 * 0.5, k % 2 == 0, &mut out).unwrap();
            assert_eq!(&out[..n * 36], &geometry);
            let m = &out[7208 * 36 + 3..];
            assert!(m.iter().all(|x| x.is_finite()));
            for joint in 0..10 {
                assert_eq!(m[joint * 16 + 15], 1.);
            }
            for joint in 0..10 {
                for col in [0, 4, 8] {
                    let v = &m[joint * 16 + col..joint * 16 + col + 3];
                    assert!((v.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 0.002);
                }
            }
        }
        assert!(render(&mut [0.; 64]).is_err());
    }
    #[test]
    fn cast_releases_only_the_active_sickle_and_returns_to_its_paw() {
        use dungeon_core::klyki_cast::{FAR, QUICK};
        for clip in [QUICK, FAR] {
            for rising in [false, true] {
                let i = usize::from(rising);
                let peak = clip.key as f32 + clip.apex;
                let (hand, blade) = chain_cast(i, peak, rising);
                assert!((blade[12] - hand[12] - clip.travel).abs() < 1e-5);
                let (other, held) = chain_cast(1 - i, peak, rising);
                assert_eq!(other, held);
                let (end, returned) = chain_cast(i, clip.key as f32 + clip.catch, rising);
                for j in 0..16 {
                    assert!((end[j] - returned[j]).abs() < 2e-5);
                }
            }
        }
    }
    #[test]
    fn extended_casts_fit_the_gpu_chain_stretch_envelope() {
        use dungeon_core::klyki_cast::{FAR, QUICK};
        let mut out = vec![0.; 7208 * 36 + META];
        let start = out.len() - META;
        // Same expression as the first-person shader. The larger cast travel
        // must not stretch beyond what its 34 original links can span.
        for clip in [QUICK, FAR, TWIN] {
            for rising in [false, true] {
                for frame in 0..=(clip.frames * 8.) as u32 {
                    let key = clip.key as f32 + frame as f32 / 8.;
                    let poses = [chain_cast(0, key, rising).1, chain_cast(1, key, rising).1];
                    let ends = endpoints(&poses);
                    let d = sub(ends[1], ends[0]);
                    palette(key, rising, &mut out).unwrap();
                    let bend = [0.12, out[start + 1], out[start + 2]];
                    let stretch = (dot(d, d).sqrt() + dot(bend, bend).sqrt() * 0.45) / 0.92;
                    assert!(stretch <= 5.9, "{stretch} at clip {}, key {key}", clip.key);
                }
            }
        }
    }

    #[test]
    fn trail_only_during_deployed_cast_matches_the_active_blade() {
        use dungeon_core::klyki_cast::{FAR, QUICK};
        let mut out = vec![0.; 7208 * 36 + META];
        let start = out.len() - META;
        for clip in [QUICK, FAR] {
            for rising in [false, true] {
                palette(clip.key as f32, rising, &mut out).unwrap();
                assert_eq!(out[start], 0.);
                palette(clip.key as f32 + clip.apex, rising, &mut out).unwrap();
                assert_eq!(out[start], if rising { -2. } else { -1. });
                palette(clip.key as f32 + clip.catch, rising, &mut out).unwrap();
                assert_eq!(out[start], 0.);
                assert_eq!(out[start + 2], 0.);
            }
        }
    }
    #[test]
    fn simultaneous_pair_releases_separately_and_catches_together() {
        let mut out = vec![0.; 7208 * 36 + META];
        let start = out.len() - META;
        palette(TWIN.key as f32 + TWIN.apex, false, &mut out).unwrap();
        assert_eq!(out[start], -3.);
        let a = chain_cast(0, TWIN.key as f32 + TWIN.apex, false);
        let b = chain_cast(1, TWIN.key as f32 + TWIN.apex, false);
        assert!(a.1[12] - a.0[12] > 2. && b.1[12] - b.0[12] > 2.);
        assert!(b.1[14] - a.1[14] > 1.);
        for i in 0..2 {
            let (hand, blade) = chain_cast(i, TWIN.key as f32 + TWIN.catch, false);
            for j in 0..16 {
                assert!((hand[j] - blade[j]).abs() < 2e-5);
            }
            let locked = guard_pose(i, 206., false).unwrap();
            let recoil = guard_pose(i, 224., false).unwrap();
            assert!(locked[12] - recoil[12] > 0.1);
            assert!(locked[6] * if i == 0 { 1. } else { -1. } > 0.5);
        }
    }

    #[test]
    fn casts_guard_and_counter_finish_in_the_neutral_rig() {
        use dungeon_core::klyki_cast::{FAR, QUICK};
        let mut out = vec![0.; 7208 * 36 + META];
        let start = out.len() - META;
        for rising in [false, true] {
            palette(0., rising, &mut out).unwrap();
            let rest = out[start..].to_vec();
            for (key, end) in [
                (QUICK.key as f32, QUICK.key as f32 + QUICK.frames),
                (FAR.key as f32, FAR.key as f32 + FAR.frames),
                (TWIN.key as f32, TWIN.key as f32 + TWIN.frames),
                (195., 221.),
                (243., 271.),
                (360., 450.),
            ] {
                for k in [key, end] {
                    palette(k, rising, &mut out).unwrap();
                    for (a, b) in rest.iter().zip(&out[start..]) {
                        assert!(
                            (a - b).abs() < 0.002,
                            "discontinuity at key {k}: {a} vs {b}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn authored_three_second_clip_closes_the_ring_and_animates_jaws() {
        let mut out = vec![0.; 7208 * 36 + META];
        let start = out.len() - META;
        palette(360., false, &mut out).unwrap();
        assert_eq!(out[start], 0.);
        palette(390., false, &mut out).unwrap();
        assert!(out[start] > 0.9);
        palette(405., false, &mut out).unwrap();
        assert!(out[start] > 0.99);
        assert_ne!(moon_quat(15., 7), moon_quat(0., 7));
        let a = authored_pose(0, 45.);
        let b = authored_pose(1, 45.);
        assert!((a[13] - b[13]).abs() > 0.5);
        palette(450., false, &mut out).unwrap();
        assert_eq!(out[start], 0.);
    }
}
