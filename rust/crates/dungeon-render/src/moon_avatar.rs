// SPDX-License-Identifier: GPL-3.0-or-later
//! Red Moon's full Dzek rig. The 12-float Jack vertex layout stores two
//! palette indices and a blend in the normal attribute. Reuse the static
//! owner meshes and animate just ten matrices, never a per-frame vertex copy.
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

pub const PALETTE_FLOATS: usize = 10 * 16;
use dungeon_core::red_moon_floor::{DUEL_SCALE as SCALE, DUEL_TIP};
const STRIDE: usize = 12;
const KATANA: &[u8; 1728 * 3 * 20] =
    include_bytes!("../assets/models/moon_katana/katana_vertices.bin");
static KATANA_MESH: OnceLock<Vec<f32>> = OnceLock::new();
static SCABBARD_MESH: OnceLock<Vec<f32>> = OnceLock::new();
const DRAW_LENGTH: f32 = DUEL_TIP + 0.03;

// Stretch only the steel above the guard. Preserve the UVs, tang and cloth.
fn steel_y(y: f32) -> f32 {
    const GUARD: f32 = 0.167;
    y + (y - GUARD).max(0.) * (DUEL_TIP - 0.891) / (0.891 - GUARD)
}
pub const WEAPON_PALETTE_FLOATS: usize = 32;
use crate::moon_weapon_stage::{self, Beat};
const BLADE: &[u8; 7208 * 3 * 14] = include_bytes!("../assets/models/berserk/vertices.bin");
static MESH: OnceLock<Vec<f32>> = OnceLock::new();

type V = [f32; 3];
const X: V = [1., 0., 0.];
const Y: V = [0., 1., 0.];
const Z: V = [0., 0., 1.];
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, f: f32) -> V {
    a.map(|v| v * f)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    mul(a, 1. / len(a).max(1e-6))
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn blend(a: V, b: V, t: f32) -> V {
    add(a, mul(sub(b, a), t))
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Affine basis columns and origin in the parent space.
#[derive(Clone, Copy)]
struct Frame(V, V, V, V);
impl Frame {
    fn translation(p: V) -> Self {
        Self(X, Y, Z, p)
    }
    fn x(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self(X, [0., c, s], [0., -s, c], [0.; 3])
    }
    fn y(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self([c, 0., -s], Y, [s, 0., c], [0.; 3])
    }
    fn z(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self([c, s, 0.], [-s, c, 0.], Z, [0.; 3])
    }
    fn rotate(self, v: V) -> V {
        add(add(mul(self.0, v[0]), mul(self.1, v[1])), mul(self.2, v[2]))
    }
    fn point(self, v: V) -> V {
        add(self.rotate(v), self.3)
    }
    fn then_local(self, b: Self) -> Self {
        Self(
            self.rotate(b.0),
            self.rotate(b.1),
            self.rotate(b.2),
            self.point(b.3),
        )
    }
    fn pivot(mut self, p: V, dest: V) -> Self {
        self.3 = sub(dest, self.rotate(p));
        self
    }
    fn scaled(self, s: f32) -> Self {
        Self(mul(self.0, s), mul(self.1, s), mul(self.2, s), self.3)
    }
    fn write(self, out: &mut [f32]) {
        for (v, col) in [self.0, self.1, self.2, self.3]
            .into_iter()
            .zip(out.chunks_exact_mut(4))
        {
            col[..3].copy_from_slice(&v);
            col[3] = 0.;
        }
        out[15] = 1.;
    }
    // Shortest rotation mapping a bind direction onto its posed direction.
    fn align(from: V, to: V) -> Self {
        let a = unit(from);
        let b = unit(to);
        let axis = cross(a, b);
        let d = dot(a, b);
        let rotate = |v| {
            if d < -0.9999 {
                let n = unit(cross(a, if a[2].abs() < 0.9 { Z } else { X }));
                return sub(mul(n, 2. * dot(v, n)), v);
            }
            add(
                add(v, cross(axis, v)),
                mul(cross(axis, cross(axis, v)), 1. / (1. + d)),
            )
        };
        Self(rotate(X), rotate(Y), rotate(Z), [0.; 3])
    }
}

// The spectator export is an unrigged A-pose. Bind in model space so seams
// sharing a position receive identical weights regardless of UV islands.
fn bind([x, y, z]: V) -> V {
    let side = if x < 0. { 1. } else { 0. };
    let u = x.abs();
    if z > 1.41 && u < 0.19 {
        [8., 1., smooth((z - 1.41) / 0.065)]
    } else if (u > 0.54 && z > 0.8)
        || (u > 0.35 && z > 0.92)
        || (y > -0.115 && u > 0.16 && z > 0.87 && z < 1.44)
    {
        let shoulder = smooth((u - 0.155) / 0.10);
        if shoulder < 1. {
            [8., 2. + side, shoulder]
        } else {
            [
                2. + side,
                4. + side,
                smooth((u - 0.345 + 0.30 * (1.14 - z)) / 0.135),
            ]
        }
    } else if z < 0.774 && y > -0.1 && u < 0.213 {
        [6. + side, 8., smooth((z - 0.54) / 0.184)]
    } else if z < 0.89 && y <= -0.105 {
        [8., 6. + side, 0.23 * smooth((0.88 - z) / 0.55)]
    } else {
        [8., 8., 0.]
    }
}

// Rigid black meteorite plates share the existing ten-joint skin. Each
// narrow crimson rim is part of the mesh, not a texture pasted on clothing.
// The original wolf's head, hands, tail and coat skirt stay recognizable.
fn armor(out: &mut Vec<f32>) {
    let metal = [0.095, 0.100, 0.125];
    let ruby = [0.49, 0.046, 0.075];
    // Octagonal beveled shell around a limb/torso, with alternating facets.
    let mut shell = |joint: usize, axis: V, x: V, rings: &[(V, f32, f32)]| {
        let y = unit(cross(axis, x));
        let point = |ring: (V, f32, f32), i: usize| {
            let angle = (i as f32 + 0.5) * TAU / 8.;
            add(
                ring.0,
                add(mul(x, ring.1 * angle.cos()), mul(y, ring.2 * angle.sin())),
            )
        };
        for (k, pair) in rings.windows(2).enumerate() {
            for i in 0..8 {
                let [a, b, c, d] = [
                    point(pair[0], i),
                    point(pair[0], i + 1),
                    point(pair[1], i + 1),
                    point(pair[1], i),
                ];
                let tint = if k == 0 || k == rings.len() - 2 {
                    ruby
                } else {
                    let facet = [1.34, 0.92, 1.06, 0.72, 1.15, 0.83, 1.25, 0.94][i];
                    mul(metal, facet)
                };
                for p in [a, b, c, a, c, d] {
                    out.extend_from_slice(&[
                        p[0],
                        p[1],
                        p[2],
                        joint as f32,
                        joint as f32,
                        0.,
                        -3.,
                        0.,
                        tint[0],
                        tint[1],
                        tint[2],
                        1.,
                    ]);
                }
            }
        }
    };
    // A tapered cuirass; the raised sagittal facets form a knightly V.
    shell(
        8,
        Z,
        X,
        &[
            ([0., -0.048, 0.90], 0.18, 0.185),
            ([0., -0.048, 0.93], 0.205, 0.21),
            ([0., -0.038, 1.22], 0.249, 0.197),
            ([0., -0.028, 1.34], 0.235, 0.175),
            ([0., -0.018, 1.375], 0.19, 0.144),
        ],
    );
    // Narrow belt and pointed fauld, leaving the original coat and tail free.
    shell(
        8,
        Z,
        X,
        &[
            ([0., -0.045, 0.79], 0.211, 0.208),
            ([0., -0.045, 0.81], 0.228, 0.215),
            ([0., -0.045, 0.88], 0.227, 0.208),
            ([0., -0.045, 0.90], 0.205, 0.196),
        ],
    );
    for (i, s) in [1., -1.].into_iter().enumerate() {
        // Articulated sabatons. Heel, raised toe, overlapping instep
        // lames and flared greave all follow the corresponding shin.
        let x = s * 0.114;
        shell(
            6 + i,
            Z,
            X,
            &[
                ([x, 0.033, 0.000], 0.092, 0.156),
                ([x, 0.033, 0.017], 0.098, 0.163),
                ([x, 0.034, 0.062], 0.098, 0.166),
                ([x, 0.015, 0.112], 0.090, 0.129),
                ([x, 0., 0.149], 0.083, 0.101),
            ],
        );
        shell(
            6 + i,
            Z,
            X,
            &[
                ([x, 0., 0.128], 0.084, 0.105),
                ([x, 0., 0.151], 0.095, 0.109),
                ([x, 0., 0.238], 0.090, 0.108),
                ([x, 0., 0.353], 0.104, 0.113),
                ([x, 0., 0.374], 0.107, 0.116),
                ([x, 0., 0.398], 0.092, 0.106),
            ],
        );
        for n in 0..3 {
            let y = 0.121 - n as f32 * 0.039;
            let z = 0.068 + n as f32 * 0.025;
            shell(
                6 + i,
                Z,
                X,
                &[
                    ([x, y, z], 0.092, 0.065),
                    ([x, y, z + 0.009], 0.094, 0.067),
                    ([x, y - 0.006, z + 0.028], 0.085, 0.055),
                    ([x, y - 0.015, z + 0.034], 0.077, 0.043),
                ],
            );
        }
        let upper = unit([s * 0.212, 0., -0.201]);
        let lower = unit([s * 0.215, 0.033, -0.169]);
        // Layered shoulder plates and forearm gauntlets stop short of the claws.
        shell(
            2 + i,
            upper,
            Y,
            &[
                ([s * 0.205, 0., 1.348], 0.128, 0.122),
                ([s * 0.249, 0., 1.322], 0.151, 0.151),
                ([s * 0.319, -0.02, 1.247], 0.143, 0.131),
                ([s * 0.345, -0.02, 1.220], 0.106, 0.101),
            ],
        );
        shell(
            4 + i,
            lower,
            Y,
            &[
                ([s * 0.410, 0., 1.137], 0.119, 0.105),
                ([s * 0.428, 0., 1.119], 0.134, 0.115),
                ([s * 0.516, 0.017, 1.050], 0.115, 0.097),
                ([s * 0.536, 0.020, 1.030], 0.098, 0.082),
            ],
        );
    }
    // Fine raised garnet crest on the chest, following the taper of the
    // hammered meteorite plate. Smaller dark edges give it a beveled relief.
    let mut facet = |points: [V; 3], tint: V| {
        for p in points {
            out.extend_from_slice(&[
                p[0], p[1], p[2], 8., 8., 0., -3., 0., tint[0], tint[1], tint[2], 1.,
            ]);
        }
    };
    for s in [1., -1.] {
        let upper = [s * 0.155, 0.113, 1.257];
        let edge = [s * 0.135, 0.143, 1.279];
        let point = [0., 0.173, 1.052];
        let inner = [0., 0.174, 1.100];
        facet([upper, edge, inner], mul(ruby, 0.85));
        facet([upper, inner, point], mul(ruby, 0.70));
    }
    let top = [0., 0.173, 1.27];
    let bottom = [0., 0.174, 1.145];
    let left = [-0.036, 0.166, 1.209];
    let right = [0.036, 0.166, 1.209];
    let center = [0., 0.19, 1.209];
    for (triangle, shade) in [
        ([top, left, center], 1.35),
        ([left, bottom, center], 0.68),
        ([bottom, right, center], 0.94),
        ([right, top, center], 1.12),
    ] {
        facet(triangle, mul(ruby, shade));
    }
}

/// Atlas U <= -1 selects black_Wolf_Dzek. Positive UVs select Berserk.
/// Keep the blade, wrapping, pommel and ribbons. Discard the source's
/// first-person paws and inverted outlines for this two-sided world draw.
pub fn vertices() -> &'static [f32] {
    MESH.get_or_init(|| {
        let mut out = Vec::with_capacity(31506 * STRIDE);
        for v in crate::dzek_inspector::body_vertices().chunks_exact(STRIDE) {
            let p = [-v[0], -v[1], v[2]];
            out.extend_from_slice(&p);
            out.extend_from_slice(&bind(p));
            out.extend_from_slice(&v[6..8]);
            out.extend_from_slice(&[1.36, 1.16, 1.24, 1.]);
        }
        // Inverse sword bind frame measured in DZW_SWORD coordinates.
        let grip = [0.149, -0.146, -0.596];
        let axis = unit([-0.447, 0.91, -1.21]);
        let normal = unit(cross([0.09, 0.30, 0.13], axis));
        let edge = cross(axis, normal);
        for v in BLADE.chunks_exact(14) {
            if v[13] != 0 || matches!(v[10], 1 | 2) {
                continue;
            }
            let p = sub(
                std::array::from_fn(|i| {
                    f32::from(i16::from_le_bytes([v[i * 2], v[i * 2 + 1]])) / 16384.
                }),
                grip,
            );
            let uv = |i: usize| f32::from(u16::from_le_bytes([v[i], v[i + 1]])) / 65536.;
            out.extend_from_slice(&[
                dot(p, edge),
                dot(p, axis),
                dot(p, normal),
                9.,
                9.,
                0.,
                crate::blade_atlas::berserk_u(uv(6)),
                uv(8),
                1.12,
                0.95,
                1.,
                1.,
            ]);
        }
        armor(&mut out);
        out
    })
}

/// Static world meshes for the extra boss weapon pass. All vertices use joint
/// 9 and share the existing 12-float GPU layout. The katana shares the forged
/// steel atlas; the separately authored scabbard uses solid colors.
pub fn weapon_vertices(part: i32) -> Option<&'static [f32]> {
    match part {
        0 => Some(KATANA_MESH.get_or_init(|| {
            let mut out = Vec::with_capacity(1728 * 3 * STRIDE);
            for v in KATANA.chunks_exact(20) {
                let f = |i: usize| f32::from_le_bytes(v[4 * i..4 * i + 4].try_into().unwrap());
                out.extend_from_slice(&[
                    f(0),
                    steel_y(f(1)),
                    f(2),
                    9.,
                    9.,
                    0.,
                    crate::blade_atlas::katana_u(f(3), f(4)),
                    f(4),
                    if f(1) > 0.18 { 1.28 } else { 1. },
                    1.,
                    1.,
                    1.,
                ]);
            }
            out
        })),
        1 => Some(SCABBARD_MESH.get_or_init(|| {
            let mut out = Vec::with_capacity(72 * STRIDE);
            let ring = |y: f32, x: f32, w: f32, d: f32| {
                let y = steel_y(y);
                [[x - w, y, -d], [x + w, y, -d], [x + w, y, d], [x - w, y, d]]
            };
            let rings = [
                ring(0.167, -0.008, 0.030, 0.014),
                ring(0.212, -0.008, 0.030, 0.014),
                ring(0.849, -0.011, 0.027, 0.012),
                ring(0.920, -0.016, 0.019, 0.009),
            ];
            let mut triangle = |points: [V; 3], tint: V| {
                for p in points {
                    out.extend_from_slice(&[
                        p[0], p[1], p[2], 9., 9., 0., -3., 0., tint[0], tint[1], tint[2], 1.,
                    ]);
                }
            };
            for segment in 0..3 {
                let [a, b] = [rings[segment], rings[segment + 1]];
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    let tint = if segment == 0 {
                        [0.23, 0.045, 0.058]
                    } else {
                        [0.085, 0.07, 0.092]
                    };
                    triangle([a[i], b[i], a[j]], tint);
                    triangle([a[j], b[i], b[j]], tint);
                }
            }
            let tip = rings[3];
            triangle([tip[0], tip[2], tip[1]], [0.18, 0.035, 0.046]);
            triangle([tip[0], tip[3], tip[2]], [0.18, 0.035, 0.046]);
            out
        })),
        _ => None,
    }
}

