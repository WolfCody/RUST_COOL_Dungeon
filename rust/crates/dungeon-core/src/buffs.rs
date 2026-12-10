// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Shattered Pixel Dungeon Buff, FlavourBuff, CounterBuff, ShieldBuff.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent buff timing, counters, and shield absorption.
//! Attachment, class reflection, localization, visuals and save bundles stay
//! in the application adapter.

pub mod buff_priority {
    pub const ACTOR: i16 = crate::scheduler::priority::BUFF;
}

/// Errors from deterministic buff-clock updates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BuffTimeError {
    NonFiniteTime,
}

impl core::fmt::Display for BuffTimeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteTime => f.write_str("buff time delta must be finite"),
        }
    }
}

impl std::error::Error for BuffTimeError {}

/// Small timing value for timed buff state. Actor scheduling remains in
/// TurnScheduler; adapters can copy this deadline into the scheduler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuffClock {
    time: f32,
}

impl Default for BuffClock {
    fn default() -> Self {
        Self { time: 0.0 }
    }
}

impl BuffClock {
    pub const fn time(self) -> f32 {
        self.time
    }

    pub fn cooldown(self, now: f32) -> f32 {
        self.time - now
    }

    pub fn deactivate(&mut self) {
        self.time = f32::MAX;
    }

    pub fn spend_constant(&mut self, amount: f32) -> Result<(), BuffTimeError> {
        if !amount.is_finite() || !(self.time + amount).is_finite() {
            return Err(BuffTimeError::NonFiniteTime);
        }
        let time = self.time + amount;
        self.time = if (time % 1.0).abs() < 0.001 {
            time.round()
        } else {
            time
        };
        Ok(())
    }
}

/// Gameplay alignment of a buff.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BuffKind {
    Positive,
    Negative,
    #[default]
    Neutral,
}

/// Shared state held by every buff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuffState {
    clock: BuffClock,
    kind: BuffKind,
    announced: bool,
    mnemonic_extended: bool,
    revive_persists: bool,
    detached: bool,
}

impl Default for BuffState {
    fn default() -> Self {
        Self::new()
    }
}

impl BuffState {
    pub fn new() -> Self {
        Self {
            clock: BuffClock::default(),
            kind: BuffKind::Neutral,
            announced: false,
            mnemonic_extended: false,
            revive_persists: false,
            detached: false,
        }
    }

    pub const fn kind(self) -> BuffKind {
        self.kind
    }

    pub fn set_kind(&mut self, kind: BuffKind) {
        self.kind = kind;
    }

    pub const fn announced(self) -> bool {
        self.announced
    }

    pub fn set_announced(&mut self, value: bool) {
        self.announced = value;
    }

    pub const fn mnemonic_extended(self) -> bool {
        self.mnemonic_extended
    }

    pub fn set_mnemonic_extended(&mut self, value: bool) {
        self.mnemonic_extended = value;
    }

    pub const fn revive_persists(self) -> bool {
        self.revive_persists
    }

    pub fn set_revive_persists(&mut self, value: bool) {
        self.revive_persists = value;
    }

    pub const fn is_detached(self) -> bool {
        self.detached
    }

    pub const fn clock(self) -> BuffClock {
        self.clock
    }

    pub fn clock_mut(&mut self) -> &mut BuffClock {
        &mut self.clock
    }

    /// Buffs act after the hero and therefore display cooldown plus one.
    pub fn visual_cooldown(self, now: f32) -> f32 {
        self.clock.cooldown(now) + 1.0
    }

    /// Base Java Buff.act deactivates itself until another effect schedules it.
    pub fn deactivate(&mut self) {
        self.clock.deactivate();
    }

    pub fn detach(&mut self) {
        self.detached = true;
    }

    pub const fn default_actor_priority() -> i16 {
        buff_priority::ACTOR
    }
}

/// A short-lived flavour buff detaches when its scheduled action runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimedBuff {
    pub state: BuffState,
}

impl TimedBuff {
    pub fn act(&mut self) {
        self.state.detach();
    }
}

/// Counter-only buff state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CounterBuff {
    pub state: BuffState,
    count: f32,
}

impl CounterBuff {
    pub const fn count(self) -> f32 {
        self.count
    }

    pub fn count_up(&mut self, amount: f32) {
        self.count += amount;
    }

    pub fn count_down(&mut self, amount: f32) {
        self.count -= amount;
    }
}

