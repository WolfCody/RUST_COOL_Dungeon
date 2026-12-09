// SPDX-License-Identifier: GPL-3.0-or-later
//
// Numeric damage pipeline adapted from Shattered Pixel Dungeon Char.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent portion of the character damage pipeline.
//!
//! The application adapter resolves source/target objects and supplies the
//! applicable buff, alignment, immunity, resistance, and random-roll values.
//! This module preserves deterministic modifier order and delegates shield
//! depletion to the shared ShieldBuff implementation.
//!
//! LifeLink propagation, bleed conversion, buff callbacks, combat text,
//! badges, animation, death hooks, and save state remain application concerns.

use crate::buffs::{process_shields, ShieldBuff};
use crate::combat_math::java_round_to_i32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DamageIgnored {
    TargetInactive,
    NegativeDamage,
    Invulnerable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DamageError {
    NonFiniteModifier,
}

impl core::fmt::Display for DamageError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteModifier => f.write_str("damage modifiers must be finite"),
        }
    }
}

impl std::error::Error for DamageError {}

/// Resolved input from the legacy Char, Buff and source-object hierarchy.
///
/// Optional multipliers are present only when their conditions have already
/// been checked by the adapter. Their order below matches Char.damage.
#[derive(Clone, Copy, Debug)]
pub struct DamageInput<'a> {
    pub raw_damage: i32,
    pub current_hp: i32,
    pub target_alive: bool,
    pub death_marked: bool,
    pub invulnerable: bool,

    pub source_is_character: bool,
    pub source_is_hunger: bool,
    pub source_is_life_link: bool,
    pub life_link_count: usize,

    /// AuraOfProtection factor, only when source/distance/alignment conditions pass.
    pub aura_of_protection_factor: Option<f32>,
    /// PowerOfMany factor (normally 0.75, or the LifeLink variant).
    pub power_of_many_factor: Option<f32>,
    pub doom_active: bool,
    pub doom_immune: bool,
    pub death_mark_active: bool,
    pub target_is_ally: bool,

    pub source_immune: bool,
    pub source_resistance: f32,
    pub champion_damage_factors: &'a [f32],

    /// The adapter calculates random AntiMagic and ArcaneArmor rolls.
    pub anti_magic_resisted: bool,
    pub anti_magic_reduction: i32,
    pub arcane_armor_reduction: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DamageResult {
    /// Damage share sent to this target and each valid LifeLink target.
    pub linked_damage_share: i32,
    pub damage_before_shields: i32,
    pub shield_absorbed: i32,
    /// Post-shield damage applied to HP (may exceed remaining HP).
    pub hp_damage: i32,
    pub hp_after: i32,
    /// Char.isAlive is HP > 0 OR deathMarked.
    pub alive_after: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DamageOutcome {
    Ignored(DamageIgnored),
    Applied(DamageResult),
}

/// Apply the deterministic portion of Char.damage.
///
/// The shield slice is mutated in descending shield-use priority. Hunger
/// damage bypasses shields. LifeLink splitting is returned as a share; the
/// adapter recursively applies that amount to linked characters with
/// source_is_life_link=true.
pub fn apply_character_damage(
    input: DamageInput<'_>,
    shields: &mut [ShieldBuff],
) -> Result<DamageOutcome, DamageError> {
    if !input.target_alive {
        return Ok(DamageOutcome::Ignored(DamageIgnored::TargetInactive));
    }
    if input.raw_damage < 0 {
        return Ok(DamageOutcome::Ignored(DamageIgnored::NegativeDamage));
    }
    if input.invulnerable {
        return Ok(DamageOutcome::Ignored(DamageIgnored::Invulnerable));
    }

    let linked_damage_share = if !input.source_is_life_link
        && !input.source_is_hunger
        && input.life_link_count > 0
    {
        let divisor = input.life_link_count.saturating_add(1) as f32;
        (input.raw_damage as f32 / divisor).ceil() as i32
    } else {
        input.raw_damage
    };

    let mut damage = linked_damage_share as f32;

    // Char.damage skips AuraOfProtection when the source is another Char:
    // Char.attack has already applied the relevant outgoing damage reduction.
    if !input.source_is_character {
        if let Some(factor) = input.aura_of_protection_factor {
            ensure_finite(factor)?;
            damage *= factor;
        }
    }

    if let Some(factor) = input.power_of_many_factor {
        ensure_finite(factor)?;
        damage *= factor;
    }
    if input.doom_active && !input.doom_immune {
        damage *= 1.67_f32;
    }
    if input.death_mark_active && !input.target_is_ally {
        damage *= 1.25_f32;
    }

    if input.source_immune {
        damage = 0.0;
    } else {
        ensure_finite(input.source_resistance)?;
        damage *= input.source_resistance;
    }

    let mut damage = java_round_to_i32(damage);

    // The original uses ceil here to favor the player against champion
    // damage reduction, particularly large champions.
    for &factor in input.champion_damage_factors {
        ensure_finite(factor)?;
        damage = ((damage as f32) * factor).ceil() as i32;
    }

    if input.anti_magic_resisted {
        damage = damage
            .wrapping_sub(input.anti_magic_reduction)
            .wrapping_sub(input.arcane_armor_reduction);
        if damage < 0 {
            damage = 0;
        }
    }

    let damage_before_shields = damage;
    let remaining_damage = process_shields(shields, damage, input.source_is_hunger)
        .remaining_damage;
    let shield_absorbed = damage_before_shields - remaining_damage;

    // Java subtracts the post-shield damage, then clamps HP at zero.
    let hp_after = input.current_hp.saturating_sub(remaining_damage).max(0);

    Ok(DamageOutcome::Applied(DamageResult {
        linked_damage_share,
        damage_before_shields,
        shield_absorbed,
        hp_damage: remaining_damage,
        hp_after,
        alive_after: hp_after > 0 || input.death_marked,
    }))
}

fn ensure_finite(value: f32) -> Result<(), DamageError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(DamageError::NonFiniteModifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input(raw_damage: i32) -> DamageInput<'static> {
        DamageInput {
            raw_damage,
            current_hp: 20,
            target_alive: true,
            death_marked: false,
            invulnerable: false,
            source_is_character: false,
            source_is_hunger: false,
            source_is_life_link: false,
            life_link_count: 0,
            aura_of_protection_factor: None,
            power_of_many_factor: None,
            doom_active: false,
            doom_immune: false,
            death_mark_active: false,
            target_is_ally: false,
            source_immune: false,
            source_resistance: 1.0,
            champion_damage_factors: &[],
            anti_magic_resisted: false,
            anti_magic_reduction: 0,
            arcane_armor_reduction: 0,
        }
    }

    fn applied(outcome: DamageOutcome) -> DamageResult {
        match outcome {
            DamageOutcome::Applied(result) => result,
            DamageOutcome::Ignored(reason) => panic!("damage unexpectedly ignored: {reason:?}"),
        }
    }

    #[test]
    fn dead_negative_and_invulnerable_targets_ignore_damage_without_consuming_shields() {
        let mut shields = [ShieldBuff::new(10, 0, true)];

        let mut input = base_input(5);
        input.target_alive = false;
        assert_eq!(
            apply_character_damage(input, &mut shields).unwrap(),
            DamageOutcome::Ignored(DamageIgnored::TargetInactive)
        );

        input = base_input(-1);
        assert_eq!(
            apply_character_damage(input, &mut shields).unwrap(),
            DamageOutcome::Ignored(DamageIgnored::NegativeDamage)
        );

        input = base_input(5);
        input.invulnerable = true;
        assert_eq!(
            apply_character_damage(input, &mut shields).unwrap(),
            DamageOutcome::Ignored(DamageIgnored::Invulnerable)
        );
        assert_eq!(shields[0].shielding(), 10);
    }

    #[test]
    fn lifelink_shares_damage_with_ceil_before_other_modifiers() {
        let mut input = base_input(10);
        input.life_link_count = 2;
        input.power_of_many_factor = Some(0.75);

        let result = applied(apply_character_damage(input, &mut []).unwrap());

        assert_eq!(result.linked_damage_share, 4);
        assert_eq!(result.damage_before_shields, 3);
        assert_eq!(result.hp_damage, 3);
    }

    #[test]
    fn damage_modifiers_follow_legacy_order_and_rounding() {
        let mut input = base_input(10);
        input.aura_of_protection_factor = Some(0.8);
        input.power_of_many_factor = Some(0.75);
        input.doom_active = true;
        input.death_mark_active = true;
        input.source_resistance = 0.5;
        input.champion_damage_factors = &[1.5, 1.1];
        input.anti_magic_resisted = true;
        input.anti_magic_reduction = 2;
        input.arcane_armor_reduction = 1;

        let result = applied(apply_character_damage(input, &mut []).unwrap());

        // 10 * .8 * .75 * 1.67 * 1.25 * .5 => Math.round 6;
        // champion ceilings => 9 then 10; AntiMagic reduces to 7.
        assert_eq!(result.linked_damage_share, 10);
        assert_eq!(result.damage_before_shields, 7);
        assert_eq!(result.hp_damage, 7);
        assert_eq!(result.hp_after, 13);
    }

    #[test]
    fn character_sources_skip_aura_protection() {
        let mut input = base_input(10);
        input.source_is_character = true;
        input.aura_of_protection_factor = Some(0.1);
        input.power_of_many_factor = Some(0.75);

        let result = applied(apply_character_damage(input, &mut []).unwrap());

        assert_eq!(result.damage_before_shields, 8);
    }

    #[test]
    fn immunity_zeros_damage_before_shields() {
        let mut input = base_input(10);
        input.source_immune = true;
        input.source_resistance = f32::NAN;
        let mut shields = [ShieldBuff::new(5, 0, true)];

        let result = applied(apply_character_damage(input, &mut shields).unwrap());

        assert_eq!(result.damage_before_shields, 0);
        assert_eq!(result.shield_absorbed, 0);
        assert_eq!(result.hp_after, 20);
        assert_eq!(shields[0].shielding(), 5);
    }

    #[test]
    fn shields_absorb_by_priority_after_champion_and_antimagic_modifiers() {
        let input = base_input(6);
        let mut shields = [
            ShieldBuff::new(4, 0, true),
            ShieldBuff::new(3, 2, true),
        ];

        let result = applied(apply_character_damage(input, &mut shields).unwrap());

        assert_eq!(result.damage_before_shields, 6);
        assert_eq!(result.shield_absorbed, 5);
        assert_eq!(result.hp_damage, 1);
        assert_eq!(result.hp_after, 19);
        assert_eq!(shields[0].shielding(), 3);
        assert_eq!(shields[1].shielding(), 0);
    }

    #[test]
    fn hunger_damage_bypasses_lifelink_and_all_shields() {
        let mut input = base_input(4);
        input.source_is_hunger = true;
        input.life_link_count = 3;
        let mut shields = [ShieldBuff::new(10, 0, true)];

        let result = applied(apply_character_damage(input, &mut shields).unwrap());

        assert_eq!(result.linked_damage_share, 4);
        assert_eq!(result.hp_damage, 4);
        assert_eq!(result.shield_absorbed, 0);
        assert_eq!(shields[0].shielding(), 10);
    }

    #[test]
    fn hp_is_clamped_at_zero_and_death_marked_characters_remain_alive() {
        let mut input = base_input(8);
        input.current_hp = 3;
        let result = applied(apply_character_damage(input, &mut []).unwrap());
        assert_eq!(result.hp_after, 0);
        assert!(!result.alive_after);

        input.death_marked = true;
        let result = applied(apply_character_damage(input, &mut []).unwrap());
        assert_eq!(result.hp_after, 0);
        assert!(result.alive_after);
    }

    #[test]
    fn nonfinite_active_modifiers_are_rejected() {
        let mut input = base_input(10);
        input.aura_of_protection_factor = Some(f32::INFINITY);
        assert_eq!(
            apply_character_damage(input, &mut []),
            Err(DamageError::NonFiniteModifier)
        );
    }
}
