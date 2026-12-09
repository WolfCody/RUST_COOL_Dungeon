// SPDX-License-Identifier: GPL-3.0-or-later
//
// Arithmetic ported from Shattered Pixel Dungeon Armor.java and Weapon.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Pure combat/equipment arithmetic shared by characters and item adapters.
//! Item classes, glyph/enchantment callbacks, inventory state, and UI remain
//! outside this module.

/// Armor augment variants from the original game.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArmorAugment {
    Evasion,
    Defense,
    #[default]
    None,
}

impl ArmorAugment {
    pub const fn factors(self) -> (f32, f32) {
        match self {
            Self::Evasion => (2.0, -1.0),
            Self::Defense => (-2.0, 1.0),
            Self::None => (0.0, 0.0),
        }
    }

    pub fn evasion_factor(self, level: i32) -> i32 {
        let (evasion, _) = self.factors();
        java_round_to_i32((2 + level) as f32 * evasion)
    }

    pub fn defense_factor(self, level: i32) -> i32 {
        let (_, defense) = self.factors();
        java_round_to_i32((2 + level) as f32 * defense)
    }
}

/// Weapon augment variants from the original game.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WeaponAugment {
    Speed,
    Damage,
    #[default]
    None,
}

impl WeaponAugment {
    pub const fn factors(self) -> (f32, f32) {
        match self {
            Self::Speed => (0.7, 2.0 / 3.0),
            Self::Damage => (1.5, 5.0 / 3.0),
            Self::None => (1.0, 1.0),
        }
    }

    /// Integer weapon damage uses Java Math.round(float) semantics.
    pub fn damage_factor_int(self, damage: i32) -> i32 {
        let (damage_factor, _) = self.factors();
        java_round_to_i32(damage as f32 * damage_factor)
    }

    pub fn damage_factor(self, damage: f32) -> f32 {
        let (damage_factor, _) = self.factors();
        damage * damage_factor
    }

    pub fn delay_factor(self, delay: f32) -> f32 {
        let (_, delay_factor) = self.factors();
        delay * delay_factor
    }
}

/// Match Java Math.round(float): floor(value + 0.5), with Java int bounds.
/// Rust's f32::round differs for negative half values.
pub fn java_round_to_i32(value: f32) -> i32 {
    if value.is_nan() {
        return 0;
    }
    (value + 0.5).floor() as i32
}

/// Strength required by Armor.STRReq(tier, level), including its optional
/// mastery-potion reduction.
pub fn armor_strength_requirement(
    tier: i32,
    level: i32,
    mastery_potion_bonus: bool,
) -> i32 {
    let base = 8_i64 + i64::from(java_round_to_i32(tier as f32 * 2.0));
    let mut requirement = base - i64::from(strength_level_reduction(level));
    if mastery_potion_bonus {
        requirement -= 2;
    }
    clamp_i64_to_i32(requirement)
}

/// Strength required by Weapon.STRReq(tier, level).
pub fn weapon_strength_requirement(tier: i32, level: i32) -> i32 {
    let requirement =
        8_i64 + 2_i64 * i64::from(tier) - i64::from(strength_level_reduction(level));
    clamp_i64_to_i32(requirement)
}

/// Maximum damage reduction provided by armor at the given level.
/// no_armor_challenge selects the original Challenge.NO_ARMOR formula.
pub fn armor_dr_max(
    tier: i32,
    level: i32,
    augment: ArmorAugment,
    no_armor_challenge: bool,
) -> i32 {
    let defense = i64::from(augment.defense_factor(level));
    let level = i64::from(level);
    let maximum = if no_armor_challenge {
        1_i64 + i64::from(tier) + level + defense
    } else {
        i64::from(tier) * (2 + level) + defense
    };

    let value = if no_armor_challenge || level <= maximum {
        maximum
    } else {
        ((level - maximum) + 1) / 2
    };
    clamp_i64_to_i32(value)
}

/// Minimum damage reduction provided by armor at the given level.
pub fn armor_dr_min(
    tier: i32,
    level: i32,
    augment: ArmorAugment,
    no_armor_challenge: bool,
) -> i32 {
    if no_armor_challenge {
        return 0;
    }

    let maximum = i64::from(armor_dr_max(tier, level, augment, false));
    let level = i64::from(level);
    clamp_i64_to_i32(if level >= maximum {
        level - maximum
    } else {
        level
    })
}

/// Apply the weapon accuracy penalty for strength encumbrance.
pub fn weapon_accuracy_with_encumbrance(
    base_accuracy: f32,
    strength_requirement: i32,
    strength: i32,
) -> f32 {
    let encumbrance = strength_requirement.saturating_sub(strength);
    if encumbrance > 0 {
        (f64::from(base_accuracy) / 1.5_f64.powi(encumbrance)) as f32
    } else {
        base_accuracy
    }
}

