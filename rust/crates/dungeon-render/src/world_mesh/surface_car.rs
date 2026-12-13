//! Small original five-door hatchback for the surface motor court.
//!
//! Coordinates stay inside the prior 4×2 tile parking footprint. The world
//! builder owns the existing vehicle marker and translates this mesh between
//! the legacy plaza and the expanded motor court; neither transform changes.

use super::{append_quad, append_solid_box, append_vertex, cross, dot, subtract, WorldMeshError};

type Point = [f32; 3];
type Paint = [f32; 4];
const fn paint(r: f32, g: f32, b: f32) -> Paint {
    [r, g, b, super::PROP_MATERIAL]
}

const BLACK: Paint = paint(0.065, 0.073, 0.083);
const BONNET: Paint = paint(0.087, 0.097, 0.110);
const EDGE: Paint = paint(0.118, 0.129, 0.141);
const TRIM: Paint = paint(0.027, 0.031, 0.037);
const TREAD: Paint = paint(0.047, 0.049, 0.053);
const SIDEWALL: Paint = paint(0.070, 0.073, 0.077);
const STEEL: Paint = paint(0.35, 0.38, 0.42);
const LIGHT: Paint = paint(0.86, 0.82, 0.65);
const RED: Paint = paint(0.65, 0.062, 0.044);
const AMBER: Paint = paint(0.84, 0.36, 0.071);
const PLATE: Paint = paint(0.65, 0.69, 0.68);
pub(super) const CAR_WHITE: Paint = paint(0.86, 0.86, 0.82);
pub(super) const CAR_GLASS: Paint = paint(0.13, 0.24, 0.29);
const GLASS_EDGE: Paint = paint(0.23, 0.35, 0.38);

const REAR: f32 = -1.84;
const FRONT: f32 = 1.84;
const HALF_WIDTH: f32 = 0.742;
const BELT: f32 = 0.866;
const AXLES: [f32; 2] = [-1.16, 1.12];
const AXLE_Z: f32 = 0.326;
const TIRE: f32 = 0.326;
const ARCH: f32 = 0.383;
const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

struct Hatchback<'a> {
    vertices: &'a mut Vec<f32>,
    floor: f32,
}

