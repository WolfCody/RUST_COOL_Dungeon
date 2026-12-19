// SPDX-License-Identifier: GPL-3.0-or-later
//! WF516 "Dzek". Coordinates follow the owner's side elevation (x right,
//! y down), with depth measured across the rifle. The mesh is built once.
use super::{
    anchor_black_wolf_arms, append_part_triangle, smooth_reload_edge, MeshPart, MeshTriangle,
    ViewmodelError, ViewmodelMesh,
};

type Ink = [u8; 3];
const BLACK: Ink = [15, 16, 19];
const RUBBER: Ink = [26, 26, 29];
const PARK: Ink = [43, 44, 49];
const GUN: Ink = [62, 62, 65];
const EDGE: Ink = [122, 118, 115];
const WEAR: Ink = [165, 155, 142];
const RED: Ink = [219, 19, 31];
const FIRE: Ink = [255, 40, 22];
const UNIT: f32 = 0.00256;
pub(super) const SIGHT_HEIGHT: f32 = (277. - 149.) * UNIT;
const fn local(x: f32, y: f32, z: f32) -> [f32; 3] {
    [(x - 535.) * UNIT, (277. - y) * UNIT, z * UNIT]
}
const FORE: [f32; 3] = local(1118., 440., -29.);
const MAG: [f32; 3] = local(791., 510., -36.);
const LATCH: [f32; 3] = local(560., 234., -48.);

