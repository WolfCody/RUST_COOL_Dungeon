// SPDX-License-Identifier: GPL-3.0-or-later
//
// Hero combat calculations adapted from Shattered Pixel Dungeon Hero.java
// and Char.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic Hero combat-stat and post-roll calculations.
//!
//! This module ports the numeric core of Hero.attackSkill, Hero.defenseSkill,
//! Hero.damageRoll and Hero.drRoll. The application adapter resolves rings,
//! equipment, talents, buffs, class identity, glyphs and RNG values, then
//! supplies those facts as snapshots.
//!
//! In particular, this module never rolls randomness. Java Random.NormalIntRange
//! results, weapon damage rolls, Ring of Force bonuses and proc damage are
//! supplied by the adapter in the same call order as the legacy game. Buff
//! consumption, riposte attachment, audio, animation, item state and Bundle
//! persistence remain in the adapter.
//!
//! The simulation remains tile-based; this module has no rendering or screen
//! coordinate dependency.

use crate::combat_math::{java_round_to_i32, WeaponAugment};

/// Java Char.INFINITE_EVASION.
pub const INFINITE_EVASION: i32 = 1_000_000;

/// A resolved Hero.attackSkill input snapshot.
///
/// The adapter sets talent presence separately from points because class and
/// metamorphosis rules can make a talent active without using its ordinary
/// point map. Ring and weapon factors are resolved by their owning item types.
#[derive(Clone, Copy, Debug)]
pub struct HeroAttackSkillInput {
    pub base_attack_skill: i32,
    pub ring_accuracy_multiplier: f32,
    pub weapon_accuracy_factor: f32,
    pub weapon_is_missile: bool,
    pub fighting_unarmed: bool,
    pub ability_weapon_is_current: bool,
    pub monk_unarmed_ability_active: bool,
    pub duelist: bool,
    pub has_precise_assault: bool,
    pub precise_assault_points: i32,
    pub has_liquid_agility: bool,
    pub liquid_agility_points: i32,
    pub precise_assault_tracker: bool,
    pub liquid_agility_tracker: bool,
    pub flail_spin_active: bool,
    pub crossbow_charged_shot_active: bool,
    pub momentum_free_running: bool,
    pub projectile_momentum_points: i32,
    pub sword_dance_active: bool,
}

/// Observable output of Hero.attackSkill.
///
/// The application adapter decrements LiquidAgilACCTracker.uses only when
/// consume_liquid_agility_use is true. No buff is mutated in this crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroAttackSkillResult {
    pub attack_skill: i32,
    pub accuracy_multiplier: f32,
    pub consume_liquid_agility_use: bool,
}

/// Calculate Hero.attackSkill while preserving Java float multiplication order.
pub fn hero_attack_skill(input: HeroAttackSkillInput) -> HeroAttackSkillResult {
    let mut accuracy = 1.0_f32;
    accuracy *= input.ring_accuracy_multiplier;

    let mut consume_liquid_agility_use = false;

    if !input.weapon_is_missile {
        let has_accuracy_talent = input.has_precise_assault || input.has_liquid_agility;
        if has_accuracy_talent
            && !input.ability_weapon_is_current
            && !input.monk_unarmed_ability_active
        {
            // Non-Duelists retain the passive Precise Assault bonus even when
            // an active weapon ability suppresses the temporary tracker bonus.
            if !input.duelist {
                accuracy *= 1.0_f32 + 0.1_f32 * input.precise_assault_points as f32;
            }

            // Flail Spin and Crossbow Charged Shot are weapon abilities, not
            // ordinary attacks. Their trackers must not be consumed here.
            if !input.flail_spin_active && !input.crossbow_charged_shot_active {
                if input.precise_assault_tracker {
                    let tracker_multiplier = match input.precise_assault_points {
                        2 => 5.0_f32,
                        3 => f32::INFINITY,
                        _ => 2.0_f32,
                    };
                    accuracy *= tracker_multiplier;
                } else if input.liquid_agility_tracker {
                    let tracker_multiplier = if input.liquid_agility_points == 2 {
                        f32::INFINITY
                    } else {
                        3.0_f32
                    };
                    accuracy *= tracker_multiplier;
                    consume_liquid_agility_use = true;
                }
            }
        }
    } else if input.momentum_free_running {
        accuracy *= 1.0_f32 + input.projectile_momentum_points as f32 / 2.0_f32;
    }

    if input.sword_dance_active {
        accuracy *= 1.50_f32;
    }

    // Match Java evaluation order exactly: (attackSkill * accuracy) is
    // rounded to f32 before the optional weapon accuracy factor is applied.
    let scaled_attack = input.base_attack_skill as f32 * accuracy;
    let attack_value = if input.fighting_unarmed {
        scaled_attack
    } else {
        scaled_attack * input.weapon_accuracy_factor
    };
    let final_accuracy = if input.fighting_unarmed {
        accuracy
    } else {
        accuracy * input.weapon_accuracy_factor
    };
    let attack_skill = java_round_to_i32(attack_value).max(1);

    HeroAttackSkillResult {
        attack_skill,
        accuracy_multiplier: final_accuracy,
        consume_liquid_agility_use,
    }
}

