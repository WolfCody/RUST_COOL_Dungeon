// SPDX-License-Identifier: GPL-3.0-or-later
//
// Poison damage rules adapted from Shattered Pixel Dungeon Poison.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic Poison damage-over-time calculations.
//!
//! The Android adapter retains target lookup, actor timing, buff duration,
//! death handling, save state and incoming-DOT cache invalidation.

/// Damage applied by one Poison actor tick.
///
/// This preserves Java's float arithmetic, truncating float-to-int conversion
/// and wrapping integer increment: (int)((left - 1) / 3) + 1.
pub fn tick_damage(left: f32) -> i32 {
    (((left - 1.0_f32) / 3.0_f32) as i32).wrapping_add(1)
}


/// Complete deterministic state transition for one Poison actor tick.
///
/// The Android adapter still performs the scheduler, damage callback and
/// buff detach; Rust decides the damage, next duration and required actions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoisonTickOutcome {
    pub damage: Option<i32>,
    pub remaining: f32,
    pub should_spend: bool,
    pub should_detach: bool,
}

/// Advance Poison once, preserving the legacy Java branch and float order.
pub fn advance_tick(left: f32, tick: f32, target_alive: bool) -> PoisonTickOutcome {
    if target_alive {
        let remaining = left - tick;
        PoisonTickOutcome {
            damage: Some(tick_damage(left)),
            remaining,
            should_spend: true,
            should_detach: remaining <= 0.0,
        }
    } else {
        PoisonTickOutcome {
            damage: None,
            remaining: left,
            should_spend: false,
            should_detach: true,
        }
    }
}

/// Sum of all future Poison tick damage for the remaining duration.
///
/// Java starts at (int) Math.ceil(left) and accumulates i / 3 + 1 while
/// i > 0. The equivalent closed form avoids a duration-proportional loop:
/// it is O(1), retains the Java int-overflow result, and handles huge or
/// non-finite restored durations without an effectively unbounded scan.
pub fn total_incoming_damage(left: f32) -> i32 {
    let ticks = (left as f64).ceil() as i32;
    if ticks <= 0 {
        return 0;
    }

    let ticks = i64::from(ticks);
    let groups = ticks / 3;
    let remainder = ticks % 3;

    // Sum floor(i / 3), i=1..ticks. The first two entries are zero;
    // each complete later group contributes three copies of its group index.
    let grouped_damage = (3 * groups * groups - groups) / 2 + groups * remainder;
    (grouped_damage + ticks) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_total_incoming_damage(left: f32) -> i32 {
        let mut total = 0_i32;
        let mut tick = (left as f64).ceil() as i32;
        while tick > 0 {
            total = total.wrapping_add(tick / 3 + 1);
            tick -= 1;
        }
        total
    }

    #[test]
    fn tick_damage_preserves_java_truncation_thresholds() {
        assert_eq!(tick_damage(0.0), 1);
        assert_eq!(tick_damage(1.0), 1);
        assert_eq!(tick_damage(3.999), 1);
        assert_eq!(tick_damage(4.0), 2);
        assert_eq!(tick_damage(7.0), 3);
        assert_eq!(tick_damage(8.0), 3);
        assert_eq!(tick_damage(10.0), 4);
    }

    #[test]
    fn tick_damage_preserves_java_nan_infinity_and_wrapping_casts() {
        assert_eq!(tick_damage(f32::NAN), 1);
        assert_eq!(tick_damage(f32::INFINITY), i32::MIN);
        assert_eq!(tick_damage(f32::NEG_INFINITY), i32::MIN + 1);
    }

    #[test]
    fn total_incoming_damage_matches_legacy_loop_for_fractional_durations() {
        for whole in 0..=256 {
            for fraction in [0.0_f32, 0.1, 0.5, 0.9] {
                let duration = whole as f32 + fraction;
                assert_eq!(
                    total_incoming_damage(duration),
                    legacy_total_incoming_damage(duration),
                    "duration {duration}"
                );
            }
        }
    }

    #[test]
    fn total_incoming_damage_handles_non_positive_and_non_finite_durations() {
        assert_eq!(total_incoming_damage(0.0), 0);
        assert_eq!(total_incoming_damage(-10.0), 0);
        assert_eq!(total_incoming_damage(f32::NEG_INFINITY), 0);
        assert_eq!(total_incoming_damage(f32::NAN), 0);
    }

    #[test]
    fn huge_duration_uses_bounded_closed_form_with_java_int_overflow() {
        assert_eq!(total_incoming_damage(f32::MAX), -357_913_942);
    }
    #[test]
    fn alive_tick_returns_damage_remaining_and_engine_actions() {
        let outcome = advance_tick(4.0, 1.0, true);
        assert_eq!(outcome.damage, Some(2));
        assert_eq!(outcome.remaining, 3.0);
        assert!(outcome.should_spend);
        assert!(!outcome.should_detach);
    }

    #[test]
    fn final_alive_tick_requests_detach_after_spending() {
        let outcome = advance_tick(0.5, 1.0, true);
        assert_eq!(outcome.damage, Some(1));
        assert_eq!(outcome.remaining, -0.5);
        assert!(outcome.should_spend);
        assert!(outcome.should_detach);
    }

    #[test]
    fn dead_target_detaches_without_damage_or_scheduler_spend() {
        let outcome = advance_tick(7.25, 1.0, false);
        assert_eq!(outcome.damage, None);
        assert_eq!(outcome.remaining, 7.25);
        assert!(!outcome.should_spend);
        assert!(outcome.should_detach);
    }

    #[test]
    fn tick_transition_preserves_java_nan_comparison_behavior() {
        let outcome = advance_tick(f32::NAN, 1.0, true);
        assert_eq!(outcome.damage, Some(1));
        assert!(outcome.remaining.is_nan());
        assert!(outcome.should_spend);
        assert!(!outcome.should_detach);
    }

}
