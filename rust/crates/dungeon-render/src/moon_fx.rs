// SPDX-License-Identifier: GPL-3.0-or-later
//! Camera-facing Red Moon sigils, telegraphs and disintegration. The same
//! fixed-step pose yields identical particles after pause, resize or restore.
//! Triangle layout is shared with the GLES additive beam pass (XYZ + RGBA).
use dungeon_core::red_moon_floor::{
    CLAW_CONTACT, CLAW_HALF_WIDTH, CLAW_LANES, CLAW_REACH, CROWN_CONTACT, CROWN_INNER_RADIUS,
    CROWN_OUTER_RADIUS, FALL_CONTACT, FALL_RADIUS, SPIN_CONTACT, SPIN_RADIUS,
};
use std::f32::consts::{PI, TAU};

pub const MAX_FLOATS: usize = 3072 * 7;
type V = [f32; 3];
type Color = [f32; 4];
const UP: V = [0., 0., 1.];
const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const RED: Color = [1., 0.018, 0.028, 1.];
const HOT: Color = [1., 0.44, 0.22, 1.];
const BLOOD: Color = [0.86, 0.008, 0.094, 1.];

fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn offset(a: V, b: V, s: f32) -> V {
    add(a, mul(b, s))
}
fn mix(a: V, b: V, t: f32) -> V {
    offset(a, sub(b, a), t)
}
fn unit(v: V) -> V {
    mul(
        v,
        1. / (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.0001),
    )
}
fn fade(mut color: Color, alpha: f32) -> Color {
    color[3] *= alpha.clamp(0., 1.);
    color
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn hash(i: usize) -> f32 {
    let mut x = (i as u32).wrapping_add(523).wrapping_mul(0x9e3779b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85ebca6b);
    (x >> 8) as f32 / 16777216.
}
fn anchor(f: &[f32], joint: usize, p: V) -> V {
    let m = &f[joint * 16..];
    std::array::from_fn(|i| m[12 + i] + m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2])
}

#[derive(Clone, Copy)]
struct Plane {
    center: V,
    x: V,
    y: V,
}
impl Plane {
    fn at(self, x: f32, y: f32) -> V {
        offset(offset(self.center, self.x, x), self.y, y)
    }
    fn radial(self, a: f32, r: f32) -> V {
        let (s, c) = a.sin_cos();
        self.at(c * r, s * r)
    }
}
struct Batch<'a> {
    out: &'a mut [f32],
    used: usize,
    right: V,
}
impl Batch<'_> {
    fn quad(&mut self, p: [V; 4], a: Color, b: Color) {
        let Some(dest) = self.out.get_mut(self.used..self.used + 42) else {
            return;
        };
        for (v, i) in dest.chunks_exact_mut(7).zip([0, 1, 2, 0, 2, 3]) {
            v[..3].copy_from_slice(&p[i]);
            v[3..].copy_from_slice(if i < 2 { &a } else { &b });
        }
        self.used += 42;
    }
    fn strip(&mut self, a: V, b: V, width: V, color: Color) {
        self.quad(
            [sub(a, width), sub(b, width), add(b, width), add(a, width)],
            color,
            color,
        );
    }
    fn spark(&mut self, p: V, r: f32, c: Color) {
        let u = mul(self.right, r);
        let v = mul(UP, r * 1.45);
        self.quad(
            [sub(p, u), add(p, v), add(p, u), sub(p, v)],
            c,
            fade(c, 0.4),
        );
    }
    fn ring(&mut self, plane: Plane, r: f32, w: f32, n: usize, c: Color) {
        let mut a = plane.at(r, 0.);
        let mut b = plane.at(r + w, 0.);
        for i in 1..=n {
            let (sin, cos) = (TAU * i as f32 / n as f32).sin_cos();
            let next = plane.at(cos * r, sin * r);
            let outer = plane.at(cos * (r + w), sin * (r + w));
            self.quad([a, next, outer, b], c, fade(c, 0.04));
            a = next;
            b = outer;
        }
    }
    fn sigil(&mut self, p: Plane, r: f32, t: f32, power: f32) {
        self.ring(p, r, 0.07 * r, 32, fade(RED, power));
        self.ring(p, r * 0.78, 0.025 * r, 24, fade(HOT, power * 0.75));
        for i in 0..9 {
            let a = t + TAU * i as f32 / 9.;
            let tip = p.radial(a, r * 1.12);
            let base = p.radial(a, r * 0.84);
            let w = sub(p.radial(a + 0.035, r), p.radial(a, r));
            self.strip(base, tip, w, fade(RED, power));
            self.strip(
                p.radial(a, r * 0.78),
                p.radial(a + TAU / 3., r * 0.78),
                mul(w, 0.46),
                fade(BLOOD, power),
            );
        }
    }
    fn orb(&mut self, hand: V, t: f32, power: f32) {
        let plane = Plane {
            center: hand,
            x: self.right,
            y: UP,
        };
        self.sigil(plane, 0.26 + power * 0.1, t * 1.9, power);
        for (r, tint) in [(0.48, fade(RED, 0.34)), (0.24, RED), (0.095, HOT)] {
            self.ring(plane, 0., r * (0.4 + power * 0.6), 16, fade(tint, power));
        }
        for i in 0..38 {
            let q = (hash(i) + t * (0.65 + 0.40 * hash(i + 151))).fract();
            let a = hash(i + 11) * TAU + q * 4.;
            let src = plane.radial(a, 0.07 + (1. - q) * 0.66);
            let dst = plane.radial(a + 0.25, 0.07 + (1. - q) * 0.61);
            self.strip(src, dst, mul(self.right, 0.012), fade(RED, power * q));
            self.spark(dst, 0.014 + hash(i) * 0.012, fade(HOT, power * q));
        }
    }
    fn ritual(&mut self, hand: V, camera: V, root: V, t: f32, dust: f32, raise: f32) {
        // Pixel masks double as fragmentation cells. Every fragment continues
        // from its own intact silhouette and spirals to the animated left palm.
        const RIFLE: &[&str] = &[
            "      ##       #  ",
            " ##  ######    #  ",
            "############### ##",
            "###  ######       ",
            "#   ##  ###       ",
            "    #    ###      ",
            "          ##      ",
        ];
        const BOMB: &[&str] = &[
            "   #### ", "  ###  #", " #####  ", "####### ", "####### ", "####### ", " #####  ",
            "  ###   ",
        ];
        const DART: &[&str] = &[
            "           ###",
            " #  ######### ",
            "############  ",
            " #  ######    ",
            "    #         ",
        ];
        const WAND: &[&str] = &[
            "       ##",
            "      ###",
            "     ##  ",
            "    ##   ",
            "   ##    ",
            "  ##     ",
            " ##      ",
            "##       ",
        ];
        let view = unit(sub(offset(root, UP, 1.1), camera));
        let up = [
            -view[2] * self.right[1],
            view[2] * self.right[0],
            view[1] * self.right[0] - view[0] * self.right[1],
        ];
        let mut seed = 0;
        for (mask, side, alt, scale, angle) in [
            (RIFLE, -0.86, 0.08, 0.064, 0.22),
            (BOMB, 0.84, -0.22, 0.064, -0.38),
            (DART, 0.62, 0.59, 0.049, -0.23),
            (WAND, -0.63, 0.61, 0.048, 0.27),
        ] {
            let start = offset(camera, view, 1.65);
            let mid = mix(camera, offset(root, UP, 1.15), 0.67);
            let center = offset(
                offset(mix(start, mid, raise), self.right, side),
                up,
                alt - 0.85 * (1. - raise),
            );
            let (s, c) = (angle + 0.13 * (t * 3. + side).sin()).sin_cos();
            let plane = Plane {
                center,
                x: offset(mul(self.right, c), up, s),
                y: offset(mul(up, c), self.right, -s),
            };
            for (iy, row) in mask.iter().enumerate() {
                for (ix, ch) in row.bytes().enumerate() {
                    if ch != b'#' {
                        continue;
                    }
                    seed += 1;
                    let h = hash(seed);
                    let q = smooth((dust - 0.34 * h - 0.16 * ix as f32 / row.len() as f32) * 2.);
                    let p = plane.at(
                        (ix as f32 - row.len() as f32 * 0.5) * scale,
                        (mask.len() as f32 * 0.5 - iy as f32) * scale,
                    );
                    let a = h * TAU + q * 6.;
                    let swirl = 0.48 * (PI * q).sin();
                    let point = offset(
                        offset(mix(p, hand, q), self.right, swirl * a.cos()),
                        up,
                        swirl * a.sin(),
                    );
                    let r = scale * (0.49 - 0.32 * q);
                    let color = [
                        0.98,
                        0.27 * (1. - q) + h * 0.08,
                        0.16 * (1. - q),
                        raise * (0.62 + 0.36 * h) * (1. - smooth(3. * q - 2.)),
                    ];
                    let dx = mul(plane.x, r);
                    self.strip(sub(point, dx), add(point, dx), mul(plane.y, r), color);
                }
            }
        }
    }
}