fn frame_between(from: Frame, to: Frame, t: f32) -> Frame {
    if t <= 0. {
        return from;
    }
    if t >= 1. {
        return to;
    }
    let f = unit(from.1);
    let g = unit(to.1);
    let aimed = if dot(f, g) < -0.985 {
        let side = unit(from.0);
        add(mul(f, (PI * t).cos()), mul(side, (PI * t).sin()))
    } else {
        unit(blend(f, g, t))
    };
    let ref_side = unit(blend(unit(from.0), unit(to.0), t));
    let across = sub(ref_side, mul(aimed, dot(aimed, ref_side)));
    let across = if len(across) > 0.01 {
        unit(across)
    } else {
        unit(cross(aimed, if aimed[2].abs() < 0.9 { Z } else { X }))
    };
    Frame(across, aimed, cross(across, aimed), blend(from.3, to.3, t)).scaled(mix(
        len(from.1),
        len(to.1),
        t,
    ))
}

#[derive(Clone, Copy)]
struct Pose {
    hand: V,
    // Sword azimuth measured from forward, elevation, blade roll.
    angles: V,
    // Torso yaw, forward bend, lateral lean.
    spine: V,
    free: V,
    support: f32,
    drop: f32,
    stride: f32,
    roll: f32,
    nod: f32,
}

impl Pose {
    fn mix(self, b: Self, t: f32) -> Self {
        Self {
            hand: blend(self.hand, b.hand, t),
            angles: blend(self.angles, b.angles, t),
            spine: blend(self.spine, b.spine, t),
            free: blend(self.free, b.free, t),
            support: mix(self.support, b.support, t),
            drop: mix(self.drop, b.drop, t),
            stride: mix(self.stride, b.stride, t),
            roll: mix(self.roll, b.roll, t),
            nod: mix(self.nod, b.nod, t),
        }
    }
}