impl Hatchback<'_> {
    fn world(&self, [x, y, z]: Point) -> Point {
        [12.0 + x, 5.0 + y, self.floor + z]
    }

    fn quad(
        &mut self,
        points: [Point; 4],
        facing: Point,
        color: Paint,
    ) -> Result<(), WorldMeshError> {
        let normal = cross(
            subtract(points[1], points[0]),
            subtract(points[2], points[0]),
        );
        let length = dot(normal, normal).sqrt();
        debug_assert!(length > 0.0);
        let flip = if dot(normal, facing) < 0.0 { -1.0 } else { 1.0 };
        let normal = normal.map(|axis| axis * flip / length);
        let points = points.map(|point| self.world(point));
        append_quad(self.vertices, points, normal, color, UV)
    }

    fn triangle(
        &mut self,
        mut points: [Point; 3],
        normal: Point,
        color: Paint,
    ) -> Result<(), WorldMeshError> {
        let actual = cross(
            subtract(points[1], points[0]),
            subtract(points[2], points[0]),
        );
        if dot(actual, normal) < 0.0 {
            points.swap(1, 2);
        }
        for (i, point) in points.into_iter().enumerate() {
            let point = self.world(point);
            append_vertex(self.vertices, point, normal, UV[i], color)?;
        }
        Ok(())
    }

    fn panel(
        &mut self,
        x: f32,
        y0: f32,
        y1: f32,
        z0: f32,
        z1: f32,
        color: Paint,
    ) -> Result<(), WorldMeshError> {
        self.quad(
            [[x, y0, z0], [x, y1, z0], [x, y1, z1], [x, y0, z1]],
            [x.signum(), 0.0, 0.0],
            color,
        )
    }

    fn body(&mut self) -> Result<(), WorldMeshError> {
        // Separate front/rear deck slopes from the central shoulder and bonnet,
        // instead of stacking overlapping cuboids.
        let deck = [
            (REAR, 0.795),
            (-1.57, BELT),
            (0.72, BELT),
            (1.46, BELT),
            (FRONT, 0.774),
        ];
        let belt = |x: f32| {
            let segment = deck
                .windows(2)
                .find(|pair| x <= pair[1].0)
                .unwrap_or(&deck[3..]);
            let [(x0, z0), (x1, z1)] = [segment[0], segment[1]];
            z0 + (z1 - z0) * ((x - x0) / (x1 - x0))
        };
        for (i, pair) in deck.windows(2).enumerate() {
            let [(a, az), (b, bz)] = [pair[0], pair[1]];
            self.quad(
                [
                    [a, -HALF_WIDTH, az],
                    [b, -HALF_WIDTH, bz],
                    [b, HALF_WIDTH, bz],
                    [a, HALF_WIDTH, az],
                ],
                [0.0, 0.0, 1.0],
                if i >= 2 { BONNET } else { BLACK },
            )?;
        }

        // True fender openings: body side ends at the arch boundary; the tire
        // does not have to poke through solid side panels.
        let arch = |x: f32, i: usize| {
            let theta = (6 - i) as f32 * core::f32::consts::PI / 6.0;
            (x + ARCH * theta.cos(), AXLE_Z + ARCH * theta.sin().max(0.0))
        };
        let mut edge = Vec::with_capacity(22);
        edge.extend([(REAR, 0.34), (-1.65, 0.30), (-1.57, 0.30)]);
        for axle in AXLES {
            edge.extend((0..=6).map(|i| arch(axle, i)));
            if axle < 0.0 {
                edge.extend([(-0.66, 0.28), (0.63, 0.28)]);
            }
        }
        edge.extend([(1.46 + 0.045, 0.30), (1.65, 0.30), (FRONT, 0.34)]);
        // Split the hood break explicitly, so the side and deck meet cleanly.
        for &x in &[0.72, 1.46] {
            let i = edge.iter().position(|p| p.0 > x).unwrap_or(edge.len());
            let [(a, az), (b, bz)] = [edge[i - 1], edge[i]];
            edge.insert(i, (x, az + (bz - az) * (x - a) / (b - a)));
        }
        for side in [-1.0_f32, 1.0] {
            let y = side * HALF_WIDTH;
            let out = [0.0, side, 0.0];
            for pair in edge.windows(2) {
                let [(a, az), (b, bz)] = [pair[0], pair[1]];
                self.quad(
                    [[a, y, az], [b, y, bz], [b, y, belt(b)], [a, y, belt(a)]],
                    out,
                    BLACK,
                )?;
            }
            // Dark recessed arch returns give the opening a lip from oblique views.
            for axle in AXLES {
                for i in 0..6 {
                    let (a, az) = arch(axle, i);
                    let (b, bz) = arch(axle, i + 1);
                    self.quad(
                        [
                            [a, y, az],
                            [a, side * 0.52, az],
                            [b, side * 0.52, bz],
                            [b, y, bz],
                        ],
                        [0.0, side * 0.18, -1.0],
                        TRIM,
                    )?;
                }
            }
            // Body-colored lower strip and door fittings, along the central
            // panel rather than across the wheel openings.
            self.quad(
                [
                    [-0.72, y + side * 0.004, 0.353],
                    [0.69, y + side * 0.004, 0.353],
                    [0.69, y + side * 0.004, 0.382],
                    [-0.72, y + side * 0.004, 0.382],
                ],
                out,
                TRIM,
            )?;
            for x in [-0.63, -0.03] {
                let yy = y + side * 0.006;
                self.quad(
                    [
                        [x, yy, 0.797],
                        [x + 0.155, yy, 0.797],
                        [x + 0.155, yy, 0.833],
                        [x, yy, 0.833],
                    ],
                    out,
                    EDGE,
                )?;
            }

            // Keep the requested three contrasting stripes on both sides.
            // All three are separate polygons; no texture or logo required.
            let y = y + side * 0.004;
            for stripe in 0..3 {
                let x = -0.63 + stripe as f32 * 0.244;
                self.quad(
                    [
                        [x, y, 0.414],
                        [x + 0.145, y, 0.414],
                        [x + 0.378, y, 0.777],
                        [x + 0.233, y, 0.777],
                    ],
                    out,
                    CAR_WHITE,
                )?;
            }
        }
        self.panel(REAR, -HALF_WIDTH, HALF_WIDTH, 0.34, 0.795, BLACK)?;
        self.panel(FRONT, -HALF_WIDTH, HALF_WIDTH, 0.34, 0.774, BLACK)?;

        // A concealed chassis panel joins the two sides over the wheel wells.
        self.quad(
            [
                [REAR, -0.52, 0.33],
                [FRONT, -0.52, 0.33],
                [FRONT, 0.52, 0.33],
                [REAR, 0.52, 0.33],
            ],
            [0.0, 0.0, -1.0],
            TRIM,
        )?;
        for side in [-1.0, 1.0] {
            self.quad(
                [
                    [REAR, side * 0.52, 0.33],
                    [FRONT, side * 0.52, 0.33],
                    [FRONT, side * 0.52, 0.79],
                    [REAR, side * 0.52, 0.79],
                ],
                [0.0, side, 0.0],
                TRIM,
            )?;
        }
        Ok(())
    }

    fn cabin(&mut self) -> Result<(), WorldMeshError> {
        const ROOF: f32 = 1.426;
        const TOP_REAR: f32 = -1.376;
        const TOP_FRONT: f32 = 0.19;
        const LOW_REAR: f32 = -1.55;
        const LOW_FRONT: f32 = 0.72;
        let cross_section = |t: f32| {
            (
                LOW_REAR + (TOP_REAR - LOW_REAR) * t,
                LOW_FRONT + (TOP_FRONT - LOW_FRONT) * t,
                0.714 + (0.595 - 0.714) * t,
                BELT + (ROOF - BELT) * t,
            )
        };
        let side_point = |side: f32, across: f32, t: f32, offset: f32| {
            let (rear, front, half, z) = cross_section(t);
            [rear + (front - rear) * across, side * (half + offset), z]
        };
        for side in [-1.0, 1.0] {
            let out = [0.0, side, 0.0];
            let p = |across, t| side_point(side, across, t, 0.0);
            self.quad(
                [p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
                out,
                BLACK,
            )?;
            // Three windows with wider C and B pillars, as on a five-door hatch.
            let glass = |across, t| side_point(side, across, t, 0.006);
            for (a, b, color) in [
                (0.060, 0.238, CAR_GLASS),
                (0.285, 0.571, GLASS_EDGE),
                (0.621, 0.938, CAR_GLASS),
            ] {
                self.quad(
                    [
                        glass(a, 0.10),
                        glass(b, 0.10),
                        glass(b, 0.91),
                        glass(a, 0.91),
                    ],
                    out,
                    color,
                )?;
            }
            // Painted roof gutter, separate from the side glazing.
            let e = |a, t| side_point(side, a, t, 0.007);
            self.quad(
                [
                    e(0.035, 0.955),
                    e(0.965, 0.955),
                    e(0.965, 0.982),
                    e(0.035, 0.982),
                ],
                out,
                EDGE,
            )?;
            let y0 = side * 0.692;
            let y1 = side * 0.833;
            let lo = self.world([0.378, y0.min(y1), 0.992]);
            let hi = self.world([0.543, y0.max(y1), 1.094]);
            append_solid_box(self.vertices, lo, hi, TRIM)?;
        }
        for end in [-1.0_f32, 1.0] {
            let p = |across: f32, t: f32, offset: f32| {
                let (rear, front, half, z) = cross_section(t);
                [
                    (if end > 0.0 { front } else { rear }) + end * offset,
                    across * half,
                    z,
                ]
            };
            let out = [end, 0.0, 0.0];
            self.quad(
                [
                    p(-1.0, 0.0, 0.0),
                    p(1.0, 0.0, 0.0),
                    p(1.0, 1.0, 0.0),
                    p(-1.0, 1.0, 0.0),
                ],
                out,
                TRIM,
            )?;
            self.quad(
                [
                    p(-0.91, 0.128, 0.007),
                    p(0.91, 0.128, 0.007),
                    p(0.86, 0.93, 0.007),
                    p(-0.86, 0.93, 0.007),
                ],
                out,
                CAR_GLASS,
            )?;
            self.quad(
                [
                    p(-0.85, 0.866, 0.010),
                    p(0.85, 0.866, 0.010),
                    p(0.84, 0.915, 0.010),
                    p(-0.84, 0.915, 0.010),
                ],
                out,
                GLASS_EDGE,
            )?;
        }
        self.quad(
            [
                [TOP_REAR, -0.595, ROOF],
                [TOP_FRONT, -0.595, ROOF],
                [TOP_FRONT, 0.595, ROOF],
                [TOP_REAR, 0.595, ROOF],
            ],
            [0.0, 0.0, 1.0],
            BONNET,
        )
    }

    fn wheel(&mut self, x: f32, side: f32) -> Result<(), WorldMeshError> {
        const SIDES: usize = 12;
        let point = |i: usize, y: f32, radius: f32| {
            let theta = i as f32 * core::f32::consts::TAU / SIDES as f32;
            [
                x + radius * theta.cos(),
                side * y,
                AXLE_Z + radius * theta.sin(),
            ]
        };
        let tire_profile = [
            (0.555, 0.281, SIDEWALL),
            (0.588, TIRE, TREAD),
            (0.801, TIRE, SIDEWALL),
            (0.842, 0.291, SIDEWALL),
            (0.845, 0.217, SIDEWALL),
        ];
        for i in 0..SIDES {
            let theta = (i as f32 + 0.5) * core::f32::consts::TAU / SIDES as f32;
            for (k, pair) in tire_profile.windows(2).enumerate() {
                let [(a, ar, shade), (b, br, _)] = [pair[0], pair[1]];
                let out = if k == 3 {
                    [0.0, side, 0.0]
                } else {
                    [theta.cos(), 0.0, theta.sin()]
                };
                self.quad(
                    [
                        point(i, a, ar),
                        point(i + 1, a, ar),
                        point(i + 1, b, br),
                        point(i, b, br),
                    ],
                    out,
                    shade,
                )?;
            }
            self.triangle(
                [
                    [x, side * 0.555, AXLE_Z],
                    point(i, 0.555, 0.281),
                    point(i + 1, 0.555, 0.281),
                ],
                [0.0, -side, 0.0],
                TREAD,
            )?;
            self.triangle(
                [
                    [x, side * 0.843, AXLE_Z],
                    point(i, 0.845, 0.217),
                    point(i + 1, 0.845, 0.217),
                ],
                [0.0, side, 0.0],
                STEEL,
            )?;
            if i % 2 == 0 {
                // Six recesses, readable even at the game's low world resolution.
                self.triangle(
                    [
                        point(i, 0.851, 0.066),
                        point(i, 0.851, 0.169),
                        point(i + 1, 0.851, 0.157),
                    ],
                    [0.0, side, 0.0],
                    TRIM,
                )?;
            }
        }
        Ok(())
    }

    fn lamps_and_bumpers(&mut self) -> Result<(), WorldMeshError> {
        for x in [REAR, FRONT] {
            let lo = self.world([x - 0.055, -0.765, 0.334]);
            let hi = self.world([x + 0.055, 0.765, 0.489]);
            append_solid_box(self.vertices, lo, hi, TRIM)?;
        }
        for (a, b) in [(-0.683, -0.374), (0.374, 0.683)] {
            self.panel(FRONT + 0.004, a, b, 0.589, 0.739, LIGHT)?;
            self.panel(REAR - 0.004, a, b, 0.557, 0.707, RED)?;
            self.panel(REAR - 0.008, a, b, 0.638, 0.680, AMBER)?;
        }
        self.panel(FRONT + 0.008, -0.350, 0.350, 0.593, 0.728, TRIM)?;
        for z in [0.617, 0.655, 0.693] {
            self.panel(FRONT + 0.012, -0.326, 0.326, z, z + 0.013, EDGE)?;
        }
        self.panel(REAR - 0.012, -0.192, 0.192, 0.501, 0.578, PLATE)?;
        self.panel(FRONT + 0.058, -0.192, 0.192, 0.372, 0.442, PLATE)?;
        self.panel(REAR - 0.016, -0.275, 0.275, 0.739, 0.754, EDGE)?;
        Ok(())
    }
}

pub(super) fn append_surface_car(
    vertices: &mut Vec<f32>,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let mut car = Hatchback { vertices, floor };
    car.body()?;
    car.cabin()?;
    for side in [-1.0, 1.0] {
        for axle in AXLES {
            car.wheel(axle, side)?;
        }
    }
    car.lamps_and_bumpers()
}