/// Apply the armor evasion penalty for strength encumbrance.
/// Glyph-specific overrides remain with the armor/glyph adapter.
pub fn armor_evasion_with_encumbrance(
    base_evasion: f32,
    strength_requirement: i32,
    strength: i32,
) -> f32 {
    let encumbrance = strength_requirement.saturating_sub(strength);
    if encumbrance > 0 {
        (f64::from(base_evasion) / 1.5_f64.powi(encumbrance)) as f32
    } else {
        base_evasion
    }
}

/// Apply the armor movement-speed penalty for strength encumbrance.
pub fn armor_speed_with_encumbrance(
    base_speed: f32,
    strength_requirement: i32,
    strength: i32,
) -> f32 {
    let encumbrance = strength_requirement.saturating_sub(strength);
    if encumbrance > 0 {
        (f64::from(base_speed) / 1.2_f64.powi(encumbrance)) as f32
    } else {
        base_speed
    }
}

fn strength_level_reduction(level: i32) -> i32 {
    let level = i64::from(level.max(0));
    let root = (8.0 * level as f64 + 1.0).sqrt();
    (((root - 1.0) as i64) / 2) as i32
}

fn clamp_i64_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_augment_factors_match_java_rounding() {
        assert_eq!(ArmorAugment::Evasion.evasion_factor(0), 4);
        assert_eq!(ArmorAugment::Evasion.defense_factor(0), -2);
        assert_eq!(ArmorAugment::Defense.evasion_factor(0), -4);
        assert_eq!(ArmorAugment::Defense.defense_factor(0), 2);
        assert_eq!(ArmorAugment::None.evasion_factor(20), 0);
        assert_eq!(ArmorAugment::None.defense_factor(20), 0);
    }

    #[test]
    fn weapon_augment_damage_and_delay_match_java_constants() {
        assert_eq!(WeaponAugment::Damage.damage_factor_int(10), 15);
        assert_eq!(WeaponAugment::Speed.damage_factor_int(10), 7);
        assert_eq!(WeaponAugment::None.damage_factor_int(10), 10);
        assert!((WeaponAugment::Speed.delay_factor(3.0) - 2.0).abs() < 0.0001);
        assert!((WeaponAugment::Damage.delay_factor(3.0) - 5.0).abs() < 0.0001);
        assert_eq!(WeaponAugment::None.delay_factor(3.0), 3.0);
    }

    #[test]
    fn java_round_handles_negative_half_values_like_math_round() {
        assert_eq!(java_round_to_i32(1.5), 2);
        assert_eq!(java_round_to_i32(-1.5), -1);
        assert_eq!(java_round_to_i32(-2.5), -2);
        assert_eq!(java_round_to_i32(f32::NAN), 0);
    }

    #[test]
    fn armor_and_weapon_strength_requirements_match_level_steps() {
        assert_eq!(armor_strength_requirement(3, 0, false), 14);
        assert_eq!(armor_strength_requirement(3, 1, false), 13);
        assert_eq!(armor_strength_requirement(3, 3, false), 12);
        assert_eq!(armor_strength_requirement(3, 3, true), 10);
        assert_eq!(weapon_strength_requirement(3, 0), 14);
        assert_eq!(weapon_strength_requirement(3, 3), 12);
        assert_eq!(weapon_strength_requirement(3, -10), 14);
    }

    #[test]
    fn armor_dr_range_matches_normal_and_no_armor_challenge_rules() {
        assert_eq!(armor_dr_max(2, 0, ArmorAugment::None, false), 4);
        assert_eq!(armor_dr_min(2, 0, ArmorAugment::None, false), 0);
        assert_eq!(armor_dr_max(2, 4, ArmorAugment::None, false), 12);
        assert_eq!(armor_dr_min(2, 4, ArmorAugment::None, false), 4);
        assert_eq!(armor_dr_max(1, 5, ArmorAugment::Evasion, false), 3);
        assert_eq!(armor_dr_min(1, 5, ArmorAugment::Evasion, false), 2);
        assert_eq!(armor_dr_max(2, 0, ArmorAugment::None, true), 3);
        assert_eq!(armor_dr_min(2, 0, ArmorAugment::None, true), 0);
    }

    #[test]
    fn encumbrance_factors_match_weapon_and_armor_formulas() {
        assert!((weapon_accuracy_with_encumbrance(1.5, 14, 12) - (1.5 / 2.25)).abs() < 0.0001);
        assert!((armor_evasion_with_encumbrance(9.0, 14, 12) - 4.0).abs() < 0.0001);
        assert!((armor_speed_with_encumbrance(1.0, 12, 10) - (1.0 / 1.44)).abs() < 0.0001);
        assert_eq!(weapon_accuracy_with_encumbrance(1.25, 10, 12), 1.25);
    }
}