// 20..22 are a continuous pre-duel rite. Each section begins at the
// previous section's last key. Keep the offhand away from the steel:
// its skinned palm is the world-space emitter for the spell effects.
fn rite(action: i32, t: f32, ready: Pose) -> Pose {
    let offering = Pose {
        free: [-0.48, 0.19, 1.72],
        hand: [0.39, 0.14, 0.94],
        angles: [0.95, -0.45, 0.67],
        spine: [0.13, -0.09, 0.055],
        nod: 0.26,
        stride: 0.07,
        ..ready
    };
    let release = Pose {
        free: [-0.05, 0.535, 1.38],
        hand: [0.53, 0.04, 1.08],
        angles: [1.98, -0.17, 0.45],
        spine: [-0.35, 0.23, 0.12],
        drop: 0.094,
        stride: -0.34,
        nod: 0.13,
        ..ready
    };
    match action {
        20 => {
            // Draw the sigil from the breast before raising the palm.
            let oath = Pose {
                free: [-0.10, 0.29, 1.24],
                nod: -0.19,
                spine: [0.05, 0.05, 0.],
                ..ready
            };
            ready
                .mix(oath, smooth(t / 0.38))
                .mix(offering, smooth((t - 0.32) / 0.68))
        }
        21 => {
            let circle = Pose {
                free: [-0.705, 0.14, 1.42],
                hand: [0.52, 0.12, 1.22],
                angles: [1.28, -0.04, 0.31],
                spine: [0.45, -0.08, -0.08],
                stride: -0.15,
                nod: 0.11,
                ..ready
            };
            offering
                .mix(circle, smooth(t / 0.42))
                .mix(release, smooth((t - 0.33) / 0.54))
        }
        _ => {
            // Lingering downward arc through the last cloud of ash.
            let ash = Pose {
                free: [-0.45, 0.35, 1.02],
                hand: [0.42, 0.23, 1.01],
                angles: [1.18, -0.30, 0.46],
                spine: [-0.18, 0.12, -0.05],
                nod: -0.14,
                stride: -0.10,
                ..ready
            };
            release
                .mix(ash, smooth(t / 0.55))
                .mix(ready, smooth((t - 0.46) / 0.54))
        }
    }
}

// Contact times are normalized simulation events from red_moon_boss::MOVES.
// The first key of every active clip is exactly the end of its windup.
fn blood_strike(action: i32, t: f32, ready: Pose) -> Pose {
    let (wind, hit, follow, contact) = match action {
        // Curse. Lift the left claw beside the muzzle and mark the target.
        23 | 24 => (
            Pose {
                free: [-0.315, 0.25, 1.66],
                hand: [0.36, 0.125, 1.12],
                angles: [0.87, 0.68, 0.42],
                spine: [0.31, -0.05, 0.01],
                nod: -0.13,
                ..ready
            },
            Pose {
                free: [-0.13, 0.55, 1.39],
                hand: [0.44, 0.08, 1.06],
                angles: [1.44, 0.21, 0.51],
                spine: [-0.20, 0.17, 0.04],
                stride: -0.25,
                nod: 0.14,
                ..ready
            },
            Pose {
                free: [-0.25, 0.43, 1.23],
                angles: [1.24, 0.04, 0.45],
                spine: [-0.28, 0.23, 0.06],
                stride: -0.29,
                drop: 0.065,
                ..ready
            },
            0.48,
        ),
        // Wave. Open both arms, then cut the horizon with the free paw.
        25 | 26 => (
            Pose {
                free: [-0.68, 0.12, 1.17],
                hand: [0.59, 0.09, 1.09],
                angles: [1.76, 0.14, 1.08],
                spine: [0.37, 0.065, -0.12],
                drop: 0.15,
                stride: -0.21,
                ..ready
            },
            Pose {
                free: [-0.38, 0.51, 1.49],
                hand: [0.48, 0.14, 1.38],
                angles: [1.68, 0.37, 1.36],
                spine: [-0.59, 0.14, 0.04],
                drop: 0.025,
                stride: -0.36,
                nod: 0.18,
                ..ready
            },
            Pose {
                free: [0.105, 0.4, 1.36],
                hand: [0.46, 0.065, 1.52],
                angles: [1.55, 0.74, 1.20],
                spine: [-0.81, 0.24, 0.09],
                stride: -0.41,
                nod: 0.11,
                ..ready
            },
            0.52,
        ),
        // Counter. A compressed cross guard snaps into an ascending riposte.
        27 | 28 => (
            Pose {
                hand: [0.23, 0.34, 1.04],
                angles: [-1.24, 0.66, 0.35],
                free: [-0.32, 0.13, 1.10],
                spine: [0.41, 0.09, 0.14],
                drop: 0.115,
                nod: 0.12,
                ..ready
            },
            Pose {
                hand: [0.12, 0.51, 1.20],
                angles: [0.035, 0.27, 1.08],
                free: [-0.45, 0.01, 1.04],
                spine: [0.035, 0.23, -0.14],
                stride: 0.35,
                nod: 0.15,
                ..ready
            },
            Pose {
                hand: [0.47, 0.34, 1.54],
                angles: [0.97, 0.74, 0.65],
                free: [-0.39, 0.04, 0.92],
                spine: [-0.32, -0.07, -0.13],
                stride: 0.28,
                nod: -0.12,
                ..ready
            },
            0.38,
        ),
        // Dash. Fold low, trail the blade, then throw the right shoulder forward.
        _ => (
            Pose {
                hand: [0.43, -0.13, 1.20],
                angles: [2.27, -0.33, 0.13],
                free: [-0.27, 0.45, 1.35],
                spine: [-0.46, 0.53, 0.10],
                drop: 0.21,
                stride: -0.43,
                nod: 0.39,
                ..ready
            },
            Pose {
                hand: [0.055, 0.52, 1.20],
                angles: [0.29, 0.39, 0.21],
                free: [-0.45, -0.13, 1.06],
                spine: [0.29, 0.49, -0.07],
                drop: 0.09,
                stride: 0.61,
                nod: 0.35,
                ..ready
            },
            Pose {
                hand: [-0.105, 0.43, 1.03],
                angles: [-0.67, 0.05, 0.34],
                free: [-0.42, 0.03, 1.43],
                spine: [0.84, 0.35, -0.16],
                drop: 0.125,
                stride: 0.47,
                nod: 0.23,
                ..ready
            },
            0.74,
        ),
    };
    if action % 2 == 1 {
        return ready.mix(wind, smooth(t));
    }
    if t < contact {
        // Hold the low draw through the first part of the dash.
        let start = if action == 30 { 0.30 } else { 0. };
        wind.mix(hit, smooth((t - start) / (contact - start)))
    } else {
        let q = (t - contact) / (1. - contact);
        hit.mix(follow, smooth(q / 0.54))
            .mix(ready, smooth((q - 0.43) / 0.57))
    }
}

// Late duel: draw the Amulet's crown with an open palm, or take one
// lateral step with the sword deliberately held back before the cut.
fn late_strike(action: i32, t: f32, ready: Pose) -> Pose {
    use dungeon_core::red_moon_floor::{CRESCENT_CONTACT, CROWN_CONTACT};
    let (wind, hit, follow, contact) = if action <= 33 {
        (
            Pose {
                hand: [0.55, 0.05, 1.44],
                angles: [1.02, 1.01, 0.40],
                free: [-0.63, 0.22, 1.53],
                spine: [0.16, -0.10, 0.07],
                nod: -0.17,
                stride: 0.10,
                ..ready
            },
            Pose {
                hand: [0.55, 0.33, 1.03],
                angles: [1.22, -0.15, 0.65],
                free: [-0.42, 0.54, 1.11],
                spine: [-0.26, 0.32, -0.07],
                drop: 0.18,
                stride: -0.23,
                nod: 0.31,
                ..ready
            },
            Pose {
                free: [-0.63, 0.09, 1.00],
                hand: [0.51, 0.08, 1.08],
                angles: [0.98, 0.02, 0.68],
                spine: [0.22, 0.15, -0.08],
                drop: 0.06,
                ..ready
            },
            CROWN_CONTACT,
        )
    } else {
        (
            Pose {
                hand: [0.47, -0.16, 1.12],
                angles: [2.05, 0.48, 0.83],
                free: [-0.49, 0.32, 1.40],
                spine: [-0.36, 0.18, 0.18],
                stride: -0.50,
                drop: 0.14,
                roll: -0.14,
                nod: 0.13,
                ..ready
            },
            Pose {
                hand: [0.20, 0.56, 1.40],
                angles: [0.17, 0.18, 1.09],
                free: [-0.54, -0.08, 1.11],
                spine: [0.37, 0.25, -0.1],
                stride: 0.52,
                drop: 0.1,
                nod: 0.21,
                ..ready
            },
            Pose {
                hand: [-0.08, 0.47, 1.26],
                angles: [-0.75, 0.24, 0.92],
                free: [-0.43, -0.035, 1.03],
                spine: [0.55, 0.17, -0.10],
                stride: 0.36,
                ..ready
            },
            CRESCENT_CONTACT,
        )
    };
    if matches!(action, 32 | 34) {
        // The step is early but the sword stays cocked for the late tell.
        let p = if action == 34 {
            smooth(t / 0.56)
        } else {
            smooth(t)
        };
        ready.mix(wind, p)
    } else if t < contact {
        let hold = if action == 35 { 0.16 } else { 0. };
        wind.mix(hit, smooth((t - hold) / (contact - hold)))
    } else {
        let q = (t - contact) / (1. - contact);
        hit.mix(follow, smooth(q / 0.56))
            .mix(ready, smooth((q - 0.46) / 0.54))
    }
}