/// Reusable shield state from the Java ShieldBuff base class.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShieldBuff {
    pub state: BuffState,
    shielding: i32,
    use_priority: i32,
    detaches_at_zero: bool,
    shield_update_needed: bool,
}

impl ShieldBuff {
    pub fn new(shielding: i32, use_priority: i32, detaches_at_zero: bool) -> Self {
        Self {
            state: BuffState::new(),
            shielding,
            use_priority,
            detaches_at_zero,
            shield_update_needed: true,
        }
    }

    pub const fn shielding(self) -> i32 {
        self.shielding
    }

    pub const fn use_priority(self) -> i32 {
        self.use_priority
    }

    pub const fn shield_update_needed(self) -> bool {
        self.shield_update_needed
    }

    pub fn clear_shield_update_flag(&mut self) {
        self.shield_update_needed = false;
    }

    /// Java setShield only raises a shield; it never lowers an existing one.
    pub fn set_shield(&mut self, value: i32) {
        if self.shielding <= value {
            self.shielding = value;
            self.shield_update_needed = true;
        }
    }

    pub fn increment_shield(&mut self, amount: i32) {
        self.shielding = self.shielding.wrapping_add(amount);
        self.shield_update_needed = true;
    }

    pub fn decrement_shield(&mut self, amount: i32) {
        self.shielding = self.shielding.wrapping_sub(amount);
        self.shield_update_needed = true;
    }

    /// Delay shield decay without changing the shield amount.
    pub fn delay(&mut self, amount: f32) -> Result<(), BuffTimeError> {
        self.state.clock_mut().spend_constant(amount)
    }

    /// Absorb damage and return the portion that passes through the shield.
    pub fn absorb_damage(&mut self, mut damage: i32) -> i32 {
        if self.shielding >= damage {
            self.shielding = self.shielding.wrapping_sub(damage);
            damage = 0;
        } else {
            damage = damage.wrapping_sub(self.shielding);
            self.shielding = 0;
        }

        if self.shielding <= 0 && self.detaches_at_zero {
            self.state.detach();
        }
        self.shield_update_needed = true;
        damage
    }
}

/// Result of applying shield buffs to incoming damage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShieldDamageResult {
    pub remaining_damage: i32,
    pub depleted_shields: Vec<usize>,
    pub processed_shields: Vec<usize>,
}

