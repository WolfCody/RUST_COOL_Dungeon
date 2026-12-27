// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Haven holiday show. One reusable triangle stream, sampled in world time.
use super::{append_quad, append_solid_box, town::GLOW, WorldMeshError, PROP_MATERIAL};
use std::f32::consts::TAU;

type Color = [f32; 4];
type Point = [f32; 3];
type Draw = Result<(), WorldMeshError>;
const GOLD: Color = [1., 0.57, 0.09, GLOW];
const ICE: Color = [0.20, 0.68, 1., GLOW];
const RED: Color = [1., 0.045, 0.025, GLOW];
const SNOW: Color = [0.92, 0.96, 1., GLOW];
const FROST: Color = [0.028, 0.19, 0.64, GLOW];
const COAT: Color = [0.58, 0.017, 0.026, GLOW];
const WOOD: Color = [0.44, 0.18, 0.055, GLOW];
const DARK: Color = [0.09, 0.035, 0.025, PROP_MATERIAL];
const UV: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
pub const HEADER: usize = 12;
pub const MAX_VERTICES: usize = 8192;
pub const END: f32 = 16.;
const BURSTS: [(f32, f32, f32); 10] = [
    (4.1, -1.5, 5.9),
    (4.8, 2.3, 6.6),
    (5.6, -3.2, 6.9),
    (6.5, 0.5, 7.3),
    (8.2, -3.6, 7.),
    (9.6, 3.4, 7.1),
    (11.1, -2.6, 6.3),
    (11.45, 2.6, 6.3),
    (12.1, 0., 7.3),
    (12.7, 0., 5.8),
];

fn block(v: &mut Vec<f32>, [x, y, z]: Point, [w, d, h]: Point, c: Color) -> Draw {
    append_solid_box(
        v,
        [x - w * 0.5, y - d * 0.5, z - h * 0.5],
        [x + w * 0.5, y + d * 0.5, z + h * 0.5],
        c,
    )
}

// The camera always watches the sky from the south. Give each trail a
// world-space width perpendicular to its projected motion.
fn streak(v: &mut Vec<f32>, a: Point, b: Point, width: f32, c: Color) -> Draw {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let scale = width / dx.hypot(dz).max(0.001);
    let edge = |p: Point, s: f32| [p[0] - s * dz * scale, p[1], p[2] + s * dx * scale];
    append_quad(
        v,
        [edge(a, -1.), edge(b, -1.), edge(b, 1.), edge(a, 1.)],
        [0., 1., 0.],
        c,
        UV,
    )
}

pub(super) fn gifts(v: &mut Vec<f32>, z: f32) -> Draw {
    for (x, y, size, color) in [
        (12.20, 9.72, 0.26, RED),
        (12.51, 9.82, 0.22, ICE),
        (12.78, 9.71, 0.29, [0.04, 0.48, 0.25, GLOW]),
        (12.5, 9.20, 0.28, RED),
    ] {
        let h = z + 0.33 + size * 0.5;
        block(v, [x, y, h], [size, size, size], color)?;
        block(v, [x, y, h], [0.045, size + 0.01, size + 0.01], GOLD)?;
        block(v, [x, y, h], [size + 0.01, 0.045, size + 0.012], GOLD)?;
        for d in [-0.038, 0.038] {
            block(
                v,
                [x + d, y, h + size * 0.5 + 0.026],
                [0.065, 0.05, 0.048],
                GOLD,
            )?;
        }
    }
    Ok(())
}

pub(super) fn launcher(v: &mut Vec<f32>, x: f32, z: f32, color: usize) -> Draw {
    let tint = if color == 1 { RED } else { ICE };
    block(v, [x, 10.5, z + 0.10], [0.56, 0.44, 0.20], DARK)?;
    block(v, [x, 10.5, z + 0.16], [0.57, 0.45, 0.05], tint)?;
    for i in -1..=1 {
        let x = x + i as f32 * 0.16;
        let h = z + if i == 0 { 0.66 } else { 0.53 };
        block(
            v,
            [x, 10.5, (z + 0.2 + h) * 0.5],
            [0.114, 0.114, h - z - 0.2],
            tint,
        )?;
        for offset in [0.055, 0.19] {
            block(v, [x, 10.5, h - offset], [0.12, 0.12, 0.04], SNOW)?;
        }
        for j in 0..3 {
            let w = 0.15 - 0.045 * j as f32;
            block(
                v,
                [x, 10.5, h + 0.025 + j as f32 * 0.05],
                [w, w, 0.05],
                GOLD,
            )?;
        }
    }
    Ok(())
}

