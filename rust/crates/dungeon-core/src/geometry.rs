// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Pixel Dungeon Point/PointF/Rect utilities.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent integer and floating-point geometry primitives.
//!
//! Integer offsets and rectangle arithmetic use wrapping operations where
//! Java's original int implementation wrapped on overflow. Floating-point
//! normalization is deliberately fallible: a zero-length vector is left
//! unchanged instead of being turned into NaN values.

/// Mutable integer point used for logical dungeon coordinates.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct PointI {
    pub x: i32,
    pub y: i32,
}

impl PointI {
    pub const ZERO: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_zero(self) -> bool {
        self.x == 0 && self.y == 0
    }

    pub fn set(&mut self, x: i32, y: i32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn scale(&mut self, factor: f32) -> &mut Self {
        self.x = (self.x as f32 * factor) as i32;
        self.y = (self.y as f32 * factor) as i32;
        self
    }

    pub fn offset(&mut self, dx: i32, dy: i32) -> &mut Self {
        self.x = self.x.wrapping_add(dx);
        self.y = self.y.wrapping_add(dy);
        self
    }

    pub fn length(self) -> f32 {
        (self.x as f32).hypot(self.y as f32)
    }

    pub fn distance(a: Self, b: Self) -> f32 {
        (a.x as f32 - b.x as f32).hypot(a.y as f32 - b.y as f32)
    }
}

/// Floating-point vector used for rendering and interpolated movement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

impl PointF {
    // Preserve the exact legacy Java constant; std::f32::consts::PI differs slightly.
    #[allow(clippy::approx_constant)]
    pub const PI: f32 = 3.141_592_6;
    pub const PI2: f32 = Self::PI * 2.0;
    pub const G2R: f32 = Self::PI / 180.0;

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub const fn from_point(point: PointI) -> Self {
        Self {
            x: point.x as f32,
            y: point.y as f32,
        }
    }

    pub const fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }

    pub fn set(&mut self, x: f32, y: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn set_uniform(&mut self, value: f32) -> &mut Self {
        self.x = value;
        self.y = value;
        self
    }

    pub fn scale(&mut self, factor: f32) -> &mut Self {
        self.x *= factor;
        self.y *= factor;
        self
    }

    pub fn inverse_scale(&mut self, factor: f32) -> &mut Self {
        self.x /= factor;
        self.y /= factor;
        self
    }

    pub fn polar(&mut self, angle: f32, length: f32) -> &mut Self {
        self.x = length * angle.cos();
        self.y = length * angle.sin();
        self
    }

    pub fn offset(&mut self, dx: f32, dy: f32) -> &mut Self {
        self.x += dx;
        self.y += dy;
        self
    }

    pub fn negate(&mut self) -> &mut Self {
        self.x = -self.x;
        self.y = -self.y;
        self
    }

    /// Normalize this vector, returning false for zero or non-finite length.
    ///
    /// The legacy Java method divided by zero for a zero vector. Returning
    /// false keeps callers from accidentally propagating NaN coordinates.
    pub fn try_normalize(&mut self) -> bool {
        let magnitude = self.length();
        if magnitude == 0.0 || !magnitude.is_finite() {
            return false;
        }
        self.x /= magnitude;
        self.y /= magnitude;
        true
    }

    /// Convert using Java's float-to-int truncation semantics (toward zero).
    pub fn trunc_to_point(self) -> PointI {
        PointI::new(self.x as i32, self.y as i32)
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn sum(a: Self, b: Self) -> Self {
        Self::new(a.x + b.x, a.y + b.y)
    }

    pub fn difference(a: Self, b: Self) -> Self {
        Self::new(a.x - b.x, a.y - b.y)
    }

    pub fn interpolate(a: Self, b: Self, amount: f32) -> Self {
        Self::new(a.x + (b.x - a.x) * amount, a.y + (b.y - a.y) * amount)
    }

    pub fn distance(a: Self, b: Self) -> f32 {
        (a.x - b.x).hypot(a.y - b.y)
    }

    pub fn angle(x: f32, y: f32) -> f32 {
        y.atan2(x)
    }

    pub fn angle_between(start: Self, end: Self) -> f32 {
        (end.y - start.y).atan2(end.x - start.x)
    }
}

/// Integer rectangle with a half-open containment contract.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right.wrapping_sub(self.left)
    }

    pub const fn height(self) -> i32 {
        self.bottom.wrapping_sub(self.top)
    }

    pub const fn area(self) -> i32 {
        self.width().wrapping_mul(self.height())
    }

    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn set(&mut self, left: i32, top: i32, right: i32, bottom: i32) -> &mut Self {
        self.left = left;
        self.top = top;
        self.right = right;
        self.bottom = bottom;
        self
    }

    pub fn set_position(&mut self, x: i32, y: i32) -> &mut Self {
        let width = self.width();
        let height = self.height();
        self.set(x, y, x.wrapping_add(width), y.wrapping_add(height))
    }

    pub fn shift(&mut self, dx: i32, dy: i32) -> &mut Self {
        self.left = self.left.wrapping_add(dx);
        self.right = self.right.wrapping_add(dx);
        self.top = self.top.wrapping_add(dy);
        self.bottom = self.bottom.wrapping_add(dy);
        self
    }