struct Model {
    faces: Vec<MeshTriangle>,
    part: MeshPart,
}
impl Model {
    fn tri(&mut self, p: [[f32; 3]; 3], inside: [f32; 3], ink: Ink) {
        // Dark albedo compensated for the GLES foreground gain.
        append_part_triangle(
            &mut self.faces,
            p,
            ink.map(|c| c as f32 / 816.),
            inside,
            self.part,
        );
    }
    fn top_mark(&mut self, shape: [[f32; 2]; 4], y: f32, ink: Ink) {
        let q = shape.map(|[x, z]| local(x, y, z));
        for idx in [[0, 1, 2], [0, 2, 3]] {
            self.tri(idx.map(|i| q[i]), local(230., 277., 0.), ink);
        }
    }
    // Connect convex sections, using a lighter bevel towards the overhead light.
    fn loft<const N: usize>(&mut self, a: [[f32; 3]; N], b: [[f32; 3]; N], ink: Ink) {
        let center =
            std::array::from_fn(|i| a.iter().chain(&b).map(|p| p[i]).sum::<f32>() / (2 * N) as f32);
        for i in 1..N - 1 {
            self.tri([a[0], a[i], a[i + 1]], center, ink);
            self.tri([b[0], b[i], b[i + 1]], center, ink);
        }
        for i in 0..N {
            let j = (i + 1) % N;
            let color = if a[i][1] + a[j][1] + b[i][1] + b[j][1] > center[1] * 4. + 0.025 {
                ink.map(|v| v.saturating_add(v / 3))
            } else {
                ink
            };
            self.tri([a[i], b[i], b[j]], center, color);
            self.tri([a[i], b[j], a[j]], center, color);
        }
    }
    fn profile<const N: usize>(&mut self, shape: [[f32; 2]; N], half: f32, ink: Ink) {
        self.loft(
            shape.map(|[x, y]| local(x, y, -half)),
            shape.map(|[x, y]| local(x, y, half)),
            ink,
        );
    }
    fn block(&mut self, [x, y, u, v]: [f32; 4], half: f32, ink: Ink) {
        self.profile([[x, y], [u, y], [u, v], [x, v]], half, ink);
    }
    // Omit the two triangles buried in the mounting strip for each tooth.
    fn rail(&mut self, x: f32, top: f32, base: f32, ink: Ink) {
        let begin = self.faces.len();
        self.block([x, top, x + 13., base], 35., ink);
        self.faces.drain(begin + 8..begin + 10);
    }
    fn barrel(&mut self, start: f32, end: f32, r: f32, ink: Ink) {
        let ring = |x| {
            std::array::from_fn::<_, 8, _>(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 8.).sin_cos();
                local(x, 277. + r * c, r * s)
            })
        };
        let first = self.faces.len();
        self.loft(ring(start), ring(end), ink);
        // The inner discs of the concentric collars are never visible.
        if r < 24. && end < 1545. {
            self.faces.drain(first..first + 12);
        }
    }
    // Thin painted or inset shapes on both faces. Keep letters readable
    // when viewed from the opposite side.
    fn paint<const N: usize>(&mut self, shape: [[f32; 2]; N], z: f32, ink: Ink) {
        for side in [-1., 1.] {
            let p = shape.map(|[x, y]| local(x, y, side * z));
            for i in 1..N - 1 {
                self.tri([p[0], p[i], p[i + 1]], [p[0][0], p[0][1], 0.], ink);
            }
        }
    }
    fn line(&mut self, [x, y, u, v]: [f32; 4], width: f32, z: f32, ink: Ink) {
        let k = 0.5 * width / (u - x).hypot(v - y);
        let (a, b) = ((v - y) * k, (x - u) * k);
        self.paint(
            [
                [x + a, y + b],
                [u + a, v + b],
                [u - a, v - b],
                [x - a, y - b],
            ],
            z,
            ink,
        );
    }
    fn vent(&mut self, x: f32, y: f32, w: f32, z: f32) {
        self.paint(
            [
                [x, y - 3.],
                [x + 4., y - 6.],
                [x + w - 5., y - 6.],
                [x + w, y - 2.],
                [x + w, y + 3.],
                [x + w - 4., y + 6.],
                [x + 4., y + 6.],
                [x, y + 2.],
            ],
            z,
            BLACK,
        );
        self.line([x + 4., y + 6., x + w - 4., y + 6.], 1.7, z + 0.4, EDGE);
    }
    fn stock(&mut self) {
        self.barrel(255., 506., 24., PARK);
        for (x, r) in [(358., 27.), (436., 27.), (452., 32.), (470., 34.)] {
            self.barrel(x, x + 10., r, GUN);
        }
        self.profile(
            [[40., 234.], [79., 234.], [116., 498.], [78., 498.]],
            42.,
            RUBBER,
        );
        self.profile(
            [[62., 233.], [76., 233.], [114., 500.], [99., 500.]],
            43.,
            GUN,
        );
        self.profile(
            [
                [75., 238.],
                [359., 238.],
                [354., 287.],
                [301., 326.],
                [84., 326.],
            ],
            39.,
            GUN,
        );
        self.profile(
            [[85., 282.], [335., 282.], [295., 319.], [86., 319.]],
            40.,
            PARK,
        );
        self.profile(
            [[95., 424.], [245., 304.], [291., 304.], [103., 459.]],
            26.,
            PARK,
        );
        self.profile(
            [
                [109., 468.],
                [165., 450.],
                [209., 370.],
                [228., 360.],
                [165., 481.],
                [110., 489.],
            ],
            18.,
            RUBBER,
        );
        self.profile(
            [[211., 425.], [224., 378.], [275., 335.], [266., 366.]],
            17.,
            PARK,
        );
        self.block([271., 316., 352., 346.], 28., RUBBER);
        self.vent(98., 295., 56., 41.);
        self.vent(199., 295., 72., 41.);
        self.line([98., 431., 244., 315.], 3., 27., EDGE);
        self.line([85., 240., 355., 240.], 3., 40., WEAR);
        for z in [-34., 34.] {
            self.top_mark(
                [[81., z - 1.], [341., z - 1.], [352., z + 1.], [81., z + 1.]],
                237.,
                EDGE,
            );
        }
        for x in [178., 205., 232.] {
            self.top_mark(
                [[x - 28., -25.], [x + 8., -6.], [x + 34., 26.], [x, 6.]],
                236.,
                RED,
            );
        }
        // Scrapes along the comb.
        for x in [91., 107., 224., 286., 333.] {
            self.line([x, 239., x - 7., 248.], 2., 40.5, WEAR);
        }
    }
    fn lower(&mut self) {
        self.profile(
            [
                [490., 300.],
                [840., 300.],
                [840., 364.],
                [720., 374.],
                [540., 374.],
                [490., 339.],
            ],
            34.,
            PARK,
        );
        self.profile(
            [[722., 323.], [838., 323.], [843., 402.], [719., 428.]],
            37.,
            GUN,
        );
        self.profile(
            [[717., 423.], [844., 395.], [850., 406.], [719., 433.]],
            40.,
            EDGE,
        );
        // Trigger and open guard.
        self.profile(
            [[602., 363.], [618., 365.], [626., 427.], [602., 436.]],
            16.,
            PARK,
        );
        self.profile(
            [[606., 426.], [718., 423.], [718., 433.], [605., 440.]],
            16.,
            GUN,
        );
        self.profile(
            [[647., 372.], [658., 372.], [648., 401.], [641., 400.]],
            7.,
            GUN,
        );
        self.profile(
            [[641., 399.], [648., 398.], [659., 421.], [653., 421.]],
            7.,
            GUN,
        );
        self.profile(
            [
                [541., 365.],
                [614., 367.],
                [610., 423.],
                [550., 570.],
                [456., 543.],
            ],
            32.,
            RUBBER,
        );
        self.profile(
            [[451., 536.], [553., 558.], [555., 576.], [446., 553.]],
            34.,
            GUN,
        );
        self.block([1092., 326., 1174., 361.], 35., PARK);
        self.profile(
            [[1097., 353.], [1168., 353.], [1167., 518.], [1099., 544.]],
            29.,
            RUBBER,
        );
        self.profile(
            [[1097., 523.], [1169., 501.], [1170., 518.], [1097., 546.]],
            31.,
            GUN,
        );
        // Overlapping cloth wraps, alternating the direction of the weave.
        for i in 0..6 {
            let d = i as f32 * 13.;
            let h = if i % 2 == 0 { 17. } else { -12. };
            let x = 502. - d * 0.39;
            self.profile(
                [
                    [x, 430. + d],
                    [x + 89., 450. + d + h],
                    [x + 83., 466. + d + h],
                    [x - 6., 446. + d],
                ],
                33. + d * 0.026,
                [94, 84, 75],
            );
            self.line([x, 432. + d, x + 88., 452. + d + h], 2., 36., WEAR);
            self.profile(
                [
                    [1094., 417. + d],
                    [1171., 397. + d + h],
                    [1173., 414. + d + h],
                    [1093., 436. + d],
                ],
                30. + d * 0.03,
                [89, 81, 73],
            );
            self.line([1095., 419. + d, 1170., 399. + d + h], 2., 33., WEAR);
        }
        // Angular wolf head stamped on the magazine well.
        for [x, y, u, v] in [
            [744., 381., 784., 354.],
            [761., 370., 778., 369.],
            [774., 366., 802., 336.],
            [801., 337., 797., 354.],
            [798., 354., 819., 344.],
            [818., 344., 808., 370.],
            [805., 359., 813., 381.],
            [810., 379., 794., 396.],
            [801., 372., 781., 398.],
            [790., 375., 762., 395.],
            [746., 380., 763., 382.],
        ] {
            self.line([x, y, u, v], 4.6, 38., EDGE);
        }
        self.line([772., 367., 781., 363.], 3., 39., RED);
    }
    fn magazine(&mut self) {
        self.part = MeshPart::Magazine;
        let left = |t: f32| 714. + t * 0.115 + t * t * 0.00044;
        for i in 0..4 {
            let t = i as f32 * 55.;
            let (x, y, u, v) = (left(t), 415. + t, left(t + 55.), 470. + t);
            self.profile(
                [[x, y], [x + 123., y - 22.], [u + 123., v - 22.], [u, v]],
                32.,
                RUBBER,
            );
            self.profile(
                [
                    [x - 2., y],
                    [x + 125., y - 22.],
                    [x + 126., y - 14.],
                    [x, y + 8.],
                ],
                35.,
                GUN,
            );
            for w in [5., 30., 105.] {
                self.line(
                    [x + w, y + 5. - w * 0.18, u + w, v - w * 0.18],
                    6.,
                    33.,
                    PARK,
                );
                self.line(
                    [x + w - 3., y + 7. - w * 0.18, u + w - 3., v - w * 0.18],
                    1.6,
                    34.,
                    GUN,
                );
            }
        }
        self.profile(
            [[756., 628.], [886., 601.], [892., 618.], [763., 652.]],
            37.,
            GUN,
        );
        self.line([763., 646., 889., 614.], 3., 38., WEAR);
        self.part = MeshPart::Receiver;
    }
    fn upper(&mut self) {
        self.block([486., 223., 868., 313.], 36., PARK);
        self.barrel(484., 871., 40., PARK);
        self.block([485., 226., 689., 246.], 40., GUN);
        self.block([687., 243., 846., 283.], 42., BLACK);
        self.part = MeshPart::Bolt;
        self.block([702., 250., 834., 276.], 43., GUN);
        self.block([753., 252., 778., 274.], 44., EDGE);
        self.block([498., 227., 675., 242.], 42., PARK);
        self.block([536., 224., 583., 246.], 51., GUN);
        self.part = MeshPart::Receiver;
        self.block([687., 288., 837., 328.], 39., GUN);
        for x in [692., 767.] {
            self.block([x, 293., x + 65., 323.], 40., PARK);
            self.line([x + 1., 322., x + 65., 322.], 2., 41., EDGE);
        }
        for (x, y) in [
            (536., 320.),
            (587., 341.),
            (705., 348.),
            (851., 317.),
            (1132., 344.),
        ] {
            self.paint(
                std::array::from_fn::<_, 8, _>(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    [x + c * 9., y + s * 9.]
                }),
                42.,
                GUN,
            );
            self.line([x - 3., y + 2., x + 3., y - 2.], 3., 43., BLACK);
        }
        self.line([585., 342., 617., 341.], 8., 43., GUN);
        self.line([578., 321., 593., 321.], 3., 42., RED);
        // Free-floating octagonal shroud with vent rows and exposed rails.
        let section = |x| {
            [
                (253., -45.),
                (236., -28.),
                (236., 28.),
                (253., 45.),
                (302., 45.),
                (322., 25.),
                (322., -25.),
                (302., -45.),
            ]
            .map(|(y, z)| local(x, y, z))
        };
        self.loft(section(861.), section(1331.), PARK);
        self.block([856., 221., 1330., 243.], 36., GUN);
        self.block([868., 317., 1329., 330.], 35., RUBBER);
        for i in 0..9 {
            let x = 879. + i as f32 * 50.;
            self.vent(x, 235., 38., 37.);
            self.vent(x, 307., 38., 43.);
        }
        for i in 0..37 {
            let x = 503. + i as f32 * 22.5;
            self.rail(x, 214., 224., if i % 4 == 0 { EDGE } else { GUN });
        }
        for i in 0..19 {
            let x = 880. + i as f32 * 23.;
            self.rail(x, 337., 326., GUN);
        }
        self.block([908., 244., 1162., 303.], 48., RUBBER);
        self.block([916., 246., 1155., 301.], 49., PARK);
        for x in [877., 896., 1157., 1284., 1304.] {
            self.block([x, 252., x + 13., 294.], 51., GUN);
        }
        self.vent(1179., 273., 87., 46.);
        self.line([915., 302., 1152., 302.], 1.6, 50., EDGE);
        // DZEK, hand-drawn in the four angular glyphs of the reference.
        for [x, y, u, v] in [
            [962., 249., 961., 296.],
            [962., 250., 983., 273.],
            [983., 272., 961., 296.],
            [999., 250., 1027., 250.],
            [1025., 250., 1000., 295.],
            [999., 295., 1027., 295.],
            [1007., 257., 1027., 272.],
            [1060., 250., 1045., 268.],
            [1044., 268., 1066., 274.],
            [1066., 274., 1047., 280.],
            [1047., 280., 1064., 296.],
            [1089., 249., 1089., 296.],
            [1111., 251., 1088., 274.],
            [1088., 273., 1111., 296.],
            [1090., 273., 1111., 273.],
        ] {
            self.line([x, y, u, v], 4.4, 50., RED);
            // Mirror in the depth axis alone reverses the inscription on
            // the left. Reverse x there once more around the plate centre.
            for t in self.faces.iter_mut().rev().skip(2).take(2) {
                for p in &mut t.points {
                    p[0] = 2. * local(1036., 0., 0.)[0] - p[0];
                }
                t.points.swap(1, 2);
            }
        }
        for x in [935., 1136.] {
            for s in [-1., 1.] {
                self.line([x, 262., x + s * 10., 273.], 2., 50., RED);
                self.line([x + s * 10., 273., x, 284.], 2., 50., RED);
            }
        }
        // Right-hand weapon light mounted clear of the vertical grip.
        self.part = MeshPart::Flashlight;
        for (x, u, w, ink) in [
            (1191., 1290., 16., RUBBER),
            (1288., 1310., 19., GUN),
            (1310., 1315., 16., WEAR),
        ] {
            let ring = |a| {
                std::array::from_fn::<_, 8, _>(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    local(a, 283. + s * w, 58. + c * w)
                })
            };
            self.loft(ring(x), ring(u), ink);
        }
        self.part = MeshPart::Receiver;
        self.barrel(1326., 1460., 17., PARK);
        for (x, r) in [
            (1330., 25.),
            (1361., 21.),
            (1433., 21.),
            (1446., 24.),
            (1457., 28.),
        ] {
            self.barrel(x, x + 11., r, GUN);
        }
        self.barrel(1467., 1543., 27., RUBBER);
        self.barrel(1543., 1545., 17., BLACK);
        for side in [-1., 1.] {
            self.paint(
                [
                    [1469., 277. + side * 8.],
                    [1538., 277. + side * 22.],
                    [1527., 277. + side * 9.],
                ],
                24.,
                RED,
            );
            self.line(
                [1494., 277. + side * 10., 1531., 277. + side * 16.],
                2.,
                25.,
                FIRE,
            );
        }
        // Upper mounting screws and worn leading edges of the teeth.
        for x in [505., 549., 796., 909., 1021., 1201.] {
            self.top_mark(
                [[x, -34.], [x + 2., -34.], [x + 2., 34.], [x, 34.]],
                213.,
                WEAR,
            );
        }
        // Front sight folds below the optical axis.
        self.block([1228., 201., 1307., 224.], 43., GUN);
        self.profile(
            [[1231., 204.], [1258., 167.], [1268., 170.], [1247., 205.]],
            10.,
            PARK,
        );
        self.profile(
            [[1258., 167.], [1274., 167.], [1304., 206.], [1288., 206.]],
            10.,
            PARK,
        );
    }
    fn optic(&mut self) {
        self.block([611., 199., 794., 218.], 50., RUBBER);
        self.block([630., 176., 788., 203.], 54., PARK);
        self.block([618., 178., 648., 202.], 50., BLACK);
        // Two red eyes face the operator. The bridge above is open, with
        // an actual aperture and an isolated sight plane, not a filled box.
        for side in [-1., 1.] {
            let ring = |x, r| {
                std::array::from_fn::<_, 10, _>(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    local(x, 189. + s * r, side * 24. + c * r)
                })
            };
            self.loft(ring(616., 12.), ring(631., 12.), GUN);
            self.loft(ring(614., 9.), ring(616., 9.), RED);
            self.loft(ring(613., 4.), ring(614., 4.), BLACK);
            let pillar = |z| {
                [[652., 181.], [668., 115.], [682., 115.], [727., 181.]]
                    .map(|[x, y]| local(x, y, z * side))
            };
            self.loft(pillar(42.), pillar(50.), GUN);
            let cut =
                |z| [[663., 165.], [675., 127.], [708., 165.]].map(|[x, y]| local(x, y, z * side));
            self.loft(cut(50.), cut(51.), RUBBER);
            self.block_side(side);
        }
        let arch = |x| {
            [
                (-44., 123.),
                (-34., 114.),
                (34., 114.),
                (44., 123.),
                (37., 129.),
                (31., 123.),
                (-31., 123.),
                (-37., 129.),
            ]
            .map(|(z, y)| local(x, y, z))
        };
        // Three separate bars keep the inside of the hood hollow.
        for idx in [[0, 1, 6, 7], [1, 2, 5, 6], [2, 3, 4, 5]] {
            self.loft(idx.map(|i| arch(699.)[i]), idx.map(|i| arch(749.)[i]), GUN);
        }
        self.block([699., 114., 749., 117.], 34., EDGE);
        self.block([624., 175., 632., 178.], 49., EDGE);
        self.block([612., 201., 618., 204.], 47., GUN);
        for x in [709., 754.] {
            self.paint(
                std::array::from_fn::<_, 10, _>(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    [x + c * 10., 188. + s * 10.]
                }),
                55.,
                RED,
            );
        }
        let plane =
            [(-37., 123.), (37., 123.), (37., 176.), (-37., 176.)].map(|(z, y)| local(726., y, z));
        for idx in [[0, 1, 2], [0, 2, 3]] {
            self.faces.push(MeshTriangle {
                points: idx.map(|i| plane[i]),
                base_color: [0.; 3],
                uv: Some([[20., 0.]; 3]),
                part: MeshPart::Receiver,
            });
        }
    }
    fn block_side(&mut self, side: f32) {
        let post = |z| {
            [[697., 121.], [750., 121.], [761., 178.], [690., 178.]]
                .map(|[x, y]| local(x, y, z * side))
        };
        self.loft(post(37.), post(45.), PARK);
        // Triangular ear tips at the back, above the viewing channel.
        let ear = |x| [(34., 124.), (52., 93.), (55., 161.)].map(|(z, y)| local(x, y, z * side));
        self.loft(ear(659.), ear(674.), GUN);
        self.tri(
            [(40., 125.), (50., 105.), (51., 145.)].map(|(z, y)| local(658., y, z * side)),
            local(668., 130., side * 46.),
            BLACK,
        );
    }
}