// Rotate a rigid box in the vertical plane, including normals. Local +Z
// follows the limb, so the cuff and thumb stay attached throughout the wave.
fn joint_box(
    v: &mut Vec<f32>,
    pivot: Point,
    angle: f32,
    offset: Point,
    size: Point,
    color: Color,
) -> Draw {
    let start = v.len();
    block(v, offset, size, color)?;
    let (sin, cos) = angle.sin_cos();
    for vertex in v[start..].chunks_exact_mut(super::WORLD_VERTEX_STRIDE) {
        for xyz in vertex[..6].chunks_exact_mut(3) {
            (xyz[0], xyz[2]) = (cos * xyz[0] - sin * xyz[2], sin * xyz[0] + cos * xyz[2]);
        }
        for axis in 0..3 {
            vertex[axis] += pivot[axis];
        }
    }
    Ok(())
}

fn along(p: Point, angle: f32, length: f32) -> Point {
    [
        p[0] - angle.sin() * length,
        p[1],
        p[2] + angle.cos() * length,
    ]
}

fn wave(v: &mut Vec<f32>, shoulder: Point, t: f32, coat: Color) -> Draw {
    let phase = TAU * 1.05 * (t - 8.);
    let upper = 1.48 + 0.07 * (phase - 0.65).sin();
    let forearm = 0.16 + 0.39 * phase.sin();
    let hand = forearm + 0.19 * (phase - 0.52).sin();
    let elbow = along(shoulder, upper, 0.31);
    let wrist = along(elbow, forearm, 0.30);
    joint_box(
        v,
        shoulder,
        upper,
        [0., 0., 0.155],
        [0.18, 0.21, 0.39],
        coat,
    )?;
    joint_box(v, elbow, forearm, [0., 0., 0.12], [0.16, 0.18, 0.36], coat)?;
    joint_box(
        v,
        elbow,
        forearm,
        [0., 0., 0.269],
        [0.195, 0.20, 0.083],
        SNOW,
    )?;
    joint_box(v, wrist, hand, [0., 0., 0.075], [0.148, 0.145, 0.18], coat)?;
    joint_box(
        v,
        wrist,
        hand,
        [0.084, 0.025, 0.058],
        [0.067, 0.10, 0.085],
        coat,
    )
}