    pub fn resize(&mut self, width: i32, height: i32) -> &mut Self {
        self.set(
            self.left,
            self.top,
            self.left.wrapping_add(width),
            self.top.wrapping_add(height),
        )
    }

    pub fn clear(&mut self) -> &mut Self {
        self.set(0, 0, 0, 0)
    }

    pub fn intersection(self, other: Self) -> Self {
        Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }

    pub fn union(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// Extend the half-open rectangle to include one logical tile coordinate.
    pub fn include_point(&mut self, point: PointI) -> &mut Self {
        if self.is_empty() {
            return self.set(
                point.x,
                point.y,
                point.x.wrapping_add(1),
                point.y.wrapping_add(1),
            );
        }

        if point.x < self.left {
            self.left = point.x;
        } else if point.x >= self.right {
            self.right = point.x.wrapping_add(1);
        }
        if point.y < self.top {
            self.top = point.y;
        } else if point.y >= self.bottom {
            self.bottom = point.y.wrapping_add(1);
        }
        self
    }

    pub const fn contains(self, point: PointI) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }

    pub fn shrink(self, amount: i32) -> Self {
        Self::new(
            self.left.wrapping_add(amount),
            self.top.wrapping_add(amount),
            self.right.wrapping_sub(amount),
            self.bottom.wrapping_sub(amount),
        )
    }

    pub fn scale(self, factor: i32) -> Self {
        Self::new(
            self.left.wrapping_mul(factor),
            self.top.wrapping_mul(factor),
            self.right.wrapping_mul(factor),
            self.bottom.wrapping_mul(factor),
        )
    }

    /// Enumerate grid points in the same x-major order as the legacy Java helper.
    ///
    /// Unlike contains(), this deliberately treats right and bottom as inclusive.
    pub fn points_inclusive(self) -> Vec<PointI> {
        let mut points = Vec::new();
        if self.left > self.right || self.top > self.bottom {
            return points;
        }

        let mut x = self.left;
        loop {
            let mut y = self.top;
            loop {
                points.push(PointI::new(x, y));
                if y == self.bottom {
                    break;
                }
                y += 1;
            }

            if x == self.right {
                break;
            }
            x += 1;
        }

        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_point_operations_preserve_java_truncation() {
        let mut point = PointI::new(3, -3);
        point.scale(0.5).offset(2, -2);
        assert_eq!(point, PointI::new(3, -3));
        assert!((point.length() - 18.0_f32.sqrt()).abs() < 0.0001);
    }

    #[test]
    fn floating_point_normalization_is_fallible_for_zero() {
        let mut zero = PointF::default();
        assert!(!zero.try_normalize());
        assert_eq!(zero, PointF::default());

        let mut vector = PointF::new(3.0, 4.0);
        assert!(vector.try_normalize());
        assert!((vector.length() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn floating_point_helpers_match_expected_vector_math() {
        let a = PointF::new(1.0, 2.0);
        let b = PointF::new(5.0, 6.0);
        assert_eq!(PointF::sum(a, b), PointF::new(6.0, 8.0));
        assert_eq!(PointF::difference(b, a), PointF::new(4.0, 4.0));
        assert_eq!(PointF::interpolate(a, b, 0.5), PointF::new(3.0, 4.0));
        assert!((PointF::distance(a, b) - 32.0_f32.sqrt()).abs() < 0.0001);
    }

    #[test]
    fn rectangle_uses_half_open_bounds_and_includes_tiles() {
        let mut rect = RectI::new(1, 2, 4, 6);
        assert!(rect.contains(PointI::new(1, 2)));
        assert!(!rect.contains(PointI::new(4, 6)));
        rect.include_point(PointI::new(5, 7));
        assert_eq!(rect, RectI::new(1, 2, 6, 8));
    }

    #[test]
    fn inclusive_rectangle_points_match_legacy_order_and_bounds() {
        let rect = RectI::new(2, 3, 3, 4);
        assert_eq!(
            rect.points_inclusive(),
            vec![
                PointI::new(2, 3),
                PointI::new(2, 4),
                PointI::new(3, 3),
                PointI::new(3, 4),
            ]
        );
    }

    #[test]
    fn inclusive_rectangle_points_handle_empty_and_inverted_ranges() {
        assert_eq!(
            RectI::new(5, 7, 5, 7).points_inclusive(),
            vec![PointI::new(5, 7)]
        );
        assert!(RectI::new(4, 0, 3, 2).points_inclusive().is_empty());
        assert!(RectI::new(0, 4, 2, 3).points_inclusive().is_empty());
    }

    #[test]
    fn rectangle_intersection_and_union_are_deterministic() {
        let a = RectI::new(0, 0, 4, 4);
        let b = RectI::new(2, 1, 6, 3);
        assert_eq!(a.intersection(b), RectI::new(2, 1, 4, 3));
        assert_eq!(a.union(b), RectI::new(0, 0, 6, 4));
        assert_eq!(a.shrink(1), RectI::new(1, 1, 3, 3));
    }
}
