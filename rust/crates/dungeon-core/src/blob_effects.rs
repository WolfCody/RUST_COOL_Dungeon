// SPDX-License-Identifier: GPL-3.0-or-later
//
// Elemental blob cell rules adapted from Shattered Pixel Dungeon:
// Fire.java, Freezing.java, ToxicGas.java, and ParalyticGas.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic per-cell rules shared by elemental dungeon blobs.
//!
//! This module contains simulation decisions only. Character lookup, buffs,
//! terrain mutation, particles, audio, badges, and actor scheduling remain
//! application-adapter responsibilities. All positions are logical grid cells.

/// Inputs needed to evaluate one fire cell for a single blob tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FireCellInput {
    /// Current fire volume at this cell.
    pub fire: i32,
    /// Current freezing volume at this cell.
    pub freezing: i32,
    /// Whether this tile can be destroyed by fire or ignited.
    pub flammable: bool,
    /// Fire volume in north, west, east, and south neighbour cells.
    pub orthogonal_fire: [i32; 4],
}

/// Result of applying the legacy Fire.evolve cell rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FireCellOutcome {
    /// Value written to the next fire buffer.
    pub next_fire: i32,
    /// Whether an overlapping freezing cell must also be cleared.
    pub clear_freezing: bool,
    /// Whether the cell's occupants, heap, and plant receive burn effects.
    pub apply_burning: bool,
    /// Whether flammable terrain is destroyed after the fire expires.
    pub destroy_terrain: bool,
    /// Whether a new fire volume was ignited from an orthogonal neighbour.
    pub spread: bool,
}

/// Evaluates one cell using the legacy fire/freezing precedence.
///
/// Existing fire is processed before checking spread. Fire and freezing
/// extinguish one another only when both fields are present in the same cell.
/// A new fire is seeded at volume four and receives burning effects immediately.
pub fn evolve_fire_cell(input: FireCellInput) -> FireCellOutcome {
    if input.fire > 0 {
        if input.freezing > 0 {
            return FireCellOutcome {
                next_fire: 0,
                clear_freezing: true,
                apply_burning: false,
                destroy_terrain: false,
                spread: false,
            };
        }

        let next_fire = input.fire - 1;
        return FireCellOutcome {
            next_fire,
            clear_freezing: false,
            apply_burning: true,
            destroy_terrain: next_fire <= 0 && input.flammable,
            spread: false,
        };
    }

    let frozen = input.freezing > 0;
    let adjacent_fire = input.orthogonal_fire.iter().any(|volume| *volume > 0);
    if !frozen && input.flammable && adjacent_fire {
        FireCellOutcome {
            next_fire: 4,
            clear_freezing: false,
            apply_burning: true,
            destroy_terrain: false,
            spread: true,
        }
    } else {
        FireCellOutcome {
            next_fire: 0,
            clear_freezing: false,
            apply_burning: false,
            destroy_terrain: false,
            spread: false,
        }
    }
}

/// Result of applying the legacy Freezing.evolve cell rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FreezingCellOutcome {
    /// Value written to the next freezing buffer.
    pub next_freezing: i32,
    /// Whether the overlapping fire cell must also be cleared.
    pub clear_fire: bool,
    /// Whether the cell's character and heap receive freezing effects.
    pub apply_freezing: bool,
}

/// Evaluates one freezing cell. Existing fire takes precedence over decay.
pub fn evolve_freezing_cell(freezing: i32, fire: i32) -> FreezingCellOutcome {
    if freezing > 0 && fire > 0 {
        FreezingCellOutcome {
            next_freezing: 0,
            clear_fire: true,
            apply_freezing: false,
        }
    } else if freezing > 0 {
        FreezingCellOutcome {
            next_freezing: freezing - 1,
            clear_fire: false,
            apply_freezing: true,
        }
    } else {
        FreezingCellOutcome {
            next_freezing: 0,
            clear_fire: false,
            apply_freezing: false,
        }
    }
}