fn sleigh(v: &mut Vec<f32>, t: f32, kind: i32) -> Draw {
    let coat = if kind == 1 { FROST } else { COAT };
    let x = 12.5 + (9.0 - t) * 2.8;
    let z = 5.08 + 0.28 * (t * 2.2).sin();
    let p = |u: f32, d: f32, h: f32| [x - u, 8.9 + d, z + h];
    // Curved runners, gilded rails and a sack behind the driver.
    for d in [-0.26, 0.26] {
        block(v, p(0., d, 0.), [2.02, 0.06, 0.06], GOLD)?;
        streak(v, p(1., d, 0.), p(1.24, d, 0.24), 0.036, GOLD)?;
        for u in [-0.64, 0.64] {
            block(v, p(u, d, 0.14), [0.08, 0.06, 0.27], GOLD)?;
        }
    }
    block(v, p(0., 0., 0.39), [1.86, 0.62, 0.34], COAT)?;
    block(v, p(0., 0., 0.57), [1.92, 0.66, 0.065], GOLD)?;
    // Gold studs and an ice-blue snowflake on the side of the sleigh.
    for u in [-0.72, -0.48, 0.48, 0.72] {
        block(v, p(u, 0.32, 0.4), [0.055, 0.028, 0.055], GOLD)?;
    }
    for j in 0..3 {
        let a = j as f32 * TAU / 6.;
        let ray = |s: f32| p(a.cos() * s, 0.33, 0.39 + a.sin() * s);
        streak(v, ray(-0.14), ray(0.14), 0.018, ICE)?;
    }
    block(v, p(-0.86, 0., 0.69), [0.18, 0.61, 0.42], COAT)?;
    block(v, p(-0.54, 0., 0.82), [0.52, 0.5, 0.47], WOOD)?;
    block(v, p(-0.54, 0., 1.08), [0.24, 0.26, 0.08], GOLD)?;
    block(v, p(-0.54, 0., 1.18), [0.34, 0.34, 0.13], WOOD)?;
    // Driver with a fur-trimmed coat, long white beard, hat and waving mitten.
    block(v, p(0.24, 0., 0.88), [0.64, 0.40, 0.59], coat)?;
    block(
        v,
        p(0.24, 0., 1.35),
        [0.43, 0.38, 0.41],
        [0.92, 0.51, 0.32, GLOW],
    )?;
    for d in [-0.10, 0.10] {
        block(v, p(0.24 + d, 0.20, 1.39), [0.052, 0.03, 0.064], DARK)?;
    }
    block(
        v,
        p(0.24, 0.275, 1.33),
        [0.10, 0.09, 0.075],
        [0.78, 0.15, 0.10, GLOW],
    )?;
    block(v, p(0.24, 0.18, 0.71), [0.66, 0.08, 0.085], DARK)?;
    block(v, p(0.24, 0.23, 0.71), [0.13, 0.05, 0.10], GOLD)?;
    for i in 0..4 {
        block(
            v,
            p(0.24, 0.22, 1.24 - i as f32 * 0.105),
            [0.48 - i as f32 * 0.095, 0.12, 0.12],
            SNOW,
        )?;
    }
    // The other sleeve joins the shoulder to the hand on the staff or reins.
    joint_box(
        v,
        p(-0.02, 0.14, 1.04),
        -1.70,
        [0., 0., 0.10],
        [0.16, 0.19, 0.28],
        coat,
    )?;
    block(v, p(-0.23, 0.24, 1.01), [0.16, 0.17, 0.16], coat)?;
    if kind == 1 {
        // Ded Moroz: blue fur cap and an ice crystal staff.
        streak(v, p(-0.19, 0.28, 0.62), p(-0.29, 0.28, 1.88), 0.027, ICE)?;
        for i in 0..4 {
            let a = i as f32 * TAU / 8.;
            let ray = |s: f32| p(-0.29 + s * a.cos(), 0.28, 1.88 + s * a.sin());
            streak(v, ray(-0.16), ray(0.16), 0.02, ICE)?;
        }
        halo(v, p(-0.29, 0.30, 1.88), 0.35, ICE)?;
        block(v, p(0.24, 0., 1.64), [0.49, 0.43, 0.24], coat)?;
        block(v, p(0.24, 0., 1.77), [0.32, 0.30, 0.06], coat)?;
    } else {
        // Santa: red stocking cap folded back over the sack.
        streak(v, p(-0.23, 0.31, 1.01), p(0.87, 0.31, 0.64), 0.016, GOLD)?;
        for (u, h, w) in [
            (0.23, 1.63, 0.46),
            (0.15, 1.73, 0.34),
            (0.01, 1.77, 0.24),
            (-0.10, 1.70, 0.13),
        ] {
            block(v, p(u, 0., h), [w, w, 0.14], coat)?;
        }
        block(v, p(-0.13, 0., 1.59), [0.15; 3], SNOW)?;
    }
    block(v, p(0.24, 0., 1.53), [0.55, 0.48, 0.10], SNOW)?;
    wave(v, p(0.48, 0.09, 1.065), t, coat)?;
    streak(v, p(0.87, 0., 0.64), p(2.54, 0., 0.73), 0.018, GOLD)?;
    // Galloping reindeer with articulated legs and branching antlers.
    for i in 0..2 {
        let phase = t * 8. + i as f32 * 2.;
        let q = |u: f32, h: f32| p(2.12 + i as f32 * 1.7 + u, 0., 0.69 + h + 0.08 * phase.sin());
        block(v, q(0., 0.), [0.86, 0.32, 0.33], WOOD)?;
        block(v, q(0.32, 0.2), [0.24, 0.26, 0.47], WOOD)?;
        block(v, q(0.52, 0.45), [0.48, 0.28, 0.23], WOOD)?;
        block(v, q(0.78, 0.44), [0.135; 3], RED)?;
        block(v, q(-0.43, 0.12), [0.14, 0.2, 0.12], SNOW)?;
        block(v, q(0., 0.), [0.075, 0.34, 0.35], COAT)?;
        if i == 1 {
            streak(v, q(-1.39, 0.10), q(0.29, 0.24), 0.016, GOLD)?;
        }
        block(v, q(0.50, 0.53), [0.065, 0.30, 0.064], DARK)?;
        block(v, q(0.32, 0.23), [0.27, 0.29, 0.06], GOLD)?;
        for side in [-1., 1.] {
            streak(v, q(0.36, 0.53), q(0.28 + side * 0.18, 0.91), 0.028, GOLD)?;
            streak(
                v,
                q(0.32 + side * 0.1, 0.72),
                q(0.1 + side * 0.12, 0.78),
                0.023,
                GOLD,
            )?;
            for leg in [-1., 1.] {
                let knee = leg * 0.33 + side * 0.17 * phase.sin();
                streak(v, q(leg * 0.28, -0.08), q(knee, -0.32), 0.044, WOOD)?;
                streak(
                    v,
                    q(knee, -0.32),
                    q(knee - 0.12 + side * 0.2 * phase.cos(), -0.53),
                    0.033,
                    WOOD,
                )?;
            }
        }
    }
    for i in 0..28 {
        let f = (t * 1.3 + i as f32 / 28.).fract();
        let a = p(-1. - f * 3.6, 0., 0.18 + f * (i as f32 * 2.4).sin() * 0.45);
        streak(
            v,
            a,
            [a[0] + 0.09, a[1], a[2] + 0.025],
            0.024 * (1. - f),
            GOLD,
        )?;
    }
    Ok(())
}

