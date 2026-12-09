// SPDX-License-Identifier: GPL-3.0-or-later
//
// Geometry helpers adapted from Shattered Pixel Dungeon Builder.java.
// Pixel Dungeon Copyright (C) 2012-2015 Oleg Dolya.
// Shattered Pixel Dungeon portions Copyright (C) 2014-2026 Evan Debenham.

//! Rendering-independent room placement geometry.
//!
//! The search preserves Builder.findFreeSpace obstacle ordering, strict-overlap
//! tests, nearest-obstacle choice, and tie-break draw boundary. Randomness is
//! injected only for the exact width/height tie case so an adapter can consume
//! the same Java RNG draw at the same point in the stream.

use crate::geometry::PointI;
use crate::room_layout::RoomBounds;

/// Return the largest axis-aligned region around start that does not overlap
/// any non-empty room in collisions.
///
/// The callback is not called unless width and height loss are equal.
/// Returning true selects a horizontal (left/right) clip. The i32 arithmetic
/// intentionally wraps where the legacy Java code used 32-bit arithmetic.
pub fn find_free_space(
    start: PointI,
    collisions: &[RoomBounds],
    max_size: i32,
    mut choose_width_on_tie: impl FnMut() -> bool,
) -> RoomBounds {
    let mut space = RoomBounds::new(
        start.x.wrapping_sub(max_size),
        start.y.wrapping_sub(max_size),
        start.x.wrapping_add(max_size),
        start.y.wrapping_add(max_size),
    );

    let mut colliding = collisions.to_vec();
    loop {
        colliding.retain(|room| {
            !room.is_empty()
                && space.left.max(room.left) < space.right.min(room.right)
                && space.top.max(room.top) < space.bottom.min(room.bottom)
        });

        if colliding.is_empty() {
            break;
        }

        let mut closest_index = None;
        let mut closest_distance = i32::MAX as f32;

        for (index, room) in colliding.iter().enumerate() {
            let mut dx = 0_i32;
            let mut dy = 0_i32;
            let mut inside = true;

            if start.x <= room.left {
                inside = false;
                dx = room.left.wrapping_sub(start.x);
            } else if start.x >= room.right {
                inside = false;
                dx = start.x.wrapping_sub(room.right);
            }

            if start.y <= room.top {
                inside = false;
                dy = room.top.wrapping_sub(start.y);
            } else if start.y >= room.bottom {
                inside = false;
                dy = start.y.wrapping_sub(room.bottom);
            }

            if inside {
                return RoomBounds::new(start.x, start.y, start.x, start.y);
            }

            // Legacy Point.length multiplies and adds signed i32 values before
            // converting the result to f64 for sqrt.
            let squared = dx
                .wrapping_mul(dx)
                .wrapping_add(dy.wrapping_mul(dy));
            let distance = (f64::from(squared).sqrt()) as f32;
            if distance < closest_distance {
                closest_distance = distance;
                closest_index = Some(index);
            }
        }

        let Some(index) = closest_index else {
            break;
        };
        let closest = colliding[index];

        let mut width_loss = i32::MAX;
        if closest.left >= start.x {
            width_loss = space
                .right
                .wrapping_sub(closest.left)
                .wrapping_mul(space.rect_height().wrapping_add(1));
        } else if closest.right <= start.x {
            width_loss = closest
                .right
                .wrapping_sub(space.left)
                .wrapping_mul(space.rect_height().wrapping_add(1));
        }

        let mut height_loss = i32::MAX;
        if closest.top >= start.y {
            height_loss = space
                .bottom
                .wrapping_sub(closest.top)
                .wrapping_mul(space.rect_width().wrapping_add(1));
        } else if closest.bottom <= start.y {
            height_loss = closest
                .bottom
                .wrapping_sub(space.top)
                .wrapping_mul(space.rect_width().wrapping_add(1));
        }

        if width_loss < height_loss || (width_loss == height_loss && choose_width_on_tie()) {
            if closest.left >= start.x && closest.left < space.right {
                space.right = closest.left;
            }
            if closest.right <= start.x && closest.right > space.left {
                space.left = closest.right;
            }
        } else {
            if closest.top >= start.y && closest.top < space.bottom {
                space.bottom = closest.top;
            }
            if closest.bottom <= start.y && closest.bottom > space.top {
                space.top = closest.bottom;
            }
        }

        colliding.remove(index);
    }

    space
}

const DEGREES_PER_RADIAN: f64 = 180.0 / core::f64::consts::PI;

