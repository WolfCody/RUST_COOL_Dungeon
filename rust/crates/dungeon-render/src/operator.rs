// SPDX-License-Identifier: GPL-3.0-or-later
//! Field unit. Local coordinates in centimetres, facing -Y, feet at Z=0.
//! Built once at inspection entry and uploaded as a single unindexed VBO.
//! The two spare UV channels are tail weight and emissive mask.
type P = [f32; 3];
type Ink = u32;
const BLACK: Ink = 0x0b0910;
const STRAP: Ink = 0x29242a;
const STEEL: Ink = 0x918889;
const BONE: Ink = 0xede0ce;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Species {
    Bear = 1,
    Fox,
    Lynx,
    Owl,
    Panther,
    Arctic,
    Wolf,
}
use Species::*;

pub struct Coat {
    pub fur: Ink,
    pub trim: Ink,
    pub cloth: Ink,
    pub eye: Ink,
    pub plate: Ink,
}

impl Species {
    pub fn from_id(id: i32) -> Option<Self> {
        [Bear, Fox, Lynx, Owl, Panther, Arctic, Wolf]
            .get(id.checked_sub(1)? as usize)
            .copied()
    }

    pub fn coat(self) -> Coat {
        let (fur, trim, cloth, eye, plate) = match self {
            Bear => (0x633c2c, 0xb47b58, 0x843e28, 0xff9926, 0x655752),
            Fox => (0xc84b27, 0xffd7b4, 0x9c2620, 0x32fbff, 0x593e38),
            Lynx => (0x856144, 0xd4bda0, 0x676331, 0xbafe4a, 0x484533),
            Owl => (0xdacfd2, 0xfff5ef, 0x485773, 0xffc82d, 0x625746),
            Panther => (0x24212c, 0x423643, 0xb01822, 0xff3621, 0x372c39),
            Arctic => (0xd7c7c2, 0xfff0e4, 0x484852, 0x59ffce, 0x746b5d),
            Wolf => (0x19191f, 0x30303b, 0x860f26, 0xff0914, 0x30292e),
        };
        Coat {
            fur,
            trim,
            cloth,
            eye,
            plate,
        }
    }
}

struct Mesh(Vec<f32>);
fn dim(c: Ink) -> Ink {
    ((c & 0xfcfcfc) >> 2) * 3
}