fn ease(x: f32) -> f32 {
    let f = x.clamp(0., 1.);
    f * f * (3. - 2. * f)
}
// Soft additive glints, drawn over the solid cores in the same batch.
fn halo(v: &mut Vec<f32>, [x, y, z]: Point, r: f32, mut tint: Color) -> Draw {
    tint[3] = 0.74;
    let y = y + 0.025;
    append_quad(
        v,
        [
            [x - r, y, z - r],
            [x + r, y, z - r],
            [x + r, y, z + r],
            [x - r, y, z + r],
        ],
        [0., 1., 0.],
        tint,
        UV,
    )
}

fn shell(v: &mut Vec<f32>, kind: i32, i: usize, age: f32, x: f32, z: f32) -> Draw {
    let color = if kind == 1 {
        [RED, GOLD, ICE, GOLD][i % 4]
    } else {
        [ICE, SNOW, GOLD][i % 3]
    };
    let start = if kind == 1 { 11.5 } else { 13.5 };
    let end = 12.5 + x;
    if age < 0. {
        let pos = |s: f32| {
            [
                start + (end - start) * s,
                10.5 - 3.5 * s,
                0.82 + (z - 0.82) * (1.4 * s - 0.4 * s * s),
            ]
        };
        for k in 0..7 {
            let u = 1. + age - k as f32 * 0.034;
            if u > 0. {
                streak(
                    v,
                    pos((u - 0.03).max(0.)),
                    pos(u),
                    0.038 - k as f32 * 0.004,
                    if k == 0 { SNOW } else { color },
                )?;
            }
        }
        return Ok(());
    }
    let fade = 1. - ease((age - 0.98) / 0.82);
    let n = if kind == 1 { 48 } else { 36 };
    for j in 0..n {
        let a = if kind == 1 {
            TAU * j as f32 / n as f32 + i as f32
        } else {
            TAU * (j / 6) as f32 / 6. + 0.28 * age
        };
        let radius = if kind == 1 {
            1.42 + 0.32 * (j as f32 * 2.4).cos()
        } else {
            0.36 + 0.29 * (j % 6) as f32
        };
        let pos = |t: f32| {
            let r = radius * (1. - (-2.8 * t).exp());
            [
                end + r * a.cos(),
                7. + 0.4 * r * (j as f32).sin(),
                z + r * a.sin() - 0.64 * t * t,
            ]
        };
        let mut tint = if j % 5 == 0 { SNOW } else { color };
        for channel in &mut tint[..3] {
            *channel *= fade;
        }
        let head = pos(age);
        // Separate bright tips from the long cooling tails.
        let mut tail = tint;
        for c in &mut tail[..3] {
            *c *= 0.40;
        }
        let mid = pos((age - 0.15).max(0.));
        streak(v, pos((age - 0.33).max(0.)), mid, 0.016 * fade, tail)?;
        streak(v, mid, head, 0.027 * fade, tint)?;
        if j % 2 == 0 || kind == 2 {
            let r = 0.055 * fade;
            streak(
                v,
                [head[0] - r, head[1], head[2]],
                [head[0] + r, head[1], head[2]],
                r * 0.58,
                tint,
            )?;
            if age > 0.08 {
                halo(v, head, 0.17 * fade, tint)?;
            }
        }
    }
    if age < 0.48 {
        halo(v, [end, 7., z], 0.68 * ease(1. - age / 0.48), color)?;
    }
    Ok(())
}