/// Legacy Builder.angleBetweenPoints, with zero degrees pointing upward.
/// Intermediate subtraction and division happen as f32 before promotion.
pub fn angle_between_points(from: [f32; 2], to: [f32; 2]) -> f32 {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let slope = f64::from(dy / dx);

    let mut angle =
        (DEGREES_PER_RADIAN * (slope.atan() + core::f64::consts::FRAC_PI_2)) as f32;
    if from[0] > to[0] {
        angle -= 180.0;
    }
    angle
}

/// Legacy Builder.angleBetweenRooms using integer room-center arithmetic.
pub fn angle_between_rooms(from: RoomBounds, to: RoomBounds) -> f32 {
    let from_center = [
        from.left.wrapping_add(from.right) as f32 / 2.0,
        from.top.wrapping_add(from.bottom) as f32 / 2.0,
    ];
    let to_center = [
        to.left.wrapping_add(to.right) as f32 / 2.0,
        to.top.wrapping_add(to.bottom) as f32 / 2.0,
    ];
    angle_between_points(from_center, to_center)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_collisions_keep_the_initial_square_search_region() {
        let space = find_free_space(PointI::new(10, 12), &[], 4, || {
            panic!("tie breaker must not be called")
        });
        assert_eq!(space, RoomBounds::new(6, 8, 14, 16));
    }

    #[test]
    fn clips_to_the_nearest_room_on_the_right() {
        let obstacles = [RoomBounds::new(2, -1, 6, 1)];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            panic!("no width/height tie expected")
        });
        assert_eq!(space, RoomBounds::new(-4, -4, 2, 4));
    }

    #[test]
    fn clips_to_the_nearest_room_below() {
        let obstacles = [RoomBounds::new(-1, 2, 1, 6)];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            panic!("no width/height tie expected")
        });
        assert_eq!(space, RoomBounds::new(-4, -4, 4, 2));
    }

    #[test]
    fn clips_multiple_obstacles_until_space_is_clear() {
        let obstacles = [
            RoomBounds::new(2, -1, 6, 1),
            RoomBounds::new(-5, -1, -2, 1),
        ];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            panic!("no width/height tie expected")
        });
        assert_eq!(space, RoomBounds::new(-2, -4, 2, 4));
    }

    #[test]
    fn a_start_strictly_inside_a_room_collapses_to_a_point() {
        let obstacles = [RoomBounds::new(-2, -2, 2, 2)];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            panic!("inside-room branch returns before tie handling")
        });
        assert_eq!(space, RoomBounds::new(0, 0, 0, 0));
    }

    #[test]
    fn obstacle_edges_are_not_treated_as_strict_interior() {
        let obstacles = [RoomBounds::new(0, -2, 2, 2)];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || true);
        assert_ne!(space, RoomBounds::new(0, 0, 0, 0));
    }

    #[test]
    fn width_height_ties_consume_one_injected_random_choice() {
        let obstacles = [RoomBounds::new(2, 2, 3, 3)];
        let mut calls = 0;
        let horizontal = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            calls += 1;
            true
        });
        assert_eq!(calls, 1);
        assert_eq!(horizontal, RoomBounds::new(-4, -4, 2, 4));

        calls = 0;
        let vertical = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            calls += 1;
            false
        });
        assert_eq!(calls, 1);
        assert_eq!(vertical, RoomBounds::new(-4, -4, 4, 2));
    }

    #[test]
    fn empty_and_non_overlapping_rooms_do_not_change_the_result() {
        let obstacles = [
            RoomBounds::new(20, 20, 20, 25),
            RoomBounds::new(20, 20, 25, 20),
            RoomBounds::new(5, 5, 8, 8),
        ];
        let space = find_free_space(PointI::new(0, 0), &obstacles, 4, || {
            panic!("all obstacles are empty or outside the search region")
        });
        assert_eq!(space, RoomBounds::new(-4, -4, 4, 4));
    }

    #[test]
    fn builder_angles_use_zero_for_up_and_90_for_right() {
        assert_eq!(angle_between_points([0.0, 0.0], [0.0, -2.0]), 0.0);
        assert_eq!(angle_between_points([0.0, 0.0], [2.0, 0.0]), 90.0);
        assert_eq!(angle_between_points([0.0, 0.0], [0.0, 2.0]), 180.0);
        assert_eq!(angle_between_points([0.0, 0.0], [-2.0, 0.0]), -90.0);
    }

    #[test]
    fn builder_room_angle_uses_room_midpoints() {
        let from = RoomBounds::new(0, 0, 4, 4);
        let right = RoomBounds::new(8, 0, 12, 4);
        assert_eq!(angle_between_rooms(from, right), 90.0);
    }

    #[test]
    fn coincident_points_keep_the_legacy_nan_result() {
        assert!(angle_between_points([1.0, 1.0], [1.0, 1.0]).is_nan());
    }
}