impl Mesh {
    fn tri(&mut self, a: P, b: P, c: P, ink: Ink) {
        let u: P = std::array::from_fn(|i| b[i] - a[i]);
        let v: P = std::array::from_fn(|i| c[i] - a[i]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
        if l < 1e-5 {
            return;
        }
        let rgb = [16, 8, 0].map(|i| ((ink >> i) & 255) as f32 / 255.);
        for p in [a, b, c] {
            self.0.extend(p.map(|x| x * 0.01));
            self.0.extend(n.map(|x| x / l));
            self.0
                .extend([((p[1] - 21.) / 43.).clamp(0., 1.), (ink >> 24) as f32]);
            self.0.extend(rgb);
            self.0.push(1.);
        }
    }

    // Successive elliptical sections [x,y,z,rx,ry]. A four-sided section
    // rotated 45 degrees gives the hard planes of belts, plates and radios.
    fn hull(&mut self, ink: Ink, n: usize, rings: &[[f32; 5]]) {
        for i in 0..n {
            let point = |r: [f32; 5], j: usize| {
                let (s, c) = ((j as f32 + 0.5) * std::f32::consts::TAU / n as f32).sin_cos();
                [r[0] + r[3] * c, r[1] + r[4] * s, r[2]]
            };
            for r in rings.windows(2) {
                let (a, b, c, d) = (
                    point(r[0], i),
                    point(r[0], i + 1),
                    point(r[1], i + 1),
                    point(r[1], i),
                );
                self.tri(a, b, c, ink);
                self.tri(a, c, d, ink);
            }
            for k in [0, rings.len() - 1] {
                let r = rings[k];
                let (a, b) = (point(r, i), point(r, i + 1));
                let center = [r[0], r[1], r[2]];
                if k == 0 {
                    self.tri(center, b, a, ink)
                } else {
                    self.tri(center, a, b, ink)
                }
            }
        }
    }

    fn block(&mut self, ink: Ink, [x, y, z]: P, [w, d, h]: P) {
        self.hull(
            ink,
            4,
            &[
                [
                    x,
                    y,
                    z - h,
                    w * std::f32::consts::SQRT_2,
                    d * std::f32::consts::SQRT_2,
                ],
                [
                    x,
                    y,
                    z + h,
                    w * std::f32::consts::SQRT_2,
                    d * std::f32::consts::SQRT_2,
                ],
            ],
        );
    }
    fn gem(&mut self, ink: Ink, [x, y, z]: P, [w, d, h]: P) {
        self.hull(
            ink,
            10,
            &[
                [x, y, z - h, w * 0.45, d * 0.45],
                [x, y, z - h * 0.33, w, d],
                [x, y, z + h * 0.37, w, d],
                [x, y, z + h, w * 0.53, d * 0.53],
            ],
        );
    }
    fn tuft(&mut self, ink: Ink, [x, y, z]: P, [w, d]: [f32; 2], [a, b, c]: P) {
        let base = [x, y, z, w, d];
        let tip = [a, b, c, 0., 0.];
        if c > z {
            self.hull(ink, 5, &[base, tip])
        } else {
            self.hull(ink, 5, &[tip, base])
        }
    }

    // Tapered, sloping ribbon across the face or chest.
    fn slash(&mut self, ink: Ink, [x, y, z]: P, [u, v, w]: P, h: f32) {
        let a = [x, y, z - h * 0.4];
        let b = [u, v, w - h];
        let c = [u, v, w + h];
        let d = [x, y, z + h * 0.4];
        self.tri(a, b, c, ink);
        self.tri(a, c, d, ink);
    }
}

impl Mesh {
    fn head(&mut self, kind: Species) {
        let Coat {
            fur,
            trim,
            cloth,
            eye,
            ..
        } = kind.coat();
        let glow = eye | 0x1000000;
        let wide = match kind {
            Bear => 19.,
            Owl => 18.,
            Panther => 14.,
            _ => 15.,
        };
        if matches!(kind, Arctic | Fox) {
            self.gem(cloth, [0., 4., 165.], [19., 16., 20.]);
        }
        self.hull(
            fur,
            12,
            &[
                [0., -5., 150., 7., 8.],
                [0., -4., 158., wide, 13.],
                [0., -3., 170., wide, 15.],
                [0., -1., 179., wide * 0.8, 12.],
                [0., 1., 183., 7., 7.],
            ],
        );
        for s in [-1., 1.] {
            if kind == Bear {
                self.gem(fur, [s * 14., 1., 179.], [6., 4., 6.]);
                self.gem(dim(fur), [s * 14., -2., 179.], [4., 2., 4.]);
            } else if kind != Owl {
                let h = match kind {
                    Panther => 184.,
                    Fox => 201.,
                    _ => 196.,
                };
                let x = if kind == Panther { 17. } else { 15. };
                self.tuft(fur, [s * 10., 0., 174.], [9., 7.], [s * x, 4., h]);
                self.tri(
                    [s * 5., -6., 176.],
                    [s * 16., -5., 175.],
                    [s * x, 1., h - 4.],
                    dim(trim),
                );
                self.tuft(trim, [s * 10., -5., 175.], [4., 2.], [s * 14., -4., 181.]);
                if kind == Lynx {
                    self.tuft(BLACK, [s * 14., 2., 190.], [3., 3.], [s * 17., 5., 204.]);
                }
            }
            // Layered ruff with a swept outline below the ears.
            for i in 0..5 {
                let t = i as f32;
                let feather = kind == Owl;
                let color = if feather && i % 2 == 0 {
                    trim
                } else if i == 3 {
                    dim(fur)
                } else {
                    fur
                };
                self.tuft(
                    color,
                    [s * (wide - 5.), -4. + 1.8 * t, 174. - 4. * t],
                    [6.8, 8.],
                    [
                        s * (wide + 4. + (i % 2) as f32 * 3.),
                        4. + t * 2.,
                        171. - 6. * t,
                    ],
                );
                if matches!(kind, Owl | Lynx) {
                    self.tuft(
                        STRAP,
                        [s * (wide - 2.), -10. + t, 175. - 3. * t],
                        [1.6, 2.],
                        [s * (wide + 1.), -9. + t, 173. - 3. * t],
                    );
                }
            }
            if kind == Owl {
                self.gem(trim, [s * 7., -13., 165.], [9., 6., 12.]);
            }
            let y = if kind == Owl { -20. } else { -18. };
            self.slash(BLACK, [s * 1.1, y, 164.], [s * 12., y + 2., 168.], 4.);
            self.slash(
                glow,
                [s * 2., y - 0.3, 164.],
                [s * 10.5, y + 1., 167.],
                2.45,
            );
            self.slash(
                BLACK,
                [s * 6., y - 0.6, 165.],
                [s * 7.1, y - 0.5, 166.],
                1.75,
            );
            self.slash(
                if kind == Owl { fur } else { dim(fur) },
                [s * 0.5, y - 0.9, 166.],
                [s * 15., y + 2., 173.],
                2.6,
            );
            if kind != Owl {
                self.tuft(fur, [s * 6., -11., 177.], [6., 5.], [s * 18., -14., 169.]);
            }
        }
        if kind == Owl {
            self.tuft(STRAP, [0., -19., 164.], [4., 6.], [0., -25., 155.]);
            for i in -3..=3 {
                let x = i as f32 * 4.;
                self.tuft(
                    STRAP,
                    [x, -13., 177.],
                    [1.6, 1.5],
                    [x * 1.1, -18., 173. + x.abs() * 0.2],
                );
            }
        } else if kind == Lynx {
            self.hull(
                cloth,
                10,
                &[[0., -2., 145., 22., 20.], [0., -4., 161., 17., 17.]],
            );
            self.slash(dim(cloth), [-11., -19., 160.], [10., -24., 149.], 2.);
            for i in [-1., 0., 1.] {
                let x = i * 9.;
                self.block(STRAP, [x, -15., 178. - i.abs() * 2.], [4.4, 6., 4.4]);
                self.gem(BLACK, [x, -21., 178. - i.abs() * 2.], [4.3, 2., 4.3]);
                self.gem(glow, [x, -23., 178. - i.abs() * 2.], [3., 1., 3.]);
            }
        } else {
            let dog = matches!(kind, Wolf | Arctic | Fox);
            let length = if dog {
                27.
            } else if kind == Bear {
                25.
            } else {
                21.
            };
            let w = if kind == Bear { 10. } else { 7.5 };
            self.hull(
                trim,
                10,
                &[
                    [0., -15., 151., w * 0.6, 5.],
                    [0., -16., 156., w, length - 15.],
                    [0., -15., 161., w, length - 14.],
                    [0., -15., 164., w * 0.55, 4.],
                ],
            );
            self.tuft(
                BLACK,
                [0., -length, 162.],
                [4.4, 2.6],
                [0., -length - 1., 158.],
            );
            self.slash(
                BLACK,
                [-5., -length - 1., 156.],
                [5., -length - 1., 157.],
                0.55,
            );
            self.tuft(
                BONE,
                [3.8, -length - 0.6, 157.],
                [1.2, 0.7],
                [4., -length, 154.],
            );
            if kind == Wolf || kind == Fox || kind == Arctic {
                for i in 0..4 {
                    let x = 6. - i as f32 * 4.;
                    self.tuft(
                        if i % 2 == 0 { fur } else { dim(fur) },
                        [x, -9., 181. - i as f32],
                        [6.5, 7.],
                        [
                            x - 5. - i as f32 * 1.5,
                            -20.,
                            if i == 1 { 164. } else { 170. - i as f32 },
                        ],
                    );
                }
            }
            if kind == Wolf {
                self.tuft(fur, [1., -1., 178.], [11., 10.], [-10., -7., 189.]);
                self.tuft(dim(fur), [-4., -8., 179.], [9., 9.], [-22., -16., 173.]);
                self.tuft(fur, [3., -13., 180.], [7., 6.], [1., -21., 163.]);
                for s in [-1., 1.] {
                    for i in 0..4 {
                        let t = i as f32;
                        self.tuft(
                            if i % 2 == 0 { fur } else { dim(fur) },
                            [s * 12., -4. + t, 171. - t * 4.],
                            [5., 8.],
                            [s * (23. - t), -6. + t * 3., 168. - t * 8.],
                        );
                    }
                }
            }
            if kind == Bear || kind == Arctic {
                self.slash(0x9b5043, [11., -15., 175.], [6., -19., 160.], 0.65);
            }
        }
        if kind == Fox {
            for s in [-1., 1.] {
                self.block(STRAP, [s * 17., -2., 166.], [3., 6., 8.]);
                self.block(STEEL, [s * 20., -2., 166.], [1., 4., 5.]);
                self.gem(STRAP, [s * 8., -21., 144.], [6., 5., 6.]);
                self.gem(STEEL, [s * 8., -25., 144.], [4., 2., 4.]);
                self.gem(BLACK, [s * 8., -27., 144.], [3., 1., 3.]);
            }
            self.block(STRAP, [0., -21., 146.], [5., 4., 4.]);
        }
    }