/// Header: camera XYZ, yaw, pitch, elapsed, bars, countdown, sound cue,
/// greeting visibility, burst light and vertical FOV. Followed by XYZ/normal/UV/RGBA.
pub fn frame(v: &mut Vec<f32>, kind: i32, previous: f32, dt: f32) -> Result<bool, WorldMeshError> {
    v.clear();
    if !(1..=2).contains(&kind) || !previous.is_finite() || !dt.is_finite() || previous < 0. {
        return Ok(false);
    }
    let t = previous + dt.clamp(0., 0.1);
    if t >= END {
        return Ok(false);
    }
    let sky = ease((t - 2.6) / 1.9) * (1. - ease((t - 13.) / 2.8));
    let follow = ease((t - 6.) / 1.8) * (1. - ease((t - 10.) / 1.6));
    let x = 12.5 + 1.45 * (0.37 * t - 0.65).sin();
    let y = 14.25 + 0.85 * sky - 0.9 * follow;
    let z = 1.12 + 0.95 * sky + 0.38 * follow;
    let target_x = 12.5 + (9. - t) * follow * 0.85;
    let distance = y - (9.5 - 2. * sky + 1.3 * follow);
    let yaw = (target_x - x).atan2(-distance);
    let pitch = (1.35 + 4.56 * sky - z).atan2(distance.hypot(target_x - x));
    let bars = ease(t / 0.5) * ease((END - t) / 0.5);
    let countdown = if (0.6..3.0).contains(&t) {
        3. - ((t - 0.6) / 0.8).floor()
    } else {
        0.
    };
    v.extend_from_slice(&[
        x,
        y,
        z,
        yaw,
        pitch,
        t,
        bars,
        countdown,
        0.,
        if (12.5..15.5).contains(&t) { 1. } else { 0. },
        0.,
        64. - 7. * follow,
    ]);
    for (i, &(time, x, z)) in BURSTS.iter().enumerate() {
        let age = t - time;
        if (-1.0..1.80).contains(&age) {
            shell(v, kind, i, age, x, z)?;
            if previous < time && t >= time {
                v[8] = 2.;
            }
            if previous < time - 1. && t >= time - 1. && v[8] == 0. {
                v[8] = 1.;
            }
            if age >= 0. {
                v[10] = v[10].max(0.85 * ease(1. - age / 0.45));
            }
        }
    }
    if (5.2..13.).contains(&t) {
        sleigh(v, t, kind)?;
    }
    for i in 0..96 {
        let f = i as f32;
        let x = 6.5 + 12. * (f * 0.618034).fract() + 0.38 * (f + t).sin();
        let y = 5.5 + 7.5 * (f * 0.75488).fract();
        let z = (f * 5.47 - t * (0.55 + (f * 0.123).fract())).rem_euclid(9.6);
        streak(v, [x, y, z], [x + 0.012, y, z + 0.034], 0.012, SNOW)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waving_sleeves_cuffs_and_mittens_keep_rigid_edges() {
        let mut v = Vec::new();
        let mut reference = Vec::new();
        for i in 0..240 {
            v.clear();
            wave(&mut v, [12., 9., 6.], 8. + i as f32 / 120., FROST).unwrap();
            let lengths: Vec<_> = v
                .chunks_exact(36)
                .flat_map(|tri| {
                    [(0, 12), (12, 24), (24, 0)].map(|(a, b)| {
                        (0..3)
                            .map(|k| (tri[a + k] - tri[b + k]).powi(2))
                            .sum::<f32>()
                    })
                })
                .collect();
            if i == 0 {
                reference = lengths;
            } else {
                assert_eq!(lengths.len(), reference.len());
                assert!(reference
                    .iter()
                    .zip(lengths)
                    .all(|(a, b)| (a - b).abs() < 0.00001));
            }
        }
    }

    #[test]
    fn both_shows_stay_below_sky_and_fit_one_upload() {
        let mut v = Vec::new();
        for kind in [1, 2] {
            let mut t = 0.;
            let mut sounds = 0;
            for _ in 0..1000 {
                if !frame(&mut v, kind, t, 1. / 30.).unwrap() {
                    break;
                }
                assert!((v.len() - HEADER) % 36 == 0 && v.len() <= HEADER + MAX_VERTICES * 12);
                assert!(v.iter().all(|f| f.is_finite()));
                assert!(v[HEADER..].chunks_exact(12).all(|p| p[2] < 10.));
                if v[8] == 2. {
                    sounds += 1;
                }
                t = v[5];
            }
            assert_eq!(sounds, BURSTS.len());
            assert!((15.95..16.).contains(&t));
        }
        assert!(!frame(&mut v, 0, 0., 0.).unwrap());
        assert!(!frame(&mut v, 1, f32::NAN, 0.).unwrap());
    }
}