// Contact frames mirror red_moon_boss::MOVES. Windups and strikes share
// the exact key at their boundary, independent of the simulation rate.
fn pose(action: i32, t: f32, clock: f32) -> Pose {
    let breath = (clock * 2.25).sin();
    let gait = (clock * 11.).sin();
    let pulse = (PI * t).sin();
    let ready = Pose {
        hand: [0.34, 0.25, 0.976 + 0.017 * breath],
        angles: [0.33, -0.40 + 0.02 * breath, 0.22],
        spine: [0.13, 0.005 * breath, 0.],
        free: [-0.34, 0.145, 0.873],
        support: 0.,
        drop: 0.01 + 0.007 * breath,
        stride: 0.14,
        roll: 0.,
        nod: 0.047 + 0.023 * breath,
    };
    let guard = Pose {
        hand: [0.14, 0.43, 1.16],
        angles: [-1.13, 0.82, 0.38],
        free: [-0.18, 0.38, 1.32],
        spine: [-0.12, 0.08, -0.04],
        drop: 0.07,
        ..ready
    };
    match action {
        1 => Pose {
            free: [-0.41, 0.34, 1.15 + 0.11 * breath],
            nod: 0.09 + 0.07 * (clock * 5.).sin(),
            angles: [0.39, -0.49, 0.11],
            ..ready
        },
        2 => Pose {
            hand: [0.44, 0.06 + 0.21 * gait, 1.04],
            free: [-0.34, 0.12 - 0.26 * gait, 1.13],
            angles: [1.94, -0.18, 0.32],
            spine: [0.19 * gait, 0.31, 0.07 * gait],
            stride: 0.58 * gait,
            drop: 0.052 - 0.078 * gait.abs(),
            nod: 0.27,
            ..ready
        },
        3 | 4 => {
            let sign = if action == 3 { -1. } else { 1. };
            Pose {
                roll: sign * 0.06,
                stride: gait * 0.28,
                drop: 0.056 + 0.018 * gait.abs(),
                spine: [0.37 * sign, 0.07, 0.],
                angles: [0.82, -0.34, 0.17],
                ..ready
            }
        }
        5 => guard,
        6 | 7 => {
            // Leave the weapon behind the leading shoulder on the slip.
            // Counter-rotate the head while the trailing foot catches up.
            let sign = if action == 6 { -1. } else { 1. };
            ready.mix(
                Pose {
                    roll: 0.45 * sign,
                    spine: [-0.59 * sign, 0.32, 0.12 * sign],
                    free: [-0.51, 0.19, 1.21],
                    hand: [0.39, 0.17, 1.14],
                    angles: [0.7 - 1.54 * sign, 0.08, 1.31],
                    drop: 0.195,
                    stride: sign * (0.48 - 0.82 * t),
                    nod: 0.29,
                    ..ready
                },
                pulse,
            )
        }
        8..=13 | 18 | 19 => {
            let (wind, hit, finish, contact) = match action {
                8 | 9 => (
                    Pose {
                        hand: [0.56, 0.05, 1.47],
                        angles: [1.13, 0.47, 0.17],
                        spine: [-0.7, 0.09, -0.05],
                        ..ready
                    },
                    Pose {
                        hand: [0.08, 0.53, 1.19],
                        angles: [0.21, 0.06, 0.16],
                        spine: [0.21, 0.22, 0.03],
                        ..ready
                    },
                    Pose {
                        hand: [-0.13, 0.34, 0.99],
                        angles: [-1., -0.28, 0.21],
                        spine: [0.79, 0.18, -0.05],
                        ..ready
                    },
                    0.36,
                ),
                10 | 11 => (
                    Pose {
                        hand: [0.07, 0.13, 1.83],
                        angles: [0., 2.02, 1.53],
                        support: 1.,
                        spine: [0., -0.16, 0.],
                        ..ready
                    },
                    Pose {
                        hand: [0.02, 0.51, 1.39],
                        angles: [0., 0.17, 1.56],
                        support: 1.,
                        spine: [0., 0.42, 0.],
                        ..ready
                    },
                    Pose {
                        hand: [0.05, 0.45, 1.26],
                        angles: [0., 0.24, 1.56],
                        support: 1.,
                        spine: [0., 0.67, 0.],
                        drop: 0.12,
                        ..ready
                    },
                    0.45,
                ),
                12 | 13 => (
                    Pose {
                        hand: [0.34, -0.11, 1.07],
                        angles: [0.26, 0.21, 0.6],
                        spine: [-0.35, 0.23, 0.],
                        drop: 0.18,
                        ..ready
                    },
                    Pose {
                        hand: [0.16, 0.53, 1.32],
                        angles: [0.26, 0.3, 0.72],
                        spine: [0.26, 0.31, -0.1],
                        stride: 0.49,
                        ..ready
                    },
                    guard,
                    0.78,
                ),
                _ => (
                    Pose {
                        hand: [0.59, 0.12, 1.18],
                        angles: [1.32, -0.14, 0.],
                        spine: [-1.4, 0.09, 0.],
                        drop: 0.12,
                        ..ready
                    },
                    Pose {
                        hand: [0.48, 0.44, 1.12],
                        angles: [0.78, 0.11, 0.],
                        spine: [0.78, 0.12, 0.],
                        ..ready
                    },
                    Pose {
                        hand: [0.39, 0.33, 1.04],
                        angles: [0.73, -0.14, 0.],
                        spine: [4.83, 0.1, 0.],
                        ..ready
                    },
                    0.5,
                ),
            };
            if action % 2 == 0 {
                ready.mix(wind, smooth(t))
            } else if t < contact {
                wind.mix(hit, smooth(t / contact))
            } else {
                let q = (t - contact) / (1. - contact);
                let end = if action == 19 {
                    Pose {
                        spine: [TAU + ready.spine[0], ready.spine[1], 0.],
                        ..ready
                    }
                } else {
                    ready
                };
                hit.mix(finish, smooth(q * 1.7))
                    .mix(end, smooth((q - 0.55) / 0.45))
            }
        }
        14 => ready.mix(
            Pose {
                hand: [0.52, 0.01, 1.57],
                angles: [0.9, 1.19, 0.08],
                spine: [0., -0.18, 0.],
                free: [-0.62, 0.06, 1.45],
                nod: 0.51,
                ..ready
            },
            pulse,
        ),
        15 => ready.mix(
            Pose {
                spine: [0.61, -0.26, -0.31],
                nod: -0.41,
                drop: 0.12,
                ..ready
            },
            pulse,
        ),
        16 => Pose {
            drop: 0.12,
            spine: [0.1, 0.36, 0.],
            nod: -0.19,
            ..ready
        }
        .mix(ready, smooth(t)),
        17 | 36 => ready.mix(
            Pose {
                drop: 0.37,
                spine: [0.14, 0.62, 0.09],
                hand: [0.34, 0.35, 1.23],
                angles: [0.84, 0.29, 1.4],
                free: [-0.22, 0.38, 1.24],
                stride: 0.91,
                nod: -0.52,
                ..ready
            },
            smooth(t * 1.15),
        ),
        47..=49 => {
            let receive = Pose {
                hand: [0.43, 0., 1.01],
                angles: [1.19, 0.04, 0.72],
                free: [-0.38, 0.61, 1.22],
                spine: [-0.23, 0.17, 0.],
                nod: -0.28,
                ..ready
            };
            let salute = Pose {
                free: [-0.16, 0.29, 1.29],
                hand: [0.34, 0.22, 1.28],
                angles: [0.78, 1.34, 0.44],
                spine: [0.04, 0.21, 0.],
                nod: -0.38,
                ..ready
            };
            let offer = Pose {
                hand: [0.58, 0.11, 1.04],
                angles: [1.08, -0.13, 0.74],
                free: [-0.24, 0.64, 1.23],
                nod: 0.11,
                ..ready
            };
            match action {
                47 => ready.mix(receive, smooth(t * 1.4)),
                48 => receive.mix(salute, smooth(t * 1.4)),
                _ => salute
                    .mix(offer, smooth(t * 2.5))
                    .mix(ready, smooth((t - 0.68) / 0.32)),
            }
        }
        52 => {
            let tremor = (t * 38.).sin();
            let press = Pose {
                hand: [0.23, 0.63 + 0.07 * t, 1.27 + 0.02 * tremor - 0.13 * t],
                free: [0.06, 0.54, 1.21 - 0.10 * t],
                angles: [-0.93, 0.38 + 0.06 * tremor, -0.6],
                spine: [-0.27, 0.34 + 0.10 * t, 0.03 * tremor],
                stride: 0.56,
                drop: 0.15,
                nod: -0.16 + 0.06 * tremor,
                ..ready
            };
            ready.mix(press, smooth(t * 6.) * (1. - smooth((t - 0.86) / 0.14)))
        }

        53..=56 => {
            use dungeon_core::red_moon_floor::{CROSS_CONTACT, REAP_CONTACT};
            let spell = action < 55;
            let contact = if spell { CROSS_CONTACT } else { REAP_CONTACT };
            let coil = if spell {
                // Cross the wrists under the chin, then tear the seal open.
                Pose {
                    hand: [-0.17, 0.395, 1.32],
                    free: [0.21, 0.49, 1.48],
                    angles: [-0.53, 1.14, 0.25],
                    spine: [0.24, 0.26, 0.025],
                    nod: -0.32,
                    drop: 0.14,
                    stride: 0.54,
                    ..ready
                }
            } else {
                // A planted, two-tempo backswing. The shoulder drops before
                // the edge starts moving, making the delay readable.
                Pose {
                    hand: [0.56, -0.27, 1.38],
                    free: [-0.39, 0.42, 1.05],
                    angles: [2.30, 0.18, 0.89],
                    spine: [-0.91, 0.23, -0.05],
                    nod: -0.19,
                    drop: 0.21,
                    stride: 0.68,
                    ..ready
                }
            };
            let impact = if spell {
                Pose {
                    hand: [0.70, 0.12, 1.02],
                    free: [-0.66, 0.235, 1.12],
                    angles: [1.13, 0.24, 0.84],
                    spine: [-0.1, -0.26, 0.09],
                    nod: 0.27,
                    stride: 0.58,
                    ..ready
                }
            } else {
                Pose {
                    hand: [-0.29, 0.57, 0.97],
                    free: [-0.49, -0.29, 1.39],
                    angles: [-1.21, -0.12, -0.21],
                    spine: [0.87, 0.31, 0.10],
                    stride: 0.78,
                    drop: 0.19,
                    nod: -0.075,
                    ..ready
                }
            };
            if action % 2 == 1 {
                let mut pose = ready.mix(coil, smooth(t / 0.72));
                pose.drop += 0.06 * (std::f32::consts::PI * smooth((t - 0.6) / 0.4)).sin();
                pose
            } else if t < contact {
                let draw = t / contact;
                coil.mix(impact, smooth(if spell { draw } else { draw * draw }))
            } else {
                impact.mix(ready, smooth((t - contact) / (1. - contact)))
            }
        }
        57 => {
            let kneel = Pose {
                hand: [0.33, 0.51, 0.88],
                free: [-0.15, 0.29, 1.35],
                angles: [0.66, -0.32, 0.03],
                drop: 0.29,
                spine: [-0.33, 0.43, 0.],
                nod: -0.52,
                stride: 0.74,
                ..ready
            };
            let howl = Pose {
                hand: [0.46, 0.04, 1.83],
                free: [-0.57, 0.15, 1.56],
                angles: [0.31, 1.38, 0.23],
                spine: [0.035, -0.18, 0.035],
                nod: 0.56,
                drop: 0.02,
                stride: 0.44,
                ..ready
            };
            let point = Pose {
                hand: [0.225, 0.69, 1.28],
                free: [-0.51, -0.18, 0.91],
                angles: [0.015, 0.03, 0.49],
                spine: [0.43, 0.21, 0.],
                nod: -0.12,
                stride: 0.64,
                ..ready
            };
            ready
                .mix(kneel, smooth(t / 0.32))
                .mix(howl, smooth((t - 0.32) / 0.19))
                .mix(point, smooth((t - 0.61) / 0.17))
                .mix(ready, smooth((t - 0.82) / 0.18))
        }
        50 | 51 => {
            use dungeon_core::red_moon_floor::FANG_CONTACT;
            // Coil the torso, drag the tip low, then cut up past the left ear.
            let coil = Pose {
                hand: [0.69, -0.18, 0.73],
                free: [-0.21, 0.49, 1.32],
                angles: [1.46, -0.62, 0.65],
                spine: [-0.74, 0.35, -0.16],
                nod: -0.23,
                stride: 0.56,
                drop: 0.24,
                ..ready
            };
            let cut = Pose {
                hand: [-0.23, 0.67, 1.48],
                free: [-0.62, -0.22, 0.84],
                angles: [-0.58, 0.85, -0.48],
                spine: [0.51, 0.12, 0.13],
                stride: 0.82,
                drop: 0.04,
                ..ready
            };
            if action == 50 {
                ready.mix(coil, smooth(t * 1.5))
            } else if t < FANG_CONTACT {
                coil.mix(cut, smooth(t / FANG_CONTACT))
            } else {
                cut.mix(ready, smooth((t - FANG_CONTACT) / (1. - FANG_CONTACT)))
            }
        }
        43..=46 => {
            use dungeon_core::red_moon_floor::{CLAW_CONTACT, FALL_CONTACT};
            let claws = action <= 44;
            let wind = if claws {
                Pose {
                    free: [-0.67, 0.02, 1.65],
                    spine: [-0.46, 0.17, -0.11],
                    hand: [0.48, -0.12, 0.84],
                    angles: [1.7, -0.3, 0.7],
                    nod: -0.15,
                    drop: 0.12,
                    ..ready
                }
            } else {
                Pose {
                    hand: [0.3, 0.09, 1.67],
                    angles: [0.21, 1.69, 0.9],
                    free: [-0.54, 0.26, 1.45],
                    stride: 0.71,
                    spine: [0.24, -0.17, 0.05],
                    nod: -0.28,
                    ..ready
                }
            };
            let hit = if claws {
                Pose {
                    free: [0.15, 0.62, 0.94],
                    spine: [0.53, 0.36, 0.09],
                    stride: 0.51,
                    drop: 0.15,
                    ..ready
                }
            } else {
                Pose {
                    hand: [0.13, 0.59, 0.69],
                    angles: [0.08, -0.27, 0.42],
                    free: [-0.39, 0.36, 0.72],
                    spine: [-0.13, 0.61, 0.1],
                    stride: 0.83,
                    drop: 0.34,
                    nod: -0.29,
                    ..ready
                }
            };
            let contact = if claws { CLAW_CONTACT } else { FALL_CONTACT };
            if action % 2 == 1 {
                let crouch = Pose {
                    drop: 0.26,
                    spine: [0., 0.46, 0.],
                    ..ready
                };
                if claws {
                    ready.mix(wind, smooth(t * 1.65))
                } else if t < 0.5 {
                    ready.mix(crouch, smooth(t * 2.))
                } else {
                    crouch.mix(wind, smooth(2. * t - 1.))
                }
            } else if t < contact {
                wind.mix(hit, smooth(t / contact))
            } else {
                hit.mix(ready, smooth((t - contact) / (1. - contact)))
            }
        }
        41 | 42 => {
            let reach = Pose {
                free: [-0.28, 0.65, 1.29],
                spine: [0., 0.19, 0.],
                ..ready
            };
            let bite = Pose {
                free: [-0.09, 0.32, 1.54],
                nod: if action == 41 { -0.33 } else { 0.23 },
                ..ready
            };
            ready
                .mix(reach, smooth(t / 0.24))
                .mix(bite, smooth((t - 0.24) / 0.34))
                .mix(ready, smooth((t - 0.72) / 0.28))
        }
        40 => Pose {
            // A peaceful knight at rest, no weapon raised or curse posture.
            hand: [0.34, 0.02, 0.92 + 0.012 * breath],
            free: [-0.32, 0.04, 0.94 + 0.012 * breath],
            spine: [0., 0.015, 0.],
            stride: 0.,
            nod: 0.025 * breath,
            ..ready
        },
        37..=39 => {
            let kneel = Pose {
                drop: 0.37,
                spine: [0.14, 0.62, 0.09],
                hand: [0.34, 0.35, 1.23],
                angles: [0.84, 0.29, 1.4],
                free: [-0.22, 0.38, 1.24],
                stride: 0.91,
                nod: -0.52,
                ..ready
            };
            let offer = Pose {
                spine: [0.04, 0.19, 0.02],
                free: [-0.32, 0.52, 1.49],
                hand: [0.39, 0.10, 0.97],
                angles: [1.20, -0.46, 0.82],
                nod: -0.12,
                ..kneel
            };
            match action {
                37 => kneel.mix(offer, smooth(t)),
                38 => {
                    // Breaking the oath: draw the palm to the breast, rise,
                    // then bow one's head in gratitude. Keep the sword low.
                    let freed = Pose {
                        free: [-0.16, 0.20, 1.30],
                        hand: [0.46, 0.08, 1.05],
                        angles: [1.24, -0.35, 0.9],
                        spine: [0., 0.05, 0.],
                        nod: -0.22,
                        ..ready
                    };
                    offer.mix(freed, smooth(t / 0.78))
                }
                _ => offer.mix(
                    Pose {
                        free: [-0.16, 0.22, 1.34],
                        nod: -0.37,
                        ..offer
                    },
                    smooth((t - 0.5) * 2.),
                ),
            }
        }
        20..=22 => rite(action, t, ready),
        23..=30 => blood_strike(action, t, ready),
        32..=35 => late_strike(action, t, ready),
        31 => {
            // At a phase change salute with the flat of the blade, then
            // unfurl the sword outwards while the left paw stays at the heart.
            let salute = Pose {
                hand: [0.22, 0.33, 1.22],
                angles: [0.03, 1.51, 0.02],
                free: [-0.13, 0.225, 1.32],
                spine: [0.04, -0.06, 0.],
                nod: -0.08,
                ..ready
            };
            let fan = Pose {
                hand: [0.62, 0.21, 1.39],
                angles: [1.36, 0.33, 0.94],
                free: [-0.21, 0.235, 1.34],
                spine: [-0.18, -0.13, -0.05],
                nod: 0.095,
                ..ready
            };
            ready
                .mix(salute, smooth(t / 0.35))
                .mix(fan, smooth((t - 0.34) / 0.36))
                .mix(ready, smooth((t - 0.69) / 0.31))
        }
        _ => ready,
    }
}

