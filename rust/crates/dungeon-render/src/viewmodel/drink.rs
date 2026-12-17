//! Bounded low-poly bottle and healing-glass burst for the wolf support paw.

use super::{cross, normalize, ViewmodelError, GPU_VIEWMODEL_VERTEX_STRIDE};

const SIDES: usize = 8;
const SHARDS: usize = 18;
const RINGS: [(f32, f32); 6] = [
    (-0.075, 0.065),
    (-0.055, 0.087),
    (0.085, 0.087),
    (0.13, 0.032),
    (0.18, 0.032),
    (0.19, 0.042),
];
// The reference flask is broad and flat rather than a cylindrical bottle.
// A few muted leather panels, a dark cord and a warm stopper read at low res.
const SKIN_RINGS: [(f32, f32); 6] = [
    (-0.092, 0.052),
    (-0.064, 0.112),
    (0.043, 0.102),
    (0.115, 0.030),
    (0.159, 0.023),
    (0.174, 0.033),
];
pub(super) const WATERSKIN_VISUAL: u8 = COLORS.len() as u8;
pub(super) const EXTRA_TRIANGLES: usize = SIDES * (RINGS.len() - 1) * 2 + SIDES * 2;

const COLORS: [[f32; 3]; 12] = [
    [0.65, 0.06, 0.10],
    [0.85, 0.38, 0.06],
    [0.85, 0.72, 0.12],
    [0.13, 0.53, 0.24],
    [0.12, 0.67, 0.64],
    [0.12, 0.40, 0.86],
    [0.24, 0.16, 0.60],
    [0.72, 0.14, 0.51],
    [0.36, 0.23, 0.12],
    [0.16, 0.16, 0.18],
    [0.65, 0.69, 0.72],
    [0.86, 0.81, 0.65],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrinkVisual {
    pub reach: f32,
    pub tilt: f32,
    pub appearance: u8,
    pub shatter: Option<f32>,
}

impl DrinkVisual {
    pub(super) fn validate(self) -> Result<(), ViewmodelError> {
        if self.appearance > WATERSKIN_VISUAL
            || (self.appearance == WATERSKIN_VISUAL && self.shatter.is_some())
            || !(0.0..=1.0).contains(&self.reach)
            || !(0.0..=1.0).contains(&self.tilt)
            || self.shatter.is_some_and(|t| !(0.0..=1.0).contains(&t))
        {
            return Err(ViewmodelError::NonFinitePose);
        }
        Ok(())
    }

    pub(super) fn offset(self) -> [f32; 3] {
        let contact = self.tilt * self.reach;
        [
            -0.50 * self.reach - 0.15 * contact,
            0.43 * self.reach + 0.10 * contact,
            -0.47 * self.reach,
        ]
    }

    pub(super) fn write_geometry(self, anchor: [f32; 3], output: &mut [f32]) -> usize {
        if let Some(t) = self.shatter {
            return self.write_shards(anchor, t, output);
        }
        if self.reach <= 0.0 {
            return 0;
        }
        let shift = self.offset();
        let center = [
            anchor[0] + shift[0] - 0.035,
            anchor[1] + shift[1] + 0.12,
            anchor[2] + shift[2],
        ];
        let (sin, cos) = (self.tilt * 1.35).sin_cos();
        let transform = |p: [f32; 3]| {
            [
                center[0] + p[0] * cos - p[1] * sin,
                center[1] + p[0] * sin + p[1] * cos,
                center[2] + p[2],
            ]
        };
        let skin = self.appearance == WATERSKIN_VISUAL;
        let profile = if skin { SKIN_RINGS } else { RINGS };
        let rings = profile.map(|(height, radius)| {
            core::array::from_fn::<_, SIDES, _>(|side| {
                let (s, c) = (core::f32::consts::TAU * side as f32 / SIDES as f32).sin_cos();
                transform([
                    radius * c,
                    height,
                    radius * s * if skin { 0.62 } else { 1.0 },
                ])
            })
        });
        let color = if skin {
            [0.43, 0.23, 0.11]
        } else {
            COLORS[self.appearance as usize]
        };
        let cork = if skin {
            [0.56, 0.39, 0.22]
        } else {
            [0.33, 0.24, 0.13]
        };
        let mut count = 0;
        for ring in 0..RINGS.len() - 1 {
            for side in 0..SIDES {
                let tint = if ring == RINGS.len() - 2 {
                    cork
                } else if skin && ring == 3 {
                    [0.19, 0.12, 0.07]
                } else if skin && matches!(side, 0 | 4) {
                    [0.31, 0.15, 0.07]
                } else {
                    color
                };
                let next = (side + 1) % SIDES;
                let a = rings[ring][side];
                let b = rings[ring][next];
                let c = rings[ring + 1][next];
                let d = rings[ring + 1][side];
                triangle(output, &mut count, [a, d, c], tint);
                triangle(output, &mut count, [a, c, b], tint);
            }
        }
        let bottom = transform([0.0, profile[0].0, 0.0]);
        let top = transform([0.0, profile[profile.len() - 1].0, 0.0]);
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            triangle(
                output,
                &mut count,
                [bottom, rings[0][side], rings[0][next]],
                color,
            );
            triangle(
                output,
                &mut count,
                [
                    top,
                    rings[RINGS.len() - 1][next],
                    rings[RINGS.len() - 1][side],
                ],
                cork,
            );
        }
        count
    }

    fn write_shards(self, anchor: [f32; 3], t: f32, output: &mut [f32]) -> usize {
        if t >= 1.0 {
            return 0;
        }
        let tint = COLORS[self.appearance as usize];
        let color = tint.map(|v| (0.4 + v * 0.6) * (1.0 - 0.65 * t));
        let center = [anchor[0] - 0.685, anchor[1] + 0.65, anchor[2] - 0.47];
        let mut count = 0;
        for i in 0..SHARDS {
            let angle = i as f32 * 2.399_963;
            let (s, c) = angle.sin_cos();
            let spread = (0.14 + 0.58 * t) * (0.7 + (i % 4) as f32 * 0.13);
            let p = [
                center[0] + 0.22 * t + 0.04 * c,
                center[1] + s * spread - 0.40 * t * t,
                center[2] + c * spread,
            ];
            let size = (0.028 + (i % 3) as f32 * 0.012) * (1.0 - 0.8 * t);
            let a = [p[0], p[1] + size * c, p[2] - size * s];
            let b = [p[0] + size * 0.5, p[1] - size * s, p[2] - size * c];
            let d = [p[0] - size * 0.3, p[1] - size * c, p[2] + size * s];
            triangle(output, &mut count, [a, b, d], color);
            triangle(output, &mut count, [a, d, b], color);
        }
        count
    }
}

