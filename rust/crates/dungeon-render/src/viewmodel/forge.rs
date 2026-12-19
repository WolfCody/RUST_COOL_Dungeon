// SPDX-License-Identifier: GPL-3.0-or-later
//! The armoury is built directly into the persistent GPU stream on equip.
//! Coordinates are distance from pommel, cutting edge, and relief above the flat.
//! Only the ten existing skin matrices change during the animation.
use super::{berserk, ViewmodelError, GPU_VIEWMODEL_METADATA_FLOATS as META};
use crate::operator::Species::{self, *};
use std::f32::consts::TAU;
type P = [f32; 3];
type Ink = u32;
const AXIS: P = [-0.29680, 0.55806, -0.77491];
const EDGE: P = [-0.33484, -0.82077, -0.46284];
const NORMAL: P = [-0.89431, 0.12210, 0.43046];
const IRON: Ink = 0x303342;
const DARK: Ink = 0x14121d;
const BRASS: Ink = 0xd38a43;
const GOLD: Ink = 0xffcf76;
const WHITE: Ink = 0xfafaff;
const SILVER: Ink = 0x9faec3;
// Upper hand beside the guard, support hand above the pommel.
const GRIPS: [(f32, f32); 2] = [(0.312, -1.), (0.071, 1.)];
// Roll the lower fist toward the operator, leaving space for the
// upper wrist. Fingers, thenar pad and wrist share the same frame.
fn hand(center: f32, side: f32, x: f32, y: f32, z: f32) -> P {
    if side > 0. {
        [center + x, 0.6 * y - 0.8 * z, 0.8 * y + 0.6 * z]
    } else {
        [center + x, y, -z]
    }
}
fn finger_offset(j: usize) -> f32 {
    (j as f32 - 1.5) * 0.041
}
fn wrist(center: f32, side: f32) -> P {
    hand(center, side, -0.026, -0.014, 0.088)
}
fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: P, t: f32) -> P {
    a.map(|x| x * t)
}
fn cross([a, b, c]: P, [d, e, f]: P) -> P {
    [b * f - c * e, c * d - a * f, a * e - b * d]
}
fn unit(a: P) -> P {
    scale(a, dot(a, a).max(1e-10).sqrt().recip())
}
fn bind([s, w, h]: P) -> P {
    // Cant the bevel into the light and present the guard to the chest camera.
    let (w, h) = (0.82 * w - 0.572 * h, 0.572 * w + 0.82 * h);
    let (s, h) = (
        0.23 + 0.976 * (s - 0.23) - 0.218 * h,
        0.218 * (s - 0.23) + 0.976 * h,
    );
    std::array::from_fn(|i| AXIS[i] * s + EDGE[i] * (w + 0.358) + NORMAL[i] * (h - 0.417))
}

