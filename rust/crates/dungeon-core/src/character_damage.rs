// SPDX-License-Identifier: GPL-3.0-or-later
//
// Deterministic damage pipeline adapted from Shattered Pixel Dungeon Char.java
// and ShieldBuff.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent character health and incoming-damage calculations.
//!
//! This module ports the deterministic section of `Char.damage`: ordered
//! floating-point modifiers, immunity/resistance, Java rounding, champion
//! damage-taken ceilings, flat reductions, shield absorption, and HP clamping.
//! LifeLink recursion, buff/property lookup, random mitigation rolls, damage
//! procs, save bundles, death callbacks, animation and UI stay in the adapter.
//!
//! Logical character state is independent of the renderer. Position remains a
//! grid-cell index elsewhere; this module stores no projected screen values.

use crate::buffs::{process_shields, ShieldBuff};
use crate::combat_math::java_round_to_i32;

/// Minimal health state owned by the future Rust character adapter.
///
/// Values intentionally mirror the public Java `HP`, `HT` and
/// `deathMarked` fields. This type does not define a save format; legacy
/// Bundle serialization must remain in the application adapter until a
/// versioned migration can round-trip existing saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterVitals {
    hp: i32,
    ht: i32,
    death_marked: bool,
}

impl CharacterVitals {
    pub const fn new(hp: i32, ht: i32) -> Self {
        Self {
            hp,
            ht,
            death_marked: false,
        }
    }

    pub const fn with_death_mark(hp: i32, ht: i32, death_marked: bool) -> Self {
        Self {
            hp,
            ht,
            death_marked,
        }
    }

    pub const fn hp(self) -> i32 {
        self.hp
    }

    pub const fn max_hp(self) -> i32 {
        self.ht
    }

    pub const fn death_marked(self) -> bool {
        self.death_marked
    }

    pub fn set_hp(&mut self, hp: i32) {
        self.hp = hp;
    }

    pub fn set_max_hp(&mut self, ht: i32) {
        self.ht = ht;
    }

    pub fn set_death_marked(&mut self, death_marked: bool) {
        self.death_marked = death_marked;
    }

    /// Mirrors `Char.isAlive()`: HP may be zero while death-marked.
    pub const fn is_alive(self) -> bool {
        self.hp > 0 || self.death_marked
    }
}

/// Calculate the damage share applied to the original character and every
/// valid LifeLink target.
///
/// The Java damage method uses ceil(raw / (link_count + 1)) before applying
/// target-specific modifiers. Hunger and recursive LifeLink sources are
/// excluded from splitting. The application adapter remains responsible for
/// resolving stale actor IDs and recursively invoking damage on linked chars.
pub fn life_link_damage_share(
    raw_damage: i32,
    valid_link_count: usize,
    source_is_life_link: bool,
    hunger_damage: bool,
) -> i32 {
    if raw_damage < 0 || source_is_life_link || hunger_damage || valid_link_count == 0 {
        return raw_damage;
    }
    let divisor = valid_link_count.saturating_add(1) as f32;
    (raw_damage as f32 / divisor).ceil() as i32
}

/// Ordered numeric effects already resolved by the application adapter.
///
/// `pre_resistance_multipliers` are applied in the order used by
/// `Char.damage` before immunity/resistance (for example Aura of Protection,
/// Power of Many, Doom, and Death Mark).
///
/// Champion factors are applied after Java `Math.round`, with a separate
/// `ceil` after each factor, rather than multiplying them into one factor.
///
/// Flat reductions are applied after champion factors, in order (for example
/// AntiMagic and Arcane Armor). The adapter supplies the already-rolled values.
#[derive(Clone, Copy, Debug)]
pub struct DamageModifiers<'a> {
    pub pre_resistance_multipliers: &'a [f32],
    pub immune: bool,
    pub resistance_multiplier: f32,
    pub champion_damage_factors: &'a [f32],
    pub post_champion_reductions: &'a [i32],
    /// Multipliers applied after armor/flat reductions but before shields (Vulnerable).
    pub post_armor_multipliers: &'a [f32],
}

