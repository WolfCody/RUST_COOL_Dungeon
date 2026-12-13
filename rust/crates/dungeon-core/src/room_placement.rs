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
use crate::room_layout::{RoomBounds, RoomGraph, RoomId};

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
            let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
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

    let mut angle = (DEGREES_PER_RADIAN * (slope.atan() + core::f64::consts::FRAC_PI_2)) as f32;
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

/// Legacy loop curvature, preserving Java's f32/f64 conversion boundaries.
pub fn loop_target_angle(percent: f32, exponent: i32, intensity: f32, offset: f32) -> f32 {
    let percent = percent + offset;
    let x = f64::from(percent);
    let power = exponent.wrapping_mul(2);
    let curve = 4.0_f64.powi(power) * ((x % 0.5) - 0.25).powi(power.wrapping_add(1))
        + 0.25
        + 0.5 * (2.0 * x).floor();
    360.0
        * (f64::from(intensity) * curve + f64::from((1.0 - intensity) * percent)
            - f64::from(offset)) as f32
}

/// Ordered f32 mean of room centers, matching the original builder.
pub fn loop_center(rooms: &[RoomBounds]) -> Option<[f32; 2]> {
    if rooms.is_empty() {
        return None;
    }
    let mut center = [0.0_f32; 2];
    for room in rooms {
        center[0] += room.left.wrapping_add(room.right) as f32 / 2.0;
        center[1] += room.top.wrapping_add(room.bottom) as f32 / 2.0;
    }
    Some([
        center[0] / rooms.len() as f32,
        center[1] / rooms.len() as f32,
    ])
}

/// Choose the closest of five legacy random angles. Deliberately use linear,
/// not circular distance, and retain the first angle on a tie.
pub fn loop_branch_angle(room: RoomBounds, center: [f32; 2], angles: [f32; 5]) -> f32 {
    let origin = [
        room.left.wrapping_add(room.right) as f32 / 2.0,
        room.top.wrapping_add(room.bottom) as f32 / 2.0,
    ];
    let mut target = angle_between_points(origin, center);
    if target < 0.0 {
        target += 360.0;
    }
    let mut selected = angles[0];
    for angle in &angles[1..] {
        if (target - angle).abs() < (target - selected).abs() {
            selected = *angle;
        }
    }
    selected
}

/// Minimum and maximum inclusive dimensions for a room type.
///
/// The dimension sampler is supplied separately to preserve the legacy order:
/// Builder.findFreeSpace consumes its optional tie-break random value first,
/// then Room.setSize() samples width followed by height.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoomSizeLimits {
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
}

impl RoomSizeLimits {
    pub const fn new(min_width: i32, max_width: i32, min_height: i32, max_height: i32) -> Self {
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    const fn is_valid(self) -> bool {
        self.min_width > 0
            && self.min_height > 0
            && self.max_width >= self.min_width
            && self.max_height >= self.min_height
    }
}

/// Invalid inputs to the room placement port.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomPlacementError {
    MissingRoom(RoomId),
    SameRoomId,
    InvalidSizeLimits,
    SampledSizeOutsideLimits,
}

impl core::fmt::Display for RoomPlacementError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingRoom(id) => write!(f, "room {id} is not present in the graph"),
            Self::SameRoomId => f.write_str("a room cannot be placed against itself"),
            Self::InvalidSizeLimits => f.write_str("room size limits are invalid"),
            Self::SampledSizeOutsideLimits => {
                f.write_str("sampled room dimensions are outside the declared limits")
            }
        }
    }
}

impl std::error::Error for RoomPlacementError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PlacementDirection {
    Left,
    Top,
    Right,
    Bottom,
}

fn java_round_f64_to_i32(value: f64) -> i32 {
    let rounded = (value + 0.5).floor();
    if rounded.is_nan() {
        0
    } else if rounded >= i64::MAX as f64 {
        i64::MAX as i32
    } else if rounded <= i64::MIN as f64 {
        i64::MIN as i32
    } else {
        (rounded as i64) as i32
    }
}

fn java_round_f32_to_i32(value: f32) -> i32 {
    if value.is_nan() {
        0
    } else {
        (value + 0.5_f32).floor() as i32
    }
}

fn legacy_gate_i32(minimum: i32, value: i32, maximum: i32) -> i32 {
    let minimum = minimum as f32;
    let value = value as f32;
    let maximum = maximum as f32;
    if value < minimum {
        minimum as i32
    } else if value > maximum {
        maximum as i32
    } else {
        value as i32
    }
}