/// Resolved Hero.defenseSkill inputs.
///
/// armor_evasion_multiplier is the result of resolving the currently equipped
/// armor's evasionFactor for the current wearer, divided into a multiplier.
/// Stone glyph is represented separately because Java returns zero immediately,
/// before Math.max(1, Math.round(...)).
/// Armor augmentation applied by Armor.evasionFactor().
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeroArmorEvasionAugment {
    Evasion,
    Defense,
    None,
}

/// Resolved inputs used by Armor.evasionFactor() for a Hero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeroArmorEvasionInput {
    pub strength_requirement: i32,
    pub hero_strength: i32,
    pub momentum_freerunning: bool,
    pub hero_level: i32,
    pub evasive_armor_talent_points: i32,
    pub augment: HeroArmorEvasionAugment,
    pub buffed_level: i32,
    /// Armor.testingNoArmDefSkill bypasses every armor modifier, but the
    /// Hero-level Stone glyph check still runs afterwards.
    pub testing_no_armor_def_skill: bool,
}

/// A resolved Hero.defenseSkill input snapshot.
#[derive(Clone, Copy, Debug)]
pub struct HeroDefenseSkillInput {
    pub base_defense_skill: f32,
    pub ring_evasion_multiplier: f32,
    pub parry_tracker: bool,
    pub guard_tracker: bool,
    pub can_attack_enemy: bool,
    pub charmed_by_enemy: bool,
    /// None means no Liquid Agility evasion tracker is present.
    pub liquid_agility_points: Option<i32>,
    pub quarterstaff_defensive_stance: bool,
    pub paralyzed: bool,
    pub armor: Option<HeroArmorEvasionInput>,
    pub stone_glyph_guaranteed_hit: bool,
}

/// Output of Hero.defenseSkill; riposte attachment remains in the adapter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroDefenseSkillResult {
    pub defense_skill: i32,
    pub schedule_riposte: bool,
    pub stone_forced_hit: bool,
}