/// Writes only the populated prefix. `frame` is the packed avatar palette
/// and presentation packet from the native Red Moon session.
pub fn write(frame: &[f32], camera: V, target: V, out: &mut [f32]) -> usize {
    if frame.len() < 174
        || frame[165] != 0.
        || out.len() < MAX_FLOATS
        || !matches!(frame[163] as i32, 8..=13 | 18..=39 | 41..=58)
        || !frame[..174]
            .iter()
            .chain(&camera)
            .chain(&target)
            .all(|x| x.is_finite())
    {
        return 0;
    }
    let action = frame[163] as i32;
    let progress = frame[164].clamp(0., 1.);
    let dust = frame[168].clamp(0., 1.);
    let root = [frame[169], frame[170], frame[171]];
    let (s, c) = frame[172].sin_cos();
    let front = [c, s, 0.];
    let side = [-s, c, 0.];
    let time = frame[173].rem_euclid(1000.);
    let hand = anchor(frame, 5, [-0.617, 0.033, 0.97]);
    let tip = anchor(frame, 9, [0., dungeon_core::red_moon_floor::DUEL_TIP, 0.]);
    let floor = Plane {
        center: offset(root, UP, 0.027),
        x: X,
        y: Y,
    };
    let eye = sub(root, camera);
    let right = if eye[0].abs() + eye[1].abs() < 0.01 {
        side
    } else {
        unit([eye[1], -eye[0], 0.])
    };
    let mut fx = Batch {
        out: &mut out[..MAX_FLOATS],
        used: 0,
        right,
    };
    if matches!(action, 8..=13 | 18 | 19 | 27..=30 | 34 | 35 | 45 | 46 | 50 | 51 | 55 | 56) {
        let grip = anchor(frame, 9, [0.; 3]);
        let wind = matches!(action, 8 | 10 | 12 | 18 | 27 | 29 | 34 | 45 | 50 | 55);
        let power = if wind {
            0.2 + 0.8 * smooth(progress)
        } else {
            1. - smooth((progress - 0.68) / 0.32)
        };
        fx.strip(
            mix(grip, tip, 0.12),
            tip,
            mul(right, 0.016),
            fade(HOT, power),
        );
        for i in 0..7 {
            let q = 0.22 + i as f32 * 0.119;
            let mark = mix(grip, tip, q);
            fx.spark(mark, 0.018 + 0.022 * power, fade(RED, power));
            fx.strip(
                offset(mark, UP, -0.055),
                offset(mix(grip, tip, q + 0.031), UP, 0.055),
                mul(right, 0.009),
                fade(HOT, power),
            );
        }
        if !wind {
            // Ribbon in the current weapon plane. Thrusts shed light backwards.
            let axis = sub(tip, grip);
            let tangent = match action {
                13 | 30 => mul(front, -0.85),
                11 | 46 => UP,
                35 => sub(side, UP),
                9 => add(side, UP),
                _ => side,
            };
            let mut prev = tip;
            for i in 1..=12 {
                let t = i as f32 / 12.;
                let sweep = t * smooth(progress * 4.) * power;
                let end = offset(
                    offset(grip, axis, 1. - 0.28 * sweep * sweep),
                    tangent,
                    sweep,
                );
                fx.quad(
                    [prev, end, mix(grip, end, 0.57), mix(grip, prev, 0.57)],
                    fade(RED, (1. - t) * power * 0.74),
                    fade(BLOOD, 0.),
                );
                fx.strip(prev, end, mul(right, 0.013), fade(HOT, (1. - t) * power));
                prev = end;
            }
        }
    }
    match action {
        18 | 19 => {
            let power = if action == 18 {
                0.3 + 0.7 * progress
            } else {
                1. - smooth((progress - SPIN_CONTACT) / (1. - SPIN_CONTACT))
            };
            fx.ring(floor, SPIN_RADIUS - 0.075, 0.075, 64, fade(HOT, power));
            let radius = if action == 18 {
                0.7 + 0.7 * progress
            } else {
                0.5 + (SPIN_RADIUS - 0.5) * smooth(progress / SPIN_CONTACT)
            };
            fx.ring(
                floor,
                radius.min(SPIN_RADIUS - 0.12),
                0.12,
                64,
                fade(RED, power),
            );
        }

        20..=22 => {
            let rise = if action == 20 { smooth(progress) } else { 1. };
            let power = rise * (1. - smooth((dust - 0.78) * 4.55));
            fx.sigil(floor, 1.44, -time * 0.8, power * 0.9);
            fx.ritual(hand, camera, root, time, dust, rise);
            fx.orb(hand, time, power);
            for i in 0..76 {
                let h = hash(i + 89);
                let q = (time * 0.8 + h).fract();
                let from = floor.radial(h * TAU + q * 1.8, 1.16 + hash(i) * 0.49);
                let dest = offset(mix(from, hand, q), UP, 0.28 * (q * PI).sin());
                fx.spark(dest, 0.008 + 0.018 * h, fade(RED, power * (q * PI).sin()));
            }
        }
        23 | 24 => {
            let fire = if action == 24 {
                smooth((progress - 0.33) / 0.15)
            } else {
                0.
            };
            let power = if action == 23 {
                smooth(progress * 4.)
            } else {
                1. - smooth((progress - 0.55) * 2.3)
            };
            fx.orb(hand, time, power);
            // Lines bracket the exact half-width of the piercing curse.
            for width in [-0.65, 0.65] {
                let start = offset(floor.center, side, width);
                fx.strip(
                    start,
                    offset(start, front, 32.),
                    mul(side, 0.032),
                    fade(RED, power * 0.88),
                );
            }
            let height = (target[2] - root[2]).clamp(0., 0.45) + 0.64;
            let mut prev = hand;
            for i in 1..=32 {
                let mut next = offset(offset(root, front, i as f32), UP, height);
                let jitter = (time * 47. + i as f32 * 15.3).sin() * 0.16;
                next = offset(next, side, jitter);
                fx.strip(prev, next, mul(UP, 0.17), fade(RED, fire * power * 0.54));
                fx.strip(prev, next, mul(UP, 0.042), fade(HOT, fire * power));
                fx.strip(prev, next, mul(side, 0.065), fade(RED, fire * power));
                prev = next;
            }
        }

        58 => {
            // A narrow closing halo and one steel flash: no floor danger mask.
            let t = progress;
            let ring = Plane {
                center: offset(root, UP, 1.50),
                x: side,
                y: UP,
            };
            let fade_in = smooth(t / 0.18) * (1. - smooth((t - 0.67) / 0.33));
            let radius = 1.8 - 0.97 * smooth(t / 0.61);
            fx.ring(ring, radius, 0.023, 48, fade(RED, fade_in * 0.75));
            let flash = (1. - (t - 0.5).abs() / 0.12).max(0.);
            if flash > 0. {
                let crossing = offset(offset(root, front, 0.42), UP, 1.23);
                fx.ring(
                    Plane {
                        center: crossing,
                        x: side,
                        y: UP,
                    },
                    0.16 + 0.16 * flash,
                    0.015,
                    24,
                    fade(HOT, flash),
                );
            }
        }
        31 | 57 => {
            // The captive bells rise behind the shoulders. At the third
            // bell the chains fly apart and leave a broken scarlet halo.
            let end = action == 57;
            let t = progress;
            let power = smooth(t / 0.18) * (1. - smooth((t - 0.76) / 0.24));
            let breakage = if end { smooth((t - 0.42) / 0.25) } else { 0. };
            let centre = offset(
                offset(root, front, -0.48),
                UP,
                1.32 + 0.29 * smooth(t / 0.46),
            );
            let halo = Plane {
                center: centre,
                x: side,
                y: UP,
            };
            let r = 0.82 + 0.26 * smooth(t / 0.43) + 0.56 * breakage;
            fx.ring(halo, r, 0.16, 64, fade(BLOOD, power * 0.78));
            fx.ring(halo, r, 0.026, 64, fade(HOT, power));
            fx.ring(floor, 1.1 + t * 2.1, 0.12, 48, fade(RED, power));
            let flash = (1. - (t - 0.49).abs() / 0.115).max(0.);
            for i in 0..12 {
                let angle = TAU * i as f32 / 12. + t * 0.36;
                let a = halo.radial(angle, r - 0.03);
                let b = halo.radial(angle, r + 0.18 + (0.15 + breakage) * hash(i));
                fx.strip(
                    a,
                    b,
                    sub(halo.radial(angle + 0.014, r), a),
                    fade(HOT, power),
                );
            }
            for sign in [-1., 1.] {
                let root = halo.at(sign * 0.49, -0.3);
                for i in 0..11 {
                    let f = i as f32 / 11.;
                    let center = offset(
                        offset(root, side, sign * (1.62 * f + breakage * hash(i) * 1.52)),
                        UP,
                        -0.32 * (f * PI).sin() + 1.21 * f + breakage * (hash(i + 21) - 0.5) * 1.65,
                    );
                    let link = Plane {
                        center,
                        x: mul(side, 0.87),
                        y: mul(UP, if i % 2 == 0 { 0.46 } else { 0.79 }),
                    };
                    fx.ring(
                        link,
                        0.108,
                        0.034,
                        8,
                        fade(if end { HOT } else { RED }, power * (1. - 0.85 * breakage)),
                    );
                }
            }
            for i in 0..56 {
                let a = i as f32 * 2.4;
                let start = halo.radial(a, 0.85 + hash(i) * 0.31);
                let p = offset(start, UP, (t * 1.8 + hash(i + 8)).fract() * 0.72 - 0.36);
                let p = offset(p, sub(start, centre), breakage * hash(i + 4) * 2.4);
                fx.spark(p, 0.011 + 0.014 * hash(i + 6), fade(HOT, power));
            }
            fx.strip(
                hand,
                tip,
                mul(right, 0.018 + 0.028 * flash),
                fade(RED, power * 0.5),
            );
            fx.spark(tip, 0.085 + 0.21 * flash, fade(HOT, power));
        }
        53 | 54 => {
            use dungeon_core::red_moon_floor::{
                CROSS_BAR, CROSS_CONTACT, CROSS_HALF, CROSS_REACH, CROSS_SPAN,
            };
            let hit = if action == 54 { progress } else { 0. };
            let power = if action == 53 {
                0.37 + 0.63 * progress
            } else {
                1. - smooth((hit - CROSS_CONTACT) / (1. - CROSS_CONTACT))
            };
            let burst = smooth(hit / CROSS_CONTACT) * power;
            let center = offset(floor.center, front, CROSS_BAR);
            for (a, b, axis) in [
                (floor.center, offset(floor.center, front, CROSS_REACH), side),
                (
                    offset(center, side, -CROSS_SPAN),
                    offset(center, side, CROSS_SPAN),
                    front,
                ),
            ] {
                fx.strip(a, b, mul(axis, CROSS_HALF), fade(BLOOD, power * 0.29));
                for sign in [-1., 1.] {
                    let edge = mul(axis, sign * CROSS_HALF);
                    fx.strip(
                        add(a, edge),
                        add(b, edge),
                        mul(axis, 0.038),
                        fade(HOT, power),
                    );
                }
                for i in 0..28 {
                    let p = mix(a, b, i as f32 / 27.);
                    let q = offset(p, UP, 0.05 + burst * (0.75 + hash(i) * 1.34));
                    fx.strip(p, q, mul(right, 0.046), fade(RED, power * 0.78));
                    fx.spark(q, 0.03, fade(HOT, power));
                }
            }
            fx.sigil(Plane { center, ..floor }, 0.55, time, power);
            fx.orb(hand, time, power);
        }
        55 | 56 => {
            use dungeon_core::red_moon_floor::{REAP_CONTACT, REAP_HALF_ANGLE, REAP_REACH};
            let p = Plane {
                center: floor.center,
                x: front,
                y: side,
            };
            let t = if action == 56 { progress } else { 0. };
            let power = if action == 55 {
                0.36 + 0.64 * progress
            } else {
                1. - smooth((t - REAP_CONTACT) / (1. - REAP_CONTACT))
            };
            let swing = smooth(t / REAP_CONTACT);
            for sign in [-1., 1.] {
                let a = sign * REAP_HALF_ANGLE;
                fx.strip(
                    p.center,
                    p.radial(a, REAP_REACH),
                    mul(sub(p.radial(a + 0.02, 1.), p.radial(a, 1.)), 2.),
                    fade(HOT, power),
                );
            }
            for i in 0..64 {
                let arc = |j: usize, r| p.radial(REAP_HALF_ANGLE * (j as f32 / 32. - 1.), r);
                let a = arc(i, REAP_REACH);
                let b = arc(i + 1, REAP_REACH);
                fx.quad(
                    [a, b, arc(i + 1, 0.27), arc(i, 0.27)],
                    fade(RED, power * 0.24),
                    fade(RED, power * 0.06),
                );
                fx.strip(a, b, mul(sub(p.center, a), 0.015), fade(HOT, power));
                let fade_in = (swing * 64. - i as f32).clamp(0., 1.);
                let edge = |j| {
                    offset(
                        arc(j, REAP_REACH - 0.1),
                        UP,
                        0.88 + 0.22 * (j as f32 * 0.058).sin(),
                    )
                };
                fx.strip(
                    edge(i),
                    edge(i + 1),
                    mul(UP, 0.14),
                    fade(BLOOD, power * fade_in * 0.63),
                );
                fx.strip(
                    edge(i),
                    edge(i + 1),
                    mul(UP, 0.019),
                    fade(HOT, power * fade_in),
                );
            }
            fx.spark(tip, 0.09, fade(HOT, power));
        }
        25 | 26 => {
            let q = if action == 25 { 0. } else { progress };
            let r = 4.5 * (q / 0.52).min(1.);
            let power = if action == 25 {
                smooth(progress * 4.)
            } else {
                1. - smooth((q - 0.56) / 0.44)
            };
            fx.ring(floor, 4.45, 0.12, 64, fade(RED, power));
            fx.orb(hand, time, power);
            fx.ring(floor, r, 0.24, 48, fade(BLOOD, power));
            fx.ring(floor, r, 0.052, 48, fade(HOT, power));
            fx.sigil(floor, 1. + 0.18 * (time * 8.).sin(), time, power);
            for i in 0..72 {
                let a = TAU * i as f32 / 72.;
                let mid = floor.radial(a, r + 0.08);
                let v = mul(sub(floor.radial(a + 0.042, 1.), floor.radial(a, 1.)), 0.65);
                let h = 0.93;
                let top = offset(mid, UP, h * (hash(i + 13) + 0.28) * (PI * q).sin());
                fx.quad(
                    [sub(mid, v), add(mid, v), add(top, v), sub(top, v)],
                    fade(RED, power),
                    fade(RED, 0.),
                );
            }
        }
        32 | 33 => {
            // Two clear boundaries and a faint filled danger annulus. Never
            // draw an opaque cover in the safe center, even at maximum glow.
            let fire = if action == 33 {
                smooth((progress - 0.28) / (CROWN_CONTACT - 0.28))
                    * (1. - smooth((progress - CROWN_CONTACT) / (1. - CROWN_CONTACT)))
            } else {
                0.
            };
            let power = if action == 32 {
                0.36 + 0.64 * smooth(progress * 2.)
            } else {
                1. - smooth((progress - 0.78) / 0.22)
            };
            fx.ring(floor, CROWN_INNER_RADIUS, 0.09, 64, fade(HOT, power));
            fx.ring(floor, CROWN_OUTER_RADIUS - 0.08, 0.08, 64, fade(HOT, power));
            for i in 0..64 {
                let a = TAU * i as f32 / 64.;
                let b = a + TAU / 64.;
                let inner = floor.radial(a, CROWN_INNER_RADIUS);
                let outer = floor.radial(a, CROWN_OUTER_RADIUS);
                let tint = fade(BLOOD, power * (0.12 + fire * 0.40));
                fx.quad(
                    [
                        inner,
                        floor.radial(b, CROWN_INNER_RADIUS),
                        floor.radial(b, CROWN_OUTER_RADIUS),
                        outer,
                    ],
                    tint,
                    tint,
                );
                if i % 2 == 0 {
                    let r = CROWN_INNER_RADIUS
                        + (CROWN_OUTER_RADIUS - CROWN_INNER_RADIUS) * (0.08 + hash(i + 211) * 0.84);
                    let bottom = floor.radial(a, r);
                    let top = offset(bottom, UP, 0.12 + fire * (1.1 + hash(i) * 1.6));
                    let w = mul(side, 0.04);
                    fx.quad(
                        [sub(bottom, w), add(bottom, w), add(top, w), sub(top, w)],
                        fade(HOT, power * (0.32 + fire * 0.68)),
                        fade(RED, 0.),
                    );
                }
            }
            fx.orb(hand, time, power);
        }
        41 | 42 => {
            let flight = smooth(progress / 0.32);
            let origin = offset(offset(camera, unit(sub(hand, camera)), 0.65), UP, -0.18);
            let p = offset(mix(origin, hand, flight), UP, 0.32 * (PI * flight).sin());
            let size = 0.09 * (1. - smooth((progress - 0.56) / 0.14));
            for i in 0..12 {
                let q = (flight - i as f32 * 0.022).max(0.);
                fx.spark(
                    offset(mix(origin, hand, q), UP, 0.32 * (PI * q).sin()),
                    size * 0.38,
                    fade(RED, 1. - i as f32 / 12.),
                );
            }
            if action == 42 {
                fx.strip(
                    offset(p, right, -size),
                    offset(p, right, size),
                    mul(UP, size * 0.3),
                    HOT,
                );
                fx.strip(
                    offset(p, UP, -size),
                    offset(p, UP, size),
                    mul(right, size * 0.3),
                    HOT,
                );
            } else {
                fx.spark(p, size, RED);
                fx.strip(p, offset(p, UP, size * 1.3), mul(right, size * 0.25), HOT);
            }
        }
        36..=39 => {
            // The Amulet is a faceted crimson gem suspended in a golden
            // frame. On a chosen ending it glides to the player, not a gun.
            let release = action == 38;
            let transfer = if action >= 38 {
                smooth((progress - 0.30) / 0.58)
            } else {
                0.
            };
            let strength = if action == 36 {
                smooth((progress - 0.5) * 2.)
            } else {
                1.
            };
            let emitter = offset(hand, UP, 0.19);
            let gem = mix(emitter, offset(target, UP, 1.14), transfer);
            let tint = fade(
                [1., 0.68, 0.24, 1.],
                strength * (1. - smooth((transfer - 0.86) / 0.14)),
            );
            let red = fade(if release { [0.78, 0.96, 1., 1.] } else { HOT }, tint[3]);
            let plane = Plane {
                center: gem,
                x: right,
                y: UP,
            };
            fx.ring(plane, 0.12, 0.025, 4, tint);
            fx.ring(plane, 0., 0.081, 4, red);
            for i in 0..36 {
                let a = TAU * i as f32 / 36. + time * 0.9;
                let spark = plane.radial(a, 0.18 + 0.10 * hash(i));
                fx.spark(spark, 0.013 + hash(i) * 0.014, fade(tint, 0.65));
            }
            if release {
                // Gold-white light removes three floor seals and rises from
                // the armor as the wolf stands, before the camera returns.
                // A second, personal spell opens a sunlit gate after the
                // Amulet leaves his hand. The closing ring survives his fade.
                let gate =
                    smooth((progress - 0.52) / 0.23) * (1. - smooth((progress - 0.92) / 0.08));
                let portal = Plane {
                    center: offset(root, UP, 0.83),
                    x: side,
                    y: mul(UP, 1.30),
                };
                fx.ring(portal, 0.83, 0.055, 48, fade([1., 0.83, 0.42, 1.], gate));
                fx.ring(portal, 0.92, 0.018, 48, fade([1., 0.97, 0.78, 1.], gate));
                for i in 0..40 {
                    let a = TAU * hash(i + 201) + time * 2.;
                    let p = portal.radial(a, 0.85 + 0.22 * hash(i + 311));
                    fx.spark(p, 0.015 + 0.023 * hash(i), fade([1., 0.91, 0.62, 1.], gate));
                }
                let power = (PI * progress).sin().max(0.);
                for j in 0..3 {
                    fx.ring(
                        floor,
                        0.75 + j as f32 * 0.43,
                        0.04,
                        48,
                        fade([0.85, 0.94, 1., 1.], power),
                    );
                }
                for i in 0..48 {
                    let angle = TAU * hash(i + 72) + progress * 3.;
                    let p = offset(
                        floor.radial(angle, 0.45 + hash(i) * 0.85),
                        UP,
                        0.15 + 2.5 * progress * hash(i + 12),
                    );
                    fx.spark(p, 0.028, fade([0.94, 0.82, 0.48, 1.], power));
                }
            } else if action == 39 {
                // Without cleansing his oath consumes the remaining cursed
                // form. There is no portal, only a slow fall of crimson ash.
                let q = smooth((progress - 0.68) / 0.32);
                let power = q * (1. - smooth((progress - 0.94) / 0.06));
                for i in 0..84 {
                    let h = hash(i + 78);
                    let a = TAU * hash(i + 151) + q;
                    let p = offset(
                        floor.radial(a, 0.12 + q * (0.25 + h * 0.8)),
                        UP,
                        1.23 * hash(i + 23) * (1. - q * 0.8),
                    );
                    fx.spark(p, 0.012 + 0.021 * h, fade([0.74, 0.12, 0.08, 1.], power));
                }
            }
        }
        47..=49 => {
            // A solid band of light with eight triangular points travels
            // from the operator to the open paw, then rises above the ears.
            let gold = [1., 0.67, 0.20, 1.];
            let palm = offset(hand, UP, 0.14);
            let brow = offset(root, UP, 1.98);
            let center = match action {
                47 => mix(
                    offset(offset(camera, front, -0.88), UP, -0.24),
                    palm,
                    smooth(progress),
                ),
                48 => mix(palm, brow, smooth(progress)),
                _ => brow,
            };
            let power = if action == 49 {
                1. - smooth(progress)
            } else {
                1.
            };
            let circle = Plane { center, x: X, y: Y };
            for i in 0..16 {
                let angle = i as f32 * PI / 8. + time * 0.65;
                let a = circle.radial(angle, 0.19);
                let b = circle.radial(angle + PI / 8., 0.19);
                let peak = if i % 2 == 0 { 0.17 } else { 0.055 };
                fx.quad(
                    [a, b, offset(b, UP, 0.225 - peak), offset(a, UP, peak)],
                    fade(gold, power),
                    fade([1., 0.94, 0.67, 1.], power * 0.8),
                );
                if i % 2 == 0 {
                    fx.spark(offset(a, UP, peak), 0.024, fade(HOT, power));
                }
            }
            let light = if action == 47 {
                smooth(progress)
            } else if action == 48 {
                1.
            } else {
                power
            };
            fx.ring(floor, 0.92 + 0.18 * light, 0.05, 48, fade(gold, light));
            for i in 0..48 {
                let p = floor.radial(TAU * hash(i), 0.48 + hash(i + 10));
                fx.spark(
                    offset(p, UP, (hash(i + 75) * 2. + time * 0.65) % 2.),
                    0.015,
                    fade(gold, light),
                );
            }
            if action == 49 {
                let q = smooth((progress - 0.32) / 0.53);
                let jewel = mix(palm, offset(camera, front, -0.7), q);
                let color = fade(
                    gold,
                    smooth(progress * 4.) * (1. - smooth((progress - 0.75) * 4.)),
                );
                for sign in [-1., 1.] {
                    let corner = offset(jewel, right, 0.092 * sign);
                    for z in [-0.14, 0.14] {
                        fx.strip(corner, offset(jewel, UP, z), mul(right, 0.018), color);
                    }
                }
                fx.spark(jewel, 0.065, color);
            }
        }
        43 | 44 => {
            let flash = if action == 43 {
                0.
            } else {
                1. - ((progress - CLAW_CONTACT) * 3.).abs().min(1.)
            };
            let fadeout = if action == 43 {
                1.
            } else {
                1. - smooth((progress - CLAW_CONTACT) / (1. - CLAW_CONTACT))
            };
            for lane in CLAW_LANES {
                let base = offset(floor.center, side, lane);
                let end = offset(base, front, CLAW_REACH);
                fx.strip(
                    base,
                    end,
                    mul(side, CLAW_HALF_WIDTH),
                    fade(BLOOD, 0.24 * fadeout),
                );
                for sign in [-1., 1.] {
                    let edge = mul(side, sign * CLAW_HALF_WIDTH);
                    fx.strip(
                        add(base, edge),
                        add(end, edge),
                        mul(side, 0.025),
                        fade(RED, fadeout),
                    );
                }
                // Three high, tapering claw marks like the owner's sketch.
                let mut prev = offset(base, UP, 1.7);
                for i in 1..=24 {
                    let t = i as f32 / 24.;
                    let p = offset(
                        mix(base, end, t),
                        UP,
                        0.04 + 1.66 * (1. - t).powi(3) + flash * t,
                    );
                    fx.strip(
                        prev,
                        p,
                        mul(UP, 0.008 + 0.085 * flash * (1. - t)),
                        fade(HOT, fadeout * (0.42 + 0.58 * flash)),
                    );
                    prev = p;
                }
            }
            fx.orb(hand, time, fadeout);
        }
        52 => {
            let clash = mix(tip, anchor(frame, 9, [0., 0., 0.]), 0.64);
            let power = smooth(progress * 8.) * (1. - smooth((progress - 0.80) * 5.));
            fx.spark(clash, 0.10, fade(HOT, power));
            for i in 0..28 {
                let t = (time * 3. + hash(i)).fract();
                let p = offset(
                    offset(clash, side, (hash(i + 40) - 0.5) * t * 1.35),
                    UP,
                    t * (0.72 * hash(i + 80) - t),
                );
                fx.strip(
                    p,
                    offset(p, UP, 0.07),
                    mul(right, 0.009),
                    fade(HOT, power * (1. - t)),
                );
            }
        }
        50 | 51 => {
            use dungeon_core::red_moon_floor::{fang_half_width, FANG_CONTACT, FANG_REACH};
            let origin = floor.center;
            let end = offset(origin, front, FANG_REACH);
            let a = mul(side, fang_half_width(0.));
            let b = mul(side, fang_half_width(FANG_REACH));
            let sweep = if action == 50 {
                0.
            } else {
                smooth(progress / FANG_CONTACT)
            };
            let power = if action == 50 {
                1.
            } else {
                1. - smooth((progress - FANG_CONTACT) / (1. - FANG_CONTACT))
            };
            let glow = fade(BLOOD, 0.28 * power);
            fx.quad(
                [sub(origin, a), sub(end, b), add(end, b), add(origin, a)],
                glow,
                glow,
            );
            let current = mix(origin, end, sweep);
            let width = mul(side, fang_half_width(sweep * FANG_REACH));
            for sign in [-1., 1.] {
                fx.strip(
                    offset(origin, a, sign),
                    offset(end, b, sign),
                    mul(side, 0.033),
                    fade(RED, power),
                );
                let p = offset(current, width, sign);
                fx.strip(
                    p,
                    offset(current, UP, 1.65 * sweep),
                    mul(side, 0.065),
                    fade(HOT, power),
                );
            }
            fx.strip(
                sub(end, b),
                add(end, b),
                mul(front, 0.035),
                fade(RED, power),
            );
            fx.strip(origin, current, mul(UP, 0.12), fade(HOT, power * sweep));
            fx.spark(tip, 0.095 + 0.06 * sweep, fade(HOT, power));
        }
        45 | 46 => {
            let q = if action == 45 {
                0.
            } else {
                smooth((progress - FALL_CONTACT) / (1. - FALL_CONTACT))
            };
            let charge = if action == 45 {
                progress * 0.67
            } else {
                0.67 + 0.33 * (progress / FALL_CONTACT).min(1.)
            };
            fx.ring(floor, FALL_RADIUS, 0.09, 64, fade(RED, 1. - q));
            fx.ring(floor, FALL_RADIUS * charge, 0.16, 64, fade(HOT, 1. - q));
            fx.sigil(floor, 1.25, time, 1. - q);
            for i in 0..24 {
                let p = floor.radial(TAU * i as f32 / 24., FALL_RADIUS);
                fx.strip(
                    p,
                    offset(p, UP, 0.22 + 0.9 * (PI * q).sin()),
                    mul(right, 0.024),
                    fade(RED, 1. - q),
                );
            }
            fx.strip(
                anchor(frame, 9, [0.; 3]),
                tip,
                mul(right, 0.048),
                fade(HOT, charge * (1. - q)),
            );
        }
        34 | 35 => {
            // An elegant crescent along the live sword, with a short streak
            // instead of a misleading second damage volume.
            let power = if action == 34 {
                smooth(progress * 3.)
            } else {
                1. - smooth((progress - 0.74) / 0.26)
            };
            let grip = anchor(frame, 9, [0.; 3]);
            fx.strip(grip, tip, mul(right, 0.066), fade(HOT, power));
            if frame[161] >= 3. {
                use dungeon_core::red_moon_floor::{DUAL_CRESCENT_HALF_ANGLE, DUAL_CRESCENT_REACH};
                // A dual blade reaps both sides of the same, finite sector.
                // Ground markings follow the current normalised pose/yaw.
                // They announce the contact envelope, not an extra hitbox.
                let plane = Plane {
                    center: floor.center,
                    x: front,
                    y: side,
                };
                let tell = if action == 34 {
                    0.35 + 0.65 * progress
                } else {
                    power
                };
                for i in 0..32 {
                    let arc = |j: usize, radius| {
                        plane.radial(DUAL_CRESCENT_HALF_ANGLE * (j as f32 / 16. - 1.), radius)
                    };
                    let a = arc(i, DUAL_CRESCENT_REACH);
                    let b = arc(i + 1, DUAL_CRESCENT_REACH);
                    fx.quad(
                        [a, b, arc(i + 1, 0.24), arc(i, 0.24)],
                        fade(RED, tell * 0.18),
                        fade(RED, tell * 0.05),
                    );
                    fx.strip(a, b, mul(sub(plane.center, a), 0.012), fade(HOT, tell));
                }
                if frame.len() >= 196 && frame[180..196].iter().all(|v| v.is_finite()) {
                    // The native packet contains the actual katana matrix.
                    let katana_grip = anchor(&frame[180..], 0, [0.; 3]);
                    let katana_tip = anchor(
                        &frame[180..],
                        0,
                        [0., dungeon_core::red_moon_floor::DUEL_TIP, 0.],
                    );
                    fx.strip(
                        katana_grip,
                        katana_tip,
                        mul(right, 0.042),
                        fade(RED, power * 0.8),
                    );
                }
            }
            for i in 0..48 {
                let q = i as f32 / 48.;
                let p = mix(grip, tip, q);
                let h = hash(i + 91);
                let glow = offset(offset(p, side, (h - 0.5) * 0.7), UP, h * 0.27);
                fx.spark(glow, 0.022 + 0.02 * h, fade(RED, power * (0.4 + q * 0.6)));
            }
        }
        27..=30 => {
            let counter = action < 29;
            let wind = action % 2 == 1;
            let power = if wind {
                smooth(progress * 4.)
            } else {
                1. - smooth((progress - 0.76) * 4.2)
            };
            let shade = if counter { HOT } else { BLOOD };
            let grip = anchor(frame, 9, [0.; 3]);
            fx.strip(tip, grip, mul(right, 0.047), fade(shade, power));
            if counter {
                fx.sigil(
                    Plane {
                        center: offset(offset(root, UP, 0.96), front, 0.46),
                        x: side,
                        y: UP,
                    },
                    0.52,
                    -time * 2.7,
                    power,
                );
            }
            for i in 0..60 {
                let age = (hash(i) + time * 1.8).fract();
                let p = offset(
                    mix(grip, tip, hash(i + 77)),
                    front,
                    if counter { -age * 0.26 } else { -age * 1.66 },
                );
                let p = offset(p, UP, age * (hash(i + 145) - 0.5));
                fx.spark(p, 0.033 * (1. - age), fade(shade, power * (1. - age)));
            }
        }
        _ => {}
    }
    fx.used
}
pub const GATE_FLOATS: usize = 1024 * 7;
/// A horizontal floor seal, two upright hoops and rising motes. Readable from
/// either stair direction, including the wide landing of the dwarf citadel.
pub fn gate(base: V, t: f32, out: &mut [f32]) -> usize {
    if !t.is_finite() || !base.iter().all(|c| c.is_finite()) || out.len() < GATE_FLOATS {
        return 0;
    }
    let mut b = Batch {
        out,
        used: 0,
        right: X,
    };
    let cyan = [0.22, 1., 0.88, 0.86];
    let gold = [1., 0.70, 0.3, 0.95];
    let floor = Plane {
        center: offset(base, UP, 0.055),
        x: X,
        y: Y,
    };
    b.ring(floor, 0.55, 0.028, 28, cyan);
    let (s, c) = (t * 0.7).sin_cos();
    let center = offset(base, UP, 0.7 + 0.026 * (t * 2.).sin());
    for right in [[s, c, 0.], [c, -s, 0.]] {
        b.right = right;
        let hoop = Plane {
            center,
            x: right,
            y: UP,
        };
        b.ring(hoop, 0.43, 0.016, 30, cyan);
        b.ring(hoop, 0.375, 0.045, 24, fade(cyan, 0.20));
        for i in 0..6 {
            let angle = i as f32 * TAU / 6. + t;
            b.spark(hoop.radial(angle, 0.43), 0.032, gold);
            let lift = (hash(i) + 0.42 * t).fract();
            b.spark(
                offset(offset(base, right, hash(i + 14) - 0.5), UP, 1.45 * lift),
                0.023,
                fade(cyan, (PI * lift).sin()),
            );
        }
    }
    b.used
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(action: i32, progress: f32) -> [f32; 175] {
        let mut f = [0.; 175];
        f[163] = action as f32;
        f[164] = progress;
        f[168] = progress;
        f[169..174].copy_from_slice(&[16., 18., 0., -PI / 2., progress * 5.]);
        f
    }

    #[test]
    fn packet_is_bounded_and_reproducible_across_restore() {
        let mut a = vec![-9.; MAX_FLOATS + 1];
        let mut b = vec![0.; MAX_FLOATS];
        for action in (8..=13).chain(18..=39).chain(41..=58) {
            for i in 0..=20 {
                let f = frame(action, i as f32 / 20.);
                let n = write(&f, [16., 12., 1.5], [16., 10., 0.], &mut a);
                assert!(n > 0 && n < MAX_FLOATS, "action {action} budget");
                assert_eq!(n % 42, 0);
                assert_eq!(n, write(&f, [16., 12., 1.5], [16., 10., 0.], &mut b));
                assert_eq!(a[..n], b[..n]);
                assert!(a[..n].iter().all(|x| x.is_finite()));
                assert_eq!(a[MAX_FLOATS], -9.);
            }
        }
    }

    #[test]
    fn third_phase_dual_crescent_marks_the_shared_frontal_sector_and_stays_bounded() {
        use crate::moon_avatar::{self, CombatPose};
        use dungeon_core::red_moon_floor::{CRESCENT_CONTACT, DUAL_CRESCENT_REACH};
        let root = [16., 18., 0.];
        let mut single = [0.; 212];
        let mut dual = [0.; 212];
        let mut output = vec![0.; MAX_FLOATS];
        for (phase, packet) in [(2, &mut single), (3, &mut dual)] {
            let mut weapon = [0.; moon_avatar::WEAPON_PALETTE_FLOATS];
            assert!(moon_avatar::write_combat_palette(
                CombatPose {
                    position: root,
                    yaw: 0.,
                    action: 35,
                    progress: CRESCENT_CONTACT,
                    time: 1.,
                    phase,
                    stage_progress: CRESCENT_CONTACT,
                },
                &mut packet[..160],
                &mut weapon
            ));
            packet[161] = phase as f32;
            packet[163] = 35.;
            packet[164] = CRESCENT_CONTACT;
            packet[169..172].copy_from_slice(&root);
            packet[180..212].copy_from_slice(&weapon);
        }
        let a = write(&single, [16., 12., 1.5], root, &mut output);
        let b = write(&dual, [16., 12., 1.5], root, &mut output);
        assert!(b > a && b < MAX_FLOATS && b % 42 == 0);
        assert!(output[..b].iter().all(|v| v.is_finite()));
        let ground: Vec<_> = output[..b]
            .chunks_exact(7)
            .filter(|v| (v[2] - 0.027).abs() < 0.001)
            .collect();
        assert!(ground.iter().any(|v| {
            ((v[0] - root[0]).hypot(v[1] - root[1]) - DUAL_CRESCENT_REACH).abs() < 0.075
        }));
        assert!(ground.iter().all(|v| v[0] >= root[0] - 0.075));
    }

    #[test]
    fn rejects_missing_and_invalid_frames() {
        let mut out = vec![0.; MAX_FLOATS];
        let mut f = frame(20, 0.5);
        assert_eq!(write(&f[..170], X, Y, &mut out), 0);
        assert_eq!(write(&f, X, Y, &mut out[..42]), 0);
        assert_eq!(write(&frame(17, 0.5), X, Y, &mut out), 0);
        f[165] = 1.;
        assert_eq!(write(&f, X, Y, &mut out), 0);
        f[165] = 0.;
        f[170] = f32::NAN;
        assert_eq!(write(&f, X, Y, &mut out), 0);
    }
}
