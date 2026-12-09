// SPDX-License-Identifier: GPL-3.0-or-later
//
// Corrosion damage-over-time logic adapted from Shattered Pixel Dungeon Corrosion.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic state transitions for the Corrosion damage-over-time buff.
//!
//! Character damage application, source-class provenance, death callbacks,
//! localization, save-bundle IO and visuals remain adapter responsibilities.
//! This module owns the persisted numeric damage and duration progression.

/// Persistent numeric state stored by the legacy Corrosion buff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrosionState {
    damage: f32,
    left: f32,
}

impl Default for CorrosionState {
    fn default() -> Self {
        Self {
            damage: 1.0,
            left: 0.0,
        }
    }
}

impl CorrosionState {
    /// Restore the numeric fields persisted by Corrosion.storeInBundle.
    pub const fn from_saved_state(damage: f32, left: f32) -> Self {
        Self { damage, left }
    }

    pub const fn damage(self) -> f32 {
        self.damage
    }

    pub const fn remaining(self) -> f32 {
        self.left
    }

    /// Set duration and damage without reducing either existing value.
    ///
    /// The Java implementation replaces source provenance on every call;
    /// source tracking is intentionally kept by the application adapter.
    pub fn set(&mut self, duration: f32, damage: i32) {
        self.left = if duration.is_nan() || self.left.is_nan() {
            f32::NAN
        } else {
            self.left.max(duration)
        };
        if self.damage < damage as f32 {
            self.damage = damage as f32;
        }
    }

    /// Extend the remaining duration without changing damage.
    pub fn extend(&mut self, duration: f32) {
        self.left += duration;
    }

    /// Apply one Corrosion buff tick using the legacy scaling-depth ramp.
    ///
    /// Java truncates the current floating damage to an integer for the hit,
    /// then raises the stored damage by one below the depth threshold or by
    /// one-half at and above it.
    pub fn tick(&mut self, target_alive: bool, scaling_depth: i32) -> CorrosionTickOutcome {
        let damage = if target_alive {
            let damage = self.damage as i32;
            self.increase_damage(scaling_depth);
            self.left -= 1.0;
            Some(damage)
        } else {
            None
        };

        CorrosionTickOutcome {
            damage,
            detach: !target_alive || self.left <= 0.0,
            needs_incoming_dot_update: true,
        }
    }

    /// Estimate total remaining damage using the same per-tick truncation and
    /// progression as Corrosion.totalIncomingDMG.
    pub fn total_incoming_damage(self, scaling_depth: i32) -> i32 {
        let mut ticks = self.left.ceil() as i32;
        let mut damage = self.damage;
        let mut total = 0_i32;
        while ticks > 0 {
            total = total.wrapping_add(damage as i32);
            Self::increase_damage_value(&mut damage, scaling_depth);
            ticks -= 1;
        }
        total
    }

    fn increase_damage(&mut self, scaling_depth: i32) {
        Self::increase_damage_value(&mut self.damage, scaling_depth);
    }

    fn increase_damage_value(damage: &mut f32, scaling_depth: i32) {
        let threshold = scaling_depth / 2 + 2;
        if *damage < threshold as f32 {
            *damage += 1.0;
        } else {
            *damage += 0.5;
        }
    }
}

/// Side effects requested by one Corrosion tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorrosionTickOutcome {
    /// Integer damage to apply, or None when the target was already dead.
    pub damage: Option<i32>,
    pub detach: bool,
    /// Corrosion invalidates the cached incoming-DOT estimate every tick.
    pub needs_incoming_dot_update: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_only_increases_duration_and_damage() {
        let mut corrosion = CorrosionState::from_saved_state(4.5, 6.0);
        corrosion.set(2.0, 3);
        assert_eq!(corrosion.remaining(), 6.0);
        assert_eq!(corrosion.damage(), 4.5);

        corrosion.set(9.0, 8);
        assert_eq!(corrosion.remaining(), 9.0);
        assert_eq!(corrosion.damage(), 8.0);
    }

    #[test]
    fn damage_ramps_by_one_then_half_at_the_depth_threshold() {
        let mut corrosion = CorrosionState::from_saved_state(5.0, 3.0);
        let first = corrosion.tick(true, 8);
        assert_eq!(first.damage, Some(5));
        assert_eq!(corrosion.damage(), 6.0);
        assert_eq!(corrosion.remaining(), 2.0);

        let second = corrosion.tick(true, 8);
        assert_eq!(second.damage, Some(6));
        assert_eq!(corrosion.damage(), 6.5);
        assert!(!second.detach);

        let third = corrosion.tick(true, 8);
        assert_eq!(third.damage, Some(6));
        assert_eq!(corrosion.damage(), 7.0);
        assert!(third.detach);
    }

    #[test]
    fn damage_progression_uses_integer_depth_division() {
        let mut corrosion = CorrosionState::from_saved_state(3.0, 1.0);
        corrosion.tick(true, 7);
        // 7 / 2 + 2 is 5 using Java integer division.
        assert_eq!(corrosion.damage(), 4.0);
    }

    #[test]
    fn dead_target_detaches_without_consuming_duration() {
        let mut corrosion = CorrosionState::from_saved_state(4.0, 2.5);
        let outcome = corrosion.tick(false, 10);
        assert_eq!(
            outcome,
            CorrosionTickOutcome {
                damage: None,
                detach: true,
                needs_incoming_dot_update: true,
            }
        );
        assert_eq!(corrosion.remaining(), 2.5);
        assert_eq!(corrosion.damage(), 4.0);
    }

    #[test]
    fn incoming_damage_estimate_truncates_each_tick_individually() {
        let corrosion = CorrosionState::from_saved_state(5.5, 2.5);
        // Java increments 5.5 to 6.5, then to 7.0: emitted damage is 5 + 6 + 7.
        assert_eq!(corrosion.total_incoming_damage(8), 18);
    }

    #[test]
    fn fractional_damage_uses_legacy_integer_increment_before_half_steps() {
        let mut corrosion = CorrosionState::from_saved_state(5.5, 2.0);

        corrosion.tick(true, 8);
        assert_eq!(corrosion.damage(), 6.5);

        corrosion.tick(true, 8);
        assert_eq!(corrosion.damage(), 7.0);
    }

    #[test]
    fn extending_duration_does_not_change_damage() {
        let mut corrosion = CorrosionState::from_saved_state(6.5, 1.0);
        corrosion.extend(2.25);
        assert_eq!(corrosion.remaining(), 3.25);
        assert_eq!(corrosion.damage(), 6.5);
    }
}