// Two-link IK keeps the elbow on the outside and carries the blade from
// the solved right palm rather than the requested (possibly unreachable) point.
fn arm(joints: &mut [Frame; 10], side: usize, target: V) -> V {
    let s = if side == 0 { 1. } else { -1. };
    let shoulder = [s * 0.19, 0., 1.34];
    let elbow = [s * 0.402, 0., 1.139];
    let hand = [s * 0.617, 0.033, 0.97];
    let upper = sub(elbow, shoulder);
    let lower = sub(hand, elbow);
    let a = len(upper);
    let b = len(lower);
    let ray = sub(target, shoulder);
    let dir = unit(ray);
    let distance = len(ray).clamp(0.11, a + b - 0.002);
    let reach = (a * a - b * b + distance * distance) / (2. * distance);
    let bend = (a * a - reach * reach).max(0.).sqrt();
    let pole = [s * 0.64, -0.59, -0.95];
    let normal = unit(sub(pole, mul(dir, dot(pole, dir))));
    let joint = add(shoulder, add(mul(dir, reach), mul(normal, bend)));
    let palm = add(shoulder, mul(dir, distance));
    joints[2 + side] =
        joints[8].then_local(Frame::align(upper, sub(joint, shoulder)).pivot(shoulder, shoulder));
    joints[4 + side] =
        joints[8].then_local(Frame::align(lower, sub(palm, joint)).pivot(elbow, joint));
    palm
}