/// Inputs for the character-side chill/frost decision made by Freezing.freeze.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreezingCharacterInput {
    /// Whether the character already has Frost.
    pub already_frosted: bool,
    /// Whether the character already has Chill.
    pub already_chilled: bool,
    /// Current Chill cooldown, when Chill exists.
    pub chill_cooldown: f32,
    /// Character resistance multiplier for Chill.
    pub chill_resistance: f32,
    /// Whether the cell contains water.
    pub in_water: bool,
    /// Whether the character is immune to Frost.
    pub frost_immune: bool,
}

/// Character-side durations requested by one Freezing.freeze call.
///
/// None means that the adapter must not attach or prolong that effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreezingCharacterOutcome {
    /// Duration to add to Frost (existing Frost gets two game-time units).
    pub frost_duration: Option<f32>,
    /// Duration to add to Chill.
    pub chill_duration: Option<f32>,
}

/// Evaluates the legacy Freezing.freeze character rules without applying buffs.
///
/// Water increases the initial Chill addition from three to five. Existing
/// Chill is capped at the ten-unit Chill duration after resistance is
/// accounted for. Reaching that cap can trigger Frost unless Frost-immune.
pub fn freezing_character_effect(input: FreezingCharacterInput) -> FreezingCharacterOutcome {
    if input.already_frosted {
        return FreezingCharacterOutcome {
            frost_duration: Some(2.0),
            chill_duration: None,
        };
    }

    let mut chill_to_add: f32 = if input.in_water { 5.0 } else { 3.0 };
    if input.already_chilled {
        let chill_to_cap = (10.0 - input.chill_cooldown) / input.chill_resistance;
        // Java Math.min propagates NaN, while Rust f32::min ignores one NaN
        // operand. Preserve the original Buff cooldown arithmetic exactly.
        chill_to_add = if chill_to_cap.is_nan() {
            f32::NAN
        } else {
            chill_to_add.min(chill_to_cap)
        };
    }

    let applies_chill = chill_to_add > 0.0;
    let chill_duration = applies_chill.then_some(chill_to_add);
    // Java checks Chill.cooldown() after Buff.affect has spent the resistance-
    // scaled duration, not against the pre-effect cooldown supplied by caller.
    let cooldown_after_chill = if input.already_chilled && applies_chill {
        input.chill_cooldown + chill_to_add * input.chill_resistance
    } else {
        input.chill_cooldown
    };
    let frost_duration =
        if input.already_chilled && cooldown_after_chill >= 10.0 && !input.frost_immune {
            Some(10.0)
        } else {
            None
        };

    FreezingCharacterOutcome {
        frost_duration,
        chill_duration,
    }
}

/// Returns whether a positive-volume gas cell affects a non-immune character.
///
/// ToxicGas and ParalyticGas both use this exact volume/immune gate before
/// applying their distinct character-side effects.
pub const fn gas_affects_character(volume: i32, immune: bool) -> bool {
    volume > 0 && !immune
}

/// Computes ToxicGas damage from the legacy scaling-depth formula.
///
/// Java integer division truncates toward zero; Rust signed integer division
/// has the same behavior. Wrapping addition preserves Java int overflow.
pub fn toxic_gas_damage(scaling_depth: i32) -> i32 {
    1_i32.wrapping_add(scaling_depth / 5)
}

/// Duration applied by ParalyticGas.prolong, in legacy game-time units.
pub const PARALYSIS_GAS_DURATION: f32 = 10.0;

/// Returns the damage applied by ToxicGas at an active cell.
///
/// The Java caller first checks positive cell volume and class immunity,
/// then applies the depth-scaled damage. Returning None preserves that gate
/// for adapters without performing character lookup here.
pub fn toxic_gas_damage_at_cell(volume: i32, immune: bool, scaling_depth: i32) -> Option<i32> {
    if gas_affects_character(volume, immune) {
        Some(toxic_gas_damage(scaling_depth))
    } else {
        None
    }
}

