// SPDX-License-Identifier: GPL-3.0-or-later
//
// Burning status logic adapted from Shattered Pixel Dungeon Burning.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic state transitions for the Burning damage-over-time buff.
//!
//! Character lookup, immunity resolution, RNG ownership, inventory burning,
//! fire-blob creation, death callbacks, visuals and save-bundle IO remain
//! application-adapter responsibilities. Random damage rolls are supplied by
//! the adapter so the legacy generator stream and save compatibility remain
//! under its control.

/// Default duration applied when a character is reignited.
pub const BURNING_DURATION: f32 = 8.0;
/// Legacy buff tick interval in game-time units.
pub const BURNING_TICK: f32 = 1.0;

/// Persistent state stored by the legacy Burning buff.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BurningState {
    left: f32,
    acted: bool,
    burn_increment: i32,
    next_hit: i32,
}

impl BurningState {
    /// Restore the gameplay fields persisted by Burning.storeInBundle.
    pub const fn from_saved_state(
        left: f32,
        acted: bool,
        burn_increment: i32,
        next_hit: i32,
    ) -> Self {
        Self {
            left,
            acted,
            burn_increment,
            next_hit,
        }
    }

    pub const fn remaining(self) -> f32 {
        self.left
    }

    pub const fn has_acted(self) -> bool {
        self.acted
    }

    pub const fn burn_increment(self) -> i32 {
        self.burn_increment
    }

    pub const fn next_hit(self) -> i32 {
        self.next_hit
    }

    /// Reapply Burning without shortening a longer existing duration.
    /// Reignition resets the first-tick water check exactly as the Java buff.
    pub fn reignite(&mut self, duration: f32) {
        if self.left < duration {
            self.left = duration;
        }
        self.acted = false;
    }

    /// Extend the remaining duration, matching Burning.extend.
    pub fn extend(&mut self, duration: f32) {
        self.left += duration;
    }

    /// Advance one legacy Burning tick using already-resolved adapter inputs.
    ///
    /// The caller supplies both possible damage rolls because Java lazily
    /// initializes nextHit and immediately rolls the following tick's damage.
    pub fn tick(&mut self, input: BurningTickInput) -> BurningTickOutcome {
        let submerged = input.in_water && !input.flying;
        let mut damage = None;
        let mut increment_hero_burn_counter = false;
        let mut detach = false;

        if self.acted && submerged {
            detach = true;
        } else if input.target_alive && !input.immune {
            self.acted = true;
            if self.next_hit == 0 {
                self.next_hit = input.initial_damage_roll;
            }
            damage = Some(self.next_hit);
            self.next_hit = input.next_damage_roll;

            if input.tracks_hero_items {
                self.burn_increment = self.burn_increment.wrapping_add(1);
                increment_hero_burn_counter = true;
            }
        } else {
            detach = true;
        }

        let ignite_fire = input.flammable && input.fire_volume == 0;
        self.left -= BURNING_TICK;
        if self.left <= 0.0 || submerged {
            detach = true;
        }

        BurningTickOutcome {
            damage,
            ignite_fire,
            detach,
            increment_hero_burn_counter,
            needs_incoming_dot_update: true,
        }
    }

    /// Estimate incoming damage using the legacy next-hit plus average-tail rule.
    ///
    /// If nextHit has not yet been initialized, the adapter supplies the same
    /// pre-rolled NormalIntRange value that Java would generate and this state
    /// retains it for the next actual tick.
    pub fn total_incoming_damage(&mut self, scaling_depth: i32, initial_damage_roll: i32) -> i32 {
        if self.next_hit == 0 {
            self.next_hit = initial_damage_roll;
        }
        let average_damage = 2.0_f32 + scaling_depth as f32 / 8.0_f32;
        let future_ticks = (self.left - 1.0_f32).ceil();
        let estimate = self.next_hit as f32 + future_ticks * average_damage;
        (estimate + 0.5_f32).floor() as i32
    }
}

/// Inputs resolved by the application adapter for one Burning tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurningTickInput {
    pub target_alive: bool,
    pub immune: bool,
    pub in_water: bool,
    pub flying: bool,
    pub flammable: bool,
    pub fire_volume: i32,
    /// True for a hero tick that is eligible to advance item-burn chance.
    pub tracks_hero_items: bool,
    /// First NormalIntRange(1, 3 + scalingDepth / 4) roll when nextHit is zero.
    pub initial_damage_roll: i32,
    /// The next NormalIntRange roll, generated after consuming current damage.
    pub next_damage_roll: i32,
}