/// Calculate Hero.defenseSkill in legacy operation order.
///
/// Armor modifiers intentionally remain separate from a multiplier: the
/// strength penalty is exponential, Momentum is additive, and armor augment
/// rounding occurs after both. Parry/Guard/Liquid Agility preserve their
/// legacy early-return precedence.
pub fn hero_defense_skill(input: HeroDefenseSkillInput) -> HeroDefenseSkillResult {
    if input.parry_tracker {
        return HeroDefenseSkillResult {
            defense_skill: INFINITE_EVASION,
            schedule_riposte: input.can_attack_enemy && !input.charmed_by_enemy,
            stone_forced_hit: false,
        };
    }
    if input.guard_tracker {
        return HeroDefenseSkillResult {
            defense_skill: INFINITE_EVASION,
            schedule_riposte: false,
            stone_forced_hit: false,
        };
    }

    let mut evasion = input.base_defense_skill;
    evasion *= input.ring_evasion_multiplier;

    if let Some(points) = input.liquid_agility_points {
        if points == 1 {
            evasion *= 3.0_f32;
        } else if points == 2 {
            return HeroDefenseSkillResult {
                defense_skill: INFINITE_EVASION,
                schedule_riposte: false,
                stone_forced_hit: false,
            };
        }
    }

    if input.quarterstaff_defensive_stance {
        evasion *= 3.0_f32;
    }

    if input.paralyzed {
        evasion /= 2.0_f32;
    }

    if let Some(armor) = input.armor {
        if !armor.testing_no_armor_def_skill {
            // Armor.evasionFactor checks Stone before any strength, Momentum
            // or augment calculation. Hero then repeats this check outside
            // the armor method; both paths produce a guaranteed hit.
            if input.stone_glyph_guaranteed_hit {
                return HeroDefenseSkillResult {
                    defense_skill: 0,
                    schedule_riposte: false,
                    stone_forced_hit: true,
                };
            }

            let armor_strength_encumbrance =
                armor.strength_requirement.wrapping_sub(armor.hero_strength);
            if armor_strength_encumbrance > 0 {
                // Java compound assignment divides in double precision and
                // casts the result back to float.
                evasion = (f64::from(evasion)
                    / 1.5_f64.powi(armor_strength_encumbrance)) as f32;
            }

            if armor.momentum_freerunning {
                let excess_armor_strength = armor_strength_encumbrance.wrapping_neg().max(0);
                let momentum_bonus = (armor.hero_level / 2).wrapping_add(
                    excess_armor_strength.wrapping_mul(armor.evasive_armor_talent_points),
                );
                evasion += momentum_bonus as f32;
            }

            let augment_factor = match armor.augment {
                HeroArmorEvasionAugment::Evasion => 2.0_f32,
                HeroArmorEvasionAugment::Defense => -2.0_f32,
                HeroArmorEvasionAugment::None => 0.0_f32,
            };
            let augment_level = 2_i32.wrapping_add(armor.buffed_level);
            let augment_bonus = java_round_to_i32(augment_level as f32 * augment_factor);
            evasion += augment_bonus as f32;
        }
    }

    // Hero.defenseSkill checks Stone after Armor.evasionFactor even when
    // Armor.testingNoArmDefSkill short-circuits the armor method.
    if input.stone_glyph_guaranteed_hit {
        return HeroDefenseSkillResult {
            defense_skill: 0,
            schedule_riposte: false,
            stone_forced_hit: true,
        };
    }

    HeroDefenseSkillResult {
        defense_skill: java_round_to_i32(evasion).max(1),
        schedule_riposte: false,
        stone_forced_hit: false,
    }
}

/// One already-rolled defensive contribution from Hero.drRoll.
///
/// RNG order and NormalIntRange bounds are supplied by the adapter; this type
/// applies the post-roll Strength penalty and positive-only contribution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeroDefenseRoll {
    pub rolled_defense: i32,
    pub strength_requirement: i32,
}

/// Inputs to Hero.drRoll after super.drRoll and any random ranges are resolved.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeroDamageReductionInput {
    pub base_damage_reduction: i32,
    pub armor_roll: Option<HeroDefenseRoll>,
    /// The equipped weapon's defensive roll is absent while Ring of Force is
    /// causing the hero to fight unarmed.
    pub weapon_roll: Option<HeroDefenseRoll>,
    pub strength: i32,
    pub hold_fast_bonus: i32,
}

/// Apply the deterministic portion of Hero.drRoll.
///
/// Java subtracts twice the Strength deficit from each random equipment roll,
/// adds only positive adjusted rolls, and adds HoldFast after both items.
pub fn hero_damage_reduction(input: HeroDamageReductionInput) -> i32 {
    let mut damage_reduction = input.base_damage_reduction;

    if let Some(armor) = input.armor_roll {
        let adjusted = strength_adjusted_defense(armor, input.strength);
        if adjusted > 0 {
            damage_reduction = damage_reduction.wrapping_add(adjusted);
        }
    }

    if let Some(weapon) = input.weapon_roll {
        let adjusted = strength_adjusted_defense(weapon, input.strength);
        if adjusted > 0 {
            damage_reduction = damage_reduction.wrapping_add(adjusted);
        }
    }

    damage_reduction.wrapping_add(input.hold_fast_bonus)
}

fn strength_adjusted_defense(roll: HeroDefenseRoll, strength: i32) -> i32 {
    if strength < roll.strength_requirement {
        let deficit = roll.strength_requirement.wrapping_sub(strength);
        roll.rolled_defense
            .wrapping_sub(2_i32.wrapping_mul(deficit))
    } else {
        roll.rolled_defense
    }
}