/// Returns the paralysis duration applied by ParalyticGas at an active cell.
///
/// ParalyticGas uses the same positive-volume/immunity gate as ToxicGas and
/// prolongs the effect by Paralysis.DURATION (10 game-time units).
pub fn paralytic_gas_duration_at_cell(volume: i32, immune: bool) -> Option<f32> {
    if gas_affects_character(volume, immune) {
        Some(PARALYSIS_GAS_DURATION)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_fire_decays_and_burns_before_terrain_destruction() {
        let outcome = evolve_fire_cell(FireCellInput {
            fire: 1,
            freezing: 0,
            flammable: true,
            orthogonal_fire: [0; 4],
        });

        assert_eq!(outcome.next_fire, 0);
        assert!(outcome.apply_burning);
        assert!(outcome.destroy_terrain);
        assert!(!outcome.spread);
    }

    #[test]
    fn active_fire_on_nonflammable_terrain_expires_without_destruction() {
        let outcome = evolve_fire_cell(FireCellInput {
            fire: 1,
            freezing: 0,
            flammable: false,
            orthogonal_fire: [0; 4],
        });

        assert_eq!(outcome.next_fire, 0);
        assert!(outcome.apply_burning);
        assert!(!outcome.destroy_terrain);
    }

    #[test]
    fn fire_and_freezing_extinguish_each_other_before_burning() {
        let fire = evolve_fire_cell(FireCellInput {
            fire: 3,
            freezing: 2,
            flammable: true,
            orthogonal_fire: [9; 4],
        });
        let freezing = evolve_freezing_cell(2, 3);

        assert_eq!(fire.next_fire, 0);
        assert!(fire.clear_freezing);
        assert!(!fire.apply_burning);
        assert_eq!(freezing.next_freezing, 0);
        assert!(freezing.clear_fire);
        assert!(!freezing.apply_freezing);
    }

    #[test]
    fn fire_spreads_only_to_flammable_unfrozen_cells() {
        let spread = evolve_fire_cell(FireCellInput {
            fire: 0,
            freezing: 0,
            flammable: true,
            orthogonal_fire: [0, 5, 0, 0],
        });
        let blocked = evolve_fire_cell(FireCellInput {
            fire: 0,
            freezing: 1,
            flammable: true,
            orthogonal_fire: [5, 0, 0, 0],
        });
        let nonflammable = evolve_fire_cell(FireCellInput {
            fire: 0,
            freezing: 0,
            flammable: false,
            orthogonal_fire: [5, 0, 0, 0],
        });

        assert_eq!(spread.next_fire, 4);
        assert!(spread.spread);
        assert!(spread.apply_burning);
        assert_eq!(blocked.next_fire, 0);
        assert_eq!(nonflammable.next_fire, 0);
    }

    #[test]
    fn freezing_decays_and_applies_effects_only_to_active_cells() {
        assert_eq!(
            evolve_freezing_cell(3, 0),
            FreezingCellOutcome {
                next_freezing: 2,
                clear_fire: false,
                apply_freezing: true,
            }
        );
        assert_eq!(
            evolve_freezing_cell(0, 0),
            FreezingCellOutcome {
                next_freezing: 0,
                clear_fire: false,
                apply_freezing: false,
            }
        );
    }

    #[test]
    fn freezing_adds_water_bonus_and_respects_existing_frost() {
        let dry = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: false,
            chill_cooldown: 0.0,
            chill_resistance: 1.0,
            in_water: false,
            frost_immune: false,
        });
        let wet = freezing_character_effect(FreezingCharacterInput {
            in_water: true,
            ..FreezingCharacterInput {
                already_frosted: false,
                already_chilled: false,
                chill_cooldown: 0.0,
                chill_resistance: 1.0,
                in_water: false,
                frost_immune: false,
            }
        });
        let frosted = freezing_character_effect(FreezingCharacterInput {
            already_frosted: true,
            ..FreezingCharacterInput {
                already_frosted: false,
                already_chilled: false,
                chill_cooldown: 0.0,
                chill_resistance: 1.0,
                in_water: false,
                frost_immune: false,
            }
        });

        assert_eq!(dry.chill_duration, Some(3.0));
        assert_eq!(wet.chill_duration, Some(5.0));
        assert_eq!(frosted.frost_duration, Some(2.0));
        assert_eq!(frosted.chill_duration, None);
    }

    #[test]
    fn freezing_caps_existing_chill_and_triggers_frost_at_threshold() {
        let capped = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: 8.0,
            chill_resistance: 1.0,
            in_water: true,
            frost_immune: false,
        });
        let frost = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: 10.0,
            chill_resistance: 1.0,
            in_water: false,
            frost_immune: false,
        });
        let immune = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: 10.0,
            chill_resistance: 1.0,
            in_water: false,
            frost_immune: true,
        });

        assert_eq!(capped.chill_duration, Some(2.0));
        assert_eq!(capped.frost_duration, Some(10.0));
        assert_eq!(frost.chill_duration, None);
        assert_eq!(frost.frost_duration, Some(10.0));
        assert_eq!(immune.frost_duration, None);
    }

    #[test]
    fn freezing_matches_java_nan_min_and_post_effect_frost_threshold() {
        let nan_cap = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: 10.0,
            chill_resistance: 0.0,
            in_water: false,
            frost_immune: false,
        });
        assert_eq!(nan_cap.chill_duration, None);
        assert_eq!(nan_cap.frost_duration, Some(10.0));

        let nan_cooldown = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: f32::NAN,
            chill_resistance: 1.0,
            in_water: false,
            frost_immune: false,
        });
        assert_eq!(nan_cooldown.chill_duration, None);
        assert_eq!(nan_cooldown.frost_duration, None);
    }

    #[test]
    fn zero_resistance_does_not_advance_chill_cooldown() {
        let outcome = freezing_character_effect(FreezingCharacterInput {
            already_frosted: false,
            already_chilled: true,
            chill_cooldown: 9.5,
            chill_resistance: 0.0,
            in_water: false,
            frost_immune: false,
        });

        assert_eq!(outcome.chill_duration, Some(3.0));
        assert_eq!(outcome.frost_duration, None);
    }

    #[test]
    fn toxic_gas_applies_depth_scaled_damage_only_to_active_nonimmune_cells() {
        assert_eq!(toxic_gas_damage_at_cell(3, false, 14), Some(3));
        assert_eq!(toxic_gas_damage_at_cell(0, false, 14), None);
        assert_eq!(toxic_gas_damage_at_cell(-1, false, 14), None);
        assert_eq!(toxic_gas_damage_at_cell(3, true, 14), None);
    }

    #[test]
    fn paralytic_gas_uses_legacy_duration_and_immunity_gate() {
        assert_eq!(paralytic_gas_duration_at_cell(1, false), Some(10.0));
        assert_eq!(paralytic_gas_duration_at_cell(0, false), None);
        assert_eq!(paralytic_gas_duration_at_cell(1, true), None);
    }

    #[test]
    fn gas_effect_gate_requires_positive_volume_and_no_immunity() {
        assert!(gas_affects_character(1, false));
        assert!(!gas_affects_character(0, false));
        assert!(!gas_affects_character(-1, false));
        assert!(!gas_affects_character(10, true));
    }

    #[test]
    fn toxic_gas_damage_matches_integer_scaling_depth_steps() {
        assert_eq!(toxic_gas_damage(0), 1);
        assert_eq!(toxic_gas_damage(4), 1);
        assert_eq!(toxic_gas_damage(5), 2);
        assert_eq!(toxic_gas_damage(14), 3);
        assert_eq!(toxic_gas_damage(15), 4);
    }
}