/// Feet at position, +X yaw zero. Clock is simulation time in seconds.
pub fn write_palette(
    position: V,
    yaw: f32,
    action: i32,
    phase: f32,
    time: f32,
    out: &mut [f32],
) -> bool {
    write_rig(position, yaw, action, phase, time, None, out)
}

/// Fixed-tick boss snapshot, with the separate visual clock for weapon handoffs.
pub struct CombatPose {
    pub position: [f32; 3],
    pub yaw: f32,
    pub action: i32,
    pub progress: f32,
    pub time: f32,
    pub phase: i32,
    pub stage_progress: f32,
}

/// Boss-only weapon choreography; ordinary Dzek keeps the legacy palette.
pub fn write_combat_palette(
    pose: CombatPose,
    out: &mut [f32],
    weapons: &mut [f32; WEAPON_PALETTE_FLOATS],
) -> bool {
    write_rig(
        pose.position,
        pose.yaw,
        pose.action,
        pose.progress,
        pose.time,
        Some((pose.phase, pose.stage_progress, weapons)),
        out,
    )
}

fn write_rig(
    position: V,
    yaw: f32,
    action: i32,
    phase: f32,
    time: f32,
    combat: Option<(i32, f32, &mut [f32; WEAPON_PALETTE_FLOATS])>,
    out: &mut [f32],
) -> bool {
    if out.len() < PALETTE_FLOATS
        || !position
            .into_iter()
            .chain([yaw, phase, time])
            .all(f32::is_finite)
        || (!(0..=57).contains(&action) && !(action == 58 && combat.is_some()))
    {
        return false;
    }
    let clock = time.rem_euclid(10000.);
    let mut p = pose(action, phase.clamp(0., 1.), clock);
    // Blend locomotion and recoil through a common guard. The saved
    // normalized clock fixes the same pose on either side of a reload.
    if combat.is_some() {
        let ready = pose(8, 0., clock);
        let t = phase.clamp(0., 1.);
        match action {
            2..=7 => p = ready.mix(p, smooth(t / 0.16) * smooth((1. - t) / 0.18)),
            16 => {
                let weight = (PI * t).sin();
                p = ready.mix(p, weight);
                p.stride -= 0.32 * weight;
                p.spine[1] -= 0.18 * weight;
            }
            36 => {
                let impact = smooth((t - 0.43) / 0.16) * (1. - smooth((t - 0.59) / 0.32));
                p.drop += 0.065 * impact;
                p.nod -= 0.21 * impact;
                p.spine[1] += 0.13 * impact;
            }
            _ => {}
        }
    }
    let stage = combat.as_ref().map(|(phase, progress, _)| {
        let beat = match action {
            31 => Beat::PlantAndDraw,
            57 => Beat::Reclaim,
            _ => Beat::Fight,
        };
        moon_weapon_stage::stage(*phase, beat, *progress)
    });
    let hip_grip = [-0.29, -0.065, 1.04];
    let scabbard_local = Frame::translation(hip_grip)
        .then_local(Frame::z(2.82))
        .then_local(Frame::x(-0.38));
    let [altar_x, altar_y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
    let distance = (position[0] - altar_x).hypot(position[1] - altar_y);
    let walking_mask =
        stage.map_or(0., |s| s.approach_stride) * ((distance - 0.57) / 0.3).clamp(0., 1.);
    if let (Some((boss_phase, t, _)), Some(stage)) = (combat.as_ref(), stage) {
        if *boss_phase >= 2 {
            // Opening from the left hip, then keep the off hand free for
            // spell poses. In the last phase the same arm takes Berserk.
            if action == 31 {
                let plant = Pose {
                    hand: [0.16, 0.46, 1.29],
                    angles: [0.09, -1.35, 0.12],
                    free: [-0.28, 0.00, 1.12],
                    spine: [0.13, 0.14, 0.04],
                    drop: 0.07,
                    support: 0.,
                    ..p
                };
                let draw = Pose {
                    hand: [0.46, 0.28, 1.27],
                    angles: [0.80, 0.27, -0.27],
                    free: hip_grip,
                    spine: [-0.32, 0.07, -0.06],
                    drop: 0.037,
                    support: 0.,
                    ..p
                };
                let ready = pose(8, 1., clock);
                p = p
                    .mix(plant, stage.greatsword_to_altar)
                    .mix(draw, stage.katana_draw)
                    .mix(ready, smooth((*t - 0.91) / 0.09));
            } else if action == 58 {
                let ready = pose(8, 1., clock);
                let crossing = Pose {
                    hand: [0.33, 0.39, 1.19],
                    free: [-0.34, 0.35, 1.15],
                    angles: [-1.17, 0.57, 0.23],
                    spine: [-0.04, 0.12, 0.0],
                    nod: 0.17,
                    drop: 0.055,
                    stride: 0.12,
                    support: 0.,
                    ..ready
                };
                let released = Pose {
                    hand: [0.45, 0.25, 1.11],
                    free: [-0.43, 0.22, 1.09],
                    angles: [0.54, 0.22, -0.2],
                    spine: [0.12, -0.02, -0.04],
                    nod: -0.12,
                    ..ready
                };
                p = ready
                    .mix(crossing, smooth(*t / 0.32))
                    .mix(released, smooth((*t - 0.58) / 0.29))
                    .mix(ready, smooth((*t - 0.87) / 0.13));
            } else if action == 57 {
                let reclaim = Pose {
                    free: [-0.15, 0.44, 1.26],
                    hand: [0.39, 0.25, 1.22],
                    angles: [0.84, 0.22, 0.14],
                    drop: 0.07,
                    spine: [-0.13, 0.19, -0.04],
                    support: 0.,
                    ..p
                };
                p = p
                    .mix(
                        reclaim,
                        smooth((*t - moon_weapon_stage::RECLAIM_BEGIN) / 0.17),
                    )
                    .mix(pose(8, 1., clock), smooth((*t - 0.84) / 0.16));
            }
            p = p.mix(pose(2, phase, clock), walking_mask);
            p.support = 0.;
            if action == 31 && *t >= moon_weapon_stage::DRAW_BEGIN && *t < 0.9 {
                let reach = 1. - smooth((*t - 0.84) / 0.06);
                p.hand = blend(
                    p.hand,
                    sub(
                        hip_grip,
                        mul(scabbard_local.1, DRAW_LENGTH * 0.55 * stage.katana_draw),
                    ),
                    reach,
                );
            }
            // The return cut rises from the opposite hip. Both keys
            // share the wound pose at 34 -> 35, including the blade roll.
            if matches!(action, 34 | 35) {
                let coil = Pose {
                    hand: [0.41, 0.08, 0.81],
                    angles: [1.21, -0.51, -0.65],
                    spine: [-0.56, 0.27, 0.13],
                    drop: 0.16,
                    stride: -0.38,
                    ..pose(8, 0., clock)
                };
                let high = Pose {
                    hand: [-0.08, 0.39, 1.50],
                    angles: [-1.12, 0.68, -0.29],
                    spine: [0.68, -0.03, -0.12],
                    stride: 0.42,
                    ..coil
                };
                let ready = pose(8, 0., clock);
                let hit = Pose {
                    hand: [0.14, 0.53, 1.23],
                    angles: [0., 0.06, -0.47],
                    spine: [0.12, 0.17, 0.],
                    ..ready
                };
                let mark = dungeon_core::red_moon_floor::CRESCENT_CONTACT;
                p = if action == 34 {
                    ready.mix(coil, smooth(phase / 0.8))
                } else if phase < mark {
                    coil.mix(hit, smooth(phase / mark))
                } else {
                    hit.mix(high, smooth((phase - mark) / 0.18))
                        .mix(ready, smooth((phase - 0.8) / 0.2))
                };
            }
            // Locked contact frames still belong to the existing combat
            // simulation. Adjust the silhouette rather than the hit schedule.
            if matches!(
                action,
                9 | 11 | 13 | 19 | 24 | 28 | 30 | 35 | 44 | 50 | 51 | 54 | 56
            ) {
                let arc = (PI * phase.clamp(0., 1.)).sin();
                p.angles[2] += 0.32 * arc;
                p.spine[0] -= 0.15 * arc;
            }
            if *boss_phase >= 3 && !matches!(action, 57 | 58 | 36..=39 | 47..=49) {
                let swing = if matches!(action, 9 | 11 | 13 | 19 | 51 | 54 | 56) {
                    (PI * phase.clamp(0., 1.)).sin()
                } else {
                    0.
                };
                p.free = blend([-0.44, 0.07, 1.01], [-0.18, 0.50, 1.20], swing);
                if matches!(action, 34 | 35) {
                    // The third bell's Crescent is a dual cut. Move the
                    // left blade through an independent mirrored arc and
                    // meet the authored right-hand contact together.
                    let relaxed = [-0.44, 0.07, 1.01];
                    let coil = [-0.58, -0.12, 1.27];
                    let cross = [-0.12, 0.58, 1.26];
                    let finish = [-0.48, 0.24, 1.48];
                    let mark = dungeon_core::red_moon_floor::CRESCENT_CONTACT;
                    p.free = if action == 34 {
                        blend(relaxed, coil, smooth(phase / 0.8))
                    } else if phase < mark {
                        blend(coil, cross, smooth(phase / mark))
                    } else {
                        blend(
                            blend(cross, finish, smooth((phase - mark) / 0.18)),
                            relaxed,
                            smooth((phase - 0.8) / 0.2),
                        )
                    };
                }
                if !dungeon_core::red_moon_floor::leads_with_katana(*boss_phase, action) {
                    let w = if matches!(action, 10 | 18 | 45 | 55) {
                        smooth(phase * 3.)
                    } else {
                        smooth((1. - phase) * 4.)
                    };
                    p.free = blend(p.free, [-p.hand[0], p.hand[1], p.hand[2]], w);
                    p.hand = blend(p.hand, [0.46, 0.09, 1.12], w);
                }
            }
        }
    }
    // Ballistic ascent and descent about the wind/strike boundary.
    let lift = match action {
        45 => 1. - ((1. - phase.clamp(0.5, 1.)) * 2.).powi(2),
        46 => {
            1. - (phase / dungeon_core::red_moon_floor::FALL_CONTACT)
                .clamp(0., 1.)
                .powi(2)
        }
        _ => 0.,
    };
    let root = Frame::translation(add(position, mul(Z, 0.92 * lift)))
        .then_local(Frame::z(yaw - FRAC_PI_2))
        .scaled(SCALE);
    let mut joints = [root; 10];
    let hip = [0., 0., 0.82];
    let turn = if matches!(action, 18 | 19) {
        p.spine[0]
    } else {
        0.
    };
    let hip_pose = Frame::z(turn)
        .then_local(Frame::y(p.roll))
        .pivot(hip, sub(hip, mul(Z, p.drop)));
    let spine = hip_pose.then_local(
        Frame::z(p.spine[0] - turn)
            .then_local(Frame::x(-p.spine[1]))
            .then_local(Frame::y(p.spine[2]))
            .pivot(hip, hip),
    );
    joints[8] = root.then_local(spine);
    let neck = [0., 0., 1.43];
    joints[1] = joints[8].then_local(
        Frame::y(-p.roll * 0.76)
            .then_local(Frame::x(p.nod))
            .then_local(Frame::z(-0.74 * (p.spine[0] - turn)))
            .pivot(neck, neck),
    );
    for (i, s) in [1., -1.].into_iter().enumerate() {
        let hinge = [s * 0.107, 0., 0.82];
        // Keep the sole on the ash as the hips lower. The swing foot
        // lifts on the return stroke, not while taking the body weight.
        let mut leg = hip_pose
            .then_local(Frame::x(s * p.stride))
            .then_local(Frame::y(-s * (0.1 + p.drop * 0.75) - p.roll));
        let lift = if (2..=4).contains(&action) || walking_mask > 0. {
            (s * (time * 11.).cos()).max(0.)
                * 0.11
                * if (2..=4).contains(&action) {
                    1.
                } else {
                    walking_mask
                }
        } else {
            0.
        };
        let heel = leg.point(hinge);
        let foot_depth = 0.09 * leg.0[2].abs() + (-0.184 * leg.1[2]).max(0.115 * leg.1[2]);
        leg.2[2] = (heel[2] - foot_depth - lift) / hinge[2];
        joints[6 + i] = root.then_local(leg.pivot(hinge, heel));
    }
    let palm = arm(&mut joints, 0, p.hand);
    let mut blade = Frame::z(-p.angles[0])
        .then_local(Frame::x(p.angles[1]))
        .then_local(Frame::y(p.angles[2]));
    // Stop the steel at the floor through the follow-through and kneel.
    // Work in the torso frame, keeping both hands on the adjusted hilt.
    let up = [spine.0[2], spine.1[2], spine.2[2]];
    let dz = dot(blade.1, up);
    let limit = (0.115 - spine.point(palm)[2]) / 1.62;
    if dz < limit {
        let horizontal = unit(sub(blade.1, mul(up, dz)));
        let corrected = add(mul(horizontal, (1. - limit * limit).sqrt()), mul(up, limit));
        blade = Frame::align(blade.1, corrected).then_local(blade);
    }
    let left = arm(
        &mut joints,
        1,
        blend(p.free, sub(palm, mul(blade.1, 0.145)), p.support),
    );
    joints[9] = joints[8]
        .then_local(Frame::translation(palm))
        .then_local(blade);
    if let (Some((boss_phase, _, weapons)), Some(stage)) = (combat, stage) {
        let [x, y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
        let planted = Frame::translation([x, y, 1.62 * SCALE + 0.025])
            .then_local(Frame::x(-FRAC_PI_2))
            .scaled(SCALE);
        let heavy =
            boss_phase >= 3 && !dungeon_core::red_moon_floor::leads_with_katana(boss_phase, action);
        let transfer = if !heavy {
            0.
        } else if matches!(action, 10 | 18 | 45 | 55) {
            smooth(phase * 3.)
        } else {
            smooth((1. - phase) * 4.)
        };
        let left_sword = joints[8]
            .then_local(Frame::translation(left))
            .then_local(Frame::z(p.angles[0] * mix(0.64, 1., transfer)))
            .then_local(Frame::x(mix(
                (0.25 + 0.50 * p.angles[1]).clamp(-0.25, 0.85),
                p.angles[1].clamp(-0.3, 1.65),
                transfer,
            )));
        joints[9] = frame_between(
            frame_between(joints[9], planted, stage.greatsword_to_altar),
            left_sword,
            stage.greatsword_to_left,
        );
        let scabbard = joints[8].then_local(scabbard_local);
        let withdrawn = scabbard.then_local(Frame::translation([
            0.,
            -DRAW_LENGTH * stage.katana_draw,
            0.,
        ]));
        let grip = joints[8]
            .then_local(Frame::translation(palm))
            .then_local(frame_between(
                blade,
                Frame::z(-1.34).then_local(Frame::x(0.38)),
                transfer,
            ));
        let turn = smooth((stage.katana_draw - 0.54) / 0.46);
        let mut katana = frame_between(withdrawn, grip, turn);
        if boss_phase <= 1 || stage.katana_draw == 0. {
            // The scabbard covers the blade; the original hilt is still visible.
            katana = scabbard;
        }
        katana.write(&mut weapons[..16]);
        scabbard.write(&mut weapons[16..]);
    }
    if action == 40 {
        // The sword has been put away. All sword-only triangles collapse,
        // while the independently skinned paws and armor stay intact.
        joints[9] = joints[9].scaled(0.);
    }
    for (matrix, chunk) in joints.into_iter().zip(out.chunks_exact_mut(16)) {
        matrix.write(chunk);
    }
    true
}

/// Town idle pose; face the open plaza to the north.
pub fn write_free_dzek(position: V, time: f32, out: &mut [f32]) -> bool {
    write_palette(position, -FRAC_PI_2, 40, 0., time, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(p: &[f32], joint: usize, point: V) -> V {
        let m = &p[joint * 16..];
        std::array::from_fn(|i| {
            m[12 + i] + point[0] * m[i] + point[1] * m[4 + i] + point[2] * m[8 + i]
        })
    }

    #[test]
    fn combat_weapon_mounts_follow_the_three_saved_phases() {
        let mut p = [0.; PALETTE_FLOATS];
        let mut w = [0.; WEAPON_PALETTE_FLOATS];
        let mut sample = |phase, action, t, x| {
            assert!(write_combat_palette(
                CombatPose {
                    position: [x, 12., 0.],
                    yaw: 0.7,
                    action,
                    progress: t,
                    time: 10.,
                    phase,
                    stage_progress: t,
                },
                &mut p,
                &mut w
            ));
            assert!(p.iter().chain(w.iter()).all(|x| x.is_finite()));
            (
                world(&p, 9, [0.; 3]),
                [w[12], w[13], w[14]],
                [w[28], w[29], w[30]],
            )
        };
        let (first, katana, scabbard) = sample(1, 8, 0., 10.);
        assert_eq!(katana, scabbard);
        assert!((first[0] - 10.).abs() < 1.);
        let (planted, katana, scabbard) = sample(2, 8, 0., 12.);
        let [x, y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
        assert_eq!([planted[0], planted[1]], [x, y]);
        assert_ne!(katana, scabbard);
        assert_eq!(sample(2, 8, 0.5, 26.).0, planted);
        let (second, katana, scabbard) = sample(3, 9, 0.4, 25.);
        assert!((second[0] - 25.).abs() < 1.);
        assert_ne!(katana, scabbard);
        assert!(len(sub(second, katana)) > 0.1);
        assert_eq!(sample(3, 57, 0.4, 24.).0, planted);
    }

    #[test]
    fn dual_crescent_moves_both_authored_blades_and_preserves_the_handoff_boundary() {
        let sample = |phase, action, progress| {
            let mut p = [0.; PALETTE_FLOATS];
            let mut w = [0.; WEAPON_PALETTE_FLOATS];
            assert!(write_combat_palette(
                CombatPose {
                    position: [15., 15., 0.],
                    yaw: 0.2,
                    action,
                    progress,
                    time: 1.,
                    phase,
                    stage_progress: progress,
                },
                &mut p,
                &mut w
            ));
            (world(&p, 9, [0., 0., 0.]), world(&w, 0, [0., 0., 0.]))
        };
        let wound = sample(3, 34, 1.);
        let start = sample(3, 35, 0.);
        assert!(len(sub(wound.0, start.0)) < 0.02);
        assert!(len(sub(wound.1, start.1)) < 0.02);
        let contact = sample(3, 35, dungeon_core::red_moon_floor::CRESCENT_CONTACT);
        assert!(len(sub(contact.0, start.0)) > 0.12);
        assert!(len(sub(contact.1, start.1)) > 0.12);
    }

    #[test]
    fn boss_uses_original_textured_katana_and_separate_scabbard_mesh() {
        let blade = weapon_vertices(0).unwrap();
        let sheath = weapon_vertices(1).unwrap();
        let tip = |v: &[f32]| {
            v.chunks_exact(STRIDE)
                .filter(|v| v[3] == 9.)
                .map(|v| v[1])
                .fold(0f32, f32::max)
        };
        assert!((tip(blade) - tip(vertices())).abs() < 0.001);
        assert!(tip(sheath) > tip(blade));
        assert_eq!(blade.len(), 1728 * 3 * STRIDE);
        assert!(blade
            .chunks_exact(STRIDE)
            .all(|v| v[3] == 9. && (0.0..=1.0).contains(&v[6])));
        assert!(!sheath.is_empty() && sheath.len() % (3 * STRIDE) == 0);
        assert!(sheath.chunks_exact(STRIDE).all(|v| v[6] == -3.));
        assert!(weapon_vertices(2).is_none());
    }

    #[test]
    fn free_knight_idle_has_no_sword_and_keeps_animated_body() {
        let mut a = [0.; PALETTE_FLOATS];
        let mut b = a;
        assert!(write_free_dzek([15.5, 15.5, 0.], 0., &mut a));
        assert!(write_free_dzek([15.5, 15.5, 0.], 1., &mut b));
        assert_ne!(a, b);
        assert!(a.iter().chain(b.iter()).all(|v| v.is_finite()));
        assert_eq!(world(&a, 9, [0., 0., 0.]), world(&a, 9, [0., 1.59, 0.]));
        assert!(world(&a, 1, [0., 0., 1.59])[2] > 1.0);
        assert!(!write_free_dzek([f32::NAN, 0., 0.], 1., &mut a));
    }

    #[test]
    fn complete_static_body_and_blade_use_separate_atlases() {
        let v = vertices();
        assert!(v.len() > 31506 * STRIDE && v.len() < 35000 * STRIDE);
        let (model, plates) = v.split_at(31506 * STRIDE);
        let (body, sword) = model.split_at(7318 * 3 * STRIDE);
        assert!(plates
            .chunks_exact(STRIDE)
            .all(|x| x[6] == -3. && x[3] == x[4]));
        assert!(body.chunks_exact(STRIDE).all(|x| x[6] <= -1.));
        assert!(sword.chunks_exact(STRIDE).all(|x| x[3] == 9. && x[6] >= 0.));
        for x in v.chunks_exact(STRIDE) {
            assert!(x.iter().all(|f| f.is_finite()));
            assert!(x[3..5]
                .iter()
                .all(|j| (0.0..10.0).contains(j) && j.fract() == 0.));
            assert!((0.0..=1.0).contains(&x[5]));
        }
        // The tips of the claws sit slightly below the wrists in the
        // export. Never bind them to the torso or the long coat below.
        for v in body.chunks_exact(STRIDE).filter(|v| v[0].abs() > 0.54) {
            if v[2] > 0.8 {
                assert!(matches!(v[4] as usize, 4 | 5) && v[5] == 1.);
            } else {
                assert_eq!(v[3], 8.);
            }
        }
        assert!(std::ptr::eq(v, vertices()));
    }

    #[test]
    fn blade_grip_tracks_palm_and_root_stays_on_floor() {
        let pos = [12., 15., 0.25];
        let mut p = [0.; PALETTE_FLOATS + 2];
        for action in 0..=57 {
            for step in 0..=64 {
                let phase = step as f32 / 64.;
                assert!(write_palette(pos, 1.65, action, phase, phase * 3., &mut p));
                assert!(p.iter().all(|x| x.is_finite()));
                if (action == 45 && phase > 0.5) || (action == 46 && phase < 0.5) {
                    assert_eq!(&p[12..14], &pos[..2]);
                    assert!(p[14] > pos[2] && p[14] <= pos[2] + 0.921);
                } else {
                    assert_eq!(&p[12..15], &pos);
                }
                assert_eq!(&p[PALETTE_FLOATS..], &[0., 0.]);
                let tip = world(&p, 9, [0., 1.59, 0.]);
                assert!(tip[2] > pos[2], "floor clip at {action} {phase}");
                let hand = world(&p, 4, [0.617, 0.033, 0.97]);
                let hilt = world(&p, 9, [0.; 3]);
                assert!(len(sub(hand, hilt)) < 0.0001);
            }
        }
        let copy = p;
        assert!(!write_palette(pos, f32::NAN, 1, 0., 0., &mut p));
        assert!(!write_palette(pos, 0., 1, 0., 0., &mut p[..150]));
        assert_eq!(copy, p);
    }

    #[test]
    fn ritual_and_spell_keys_join_at_their_boundaries() {
        let mut p = [0.; PALETTE_FLOATS];
        for (a, b) in [
            (20, 21),
            (21, 22),
            (22, 0),
            (23, 24),
            (25, 26),
            (27, 28),
            (29, 30),
            (31, 0),
            (32, 33),
            (34, 35),
            (33, 0),
            (35, 0),
            (36, 37),
            (37, 38),
            (37, 39),
            (43, 44),
            (44, 0),
            (45, 46),
            (46, 0),
            (47, 48),
            (48, 49),
            (49, 0),
            (50, 51),
            (51, 0),
            (53, 54),
            (54, 0),
            (55, 56),
            (56, 0),
            (57, 0),
        ] {
            assert!(write_palette([0.; 3], 0., a, 1., 1., &mut p));
            let end = p;
            assert!(write_palette([0.; 3], 0., b, 0., 1., &mut p));
            assert!(
                p.iter().zip(end).all(|(v, u)| (v - u).abs() < 1e-5),
                "{a} -> {b}"
            );
        }
        assert!(write_palette([0.; 3], 0., 20, 1., 1., &mut p));
        let emitter = world(&p, 5, [-0.617, 0.033, 0.97]);
        let brow = world(&p, 1, [0., 0.08, 1.59]);
        assert!(emitter[2] > brow[2]);
        assert!(!write_palette([0.; 3], 0., 58, 0., 1., &mut p));
    }

    #[test]
    fn each_new_silhouette_is_distinct_and_the_edge_clears_the_caster() {
        let mut poses = Vec::new();
        let mut p = [0.; PALETTE_FLOATS];
        for action in 20..=35 {
            for step in 0..=64 {
                assert!(write_palette(
                    [0.; 3],
                    0.,
                    action,
                    step as f32 / 64.,
                    1.,
                    &mut p
                ));
                let hilt = world(&p, 9, [0.; 3]);
                let blade = sub(world(&p, 9, [0., 1.59, 0.]), hilt);
                let palm = world(&p, 5, [-0.617, 0.033, 0.97]);
                let face = world(&p, 1, [0., 0.066, 1.56]);
                for point in [palm, face, world(&p, 8, [0., 0.1, 1.2])] {
                    let offset = sub(point, hilt);
                    let along = (dot(offset, blade) / dot(blade, blade)).clamp(0., 1.);
                    assert!(
                        len(sub(offset, mul(blade, along))) > 0.18,
                        "clip {action}, step {step}"
                    );
                }
                if step == 32 {
                    let silhouette = [palm, hilt, blade, face];
                    for old in &poses {
                        assert!(
                            silhouette
                                .iter()
                                .zip(*old)
                                .any(|(&a, b)| len(sub(a, b)) > 0.05),
                            "duplicate pose {action}"
                        );
                    }
                    poses.push(silhouette);
                }
            }
        }
    }

    #[test]
    fn windup_end_matches_strike_start_and_edge_reaches_forward() {
        let mut p = [0.; PALETTE_FLOATS];
        for (action, contact) in [
            (9, 0.36),
            (11, 0.45),
            (13, 0.78),
            (19, 0.50),
            (28, 0.38),
            (30, 0.74),
            (35, dungeon_core::red_moon_floor::CRESCENT_CONTACT),
        ] {
            assert!(write_palette([0.; 3], 0., action - 1, 1., 0., &mut p));
            let end = p;
            assert!(write_palette([0.; 3], 0., action, 0., 0., &mut p));
            assert!(p.iter().zip(end).all(|(x, y)| (x - y).abs() < 0.00001));
            assert!(write_palette([0.; 3], 0., action, contact, 0., &mut p));
            let tip = world(&p, 9, [0., 1.59, 0.]);
            assert!(tip[0] > 1.5 && tip[2] > 0.1, "{action} {tip:?}");
        }
    }
}