/// Source of the damage value before Hero-specific empowerment/recharging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroDamageRollSource {
    /// Normal equipped weapon damage plus Ring of Force's already-rolled armed
    /// bonus. A melee augment applies only to the Ring of Force bonus.
    EquippedWeapon {
        weapon_damage: i32,
        ring_force_bonus: i32,
        ring_force_bonus_augment: Option<WeaponAugment>,
    },
    /// Ring of Force's unarmed damage roll. When the original Hero code says
    /// unarmed attacks receive the current weapon augment, it applies to the
    /// complete unarmed roll.
    Unarmed {
        ring_force_damage: i32,
        weapon_augment: Option<WeaponAugment>,
    },
}

/// Inputs to Hero.damageRoll after weapon/Ring of Force RNG has run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroDamageRollInput {
    pub source: HeroDamageRollSource,
    /// PhysicalEmpower.dmgBoost when the buff is present; its use counter and
    /// detach callback are still owned by the adapter.
    pub physical_empower_bonus: Option<i32>,
    /// Some(points) only when a non-Duelist has WeaponRecharging talent and
    /// either Recharging or ArtifactRecharge is active.
    pub weapon_recharging_points: Option<i32>,
}

/// Final numeric damage and the fact that PhysicalEmpower was applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroDamageRollResult {
    pub damage: i32,
    pub consumed_physical_empowerment: bool,
    pub applied_weapon_recharging: bool,
}