    fn mantle(&mut self, kind: Species) {
        let Coat {
            cloth, trim, fur, ..
        } = kind.coat();
        self.hull(
            cloth,
            12,
            &[
                [0., 0., 137., 23., 18.],
                [0., -1., 144., 27., 22.],
                [0., 1., 153., 19., 17.],
            ],
        );
        self.tuft(
            dim(cloth),
            [0., -14., 148.],
            [20., 10.],
            [6., -20., if kind == Lynx { 116. } else { 132. }],
        );
        self.slash(cloth, [-18., -18., 147.], [9., -24., 137.], 2.4);
        if matches!(kind, Panther | Wolf | Fox) {
            for s in [-1., 1.] {
                self.tuft(
                    cloth,
                    [-9., 14., 149.],
                    [11., 7.],
                    [-40. + s * 10., 33., 103. + s * 16.],
                );
            }
        }
        if matches!(kind, Owl | Lynx | Bear | Wolf) {
            for s in [-1., 1.] {
                for i in 0..8 {
                    let t = i as f32;
                    let c = if i % 3 == 1 && kind != Wolf {
                        trim
                    } else {
                        fur
                    };
                    self.tuft(
                        c,
                        [s * (12. + t * 2.2), -7. + 2.7 * t, 147. - 0.7 * t],
                        [7., 9.],
                        [
                            s * (25. + 2.7 * t),
                            t * 3.,
                            if kind == Owl { 104. - 3. * t } else { 133. - t },
                        ],
                    );
                }
            }
        }
    }
}

impl Mesh {
    fn gear(&mut self, kind: Species) {
        let Coat {
            plate, cloth, eye, ..
        } = kind.coat();
        let shoulder = match kind {
            Bear => 32.,
            Wolf => 27.,
            Fox | Panther => 22.,
            _ => 25.,
        };
        self.hull(
            STRAP,
            10,
            &[
                [0., 1., 78., 18., 14.],
                [0., 1., 101., 17., 13.],
                [0., 0., 131., shoulder + 2., 16.],
                [0., 0., 145., shoulder - 3., 12.],
            ],
        );
        self.block(plate, [0., 14., 118.], [17., 7., 21.]);
        self.block(dim(plate), [0., 22., 118.], [14., 2., 16.]);
        self.hull(
            plate,
            8,
            &[
                [0., -7., 99., 18., 11.],
                [0., -6., 128., shoulder, 15.],
                [0., -5., 139., 19., 12.],
            ],
        );
        for s in [-1., 1.] {
            self.hull(
                STRAP,
                4,
                &[
                    [s * 12., -16., 112., 5., 4.],
                    [s * 14., -17., 133., 5., 4.],
                    [s * 18., -5., 144., 5., 6.],
                ],
            );
            self.block(STEEL, [s * 14., -20., 129.], [3.8, 1., 2.]);
            self.block(BLACK, [s * 14., -21., 129.], [2.7, 1., 1.]);
            self.block(STRAP, [s * 9., 21., 117.], [2., 3.5, 21.]);
            self.block(plate, [s * 19., -4., 92.], [4., 7., 7.]);
            self.block(STRAP, [s * 19., -5., 95.], [4.5, 7.5, 2.]);
        }
        self.hull(
            BLACK,
            10,
            &[[0., 0., 89., 21., 16.], [0., 0., 97., 21., 16.]],
        );
        self.block(STEEL, [0., -16., 93.], [5., 2., 3.]);
        self.block(STRAP, [0., -18., 93.], [3.5, 1., 1.8]);
        for x in [-12., -4., 4., 12.] {
            self.block(STRAP, [x, -17., 109.], [3.8, 4., 8.]);
            self.block(plate, [x, -21., 112.], [3.6, 1., 4.]);
            self.block(STEEL, [x, -22., 110.], [0.7, 0.6, 0.7]);
        }
        // Unit-specific chest and back equipment.
        match kind {
            Bear => {
                self.slash(cloth, [-16., -23., 136.], [18., -24., 112.], 6.);
                for i in 0..5 {
                    self.block(
                        0xba8853,
                        [6. + i as f32 * 3., -25., 125. - i as f32 * 3.],
                        [1.3, 2., 4.],
                    );
                }
            }
            Panther => {
                self.hull(
                    BLACK,
                    6,
                    &[[-26., 21., 58., 3., 3.], [22., 21., 151., 4., 4.]],
                );
                self.block(STEEL, [22., 21., 151.], [6., 5., 1.]);
                self.hull(
                    cloth,
                    6,
                    &[[22., 21., 152., 2., 2.], [34., 21., 172., 2., 2.]],
                );
            }
            Arctic => {
                for size in [[5., 1., 1.6], [1.6, 1., 5.]] {
                    self.block(BONE, [-8., 25., 118.], size);
                }
                self.block(BLACK, [0., -20., 114.], [9., 2., 6.]);
                for p in [
                    [-8., 0.],
                    [-4., 0.],
                    [-2., 3.],
                    [1., -4.],
                    [3., 0.],
                    [8., 0.],
                ]
                .windows(2)
                {
                    self.slash(
                        eye | 0x1000000,
                        [p[0][0], -23., 114. + p[0][1]],
                        [p[1][0], -23., 114. + p[1][1]],
                        1.,
                    );
                }
            }
            Wolf => {}
            _ => {
                self.block(STRAP, [18., 12., 140.], [4., 4., 9.]);
                self.block(BLACK, [19., 12., 158.], [0.6, 0.6, 13.]);
                self.block(eye | 0x1000000, [22., 11., 145.], [0.6, 1., 1.]);
            }
        }

        // Centre the recording lens on the sternum. Keep the medic's
        // heart trace and the breacher's shell carrier clear of the mount.
        let z = LENS_HEIGHT * 100.;
        self.block(STRAP, [0., -21., z], [6., 3., 5.]);
        self.block(BLACK, [0., -24., z], [5., 1., 4.]);
        self.gem(STEEL, [0., -25., z], [3., 0.8, 3.]);
        self.gem(BLACK, [0., -26., z], [2.4, 0.6, 2.4]);
        self.gem(
            eye | 0x1000000,
            [0., -LENS_FRONT * 100., z],
            [1.25, 0.4, 1.25],
        );
        for s in [-1., 1.] {
            let x = shoulder * s;
            let r = match kind {
                Bear => 12.,
                Wolf => 10.,
                _ => 8.,
            };
            // Relaxed elbows, offset wrists and individual knuckles.
            self.hull(
                dim(plate),
                8,
                &[
                    [x + s * 9., -3., 99., r - 1., r],
                    [x + s * 4., 1., 122., r, r + 1.],
                    [x, 0., 138., r, r],
                ],
            );
            self.gem(plate, [x, 0., 133.], [r + 1., r + 3., r + 1.]);
            if kind == Bear {
                for i in 0..3 {
                    self.gem(
                        if i == 0 { STEEL } else { plate },
                        [x + s * i as f32, 1., 135. - 6. * i as f32],
                        [16., 17., 8.],
                    );
                }
            } else {
                self.block(cloth, [x, -r - 2., 133.], [4., 1., 2.]);
            }
            let hand = x + 6. * s;
            self.hull(
                kind.coat().fur,
                8,
                &[
                    [hand, -14., 80., 6., 6.],
                    [x + s * 10., -6., 100., r, r + 1.],
                    [x + s * 9., -3., 109., r - 1., r],
                ],
            );
            self.hull(
                plate,
                8,
                &[
                    [hand, -13., 83., 7., 7.],
                    [x + s * 10., -9., 97., r + 1., r + 2.],
                ],
            );
            self.gem(cloth, [hand, -12., 85.], [8., 8., 3.]);
            self.gem(STRAP, [hand, -15., 77.], [6., 7., 7.]);
            for j in -1..=1 {
                let y = -15. + j as f32 * 4.;
                self.gem(dim(plate), [hand + s * 1.5, y, 72.], [4., 2.5, 5.]);
                self.tuft(BLACK, [hand, y, 70.], [3., 2.], [hand - 2. * s, y, 65.]);
            }
            self.gem(plate, [hand - 2. * s, -21., 77.], [3., 3., 5.]);

            let foot = 17. * s;
            let y = 4. * s;
            self.hull(
                dim(plate),
                9,
                &[
                    [foot, y, 12., 7., 8.],
                    [foot, y + 3., 31., 8., 10.],
                    [foot, y - 3., 51., 9., 9.],
                    [s * 12., y, 75., 12., 12.],
                    [s * 10., 0., 89., 11., 12.],
                ],
            );
            self.gem(plate, [foot, y - 10., 49.], [8., 6., 10.]);
            self.block(STRAP, [foot, y - 15., 49.], [5., 1., 2.]);
            self.gem(STRAP, [foot, y, 64.], [11., 12., 3.]);
            self.hull(
                STRAP,
                8,
                &[
                    [foot, y - 4., 1., 10., 16.],
                    [foot, y - 4., 9., 10., 16.],
                    [foot, y, 23., 9., 10.],
                ],
            );
            self.gem(plate, [foot, y - 12., 7.], [10., 10., 6.]);
            self.hull(
                BLACK,
                10,
                &[
                    [foot, y - 6., 0., 10., 16.],
                    [foot, y - 6., 2., 11., 17.],
                    [foot, y - 6., 4., 10., 16.],
                ],
            );
            for i in 0..3 {
                self.block(plate, [foot, y - 10., 12. + i as f32 * 4.], [6., 2., 1.]);
            }
        }
    }
    fn tail(&mut self, kind: Species) {
        let Coat { fur, trim, .. } = kind.coat();
        match kind {
            Bear | Lynx => self.gem(fur, [0., 17., 83.], [8., 10., 8.]),
            Owl => {
                for x in -3..=3 {
                    let t = x as f32;
                    self.tuft(
                        if x % 2 == 0 { fur } else { trim },
                        [t * 4., 20., 113.],
                        [9., 6.],
                        [t * 9., 34., 53. + t.abs() * 6.],
                    );
                }
            }
            Panther => self.hull(
                fur,
                7,
                &[
                    [27., 45., 26., 3., 3.],
                    [19., 37., 41., 3., 3.],
                    [10., 33., 64., 3., 3.],
                    [0., 10., 88., 4., 4.],
                ],
            ),
            _ => {
                self.hull(
                    fur,
                    9,
                    &[
                        [27., 57., 39., 9., 10.],
                        [17., 49., 51., 13., 14.],
                        [9., 36., 72., 10., 11.],
                        [0., 10., 87., 6., 7.],
                    ],
                );
                self.tuft(
                    if kind == Fox { BONE } else { trim },
                    [27., 57., 40.],
                    [10., 11.],
                    [33., 68., 24.],
                );
                for t in [0., 1., 2.] {
                    self.tuft(
                        fur,
                        [15. + t * 4., 48. + t * 6., 65. - t * 8.],
                        [8., 8.],
                        [24. + t * 5., 62. + t * 4., 51. - t * 9.],
                    );
                }
            }
        }
    }
}

pub(crate) const LENS_HEIGHT: f32 = 1.25;
pub(crate) const LENS_FRONT: f32 = 0.27;

pub fn body(kind: Species) -> Vec<f32> {
    let mut mesh = Mesh(Vec::with_capacity(4500 * 36));
    mesh.gear(kind);
    mesh.tail(kind);
    mesh.mantle(kind);
    mesh.head(kind);
    mesh.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_unit_fits_the_android_inspector() {
        let mut shapes = std::collections::BTreeSet::new();
        for id in 1..=7 {
            let data = body(Species::from_id(id).unwrap());
            for side in [-1., 1.] {
                let sole = data
                    .chunks_exact(12)
                    .filter(|v| v[2] == 0. && v[0] * side > 0.)
                    .count();
                assert!(sole >= 30, "{id}: {sole}");
                assert!(data
                    .chunks_exact(12)
                    .any(|v| v[0] * side > 0.25 && (v[2] - 0.65).abs() < 0.001 && v[1] < 0.));
            }
            assert!(data.chunks_exact(12).all(|v| v[2] >= 0.));
            assert!(data
                .chunks_exact(12)
                .any(|v| (v[2] - LENS_HEIGHT).abs() < 0.006
                    && (v[1] + LENS_FRONT).abs() < 0.005
                    && v[7] == 1.));
            assert!(data.len() <= 8192 * 36 && data.len() % 36 == 0);
            assert!(data.iter().all(|f| f.is_finite()));
            assert!(data.chunks_exact(12).any(|v| v[7] == 1.));
            assert!(shapes.insert(
                data.chunks_exact(12)
                    .map(|v| v[0].to_bits())
                    .collect::<Vec<_>>()
            ));
        }
    }
}