/// Shared placement ray, independent of the room graph and random stream.
fn placement_line(
    prev: RoomBounds,
    requested_angle: f32,
) -> (PointI, PlacementDirection, f64, f64) {
    let mut angle = requested_angle % 360.0;
    if angle < 0.0 {
        angle += 360.0;
    }

    let prev_center_x = prev.left.wrapping_add(prev.right) as f32 / 2.0;
    let prev_center_y = prev.top.wrapping_add(prev.bottom) as f32 / 2.0;

    // Builder.java promotes the f32 angle to f64 before dividing by A.
    let slope = (f64::from(angle) / DEGREES_PER_RADIAN + core::f64::consts::FRAC_PI_2).tan();
    let intercept = f64::from(prev_center_y) - slope * f64::from(prev_center_x);

    let (mut start, direction) = if slope.abs() >= 1.0 {
        // Written as in Builder.java; a range check would treat NaN differently.
        #[allow(clippy::manual_range_contains)]
        let top_side = angle < 90.0 || angle > 270.0;
        if top_side {
            (
                PointI::new(
                    java_round_f64_to_i32((f64::from(prev.top) - intercept) / slope),
                    prev.top,
                ),
                PlacementDirection::Top,
            )
        } else {
            (
                PointI::new(
                    java_round_f64_to_i32((f64::from(prev.bottom) - intercept) / slope),
                    prev.bottom,
                ),
                PlacementDirection::Bottom,
            )
        }
    } else if angle < 180.0 {
        (
            PointI::new(
                prev.right,
                java_round_f64_to_i32(slope * f64::from(prev.right) + intercept),
            ),
            PlacementDirection::Right,
        )
    } else {
        (
            PointI::new(
                prev.left,
                java_round_f64_to_i32(slope * f64::from(prev.left) + intercept),
            ),
            PlacementDirection::Left,
        )
    };

    match direction {
        PlacementDirection::Top | PlacementDirection::Bottom => {
            start.x = legacy_gate_i32(
                prev.left.wrapping_add(1),
                start.x,
                prev.right.wrapping_sub(1),
            );
        }
        PlacementDirection::Left | PlacementDirection::Right => {
            start.y = legacy_gate_i32(
                prev.top.wrapping_add(1),
                start.y,
                prev.bottom.wrapping_sub(1),
            );
        }
    }
    (start, direction, slope, intercept)
}

/// Resolve free space using the same tie-break boundary as the legacy builder.
pub fn find_placement_space(
    prev: RoomBounds,
    collisions: &[RoomBounds],
    max_size: i32,
    requested_angle: f32,
    choose_width_on_tie: impl FnMut() -> bool,
) -> RoomBounds {
    let (start, _, _, _) = placement_line(prev, requested_angle);
    find_free_space(start, collisions, max_size, choose_width_on_tie)
}

/// Position an already-sized room. The Android adapter retains concrete room
/// sizing and connection callbacks, including subclass-specific behavior.
pub fn position_room_in_space(
    prev: RoomBounds,
    space: RoomBounds,
    requested_angle: f32,
    next_width: i32,
    next_height: i32,
) -> RoomBounds {
    let (_, direction, slope, intercept) = placement_line(prev, requested_angle);
    let (mut next_left, mut next_top) = match direction {
        PlacementDirection::Top => {
            let target_y = prev.top as f32 - (next_height - 1) as f32 / 2.0;
            let target_x = ((f64::from(target_y) - intercept) / slope) as f32;
            (
                java_round_f32_to_i32(target_x - (next_width - 1) as f32 / 2.0),
                prev.top.wrapping_sub(next_height - 1),
            )
        }
        PlacementDirection::Bottom => {
            let target_y = prev.bottom as f32 + (next_height - 1) as f32 / 2.0;
            let target_x = ((f64::from(target_y) - intercept) / slope) as f32;
            (
                java_round_f32_to_i32(target_x - (next_width - 1) as f32 / 2.0),
                prev.bottom,
            )
        }
        PlacementDirection::Right => {
            let target_x = prev.right as f32 + (next_width - 1) as f32 / 2.0;
            let target_y = (slope * f64::from(target_x) + intercept) as f32;
            (
                prev.right,
                java_round_f32_to_i32(target_y - (next_height - 1) as f32 / 2.0),
            )
        }
        PlacementDirection::Left => {
            let target_x = prev.left as f32 - (next_width - 1) as f32 / 2.0;
            let target_y = (slope * f64::from(target_x) + intercept) as f32;
            (
                prev.left.wrapping_sub(next_width - 1),
                java_round_f32_to_i32(target_y - (next_height - 1) as f32 / 2.0),
            )
        }
    };

    let mut next_right = next_left.wrapping_add(next_width - 1);
    let mut next_bottom = next_top.wrapping_add(next_height - 1);

    match direction {
        PlacementDirection::Top | PlacementDirection::Bottom => {
            if next_right < prev.left.wrapping_add(2) {
                let shift = prev.left.wrapping_add(2).wrapping_sub(next_right);
                next_left = next_left.wrapping_add(shift);
                next_right = next_right.wrapping_add(shift);
            } else if next_left > prev.right.wrapping_sub(2) {
                let shift = prev.right.wrapping_sub(2).wrapping_sub(next_left);
                next_left = next_left.wrapping_add(shift);
                next_right = next_right.wrapping_add(shift);
            }

            if next_right > space.right {
                let shift = space.right.wrapping_sub(next_right);
                next_left = next_left.wrapping_add(shift);
                next_right = next_right.wrapping_add(shift);
            } else if next_left < space.left {
                let shift = space.left.wrapping_sub(next_left);
                next_left = next_left.wrapping_add(shift);
                next_right = next_right.wrapping_add(shift);
            }
        }
        PlacementDirection::Left | PlacementDirection::Right => {
            if next_bottom < prev.top.wrapping_add(2) {
                let shift = prev.top.wrapping_add(2).wrapping_sub(next_bottom);
                next_top = next_top.wrapping_add(shift);
                next_bottom = next_bottom.wrapping_add(shift);
            } else if next_top > prev.bottom.wrapping_sub(2) {
                let shift = prev.bottom.wrapping_sub(2).wrapping_sub(next_top);
                next_top = next_top.wrapping_add(shift);
                next_bottom = next_bottom.wrapping_add(shift);
            }

            if next_bottom > space.bottom {
                let shift = space.bottom.wrapping_sub(next_bottom);
                next_top = next_top.wrapping_add(shift);
                next_bottom = next_bottom.wrapping_add(shift);
            } else if next_top < space.top {
                let shift = space.top.wrapping_sub(next_top);
                next_top = next_top.wrapping_add(shift);
                next_bottom = next_bottom.wrapping_add(shift);
            }
        }
    }

    RoomBounds::new(next_left, next_top, next_right, next_bottom)
}

