// SPDX-License-Identifier: GPL-3.0-or-later
//! Destructible wooden scenery in the live dungeon. The visible barrel
//! profile and barricade dimensions also define the ray contact volume.
use core::f32::consts::{PI, TAU};

pub const BARREL_PROFILE: [(f32, f32); 7] = [
    (0.0, 0.29),
    (0.13, 0.34),
    (0.22, 0.36),
    (0.56, 0.40),
    (0.65, 0.40),
    (1.03, 0.34),
    (1.12, 0.30),
];
pub const BARRICADE_HEIGHT: f32 = 0.88;
pub const BARRICADE_INSET: f32 = 0.08;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WoodenProp {
    Barrel,
    Barricade,
}

impl WoodenProp {
    /// Town furniture reuses barricade IDs. Do not damage it. Other regional
    /// decorations are statues/rubble, not sewer barrels.
    pub fn campaign(tile: i32, depth: i32, branch: i32) -> Option<Self> {
        match tile {
            13 if depth > 0 => Some(Self::Barricade),
            33 | 34 if branch == 0 && (1..=5).contains(&depth) => Some(Self::Barrel),
            _ => None,
        }
    }

    // Cleared cells use the campaign's existing floor IDs and save format.
    // The barrel variants preserve the same water/dry distinction as SewerLevel.
    pub fn replacement(self, tile: i32) -> i32 {
        match (self, tile) {
            (Self::Barrel, 33) => 29, // WATER
            (Self::Barrel, 34) => 14, // EMPTY_SP
            _ => 1,                   // EMPTY
        }
    }

    pub fn distance(
        self,
        center: [f32; 3],
        origin: [f32; 3],
        direction: [f32; 3],
        limit: f32,
    ) -> Option<f32> {
        if !center
            .iter()
            .chain(&origin)
            .chain(&direction)
            .all(|v| v.is_finite())
            || direction.iter().all(|&v| v == 0.0)
            || !limit.is_finite()
            || limit < 0.0
        {
            return None;
        }
        let local = std::array::from_fn(|i| origin[i] - center[i]);
        let intersect = |planes: &[([f32; 3], f32)]| {
            let mut first = 0.0_f32;
            let mut last = limit;
            for &(normal, bound) in planes {
                let dot = |v: [f32; 3]| (0..3).map(|i| normal[i] * v[i]).sum::<f32>();
                let offset = bound - dot(local);
                let speed = dot(direction);
                if speed.abs() < 1e-7 {
                    if offset < 0.0 {
                        return None;
                    }
                } else if speed > 0.0 {
                    last = last.min(offset / speed);
                } else {
                    first = first.max(offset / speed);
                }
                if first > last {
                    return None;
                }
            }
            Some(first)
        };
        match self {
            Self::Barricade => {
                let r = 0.5 - BARRICADE_INSET;
                intersect(&[
                    ([1., 0., 0.], r),
                    ([-1., 0., 0.], r),
                    ([0., 1., 0.], r),
                    ([0., -1., 0.], r),
                    ([0., 0., 1.], BARRICADE_HEIGHT),
                    ([0., 0., -1.], 0.),
                ])
            }
            Self::Barrel => BARREL_PROFILE
                .windows(2)
                .filter_map(|band| {
                    let [(z0, r0), (z1, r1)] = [band[0], band[1]];
                    let apothem = (PI / 8.0).cos();
                    let slope = (r1 - r0) / (z1 - z0) * apothem;
                    let mut planes = [([0.; 3], 0.); 10];
                    for (i, plane) in planes[..8].iter_mut().enumerate() {
                        let angle = (i as f32 + 0.5) * TAU / 8.0;
                        *plane = (
                            [angle.cos(), angle.sin(), -slope],
                            r0 * apothem - z0 * slope,
                        );
                    }
                    planes[8] = ([0., 0., 1.], z1);
                    planes[9] = ([0., 0., -1.], -z0);
                    intersect(&planes)
                })
                .min_by(f32::total_cmp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_hit_visible_wood_not_empty_space_above_or_around_it() {
        let origin = [0., 0., 0.];
        for prop in [WoodenProp::Barrel, WoodenProp::Barricade] {
            assert!(prop
                .distance(origin, [-2., 0., 0.5], [1., 0., 0.], 3.)
                .is_some());
            assert_eq!(
                prop.distance(origin, [-2., 0., 1.4], [1., 0., 0.], 3.),
                None
            );
            assert_eq!(
                prop.distance(origin, [-2., 0.49, 0.5], [1., 0., 0.], 3.),
                None
            );
            assert!(prop
                .distance(origin, [0., 0., 2.], [0., 0., -1.], 3.)
                .is_some());
            assert_eq!(
                prop.distance(origin, [-2., 0., 0.5], [1., 0., 0.], 1.),
                None
            );
        }
    }

    #[test]
    fn only_campaign_wood_is_eligible() {
        assert_eq!(WoodenProp::campaign(13, 0, 0), None);
        assert_eq!(WoodenProp::campaign(33, 8, 0), None);
        assert_eq!(WoodenProp::campaign(34, 4, 1), None);
        assert_eq!(WoodenProp::campaign(33, 1, 0).unwrap().replacement(33), 29);
        assert_eq!(WoodenProp::campaign(34, 5, 0).unwrap().replacement(34), 14);
        assert_eq!(WoodenProp::campaign(13, 8, 0), Some(WoodenProp::Barricade));
        assert_eq!(WoodenProp::campaign(10, 8, 0), None);
    }
}
