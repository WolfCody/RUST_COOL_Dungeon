// SPDX-License-Identifier: GPL-3.0-or-later
//
// Bleeding damage rules adapted from Shattered Pixel Dungeon Bleeding.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic numeric rules for the Bleeding damage-over-time buff.
//!
//! Random level reduction, target damage application, death callbacks,
//! source provenance, visuals and save-bundle IO remain adapter responsibilities.

/// Match Java Math.round(float): floor(value + 0.5), including its saturating
/// float-to-int conversion for NaN and values outside the i32 range.
fn java_round(value: f32) -> i32 {
    (value + 0.5_f32).floor() as i32
}

/// Damage selected for one Bleeding tick.
///
/// Java applies damage and spends one tick only when the rounded value is
/// positive; a non-positive result therefore becomes None.
pub fn tick_damage(level: f32) -> Option<i32> {
    let damage = java_round(level);
    (damage > 0).then_some(damage)
}

/// Whether the buff detaches after Java's random post-damage level reduction.
pub fn should_detach_after_tick(next_level: f32) -> bool {
    java_round(next_level) <= 0
}

/// Average future damage estimate used by Bleeding.totalIncomingDMG().
///
/// Keep the multiply-before-round order from Java's Math.round(level * 4f).
pub fn total_incoming_damage(level: f32) -> i32 {
    java_round(level * 4.0_f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_damage_uses_java_rounding_and_positive_damage_gate() {
        assert_eq!(tick_damage(0.0), None);
        assert_eq!(tick_damage(0.49), None);
        assert_eq!(tick_damage(0.5), Some(1));
        assert_eq!(tick_damage(1.5), Some(2));
        assert_eq!(tick_damage(8.49), Some(8));
        assert_eq!(tick_damage(-0.5), None);
    }

    #[test]
    fn detach_threshold_matches_rounded_post_tick_level() {
        assert!(should_detach_after_tick(-2.0));
        assert!(should_detach_after_tick(-0.49));
        assert!(should_detach_after_tick(0.49));
        assert!(!should_detach_after_tick(0.5));
        assert!(!should_detach_after_tick(1.0));
    }

    #[test]
    fn incoming_damage_multiplies_before_rounding() {
        assert_eq!(total_incoming_damage(0.12), 0);
        assert_eq!(total_incoming_damage(0.13), 1);
        assert_eq!(total_incoming_damage(1.125), 5);
        assert_eq!(total_incoming_damage(3.0), 12);
    }

    #[test]
    fn java_rounding_handles_non_finite_and_extreme_values() {
        assert_eq!(java_round(f32::NAN), 0);
        assert_eq!(java_round(f32::INFINITY), i32::MAX);
        assert_eq!(java_round(f32::NEG_INFINITY), i32::MIN);
        assert_eq!(java_round(i32::MAX as f32), i32::MAX);
        assert_eq!(java_round(i32::MIN as f32), i32::MIN);
    }

    #[test]
    fn negative_half_values_follow_java_not_rust_rounding() {
        assert_eq!(java_round(-0.5), 0);
        assert_eq!(java_round(-1.5), -1);
        assert_eq!(java_round(-2.5), -2);
    }
}