pub(super) fn build() -> Result<ViewmodelMesh, ViewmodelError> {
    let mut model = Model {
        faces: Vec::with_capacity(4000),
        part: MeshPart::Receiver,
    };
    model.stock();
    model.upper();
    model.lower();
    model.magazine();
    model.optic();
    let mut triangles = model.faces;
    // The upper half of the positive UV range is reserved for WF516 metal.
    // Project in rest space so wear follows the moving bolt and magazine.
    for face in &mut triangles {
        if face.uv.is_none() {
            face.uv = Some(
                face.points
                    .map(|[x, y, z]| [10. + x + z * 0.37, y + z * 0.82]),
            );
        }
    }
    let grip = [
        local(567., 369., -32.),
        local(567., 369., 32.),
        local(501., 558., -32.),
        local(501., 558., 32.),
    ];
    let (mut anchors, _, rotation, scale) = anchor_black_wolf_arms(
        &mut triangles,
        &grip,
        &[local(1096., 356., -30.), local(1168., 431., 30.)],
    )?;
    anchors[1] = FORE;
    if triangles.len() > super::MAX_VIEWMODEL_TRIANGLES {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: local(1545., 277., 0.),
        magazine_pivot: [MAG[0], MAG[1]],
        wf516: true,
        support_magazine_shift_x: 0.,
        support_bolt_shift_x: 0.,
        support_bolt_shift_y: 0.,
        support_bolt_side_shift: None,
        pistol_rig: None,
        dzek_anchors: anchors,
        dzek_grip_rotation: rotation,
        dzek_grip_scale: scale,
    })
}