/// Port of Builder.placeRoom over the logical RoomGraph.
///
/// Returns the resulting center-to-center angle, or -1.0 when the room cannot
/// fit or cannot connect, matching the legacy sentinel. A failed connection
/// intentionally leaves the candidate bounds and any neighbour side effect in
/// place, because Java Room.connect() may add a neighbour before capacity or
/// entrance/exit checks fail.
///
/// Random calls are injected at their original boundaries. The tie-breaker is
/// consulted only by find_free_space; sample_dimensions is called only after
/// the free-space minimum-size check succeeds, and its tuple is interpreted as
/// the width sample followed by the height sample from Java NormalIntRange.
pub fn place_room(
    graph: &mut RoomGraph,
    prev_id: RoomId,
    next_id: RoomId,
    limits: RoomSizeLimits,
    requested_angle: f32,
    mut choose_width_on_tie: impl FnMut() -> bool,
    mut sample_dimensions: impl FnMut() -> (i32, i32),
) -> Result<f32, RoomPlacementError> {
    if prev_id == next_id {
        return Err(RoomPlacementError::SameRoomId);
    }
    if !limits.is_valid() {
        return Err(RoomPlacementError::InvalidSizeLimits);
    }

    let prev = graph
        .room(prev_id)
        .ok_or(RoomPlacementError::MissingRoom(prev_id))?
        .bounds;
    if graph.room(next_id).is_none() {
        return Err(RoomPlacementError::MissingRoom(next_id));
    }

    // Builder receives the existing room list as collision input. Empty rooms
    // are filtered by find_free_space, while a previously attempted placement
    // remains visible exactly as in the Java ArrayList path.
    let collisions: Vec<_> = graph.rooms().iter().map(|room| room.bounds).collect();
    let space = find_placement_space(
        prev,
        &collisions,
        limits.max_width.max(limits.max_height),
        requested_angle,
        &mut choose_width_on_tie,
    );

    let available_width = space.rect_width().wrapping_add(1);
    let available_height = space.rect_height().wrapping_add(1);
    if available_width < limits.min_width || available_height < limits.min_height {
        return Ok(-1.0);
    }

    // This callback represents Room.setSize() and is deliberately called only
    // after free-space resolution to preserve the Java RNG consumption order.
    let (sampled_width, sampled_height) = sample_dimensions();
    if sampled_width < limits.min_width
        || sampled_width > limits.max_width
        || sampled_height < limits.min_height
        || sampled_height > limits.max_height
    {
        return Err(RoomPlacementError::SampledSizeOutsideLimits);
    }

    let next_width = sampled_width.min(available_width);
    let next_height = sampled_height.min(available_height);

    let next_bounds = position_room_in_space(prev, space, requested_angle, next_width, next_height);
    graph
        .room_mut(next_id)
        .ok_or(RoomPlacementError::MissingRoom(next_id))?
        .bounds = next_bounds;

    if graph.connect(next_id, prev_id) {
        Ok(angle_between_rooms(prev, next_bounds))
    } else {
        Ok(-1.0)
    }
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
        let obstacles = [RoomBounds::new(2, -1, 6, 1), RoomBounds::new(-5, -1, -2, 1)];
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

    fn add_room(graph: &mut RoomGraph, id: RoomId, bounds: RoomBounds, entrance: bool, exit: bool) {
        let mut room = crate::room_layout::Room::new(id, bounds);
        room.is_entrance = entrance;
        room.is_exit = exit;
        assert!(graph.add_room(room));
    }

    #[test]
    fn place_room_to_the_right_preserves_dimensions_and_connection_graph() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), false, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, false);
        let limits = RoomSizeLimits::new(5, 5, 5, 5);
        let mut sampled = 0;

        let angle = place_room(
            &mut graph,
            1,
            2,
            limits,
            90.0,
            || panic!("no tie expected in this placement"),
            || {
                sampled += 1;
                (5, 5)
            },
        )
        .unwrap();

        assert_eq!(sampled, 1);
        assert!((angle - 90.0).abs() < 0.001);
        assert_eq!(graph.room(2).unwrap().bounds, RoomBounds::new(4, 0, 8, 4));
        assert!(graph.room(1).unwrap().is_connected_to(2));
        assert!(graph.room(2).unwrap().is_connected_to(1));
    }

    #[test]
    fn place_room_above_previous_room_uses_the_legacy_zero_angle() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), false, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, false);

        let angle = place_room(
            &mut graph,
            1,
            2,
            RoomSizeLimits::new(5, 5, 5, 5),
            0.0,
            || panic!("no tie expected in this placement"),
            || (5, 5),
        )
        .unwrap();

        assert!(angle.abs() < 0.001);
        assert_eq!(graph.room(2).unwrap().bounds, RoomBounds::new(0, -4, 4, 0));
        assert!(graph.room(1).unwrap().is_connected_to(2));
    }

    #[test]
    fn failed_entrance_exit_connection_keeps_the_candidate_and_neighbour_side_effect() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), true, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, true);

        let result = place_room(
            &mut graph,
            1,
            2,
            RoomSizeLimits::new(5, 5, 5, 5),
            90.0,
            || panic!("no tie expected in this placement"),
            || (5, 5),
        )
        .unwrap();

        assert_eq!(result, -1.0);
        assert_eq!(graph.room(2).unwrap().bounds, RoomBounds::new(4, 0, 8, 4));
        assert!(graph.room(1).unwrap().has_neighbour(2));
        assert!(graph.room(2).unwrap().has_neighbour(1));
        assert!(!graph.room(1).unwrap().is_connected_to(2));
    }

    #[test]
    fn insufficient_free_space_does_not_sample_room_dimensions() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), false, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, false);
        add_room(&mut graph, 3, RoomBounds::new(7, 0, 11, 4), false, false);

        let result = place_room(
            &mut graph,
            1,
            2,
            RoomSizeLimits::new(5, 5, 5, 5),
            90.0,
            || panic!("no tie expected in this placement"),
            || panic!("size sampling must not occur when minimum size cannot fit"),
        )
        .unwrap();

        assert_eq!(result, -1.0);
        assert_eq!(graph.room(2).unwrap().bounds, RoomBounds::default());
    }

    #[test]
    fn sampled_dimensions_are_validated_before_mutating_the_candidate() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), false, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, false);

        let result = place_room(
            &mut graph,
            1,
            2,
            RoomSizeLimits::new(5, 7, 5, 7),
            90.0,
            || panic!("no tie expected in this placement"),
            || (4, 6),
        );

        assert_eq!(result, Err(RoomPlacementError::SampledSizeOutsideLimits));
        assert_eq!(graph.room(2).unwrap().bounds, RoomBounds::default());
    }

    #[test]
    fn invalid_room_profiles_and_missing_rooms_are_rejected() {
        let mut graph = RoomGraph::new();
        add_room(&mut graph, 1, RoomBounds::new(0, 0, 4, 4), false, false);
        add_room(&mut graph, 2, RoomBounds::default(), false, false);

        let invalid = place_room(
            &mut graph,
            1,
            2,
            RoomSizeLimits::new(0, 5, 5, 5),
            90.0,
            || false,
            || (5, 5),
        );
        assert_eq!(invalid, Err(RoomPlacementError::InvalidSizeLimits));

        let missing = place_room(
            &mut graph,
            1,
            99,
            RoomSizeLimits::new(5, 5, 5, 5),
            90.0,
            || false,
            || (5, 5),
        );
        assert_eq!(missing, Err(RoomPlacementError::MissingRoom(99)));
    }
}