impl DamageModifiers<'_> {
    pub const fn neutral() -> DamageModifiers<'static> {
        DamageModifiers {
            pre_resistance_multipliers: &[],
            immune: false,
            resistance_multiplier: 1.0,
            champion_damage_factors: &[],
            post_champion_reductions: &[],
            post_armor_multipliers: &[],
        }
    }
}

/// Why the legacy damage method returned without changing HP or shields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageSkipReason {
    TargetAlreadyDead,
    NegativeDamage,
    Invulnerable,
}

/// Whether damage was applied or ignored by the legacy early-return rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageDisposition {
    Applied,
    Ignored(DamageSkipReason),
}

/// Observable result useful to gameplay adapters and deterministic tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageResolution {
    pub disposition: DamageDisposition,
    pub damage_before_shields: i32,
    pub damage_after_shields: i32,
    pub damage_absorbed: i32,
    pub hp_before: i32,
    pub hp_after: i32,
    pub target_died: bool,
}

impl DamageResolution {
    fn ignored(reason: DamageSkipReason, hp: i32) -> Self {
        Self {
            disposition: DamageDisposition::Ignored(reason),
            damage_before_shields: 0,
            damage_after_shields: 0,
            damage_absorbed: 0,
            hp_before: hp,
            hp_after: hp,
            target_died: false,
        }
    }
}

/// Calculate damage before shields, preserving the legacy operation order.
///
/// Java performs float multiplications first, rounds once using
/// `Math.round(float)`, applies each champion factor using `Math.ceil`, then
/// applies AntiMagic/Arcane Armor reductions. Negative final damage is clamped
/// to zero by the same branch as `Char.damage`.
pub fn calculate_pre_shield_damage(raw_damage: i32, modifiers: DamageModifiers<'_>) -> i32 {
    if modifiers.immune {
        return 0;
    }

    let mut damage = raw_damage as f32;
    for &multiplier in modifiers.pre_resistance_multipliers {
        damage *= multiplier;
    }
    damage *= modifiers.resistance_multiplier;

    let mut resolved = java_round_to_i32(damage);
    for &factor in modifiers.champion_damage_factors {
        // Java evaluates int * float as f32, passes that result to Math.ceil,
        // then narrows the resulting double back to int.
        resolved = ((resolved as f32) * factor).ceil() as i32;
    }
    for &reduction in modifiers.post_champion_reductions {
        resolved = resolved.wrapping_sub(reduction);
    }
    for &multiplier in modifiers.post_armor_multipliers {
        // Char.attack uses int compound assignment for Vulnerable after DR,
        // truncating the product rather than applying Math.round.
        resolved = ((resolved as f32) * multiplier) as i32;
    }

    resolved.max(0)
}

