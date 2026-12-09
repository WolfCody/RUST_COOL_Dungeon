// SPDX-License-Identifier: GPL-3.0-or-later
//
// Stench-gas gameplay decision adapted from Shattered Pixel Dungeon.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent StenchGas cell decisions.
//!
//! Character lookup, buff attachment, quest-score storage, mob enumeration,
//! particles and localization remain application-adapter responsibilities.

/// Paralysis duration requested by one active StenchGas cell.
pub const STENCH_GAS_PARALYSIS_DURATION: f32 = 2.0;

/// Inputs resolved by the application adapter for one occupied gas cell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StenchGasCellInput {
    /// Current gas volume at the character's cell.
    pub volume: i32,
    /// Whether the character is immune to StenchGas.
    pub immune: bool,
    /// Whether the affected character is the hero.
    pub is_hero: bool,
    /// Whether the hero already has Paralysis before this cell is processed.
    pub already_paralysed: bool,
    /// Whether a Fetid Rat is currently present in the level.
    pub fetid_rat_present: bool,
}

/// Side effects requested by one occupied StenchGas cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StenchGasCellOutcome {
    /// Duration to add to Paralysis, or None when no effect applies.
    pub paralysis_duration: Option<f32>,
    /// Whether the adapter should apply the legacy -100 quest-score change.
    pub apply_quest_score_penalty: bool,
}

/// Android adapter bit indicating that the legacy paralysis buff must be extended.
pub const STENCH_GAS_EFFECT_PARALYSIS: u8 = 1 << 0;
/// Android adapter bit indicating the one-time hero quest-score penalty.
pub const STENCH_GAS_EFFECT_QUEST_SCORE_PENALTY: u8 = 1 << 1;

impl StenchGasCellOutcome {
    /// Pack the requested application-side changes into the stable JNI bitmask.
    pub fn effect_flags(&self) -> u8 {
        let mut flags = 0;

        if self.paralysis_duration.is_some() {
            flags |= STENCH_GAS_EFFECT_PARALYSIS;
        }
        if self.apply_quest_score_penalty {
            flags |= STENCH_GAS_EFFECT_QUEST_SCORE_PENALTY;
        }

        flags
    }
}

/// Evaluate the legacy StenchGas character-side rules.
///
/// The quest penalty is hero-only and is requested only when the hero was not
/// already paralysed and a Fetid Rat exists. Gas immunity and empty cells
/// suppress both the paralysis and the quest-score side effect.
pub fn stench_gas_cell_effect(input: StenchGasCellInput) -> StenchGasCellOutcome {
    if input.volume <= 0 || input.immune {
        return StenchGasCellOutcome {
            paralysis_duration: None,
            apply_quest_score_penalty: false,
        };
    }

    StenchGasCellOutcome {
        paralysis_duration: Some(STENCH_GAS_PARALYSIS_DURATION),
        apply_quest_score_penalty: input.is_hero
            && !input.already_paralysed
            && input.fetid_rat_present,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_hero_cell() -> StenchGasCellInput {
        StenchGasCellInput {
            volume: 1,
            immune: false,
            is_hero: true,
            already_paralysed: false,
            fetid_rat_present: true,
        }
    }

    #[test]
    fn active_hero_cell_requests_paralysis_and_quest_penalty() {
        assert_eq!(
            stench_gas_cell_effect(active_hero_cell()),
            StenchGasCellOutcome {
                paralysis_duration: Some(2.0),
                apply_quest_score_penalty: true,
            }
        );
    }

    #[test]
    fn quest_penalty_requires_a_hero_without_existing_paralysis_and_a_rat() {
        let mut input = active_hero_cell();
        input.already_paralysed = true;
        assert!(!stench_gas_cell_effect(input).apply_quest_score_penalty);

        input.already_paralysed = false;
        input.fetid_rat_present = false;
        assert!(!stench_gas_cell_effect(input).apply_quest_score_penalty);

        input.is_hero = false;
        input.fetid_rat_present = true;
        assert!(!stench_gas_cell_effect(input).apply_quest_score_penalty);
    }

    #[test]
    fn effect_flags_preserve_paralysis_and_quest_decisions_for_android() {
        let hero = stench_gas_cell_effect(active_hero_cell());
        assert_eq!(
            hero.effect_flags(),
            STENCH_GAS_EFFECT_PARALYSIS | STENCH_GAS_EFFECT_QUEST_SCORE_PENALTY
        );

        let mut input = active_hero_cell();
        input.is_hero = false;
        assert_eq!(
            stench_gas_cell_effect(input).effect_flags(),
            STENCH_GAS_EFFECT_PARALYSIS
        );

        input.is_hero = true;
        input.immune = true;
        assert_eq!(stench_gas_cell_effect(input).effect_flags(), 0);
    }

    #[test]
    fn immune_or_inactive_cells_do_not_apply_any_effect() {
        let mut input = active_hero_cell();
        input.immune = true;
        assert_eq!(
            stench_gas_cell_effect(input),
            StenchGasCellOutcome {
                paralysis_duration: None,
                apply_quest_score_penalty: false,
            }
        );

        input.immune = false;
        input.volume = 0;
        assert_eq!(
            stench_gas_cell_effect(input),
            StenchGasCellOutcome {
                paralysis_duration: None,
                apply_quest_score_penalty: false,
            }
        );

        input.volume = -1;
        assert_eq!(stench_gas_cell_effect(input).paralysis_duration, None);
    }
}