/// Side effects requested by one Burning tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurningTickOutcome {
    /// Damage to apply, or None when the target was already extinguished,
    /// dead, or immune before this tick's damage phase.
    pub damage: Option<i32>,
    /// Seed a four-volume Fire blob when the current tile is flammable and
    /// has no active fire. The adapter performs the actual blob creation.
    pub ignite_fire: bool,
    pub detach: bool,
    /// Whether the hero-specific burn counter was advanced this tick.
    pub increment_hero_burn_counter: bool,
    /// Burning always invalidates the cached incoming-DOT estimate per tick.
    pub needs_incoming_dot_update: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick_input() -> BurningTickInput {
        BurningTickInput {
            target_alive: true,
            immune: false,
            in_water: false,
            flying: false,
            flammable: false,
            fire_volume: 0,
            tracks_hero_items: false,
            initial_damage_roll: 2,
            next_damage_roll: 3,
        }
    }

    #[test]
    fn first_tick_uses_saved_hit_then_precomputes_the_next_one() {
        let mut burning = BurningState::from_saved_state(8.0, false, 0, 0);
        let outcome = burning.tick(BurningTickInput {
            tracks_hero_items: true,
            flammable: true,
            ..tick_input()
        });

        assert_eq!(outcome.damage, Some(2));
        assert!(outcome.ignite_fire);
        assert!(outcome.increment_hero_burn_counter);
        assert!(outcome.needs_incoming_dot_update);
        assert_eq!(burning.remaining(), 7.0);
        assert!(burning.has_acted());
        assert_eq!(burning.next_hit(), 3);
        assert_eq!(burning.burn_increment(), 1);
    }

    #[test]
    fn water_extinguishes_only_after_a_damage_tick_unless_tick_expires() {
        let mut burning = BurningState::from_saved_state(5.0, true, 0, 4);
        let outcome = burning.tick(BurningTickInput {
            in_water: true,
            ..tick_input()
        });

        assert_eq!(outcome.damage, None);
        assert!(outcome.detach);
        assert_eq!(burning.remaining(), 4.0);

        let mut newly_applied = BurningState::from_saved_state(5.0, false, 0, 4);
        let first_tick = newly_applied.tick(BurningTickInput {
            in_water: true,
            ..tick_input()
        });
        assert_eq!(first_tick.damage, Some(4));
        assert!(first_tick.detach);
    }

    #[test]
    fn reignition_preserves_longer_duration_and_resets_first_tick_state() {
        let mut burning = BurningState::from_saved_state(12.0, true, 3, 2);
        burning.reignite(BURNING_DURATION);
        assert_eq!(burning.remaining(), 12.0);
        assert!(!burning.has_acted());

        burning.reignite(16.0);
        assert_eq!(burning.remaining(), 16.0);
        assert_eq!(burning.burn_increment(), 3);
    }

    #[test]
    fn incoming_damage_estimate_matches_legacy_average_tail() {
        let mut burning = BurningState::from_saved_state(8.0, false, 0, 0);
        assert_eq!(burning.total_incoming_damage(8, 2), 23);
        assert_eq!(burning.next_hit(), 2);
        assert_eq!(burning.total_incoming_damage(8, 99), 23);
    }

    #[test]
    fn dead_or_immune_targets_detach_but_can_still_ignite_flammable_tiles() {
        let mut burning = BurningState::from_saved_state(4.0, false, 0, 1);
        let outcome = burning.tick(BurningTickInput {
            target_alive: false,
            flammable: true,
            ..tick_input()
        });

        assert_eq!(outcome.damage, None);
        assert!(outcome.detach);
        assert!(outcome.ignite_fire);
    }

    #[test]
    fn flying_targets_are_not_extinguished_by_water() {
        let mut burning = BurningState::from_saved_state(3.0, true, 0, 1);
        let outcome = burning.tick(BurningTickInput {
            in_water: true,
            flying: true,
            ..tick_input()
        });

        assert_eq!(outcome.damage, Some(1));
        assert!(!outcome.detach);
    }
}