fn triangle(output: &mut [f32], count: &mut usize, points: [[f32; 3]; 3], color: [f32; 3]) {
    let a = core::array::from_fn(|i| points[1][i] - points[0][i]);
    let b = core::array::from_fn(|i| points[2][i] - points[0][i]);
    let normal = normalize(cross(a, b));
    for (i, point) in points.iter().enumerate() {
        let start = (*count * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE;
        let vertex = &mut output[start..start + GPU_VIEWMODEL_VERTEX_STRIDE];
        vertex[..3].copy_from_slice(point);
        vertex[3..6].copy_from_slice(&normal);
        vertex[6..8].fill(0.0);
        vertex[8..11].copy_from_slice(&color);
        vertex[11] = 1.0;
    }
    *count += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waterskin_has_its_own_flattened_leather_mesh_and_never_shatters() {
        let mut output = [0.0; EXTRA_TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE];
        let mut visual = DrinkVisual {
            reach: 1.0,
            tilt: 0.0,
            appearance: WATERSKIN_VISUAL,
            shatter: None,
        };
        assert!(visual.validate().is_ok());
        assert_eq!(
            visual.write_geometry([0.0; 3], &mut output),
            EXTRA_TRIANGLES
        );
        let skin = output;
        assert!(skin.iter().all(|v| v.is_finite()));
        visual.appearance = 0;
        visual.write_geometry([0.0; 3], &mut output);
        assert_ne!(skin, output);
        visual.appearance = WATERSKIN_VISUAL;
        visual.shatter = Some(0.0);
        assert!(visual.validate().is_err());
    }

    #[test]
    fn appearance_and_shards_fit_the_existing_buffer() {
        let mut output = [0.0; EXTRA_TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE];
        for appearance in 0..12 {
            let mut visual = DrinkVisual {
                reach: 1.0,
                tilt: 1.0,
                appearance,
                shatter: None,
            };
            assert!(visual.validate().is_ok());
            assert_eq!(
                visual.write_geometry([0.0; 3], &mut output),
                EXTRA_TRIANGLES
            );
            visual.shatter = Some(0.0);
            assert_eq!(visual.write_geometry([0.0; 3], &mut output), SHARDS * 2);
            let initial = output;
            visual.shatter = Some(0.5);
            assert_eq!(visual.write_geometry([0.0; 3], &mut output), SHARDS * 2);
            assert_ne!(initial, output);
            assert!(output.iter().all(|v| v.is_finite()));
            visual.shatter = Some(1.0);
            assert_eq!(visual.write_geometry([0.0; 3], &mut output), 0);
        }
    }
}