// Move the hand and the detachable box together until the seating click.
// Reach for the rear latch only after the magazine has locked.
pub(super) fn magazine(mut p: [f32; 3], t: f32) -> [f32; 3] {
    let drop = smooth_reload_edge(0.14, 0.31, t) * (1. - smooth_reload_edge(0.36, 0.52, t));
    p[0] += drop * 0.065;
    p[1] -= drop * 0.53;
    p[2] -= drop * 0.09;
    p
}
pub(super) fn hand(p: [f32; 3], t: f32) -> [f32; 3] {
    let reach = smooth_reload_edge(0., 0.14, t) * (1. - smooth_reload_edge(0.54, 0.72, t));
    let latch = smooth_reload_edge(0.54, 0.72, t) * (1. - smooth_reload_edge(0.90, 1., t));
    let mag = magazine(MAG, t);
    let bolt = super::animate_charging_handle(LATCH, t);
    let mut pos =
        std::array::from_fn(|i| p[i] + (mag[i] - FORE[i]) * reach + (bolt[i] - FORE[i]) * latch);
    let weight = reach + latch;
    pos[2] -= 0.42 * weight * (1. - weight) + 0.07 * latch;
    pos
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{CameraPose, Vec3};
    use crate::viewmodel::{
        bodycam_viewmodel_transform_for, ViewmodelKind, ViewmodelLagOffsets, ViewmodelPose,
    };

    #[test]
    fn support_tracks_the_box_then_the_latch_and_returns() {
        for t in [0.14, 0.25, 0.36, 0.52] {
            let p = hand(FORE, t);
            let target = magazine(MAG, t);
            assert!(p
                .into_iter()
                .zip(target)
                .all(|(a, b)| (a - b).abs() < 0.0001));
        }
        for t in [0.72, 0.84, 0.9] {
            let p = hand(FORE, t);
            let target = super::super::animate_charging_handle(LATCH, t);
            assert!((p[0] - target[0]).abs() < 0.0001 && (p[1] - target[1]).abs() < 0.0001);
        }
        assert_eq!(hand(FORE, 0.), FORE);
        assert_eq!(hand(FORE, 1.), FORE);
    }

    #[test]
    fn aperture_centre_stays_on_camera_ray_with_kick_roll_and_lag() {
        use super::super::{add3, cross3, dot3, rotate3, scale3, sub3};
        let lens = build()
            .unwrap()
            .triangles
            .iter()
            .filter(|t| t.uv == Some([[20., 0.]; 3]))
            .flat_map(|t| t.points)
            .collect::<Vec<_>>();
        assert_eq!(lens.len(), 6);
        let (lo, hi) = super::super::contact_bounds(&lens).unwrap();
        assert!(lo[2] < 0. && hi[2] > 0. && lo[1] < SIGHT_HEIGHT && hi[1] > SIGHT_HEIGHT);
        for pitch in [-1.22, 0., 0.85] {
            let camera = CameraPose {
                position: Vec3::new(8., 6., 1.3),
                yaw_radians: 1.5,
                pitch_radians: pitch,
            };
            let b = camera.basis();
            let up = rotate3(b.up, b.forward, 0.13);
            let eye = add3(camera.position, scale3(cross3(b.forward, up), 0.027));
            let transform = bodycam_viewmodel_transform_for(
                camera,
                0.13,
                0.027,
                ViewmodelKind::Ak102,
                ViewmodelPose {
                    sight: 1.,
                    recoil: 0.75,
                    bob_phase: 1.2,
                    ..Default::default()
                },
                ViewmodelLagOffsets {
                    yaw: 0.08,
                    pitch: -0.05,
                    roll: 0.03,
                    lateral: -0.02,
                    vertical: 0.02,
                    rearward: 0.14,
                },
            )
            .unwrap();
            let m = transform.matrix;
            let col = |i: usize| Vec3::new(m[i], m[i + 1], m[i + 2]);
            let centre = add3(
                add3(col(12), scale3(col(0), lo[0])),
                scale3(col(4), SIGHT_HEIGHT),
            );
            let ray = sub3(centre, eye);
            assert!(dot3(ray, b.forward) > 0.5);
            assert!(dot3(ray, b.right).abs() < 0.00001 && dot3(ray, b.up).abs() < 0.00001);
        }
    }
}