struct Smith<'a> {
    buf: &'a mut [f32],
    used: usize,
}
impl Smith<'_> {
    fn vertex(&mut self, p: P, colour: Ink, joints: P) {
        if let Some(v) = self.buf.get_mut(self.used..self.used + 12) {
            v[..3].copy_from_slice(&p);
            v[3..6].copy_from_slice(&joints);
            v[6..8].copy_from_slice(&[-3., 0.]);
            v[8..11].copy_from_slice(&[16, 8, 0].map(|s| ((colour >> s) & 255) as f32 / 255.));
            v[11] = 1.;
        }
        self.used += 12;
    }
    fn tri(&mut self, a: P, b: P, c: P, ink: Ink) {
        for p in [a, b, c] {
            self.vertex(bind(p), ink, [0.; 3]);
        }
    }
    fn quad(&mut self, a: P, b: P, c: P, d: P, ink: Ink) {
        self.tri(a, b, c, ink);
        self.tri(a, c, d, ink);
    }
    // Tapered octagonal stock, end caps and lacquer bands.
    fn rod(&mut self, a: P, b: P, r: f32, end: f32, ink: Ink) {
        let d = unit(sub(b, a));
        let u = unit(cross(
            d,
            if d[2].abs() < 0.92 {
                [0., 0., 1.]
            } else {
                [1., 0., 0.]
            },
        ));
        let v = cross(d, u);
        let ring = |i: usize| {
            let (s, c) = (TAU * i as f32 / 10.).sin_cos();
            let n = add(scale(u, c), scale(v, s));
            (add(a, scale(n, r)), add(b, scale(n, end)))
        };
        for i in 0..10 {
            let (x, y) = ring(i);
            let (z, w) = ring((i + 1) % 10);
            self.quad(x, z, w, y, ink);
            self.tri(a, z, x, ink);
            self.tri(b, y, w, ink);
        }
    }
    fn band(&mut self, s: f32, len: f32, r: f32, ink: Ink) {
        self.rod([s, 0., 0.], [s + len, 0., 0.], r, r, ink);
    }
    // Convex inlays and faceted guards. Auto-orient mirrored pairs for GLES culling.
    fn plate(&mut self, path: &[[f32; 2]], base: f32, high: f32, ink: Ink, ridge: Ink) {
        let n = path.len();
        let mut area = 0.;
        let mut mid = [0., 0., high];
        for (i, [s, w]) in path.iter().copied().enumerate() {
            let [x, y] = path[(i + 1) % n];
            area += s * y - x * w;
            mid[0] += s / n as f32;
            mid[1] += w / n as f32;
        }
        for i in 0..n {
            let mut a = path[i];
            let mut b = path[(i + 1) % n];
            if area < 0. {
                std::mem::swap(&mut a, &mut b);
            }
            let point = |[x, y]: [f32; 2], z| [x, y, z];
            for sign in [-1., 1.] {
                let (p, q) = if sign > 0. { (a, b) } else { (b, a) };
                self.tri(
                    point(p, base * sign),
                    point(q, base * sign),
                    [mid[0], mid[1], high * sign],
                    if p[1] < q[1] { ridge } else { ink },
                );
            }
            self.quad(
                point(a, -base),
                point(b, -base),
                point(b, base),
                point(a, base),
                IRON,
            );
        }
    }
    fn gem(&mut self, s: f32, w: f32, r: f32, h: f32, tint: Ink) {
        self.plate(
            &[[s - r, w], [s, w - r * 0.74], [s + r, w], [s, w + r * 0.74]],
            h,
            h + 0.014,
            tint,
            WHITE,
        );
    }
    // Stations specify spine, edge and thickness separately. The fuller,
    // hard shoulder and honed edge are continuous on both faces.
    fn steel(&mut self, sections: &[[f32; 4]], palette: [Ink; 6]) {
        let station = |[s, lo, hi, h]: [f32; 4], i: usize, sign: f32| {
            let (t, z) = [
                (0., 0.),
                (0.08, 0.79),
                (0.23, 1.),
                (0.32, 0.84),
                (0.38, 1.),
                (0.72, 0.92),
                (1., 0.),
            ][i];
            [s, lo + t * (hi - lo), sign * h * z]
        };
        for pair in sections.windows(2) {
            for side in [-1., 1.] {
                for (i, &ink) in palette.iter().enumerate() {
                    let (a, b) = if side > 0. { (i, i + 1) } else { (i + 1, i) };
                    let p = |k, j| station(pair[k], j, side);
                    self.quad(p(0, a), p(1, a), p(1, b), p(0, b), ink);
                }
            }
        }
        for k in [0, sections.len() - 1] {
            let sign = if k == 0 { -1. } else { 1. };
            let p = |i, z: f32| station(sections[k], i, z * sign);
            for i in 0..6 {
                self.quad(p(i, -1.), p(i + 1, -1.), p(i + 1, 1.), p(i, 1.), IRON);
            }
        }
    }
    fn blade(&mut self, who: Species) {
        let glow = who.coat().eye;
        let black = [SILVER, IRON, DARK, glow, 0x37354a, WHITE];
        match who {
            Fox => {
                // Backswept flame sabre, copper tang and paired white-tipped tails.
                self.steel(
                    &[
                        [0.49, -0.072, 0.081, 0.026],
                        [0.63, -0.083, 0.066, 0.03],
                        [0.83, -0.069, 0.054, 0.028],
                        [1.05, -0.078, 0.061, 0.026],
                        [1.26, -0.116, 0.041, 0.024],
                        [1.43, -0.184, -0.012, 0.022],
                        [1.6, -0.278, -0.159, 0.014],
                        [1.72, -0.365, -0.365, 0.],
                    ],
                    [0xffb251, 0x833020, 0x301926, 0xff641e, 0xbb4424, 0xffefd1],
                );
                for d in [-1., 1.] {
                    self.plate(
                        &[
                            [0.55, d * 0.03],
                            [0.55, d * 0.16],
                            [0.48, d * 0.244],
                            [0.415, d * 0.145],
                            [0.425, d * 0.079],
                        ],
                        0.025,
                        0.052,
                        0xb03d23,
                        0xf78029,
                    );
                    self.plate(
                        &[
                            [0.48, d * 0.244],
                            [0.415, d * 0.145],
                            [0.402, d * 0.191],
                            [0.446, d * 0.29],
                        ],
                        0.024,
                        0.035,
                        0xffd7aa,
                        WHITE,
                    );
                    self.plate(
                        &[[0.543, d * 0.112], [0.687, d * 0.117], [0.565, d * 0.014]],
                        0.04,
                        0.058,
                        0x904128,
                        0xff9b32,
                    );
                    self.plate(
                        &[[0.56, d * 0.094], [0.644, d * 0.102], [0.567, d * 0.053]],
                        0.06,
                        0.062,
                        DARK,
                        0x612431,
                    );
                }
                self.mask(0xe9501c, 0xff9a38, glow);
                self.plate(
                    &[
                        [0.58, -0.022],
                        [0.688, -0.054],
                        [0.817, -0.036],
                        [0.683, -0.01],
                    ],
                    0.031,
                    0.036,
                    GOLD,
                    0xff7a20,
                );
                self.gem(0.68, -0.031, 0.025, 0.04, glow);
            }
            Bear => {
                self.steel(
                    &[
                        [0.48, -0.127, 0.108, 0.04],
                        [0.64, -0.149, 0.168, 0.048],
                        [0.73, -0.136, 0.168, 0.048],
                        [1.31, -0.155, 0.204, 0.047],
                        [1.45, -0.199, 0.215, 0.043],
                        [1.53, -0.195, 0.185, 0.036],
                        [1.64, 0.12, 0.13, 0.007],
                    ],
                    [SILVER, 0x72503a, DARK, BRASS, 0x454552, 0xd3d5ce],
                );
                self.plate(
                    &[
                        [0.422, -0.203],
                        [0.515, -0.204],
                        [0.54, 0.204],
                        [0.422, 0.203],
                    ],
                    0.052,
                    0.061,
                    IRON,
                    0x725448,
                );
                for i in 0..4 {
                    let s = 0.77 + 0.145 * i as f32;
                    self.plate(
                        &[
                            [s, -0.14],
                            [s + 0.05, -0.14],
                            [s + 0.1, -0.065],
                            [s + 0.05, -0.065],
                        ],
                        0.05,
                        0.051,
                        BRASS,
                        GOLD,
                    );
                }
                for w in [-0.146, 0., 0.146] {
                    self.gem(0.48, w, 0.034, 0.064, glow);
                }
                self.plate(
                    &[
                        [1.27, -0.065],
                        [1.416, -0.10],
                        [1.49, -0.012],
                        [1.41, 0.065],
                        [1.27, 0.045],
                    ],
                    0.049,
                    0.055,
                    DARK,
                    IRON,
                );
                self.gem(1.37, -0.009, 0.062, 0.058, BRASS);
            }
            Lynx => {
                self.steel(
                    &[
                        [0.48, -0.076, 0.081, 0.028],
                        [0.61, -0.107, 0.098, 0.035],
                        [0.69, -0.078, 0.073, 0.034],
                        [0.78, -0.08, 0.081, 0.03],
                        [1.04, -0.053, 0.03, 0.019],
                        [1.24, -0.052, -0.052, 0.],
                    ],
                    [0xd3ffdd, 0x435350, DARK, glow, 0x244039, 0x95d4c7],
                );
                for d in [-1., 1.] {
                    self.plate(
                        &[
                            [0.43, 0.049 * d],
                            [0.452, 0.147 * d],
                            [0.738, 0.202 * d],
                            [0.526, 0.082 * d],
                        ],
                        0.022,
                        0.041,
                        IRON,
                        0x789285,
                    );
                    self.plate(
                        &[[0.48, 0.105 * d], [0.50, 0.13 * d], [0.672, 0.176 * d]],
                        0.043,
                        0.045,
                        glow,
                        0x558d34,
                    );
                    self.plate(
                        &[[0.52, 0.048 * d], [0.64, 0.077 * d], [0.86, 0.019 * d]],
                        0.037,
                        0.041,
                        0x3c6d43,
                        glow,
                    );
                }
                self.gem(0.502, 0., 0.059, 0.056, glow);
            }
            Owl => {
                self.steel(
                    &[
                        [0.48, -0.064, 0.064, 0.037],
                        [0.72, -0.072, 0.072, 0.04],
                        [0.94, -0.044, 0.044, 0.032],
                        [1.72, -0.025, 0.025, 0.018],
                        [2.16, 0., 0., 0.],
                    ],
                    [WHITE, 0x879dba, 0x22253c, GOLD, 0x6c819c, WHITE],
                );
                for d in [-1., 1.] {
                    for i in 0..4 {
                        let x = i as f32 * 0.037;
                        let w = d * (0.075 + x);
                        self.plate(
                            &[
                                [0.43, w * 0.36],
                                [0.52, w * 0.52],
                                [0.76 - x * 2., w + d * 0.13],
                                [0.53 - x, w + d * 0.05],
                            ],
                            0.02 + x * 0.19,
                            0.041 + x * 0.19,
                            0x546487,
                            0xd7ecff,
                        );
                    }
                    self.gem(0.52, d * 0.054, 0.037, 0.057, glow);
                }
                self.plate(
                    &[[0.43, 0.], [0.51, -0.029], [0.64, 0.], [0.51, 0.029]],
                    0.052,
                    0.071,
                    BRASS,
                    GOLD,
                );
            }
            Panther => {
                let mut sections = [[0.; 4]; 18];
                for (i, row) in sections.iter_mut().enumerate() {
                    let t = i as f32 / 17.;
                    let s = 0.49 + 1.52 * t;
                    let back = -0.061 - 0.206 * t * t;
                    let width = (0.119 - 0.039 * t) * ((1. - t) * 8.).min(1.);
                    *row = [s, back, back + width, 0.023 * (1. - t * 0.57)];
                }
                self.steel(
                    &sections,
                    [SILVER, 0x342b40, 0x17111e, 0xc01d32, 0x61586a, WHITE],
                );
                self.band(0.447, 0.042, 0.15, DARK);
                self.band(0.457, 0.016, 0.153, BRASS);
                for i in 0..8 {
                    let (sn, cs) = (i as f32 * TAU / 8.).sin_cos();
                    self.rod(
                        [0.438, 0.109 * sn, 0.109 * cs],
                        [0.495, 0.109 * sn, 0.109 * cs],
                        0.017,
                        0.016,
                        glow,
                    );
                }
                self.band(0.489, 0.08, 0.069, BRASS);
                for i in 0..3 {
                    self.gem(0.614 + i as f32 * 0.048, -0.01, 0.018, 0.027, glow);
                }
            }
            Arctic => {
                self.band(0.39, 1.02, 0.042, 0x323c53);
                for i in 0..6 {
                    self.band(
                        0.474 + i as f32 * 0.1,
                        0.026,
                        0.05,
                        if i % 2 == 0 { SILVER } else { glow },
                    );
                }
                self.plate(
                    &[
                        [0.957, 0.015],
                        [1.312, -0.096],
                        [1.459, 0.048],
                        [1.31, 0.29],
                        [1.05, 0.236],
                    ],
                    0.035,
                    0.065,
                    0x344354,
                    0x6594af,
                );
                self.steel(
                    &[
                        [0.81, 0.399, 0.399, 0.],
                        [1., 0.208, 0.436, 0.04],
                        [1.232, 0.142, 0.451, 0.068],
                        [1.425, 0.179, 0.405, 0.044],
                        [1.59, 0.338, 0.338, 0.],
                    ],
                    [IRON, 0x374861, 0x1c2b42, glow, 0x72cbd3, WHITE],
                );
                self.plate(
                    &[[1.044, -0.046], [1.265, -0.288], [1.237, -0.028]],
                    0.025,
                    0.06,
                    0x35698a,
                    0xacf7ff,
                );
                self.plate(
                    &[
                        [0.99, -0.07],
                        [1.245, -0.109],
                        [1.412, -0.025],
                        [1.244, 0.117],
                        [0.991, 0.069],
                    ],
                    0.065,
                    0.08,
                    SILVER,
                    0x4e6073,
                );
                self.gem(1.194, 0., 0.073, 0.083, glow);
                self.gem(0.549, 0., 0.049, 0.058, glow);
            }
            Wolf => {
                self.steel(
                    &[
                        [0.49, -0.105, 0.119, 0.038],
                        [0.69, -0.131, 0.123, 0.042],
                        [0.78, -0.072, 0.118, 0.038],
                        [0.93, -0.092, 0.092, 0.036],
                        [1.23, -0.077, 0.119, 0.035],
                        [1.43, -0.04, 0.163, 0.029],
                        [1.64, 0.054, 0.186, 0.021],
                        [1.804, 0.238, 0.238, 0.],
                    ],
                    black,
                );
                for d in [-1., 1.] {
                    self.plate(
                        &[
                            [0.435, 0.049 * d],
                            [0.452, 0.18 * d],
                            [0.585, 0.24 * d],
                            [0.52, 0.058 * d],
                        ],
                        0.033,
                        0.065,
                        0x441023,
                        0x9d1832,
                    );
                    self.plate(
                        &[
                            [0.449, 0.07 * d],
                            [0.47, 0.127 * d],
                            [0.688, 0.151 * d],
                            [0.539, 0.014 * d],
                        ],
                        0.055,
                        0.07,
                        IRON,
                        DARK,
                    );
                }
                self.mask(0x24222e, 0x514658, glow);
                for i in 0..3 {
                    let s = 0.774 + i as f32 * 0.074;
                    self.plate(
                        &[
                            [s, -0.071],
                            [s + 0.04, -0.071],
                            [s + 0.148, 0.075],
                            [s + 0.058, 0.011],
                        ],
                        0.042,
                        0.044,
                        0xa40c28,
                        0xff2239,
                    );
                }
            }
        }
    }
    fn mask(&mut self, fur: Ink, light: Ink, eye: Ink) {
        self.plate(
            &[
                [0.393, 0.],
                [0.484, -0.127],
                [0.585, -0.091],
                [0.615, 0.],
                [0.585, 0.091],
                [0.484, 0.127],
            ],
            0.058,
            0.081,
            fur,
            light,
        );
        for d in [-1., 1.] {
            self.plate(
                &[
                    [0.494, 0.],
                    [0.506, 0.078 * d],
                    [0.563, 0.102 * d],
                    [0.533, 0.024 * d],
                ],
                0.084,
                0.087,
                DARK,
                DARK,
            );
            self.plate(
                &[
                    [0.506, 0.018 * d],
                    [0.519, 0.062 * d],
                    [0.542, 0.077 * d],
                    [0.525, 0.024 * d],
                ],
                0.088,
                0.09,
                eye,
                eye,
            );
            self.plate(
                &[[0.398, 0.], [0.484, 0.088 * d], [0.501, 0.026 * d]],
                0.077,
                0.093,
                light,
                0xffd9b0,
            );
        }
        self.plate(
            &[[0.394, 0.], [0.437, -0.032], [0.437, 0.032]],
            0.091,
            0.104,
            DARK,
            IRON,
        );
    }
    fn grip(&mut self, who: Species) {
        let c = who.coat();
        let trim = if matches!(who, Bear | Fox | Owl | Panther) {
            BRASS
        } else {
            SILVER
        };
        self.band(-0.06, 0.484, 0.036, DARK);
        self.rod([-0.085, 0., 0.], [-0.022, 0., 0.], 0.02, 0.057, IRON);
        self.band(-0.035, 0.023, 0.058, trim);
        self.band(0.417, 0.023, 0.052, trim);
        for i in 0..12 {
            let x = 0.084 + i as f32 * 0.027;
            self.band(x, 0.017, 0.04, if i % 3 == 0 { c.cloth } else { IRON });
        }
        self.gem(-0.049, 0., 0.029, 0.05, c.eye);
        for (i, (center, side)) in GRIPS.into_iter().enumerate() {
            // Mirror across the flat, keeping both index fingers toward the
            // guard. All contact surfaces share the rigid shaft transform.
            let p = |x: f32, y: f32, z: f32| hand(center, side, x, y, z);
            self.rod(
                p(-0.054, 0., 0.071),
                p(0.054, 0., 0.071),
                0.046,
                0.051,
                c.plate,
            );
            self.rod(
                p(-0.033, -0.019, 0.083),
                p(0.029, 0.026, 0.075),
                0.051,
                0.045,
                c.fur,
            );
            for j in 0..4 {
                let x = finger_offset(j);
                let r = if j == 0 { 0.019 } else { 0.022 };
                let a = p(x, 0.026, 0.069);
                let b = p(x, 0.058, 0.019);
                let d = p(x, 0.051, -0.032);
                let e = p(x, 0.002, -0.056);
                self.rod(a, b, r * 1.16, r, c.fur);
                self.rod(b, d, r, r, c.fur);
                self.rod(d, e, r, r * 0.87, c.fur);
                self.rod(e, p(x - 0.003, -0.031, -0.044), r * 0.87, 0.004, DARK);
            }
            // Opposing thumb crosses the index and middle fingers.
            let a = p(-0.018, -0.041, 0.072);
            let b = p(0.054, -0.066, 0.024);
            let d = p(0.05, -0.063, -0.042);
            let e = p(0.013, -0.021, -0.078);
            self.rod(a, b, 0.037, 0.029, c.fur);
            self.rod(b, d, 0.03, 0.027, c.fur);
            self.rod(d, e, 0.027, 0.021, c.fur);
            self.rod(e, p(-0.012, 0.007, -0.078), 0.021, 0.004, DARK);
            let joints = if i == 0 { [1., 9.] } else { [2., 3.] };
            // Circular cross sections interpolate between an articulated wrist
            // and the camera-side elbow. The sleeve never inherits a blade roll.
            let sleeve = [
                (0., 0.052, c.fur),
                (0.085, 0.067, c.plate),
                (0.116, 0.078, DARK),
                (0.15, 0.082, c.cloth),
                (0.17, 0.081, trim),
                (0.185, 0.081, DARK),
                (0.36, 0.092, c.plate),
                (0.40, 0.099, c.cloth),
                (0.43, 0.1, IRON),
                (0.66, 0.102, c.plate),
                (1., 0.121, DARK),
            ];
            for pair in sleeve.windows(2) {
                let (t, r, _) = pair[0];
                let (u, q, ink) = pair[1];
                for i in 0..12 {
                    for (j, a, h) in [
                        (i, r, t),
                        (i, q, u),
                        (i + 1, q, u),
                        (i, r, t),
                        (i + 1, q, u),
                        (i + 1, r, t),
                    ] {
                        let (sn, cs) = (j as f32 * TAU / 12.).sin_cos();
                        self.vertex(
                            [0.84 * a * cs, 0.84 * a * sn, 0.],
                            ink,
                            [joints[0], joints[1], h],
                        );
                    }
                }
            }
        }
    }
}
/// Write a complete weapon and both hands. No source sword triangles survive.
pub fn render_field_blade(who: Species, out: &mut [f32]) -> Result<usize, ViewmodelError> {
    let end = out
        .len()
        .checked_sub(META)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    out.fill(0.);
    let mut mesh = Smith {
        buf: &mut out[..end],
        used: 0,
    };
    mesh.blade(who);
    mesh.grip(who);
    let used = mesh.used;
    if used > end {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    update_field_palette(who, 0., false, out)?;
    Ok(used / 36)
}

fn sleeve_matrix(dst: &mut [f32], s: P, w: P, n: P, center: P) {
    for (col, v) in dst.chunks_exact_mut(4).zip([s, w, n, center]) {
        col[..3].copy_from_slice(&v);
        col[3] = 0.;
    }
    dst[15] = 1.;
}

pub fn update_field_palette(
    who: Species,
    key: f32,
    rising: bool,
    out: &mut [f32],
) -> Result<(), ViewmodelError> {
    if who == Panther {
        berserk::update_katana_palette(key, rising, out)?;
    } else {
        berserk::update_berserk_palette(key, out)?;
    }
    let start = out.len() - META + 3;
    let m = &mut out[start..];
    // Rest the blade outside the sights, pivoting around the hand. Brief
    // forward reach for thrusts, shoulder drive for the heavier tools.
    let pulse = |at: f32, r: f32| {
        let t = (1. - (key - at).abs() / r).max(0.);
        t * t * (3. - 2. * t)
    };
    let heavy = pulse(124., 13.);
    let sweep = pulse(171., 15.);
    let thrust = match who {
        Owl | Lynx => heavy * 0.28 + sweep * 0.13,
        _ => 0.,
    };
    let (yaw, roll) = match who {
        Bear => (0.19, -0.16 * heavy),
        Fox => (0.25, 0.27 * sweep),
        Lynx => (0.18, -0.3 * sweep),
        Owl => (0.26, 0.10 * sweep),
        Panther => (0.18, 0.),
        Arctic => (0.28, -0.22 * heavy),
        Wolf => (0.24, -0.18 * sweep),
    };
    let (sn, cs) = (yaw * (1. - sweep)).sin_cos();
    let (sr, cr) = roll.sin_cos();
    let (sp, cp) = (0.125 * (1. - sweep) + 0.075 * heavy).sin_cos();
    let lift_correction = 0.108 * pulse(118., 8.);
    let backswing = pulse(162., 8.);
    for col in m[..16].chunks_exact_mut(4) {
        let w = col[3];
        let x0 = col[0] - 0.54 * w;
        let z = col[2] - 0.18 * w;
        let y0 = col[1] + 0.18 * w;
        let (x, y) = (cp * x0 - sp * y0, sp * x0 + cp * y0);
        let right = sn * x + cs * z;
        col[0] = cs * x - sn * z + (0.60 + thrust + 0.145 * backswing) * w;
        col[1] =
            cr * y - sr * right + (-0.165 + 0.14 * thrust + 0.23 * heavy - lift_correction) * w;
        col[2] = sr * y + cr * right + (0.16 - 0.235 * backswing) * w;
    }
    let mut blade = [0.; 16];
    blade.copy_from_slice(&m[..16]);
    for (i, (center, sign)) in GRIPS.into_iter().enumerate() {
        let p = bind(wrist(center, sign));
        let wrist = std::array::from_fn(|k| {
            blade[k] * p[0] + blade[k + 4] * p[1] + blade[k + 8] * p[2] + blade[k + 12]
        });
        let elbow = if i == 0 {
            [0.025, -0.425, 0.625 + 0.18 * wrist[2]]
        } else {
            [0.06, -0.51, -0.59 + 0.16 * wrist[2]]
        };
        let normal = unit(sub(wrist, elbow));
        let lateral = unit(cross(normal, [0., 0., 1.]));
        let across = cross(lateral, normal);
        let (a, b) = if i == 0 { (16, 144) } else { (32, 48) };
        sleeve_matrix(&mut m[a..a + 16], across, lateral, normal, wrist);
        sleeve_matrix(&mut m[b..b + 16], across, lateral, normal, elbow);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_paws_wrap_the_shaft_on_every_key() {
        let mut out = vec![0.; 7208 * 36 + META];
        let mut shapes = Vec::new();
        for id in 1..=7 {
            let who = Species::from_id(id).unwrap();
            let n = render_field_blade(who, &mut out).unwrap();
            assert!(n < 6000);
            assert!(!shapes.contains(&out[..n * 36].to_vec()));
            shapes.push(out[..n * 36].to_vec());
            assert!(out[n * 36..7208 * 36].iter().all(|&x| x == 0.));
            // Inspect actual skin vertices at each finger station. Both
            // sides of the shaft must be enclosed by rigid grip geometry,
            // with a pad reaching the 0.04 wrap. No free hand skin allowed.
            let mesh = &out[..n * 36];
            for (center, side) in GRIPS {
                for finger in 0..4 {
                    let x = center + finger_offset(finger);
                    let axis = bind([x, 0., 0.]);
                    let along = unit(sub(bind([x + 1., 0., 0.]), axis));
                    let palm = unit(sub(
                        bind(hand(center, side, 0., 0., 1.)),
                        bind([center, 0., 0.]),
                    ));
                    let mut pads = [false; 2];
                    let mut contact = false;
                    for v in mesh.chunks_exact(12) {
                        if v[3] != 0. {
                            assert!(matches!((v[3], v[4]), (1., 9.) | (2., 3.)));
                            continue;
                        }
                        if v[8..11]
                            != [16, 8, 0]
                                .map(|shift| ((who.coat().fur >> shift) & 255) as f32 / 255.)
                        {
                            continue;
                        }
                        let d = sub([v[0], v[1], v[2]], axis);
                        if dot(d, along).abs() > 0.017 {
                            continue;
                        }
                        let radial = dot(d, palm);
                        if radial.abs() > 0.047 {
                            pads[usize::from(radial > 0.)] = true;
                        }
                        contact |= dot(d, d) < 0.043 * 0.043;
                    }
                    assert!(
                        pads == [true, true] && contact,
                        "{who:?} {side} {finger} {pads:?} {contact}"
                    );
                }
            }
            for k in 0..=542 {
                update_field_palette(who, k as f32 * 0.5, k % 2 == 0, &mut out).unwrap();
                let m = &out[7208 * 36 + 3..];
                for ((center, side), offset) in GRIPS.into_iter().zip([16, 32]) {
                    let [s, w, h] = bind(wrist(center, side));
                    for i in 0..3 {
                        let expected = m[i] * s + m[i + 4] * w + m[i + 8] * h + m[i + 12];
                        assert!((expected - m[offset + 12 + i]).abs() < 1e-5);
                    }
                }
                for offset in [16, 32, 48, 144] {
                    for v in m[offset..offset + 12].chunks_exact(4) {
                        assert!((v.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-4);
                    }
                }
            }
        }
        assert!(render_field_blade(Fox, &mut [0.; 500]).is_err());
    }
}