/// Apply the deterministic portion of `Char.damage` to a character.
///
/// Callers must first resolve source-specific effects that are not represented
/// by numeric inputs here (LifeLink, bleed conversion, random AntiMagic rolls,
/// Grim/Kinetic procs, and buff attachment). For non-character sources, include
/// applicable Aura of Protection in `pre_resistance_multipliers`; omit it for
/// character sources as the Java implementation does.
///
/// Hunger damage still passes through immunity/resistance, but bypasses
/// shields. Invulnerability and negative damage return before any mutation.
pub fn apply_character_damage(
    vitals: &mut CharacterVitals,
    shields: &mut [ShieldBuff],
    raw_damage: i32,
    invulnerable: bool,
    hunger_damage: bool,
    modifiers: DamageModifiers<'_>,
) -> DamageResolution {
    let hp_before = vitals.hp;

    if !vitals.is_alive() {
        return DamageResolution::ignored(DamageSkipReason::TargetAlreadyDead, hp_before);
    }
    if raw_damage < 0 {
        return DamageResolution::ignored(DamageSkipReason::NegativeDamage, hp_before);
    }
    if invulnerable {
        return DamageResolution::ignored(DamageSkipReason::Invulnerable, hp_before);
    }

    let damage_before_shields = calculate_pre_shield_damage(raw_damage, modifiers);
    let shield_result = process_shields(shields, damage_before_shields, hunger_damage);
    let damage_after_shields = shield_result.remaining_damage;
    let damage_absorbed = damage_before_shields - damage_after_shields;

    // Java int arithmetic wraps before its explicit HP < 0 clamp.
    vitals.hp = vitals.hp.wrapping_sub(damage_after_shields);
    if vitals.hp < 0 {
        vitals.hp = 0;
    }

    DamageResolution {
        disposition: DamageDisposition::Applied,
        damage_before_shields,
        damage_after_shields,
        damage_absorbed,
        hp_before,
        hp_after: vitals.hp,
        target_died: !vitals.is_alive(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_modifier_rounding_and_champion_ceil_order() {
        let modifiers = DamageModifiers {
            pre_resistance_multipliers: &[0.75, 1.0],
            immune: false,
            resistance_multiplier: 0.8,
            champion_damage_factors: &[0.7, 0.7],
            post_champion_reductions: &[],
            post_armor_multipliers: &[],
        };

        // 10 * .75 * 1.0 * .8 = 6; ceil(6 * .7) = 5;
        // ceil(5 * .7) = 4. The per-champion ceilings are observable.
        assert_eq!(calculate_pre_shield_damage(10, modifiers), 4);
    }

    #[test]
    fn post_armor_vulnerability_runs_after_flat_reductions_and_before_shields() {
        let modifiers = DamageModifiers {
            pre_resistance_multipliers: &[],
            immune: false,
            resistance_multiplier: 1.0,
            champion_damage_factors: &[],
            post_champion_reductions: &[2],
            post_armor_multipliers: &[1.33],
        };

        // Java first subtracts the 2 points of armor (12 -> 10), then applies
        // int *= 1.33f (10 -> 13 by truncation), before shield absorption.
        assert_eq!(calculate_pre_shield_damage(12, modifiers), 13);
    }

    #[test]
    fn immunity_overrides_resistance_and_prevents_shield_consumption() {
        let modifiers = DamageModifiers {
            pre_resistance_multipliers: &[2.0],
            immune: true,
            resistance_multiplier: 0.5,
            champion_damage_factors: &[3.0],
            post_champion_reductions: &[],
            post_armor_multipliers: &[],
        };
        let mut vitals = CharacterVitals::new(20, 20);
        let mut shields = [ShieldBuff::new(7, 0, true)];

        let result = apply_character_damage(&mut vitals, &mut shields, 10, false, false, modifiers);

        assert_eq!(result.damage_before_shields, 0);
        assert_eq!(result.damage_after_shields, 0);
        assert_eq!(vitals.hp(), 20);
        assert_eq!(shields[0].shielding(), 7);
    }

    #[test]
    fn high_priority_shields_absorb_before_lower_priority_shields() {
        let mut vitals = CharacterVitals::new(20, 20);
        let mut shields = [ShieldBuff::new(5, 0, true), ShieldBuff::new(3, 2, true)];

        let result = apply_character_damage(
            &mut vitals,
            &mut shields,
            6,
            false,
            false,
            DamageModifiers::neutral(),
        );

        assert_eq!(result.damage_before_shields, 6);
        assert_eq!(result.damage_absorbed, 6);
        assert_eq!(result.damage_after_shields, 0);
        assert_eq!(shields[0].shielding(), 2);
        assert_eq!(shields[1].shielding(), 0);
        assert_eq!(vitals.hp(), 20);
    }

    #[test]
    fn hunger_damage_bypasses_shields_but_still_reduces_hp() {
        let mut vitals = CharacterVitals::new(20, 20);
        let mut shields = [ShieldBuff::new(8, 0, true)];

        let result = apply_character_damage(
            &mut vitals,
            &mut shields,
            5,
            false,
            true,
            DamageModifiers::neutral(),
        );

        assert_eq!(result.damage_absorbed, 0);
        assert_eq!(result.damage_after_shields, 5);
        assert_eq!(vitals.hp(), 15);
        assert_eq!(shields[0].shielding(), 8);
    }

    #[test]
    fn hp_is_clamped_to_zero_and_reports_death() {
        let mut vitals = CharacterVitals::new(4, 10);
        let mut shields = [];

        let result = apply_character_damage(
            &mut vitals,
            &mut shields,
            99,
            false,
            false,
            DamageModifiers::neutral(),
        );

        assert_eq!(result.hp_before, 4);
        assert_eq!(result.hp_after, 0);
        assert!(result.target_died);
        assert_eq!(vitals.hp(), 0);
        assert!(!vitals.is_alive());
    }

    #[test]
    fn death_mark_keeps_zero_hp_character_alive() {
        let mut vitals = CharacterVitals::with_death_mark(2, 10, true);
        let mut shields = [];

        let result = apply_character_damage(
            &mut vitals,
            &mut shields,
            5,
            false,
            false,
            DamageModifiers::neutral(),
        );

        assert_eq!(vitals.hp(), 0);
        assert!(!result.target_died);
        assert!(vitals.is_alive());
    }

    #[test]
    fn dead_negative_and_invulnerable_targets_are_unchanged() {
        let mut shields = [ShieldBuff::new(5, 0, true)];
        let mut dead = CharacterVitals::new(0, 10);
        let dead_result = apply_character_damage(
            &mut dead,
            &mut shields,
            3,
            false,
            false,
            DamageModifiers::neutral(),
        );
        assert_eq!(
            dead_result.disposition,
            DamageDisposition::Ignored(DamageSkipReason::TargetAlreadyDead)
        );

        let mut alive = CharacterVitals::new(10, 10);
        let negative_result = apply_character_damage(
            &mut alive,
            &mut shields,
            -1,
            false,
            false,
            DamageModifiers::neutral(),
        );
        assert_eq!(
            negative_result.disposition,
            DamageDisposition::Ignored(DamageSkipReason::NegativeDamage)
        );

        let invulnerable_result = apply_character_damage(
            &mut alive,
            &mut shields,
            4,
            true,
            false,
            DamageModifiers::neutral(),
        );
        assert_eq!(
            invulnerable_result.disposition,
            DamageDisposition::Ignored(DamageSkipReason::Invulnerable)
        );

        assert_eq!(alive.hp(), 10);
        assert_eq!(shields[0].shielding(), 5);
    }

    #[test]
    fn flat_reductions_run_after_champion_modifiers_and_clamp_to_zero() {
        let modifiers = DamageModifiers {
            pre_resistance_multipliers: &[],
            immune: false,
            resistance_multiplier: 1.0,
            champion_damage_factors: &[1.5],
            post_champion_reductions: &[2, 8],
            post_armor_multipliers: &[],
        };
        // round(3 * 1.5) is not used: Java first rounds raw 3, then ceils
        // 4.5 to 5, then applies flat reductions in their original order.
        assert_eq!(calculate_pre_shield_damage(3, modifiers), 0);
    }

    #[test]
    fn lifelink_share_uses_ceil_and_skips_recursive_or_hunger_sources() {
        assert_eq!(life_link_damage_share(10, 2, false, false), 4);
        assert_eq!(life_link_damage_share(10, 3, true, false), 10);
        assert_eq!(life_link_damage_share(10, 3, false, true), 10);
        assert_eq!(life_link_damage_share(10, 0, false, false), 10);
        assert_eq!(life_link_damage_share(-1, 2, false, false), -1);
    }
}