/// Calculate Hero.damageRoll from already-resolved and already-rolled inputs.
pub fn hero_damage_roll(input: HeroDamageRollInput) -> HeroDamageRollResult {
    let mut damage = match input.source {
        HeroDamageRollSource::EquippedWeapon {
            weapon_damage,
            ring_force_bonus,
            ring_force_bonus_augment,
        } => {
            let bonus = match ring_force_bonus_augment {
                Some(augment) => augment.damage_factor_int(ring_force_bonus),
                None => ring_force_bonus,
            };
            weapon_damage.wrapping_add(bonus)
        }
        HeroDamageRollSource::Unarmed {
            ring_force_damage,
            weapon_augment,
        } => match weapon_augment {
            Some(augment) => augment.damage_factor_int(ring_force_damage),
            None => ring_force_damage,
        },
    };

    let consumed_physical_empowerment = input.physical_empower_bonus.is_some();
    if let Some(bonus) = input.physical_empower_bonus {
        damage = damage.wrapping_add(bonus);
    }

    let applied_weapon_recharging = input.weapon_recharging_points.is_some();
    if let Some(points) = input.weapon_recharging_points {
        let multiplier = 1.025_f32 + 0.025_f32 * points as f32;
        damage = java_round_to_i32(damage as f32 * multiplier);
    }

    HeroDamageRollResult {
        damage: damage.max(0),
        consumed_physical_empowerment,
        applied_weapon_recharging,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attack_input() -> HeroAttackSkillInput {
        HeroAttackSkillInput {
            base_attack_skill: 10,
            ring_accuracy_multiplier: 1.0,
            weapon_accuracy_factor: 1.0,
            weapon_is_missile: false,
            fighting_unarmed: false,
            ability_weapon_is_current: false,
            monk_unarmed_ability_active: false,
            duelist: false,
            has_precise_assault: false,
            precise_assault_points: 0,
            has_liquid_agility: false,
            liquid_agility_points: 0,
            precise_assault_tracker: false,
            liquid_agility_tracker: false,
            flail_spin_active: false,
            crossbow_charged_shot_active: false,
            momentum_free_running: false,
            projectile_momentum_points: 0,
            sword_dance_active: false,
        }
    }

    #[test]
    fn non_duelist_precise_assault_bonus_stacks_with_ring_accuracy() {
        let input = HeroAttackSkillInput {
            ring_accuracy_multiplier: 1.3,
            has_precise_assault: true,
            precise_assault_points: 2,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 16);
        assert!((result.accuracy_multiplier - 1.56).abs() < 0.0001);
        assert!(!result.consume_liquid_agility_use);
    }

    #[test]
    fn duelist_precise_assault_tracker_uses_point_specific_multiplier() {
        let input = HeroAttackSkillInput {
            duelist: true,
            has_precise_assault: true,
            precise_assault_points: 2,
            precise_assault_tracker: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 50);
        assert_eq!(result.accuracy_multiplier, 5.0);
    }

    #[test]
    fn third_precise_assault_point_produces_java_infinite_accuracy() {
        let input = HeroAttackSkillInput {
            duelist: true,
            has_precise_assault: true,
            precise_assault_points: 3,
            precise_assault_tracker: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, i32::MAX);
        assert!(result.accuracy_multiplier.is_infinite());
    }

    #[test]
    fn liquid_agility_consumes_exactly_one_tracker_use() {
        let input = HeroAttackSkillInput {
            has_liquid_agility: true,
            liquid_agility_points: 1,
            liquid_agility_tracker: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 30);
        assert!(result.consume_liquid_agility_use);
    }

    #[test]
    fn liquid_agility_second_point_grants_infinite_accuracy() {
        let input = HeroAttackSkillInput {
            has_liquid_agility: true,
            liquid_agility_points: 2,
            liquid_agility_tracker: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, i32::MAX);
        assert!(result.consume_liquid_agility_use);
    }

    #[test]
    fn weapon_ability_exemptions_preserve_only_the_passive_precise_bonus() {
        let input = HeroAttackSkillInput {
            has_precise_assault: true,
            precise_assault_points: 1,
            precise_assault_tracker: true,
            flail_spin_active: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 11);
        assert!(!result.consume_liquid_agility_use);
    }

    #[test]
    fn ability_weapon_and_monk_unarmed_tracker_suppress_accuracy_talents() {
        let ability_weapon = HeroAttackSkillInput {
            has_precise_assault: true,
            precise_assault_points: 3,
            precise_assault_tracker: true,
            ability_weapon_is_current: true,
            ..attack_input()
        };
        let monk = HeroAttackSkillInput {
            has_liquid_agility: true,
            liquid_agility_points: 2,
            liquid_agility_tracker: true,
            monk_unarmed_ability_active: true,
            ..attack_input()
        };

        assert_eq!(hero_attack_skill(ability_weapon).attack_skill, 10);
        assert_eq!(hero_attack_skill(monk).attack_skill, 10);
    }

    #[test]
    fn missile_momentum_and_sword_dance_multiply_in_legacy_order() {
        let input = HeroAttackSkillInput {
            weapon_is_missile: true,
            momentum_free_running: true,
            projectile_momentum_points: 2,
            sword_dance_active: true,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 30);
        assert_eq!(result.accuracy_multiplier, 3.0);
    }

    #[test]
    fn attack_skill_preserves_java_float_multiplication_order() {
        let input = HeroAttackSkillInput {
            base_attack_skill: 16_777_217,
            ring_accuracy_multiplier: 1.000_000_1,
            weapon_accuracy_factor: 0.9,
            ..attack_input()
        };

        let result = hero_attack_skill(input);
        let expected = java_round_to_i32(
            (input.base_attack_skill as f32 * input.ring_accuracy_multiplier)
                * input.weapon_accuracy_factor,
        )
        .max(1);

        assert_eq!(result.attack_skill, expected);
    }

    #[test]
    fn ring_of_force_unarmed_attacks_skip_weapon_accuracy_factor() {
        let input = HeroAttackSkillInput {
            fighting_unarmed: true,
            weapon_accuracy_factor: 99.0,
            ring_accuracy_multiplier: 1.2,
            ..attack_input()
        };

        let result = hero_attack_skill(input);

        assert_eq!(result.attack_skill, 12);
    }

    fn defense_input() -> HeroDefenseSkillInput {
        HeroDefenseSkillInput {
            base_defense_skill: 10.0,
            ring_evasion_multiplier: 1.0,
            parry_tracker: false,
            guard_tracker: false,
            can_attack_enemy: false,
            charmed_by_enemy: false,
            liquid_agility_points: None,
            quarterstaff_defensive_stance: false,
            paralyzed: false,
            armor: None,
            stone_glyph_guaranteed_hit: false,
        }
    }

    fn armor_input(augment: HeroArmorEvasionAugment) -> HeroArmorEvasionInput {
        HeroArmorEvasionInput {
            strength_requirement: 10,
            hero_strength: 10,
            momentum_freerunning: false,
            hero_level: 0,
            evasive_armor_talent_points: 0,
            augment,
            buffed_level: 0,
            testing_no_armor_def_skill: false,
        }
    }

    #[test]
    fn parry_and_guard_return_infinite_evasion_before_other_modifiers() {
        let parry = HeroDefenseSkillInput {
            parry_tracker: true,
            guard_tracker: true,
            can_attack_enemy: true,
            charmed_by_enemy: false,
            liquid_agility_points: Some(2),
            quarterstaff_defensive_stance: true,
            paralyzed: true,
            stone_glyph_guaranteed_hit: true,
            ..defense_input()
        };
        let result = hero_defense_skill(parry);
        assert_eq!(result.defense_skill, INFINITE_EVASION);
        assert!(result.schedule_riposte);
        assert!(!result.stone_forced_hit);

        let guard = HeroDefenseSkillInput {
            parry_tracker: false,
            guard_tracker: true,
            ..parry
        };
        let result = hero_defense_skill(guard);
        assert_eq!(result.defense_skill, INFINITE_EVASION);
        assert!(!result.schedule_riposte);
    }

    #[test]
    fn parry_only_schedules_riposte_when_target_is_attackable_and_not_charmer() {
        let input = HeroDefenseSkillInput {
            parry_tracker: true,
            can_attack_enemy: false,
            charmed_by_enemy: true,
            ..defense_input()
        };

        let result = hero_defense_skill(input);

        assert_eq!(result.defense_skill, INFINITE_EVASION);
        assert!(!result.schedule_riposte);
    }

    #[test]
    fn defense_multipliers_preserve_armor_strength_momentum_and_augment_order() {
        let input = HeroDefenseSkillInput {
            ring_evasion_multiplier: 1.125,
            liquid_agility_points: Some(1),
            quarterstaff_defensive_stance: true,
            paralyzed: true,
            armor: Some(HeroArmorEvasionInput {
                strength_requirement: 11,
                hero_strength: 10,
                momentum_freerunning: true,
                hero_level: 11,
                evasive_armor_talent_points: 3,
                augment: HeroArmorEvasionAugment::Evasion,
                buffed_level: 0,
                testing_no_armor_def_skill: false,
            }),
            ..defense_input()
        };

        let result = hero_defense_skill(input);

        // 10 * 1.125 * 3 * 3 / 2 = 50.625; armor Strength divides by
        // 1.5, Momentum adds 5, and the EVASION augment adds 4: 42.75 => 43.
        assert_eq!(result.defense_skill, 43);
        assert!(!result.schedule_riposte);
    }

    #[test]
    fn momentum_uses_excess_armor_strength_and_defense_augment_is_negative() {
        let input = HeroDefenseSkillInput {
            armor: Some(HeroArmorEvasionInput {
                strength_requirement: 10,
                hero_strength: 14,
                momentum_freerunning: true,
                hero_level: 8,
                evasive_armor_talent_points: 2,
                augment: HeroArmorEvasionAugment::Defense,
                buffed_level: 0,
                testing_no_armor_def_skill: false,
            }),
            ..defense_input()
        };

        // Momentum: 8/2 + (14-10)*2 = 12; DEFENSE augment: -4.
        assert_eq!(hero_defense_skill(input).defense_skill, 18);
    }

    #[test]
    fn testing_no_armor_def_skill_bypasses_armor_but_stone_still_forces_a_hit() {
        let input = HeroDefenseSkillInput {
            armor: Some(HeroArmorEvasionInput {
                strength_requirement: 30,
                hero_strength: 1,
                momentum_freerunning: true,
                hero_level: 20,
                evasive_armor_talent_points: 3,
                augment: HeroArmorEvasionAugment::Evasion,
                buffed_level: 3,
                testing_no_armor_def_skill: true,
            }),
            ..defense_input()
        };
        assert_eq!(hero_defense_skill(input).defense_skill, 10);

        let stone = HeroDefenseSkillInput {
            stone_glyph_guaranteed_hit: true,
            ..input
        };
        let result = hero_defense_skill(stone);
        assert_eq!(result.defense_skill, 0);
        assert!(result.stone_forced_hit);
    }

    #[test]
    fn stone_glyph_forces_a_hit_before_minimum_evasion_clamp() {
        let input = HeroDefenseSkillInput {
            armor: Some(armor_input(HeroArmorEvasionAugment::Evasion)),
            stone_glyph_guaranteed_hit: true,
            ..defense_input()
        };

        let result = hero_defense_skill(input);

        assert_eq!(result.defense_skill, 0);
        assert!(result.stone_forced_hit);
    }

    #[test]
    fn second_liquid_agility_point_returns_infinite_before_stone_glyph() {
        let input = HeroDefenseSkillInput {
            liquid_agility_points: Some(2),
            stone_glyph_guaranteed_hit: true,
            ..defense_input()
        };

        let result = hero_defense_skill(input);

        assert_eq!(result.defense_skill, INFINITE_EVASION);
        assert!(!result.stone_forced_hit);
    }

    #[test]
    fn defense_minimum_is_one_after_java_rounding() {
        let input = HeroDefenseSkillInput {
            base_defense_skill: 0.0,
            ..defense_input()
        };

        assert_eq!(hero_defense_skill(input).defense_skill, 1);
    }

    #[test]
    fn armor_and_weapon_defense_rolls_apply_strength_penalties_then_hold_fast() {
        let input = HeroDamageReductionInput {
            base_damage_reduction: 2,
            armor_roll: Some(HeroDefenseRoll {
                rolled_defense: 8,
                strength_requirement: 14,
            }),
            weapon_roll: Some(HeroDefenseRoll {
                rolled_defense: 6,
                strength_requirement: 12,
            }),
            strength: 10,
            hold_fast_bonus: 3,
        };

        // Armor: 8 - 2*(14-10) = 0; weapon: 6 - 2*(12-10) = 2;
        // final 2 + 2 + 3.
        assert_eq!(hero_damage_reduction(input), 7);
    }

    #[test]
    fn non_positive_adjusted_equipment_rolls_do_not_reduce_base_dr() {
        let input = HeroDamageReductionInput {
            base_damage_reduction: 4,
            armor_roll: Some(HeroDefenseRoll {
                rolled_defense: 2,
                strength_requirement: 15,
            }),
            weapon_roll: Some(HeroDefenseRoll {
                rolled_defense: -1,
                strength_requirement: 10,
            }),
            strength: 5,
            hold_fast_bonus: 0,
        };

        assert_eq!(hero_damage_reduction(input), 4);
    }

    #[test]
    fn hero_damage_roll_applies_augment_to_armed_force_bonus_and_recharging_last() {
        let input = HeroDamageRollInput {
            source: HeroDamageRollSource::EquippedWeapon {
                weapon_damage: 10,
                ring_force_bonus: 2,
                ring_force_bonus_augment: Some(WeaponAugment::Damage),
            },
            physical_empower_bonus: Some(4),
            weapon_recharging_points: Some(2),
        };

        let result = hero_damage_roll(input);

        assert_eq!(result.damage, 18);
        assert!(result.consumed_physical_empowerment);
        assert!(result.applied_weapon_recharging);
    }

    #[test]
    fn hero_damage_roll_applies_unarmed_augment_to_full_damage_value() {
        let input = HeroDamageRollInput {
            source: HeroDamageRollSource::Unarmed {
                ring_force_damage: 10,
                weapon_augment: Some(WeaponAugment::Damage),
            },
            physical_empower_bonus: None,
            weapon_recharging_points: None,
        };

        let result = hero_damage_roll(input);

        assert_eq!(result.damage, 15);
        assert!(!result.consumed_physical_empowerment);
        assert!(!result.applied_weapon_recharging);
    }

    #[test]
    fn hero_damage_roll_clamps_negative_result_to_zero() {
        let input = HeroDamageRollInput {
            source: HeroDamageRollSource::EquippedWeapon {
                weapon_damage: 1,
                ring_force_bonus: -3,
                ring_force_bonus_augment: None,
            },
            physical_empower_bonus: None,
            weapon_recharging_points: None,
        };

        assert_eq!(hero_damage_roll(input).damage, 0);
    }
}