/// Apply shields by descending priority, preserving original order for ties.
/// Hunger damage bypasses shields, matching the Java ShieldBuff implementation.
pub fn process_shields(
    shields: &mut [ShieldBuff],
    damage: i32,
    is_hunger_damage: bool,
) -> ShieldDamageResult {
    if is_hunger_damage {
        return ShieldDamageResult {
            remaining_damage: damage,
            depleted_shields: Vec::new(),
            processed_shields: Vec::new(),
        };
    }

    let mut order: Vec<usize> = (0..shields.len()).collect();
    order.sort_by(|&left, &right| shields[right].use_priority.cmp(&shields[left].use_priority));

    let mut remaining = damage;
    let mut depleted = Vec::new();
    let mut processed = Vec::new();
    for index in order {
        if shields[index].shielding <= 0 {
            continue;
        }
        let before = shields[index].shielding;
        remaining = shields[index].absorb_damage(remaining);
        processed.push(index);
        if before > 0 && shields[index].shielding <= 0 {
            depleted.push(index);
        }
        // The Java loop calls absorbDamage even for a zero input and only then
        // breaks, which marks the first positive shield for UI refresh.
        if remaining == 0 {
            break;
        }
    }

    ShieldDamageResult {
        remaining_damage: remaining,
        depleted_shields: depleted,
        processed_shields: processed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buff_defaults_and_visual_cooldown_match_legacy_values() {
        let mut buff = BuffState::new();
        assert_eq!(buff.kind(), BuffKind::Neutral);
        assert!(!buff.announced());
        assert!(!buff.mnemonic_extended());
        assert!(!buff.revive_persists());
        assert_eq!(BuffState::default_actor_priority(), buff_priority::ACTOR);
        buff.clock_mut().spend_constant(4.0).unwrap();
        assert_eq!(buff.visual_cooldown(1.0), 4.0);
    }

    #[test]
    fn timed_buff_detaches_when_it_acts() {
        let mut buff = TimedBuff::default();
        assert!(!buff.state.is_detached());
        buff.act();
        assert!(buff.state.is_detached());
    }

    #[test]
    fn counter_buff_tracks_positive_and_negative_changes() {
        let mut counter = CounterBuff::default();
        counter.count_up(3.5);
        counter.count_down(1.0);
        assert_eq!(counter.count(), 2.5);
    }

    #[test]
    fn set_shield_only_increases_and_damage_is_absorbed() {
        let mut shield = ShieldBuff::new(10, 0, true);
        shield.set_shield(8);
        assert_eq!(shield.shielding(), 10);
        shield.set_shield(14);
        assert_eq!(shield.shielding(), 14);
        assert_eq!(shield.absorb_damage(9), 0);
        assert_eq!(shield.shielding(), 5);
        assert!(!shield.state.is_detached());
    }

    #[test]
    fn shield_detaches_at_zero_and_returns_unabsorbed_damage() {
        let mut shield = ShieldBuff::new(5, 0, true);
        assert_eq!(shield.absorb_damage(8), 3);
        assert_eq!(shield.shielding(), 0);
        assert!(shield.state.is_detached());
        assert!(shield.shield_update_needed());
    }

    #[test]
    fn shield_priority_controls_absorption_order() {
        let mut shields = [
            ShieldBuff::new(5, 0, true),
            ShieldBuff::new(2, 2, true),
            ShieldBuff::new(4, 1, true),
        ];
        let result = process_shields(&mut shields, 6, false);
        assert_eq!(result.remaining_damage, 0);
        assert_eq!(shields[1].shielding(), 0);
        assert_eq!(shields[2].shielding(), 0);
        assert_eq!(shields[0].shielding(), 5);
        assert_eq!(result.depleted_shields, vec![1, 2]);
    }

    #[test]
        fn shield_processing_reports_priority_order_for_java_side_effects() {
        let mut shields = [
            ShieldBuff::new(3, 0, true),
            ShieldBuff::new(2, 2, true),
            ShieldBuff::new(1, 2, true),
        ];

        // Higher-priority shields absorb all three points; lower priority stays untouched.
        let result = process_shields(&mut shields, 3, false);

        assert_eq!(result.remaining_damage, 0);
        assert_eq!(result.processed_shields, vec![1, 2]);
        assert_eq!(result.depleted_shields, vec![1, 2]);
        assert_eq!(shields[1].shielding(), 0);
        assert_eq!(shields[2].shielding(), 0);
        assert_eq!(shields[0].shielding(), 3);
    }

    #[test]
    fn remaining_shield_damage_spills_into_next_lower_priority() {
        let mut shields = [
            ShieldBuff::new(3, 0, true),
            ShieldBuff::new(2, 2, true),
            ShieldBuff::new(1, 2, true),
        ];

        // The higher-priority shields absorb three points; the last point
        // must be absorbed by the next shield in descending priority order.
        let result = process_shields(&mut shields, 3, false);

        assert_eq!(result.remaining_damage, 0);
        assert_eq!(result.processed_shields, vec![1, 2, 0]);
        assert_eq!(result.depleted_shields, vec![1, 2]);
        assert_eq!(shields[1].shielding(), 0);
        assert_eq!(shields[2].shielding(), 0);
        assert_eq!(shields[0].shielding(), 2);
    }

    #[test]
    fn negative_damage_matches_legacy_first_shield_arithmetic() {
        let mut shields = [ShieldBuff::new(4, 0, true)];

        let result = process_shields(&mut shields, -3, false);

        assert_eq!(result.remaining_damage, 0);
        assert_eq!(result.processed_shields, vec![0]);
        assert_eq!(shields[0].shielding(), 7);
        assert!(!shields[0].state.is_detached());
    }

    #[test]
    fn hunger_damage_bypasses_all_shields() {
        let mut shields = [ShieldBuff::new(10, 5, true)];
        let result = process_shields(&mut shields, 7, true);
        assert_eq!(result.remaining_damage, 7);
        assert_eq!(shields[0].shielding(), 10);
    }

    #[test]
    fn zero_damage_marks_first_positive_shield_for_update_without_consuming_it() {
        let mut shields = [ShieldBuff::new(10, 5, true)];
        shields[0].clear_shield_update_flag();

        let result = process_shields(&mut shields, 0, false);

        assert_eq!(result.remaining_damage, 0);
        assert_eq!(result.processed_shields, vec![0]);
        assert_eq!(result.depleted_shields, Vec::<usize>::new());
        assert_eq!(shields[0].shielding(), 10);
        assert!(shields[0].shield_update_needed());
    }
}
