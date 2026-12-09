// SPDX-License-Identifier: GPL-3.0-or-later
//
// Deterministic hit-roll logic adapted from Shattered Pixel Dungeon Char.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Pure accuracy-versus-evasion roll from the character combat system.
//!
//! Buff lookup, actor relationships, challenge state, hero interruption and
//! floating combat text remain in the Java/application adapter. The adapter
//! supplies ordered multipliers; this module preserves the random-roll order,
//! infinite-stat precedence and comparison used by Char.hit.

use crate::rng::RandomStack;

/// The legacy sentinel for guaranteed accuracy.
pub const INFINITE_ACCURACY: f32 = 1_000_000.0;
/// The legacy sentinel for guaranteed evasion.
pub const INFINITE_EVASION: f32 = 1_000_000.0;

/// Inputs to the core Java Char.hit calculation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitParameters {
    pub attack_skill: f32,
    pub defense_skill: f32,
    /// Final accMulti applied after attacker-side modifiers.
    pub accuracy_multiplier: f32,
    /// True only when invisibility permits a surprise attack.
    pub surprise_attack: bool,
    /// Monk Focus behaves as infinite evasion.
    pub defender_focus: bool,
}

/// Result of an accuracy-versus-evasion check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitOutcome {
    /// Accuracy stat reached the legacy infinite threshold.
    GuaranteedHit,
    /// Defender evasion wins even if the attacker also has infinite accuracy.
    GuaranteedMiss,
    /// Both finite rolls were made; equality counts as a hit.
    Rolled {
        accuracy_roll: f32,
        evasion_roll: f32,
        hit: bool,
    },
}

impl HitOutcome {
    pub const fn hit(self) -> bool {
        match self {
            Self::GuaranteedHit => true,
            Self::GuaranteedMiss => false,
            Self::Rolled { hit, .. } => hit,
        }
    }
}

/// Resolve a character hit check using the legacy random-consumption order.
///
/// attacker_multipliers must be supplied in this order:
/// Bless, Hex, Daze, ChampionEnemy factors, AscensionChallenge stat modifier,
/// optional allied-hero talent Bless multiplier. accuracy_multiplier is then
/// applied last, matching Char.hit.
///
/// defender_multipliers must be supplied in this order:
/// Bless, Hex, Daze, ChampionEnemy factors, AscensionChallenge stat modifier,
/// optional allied-hero talent Bless multiplier, and finally the FerretTuft
/// evasion multiplier.
///
/// The function does not inspect buffs or the hero class. This keeps the Rust
/// core independent of the legacy object hierarchy while preserving the exact
/// order of floating-point multiplications.
pub fn resolve_hit(
    rng: &mut RandomStack,
    use_generator_stack: bool,
    parameters: HitParameters,
    attacker_multipliers: &[f32],
    defender_multipliers: &[f32],
) -> HitOutcome {
    let mut accuracy = parameters.attack_skill;
    let mut evasion = parameters.defense_skill;

    if parameters.surprise_attack {
        accuracy = INFINITE_ACCURACY;
    }
    if parameters.defender_focus {
        evasion = INFINITE_EVASION;
    }

    // Legacy Char.hit checks infinite evasion first. It therefore beats
    // invisible surprise attacks when both sentinel values are present.
    if evasion >= INFINITE_EVASION {
        return HitOutcome::GuaranteedMiss;
    }
    if accuracy >= INFINITE_ACCURACY {
        return HitOutcome::GuaranteedHit;
    }

    let mut accuracy_roll = rng.float_below(accuracy, use_generator_stack);
    for &multiplier in attacker_multipliers {
        accuracy_roll *= multiplier;
    }
    accuracy_roll *= parameters.accuracy_multiplier;

    let mut evasion_roll = rng.float_below(evasion, use_generator_stack);
    for &multiplier in defender_multipliers {
        evasion_roll *= multiplier;
    }

    HitOutcome::Rolled {
        accuracy_roll,
        evasion_roll,
        hit: accuracy_roll >= evasion_roll,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infinite_evasion_beats_invisible_surprise_attack() {
        let mut rng = RandomStack::new(0);
        let before = rng.clone();

        let outcome = resolve_hit(
            &mut rng,
            true,
            HitParameters {
                attack_skill: 10.0,
                defense_skill: 5.0,
                accuracy_multiplier: 2.0,
                surprise_attack: true,
                defender_focus: true,
            },
            &[1.25],
            &[0.5],
        );

        assert_eq!(outcome, HitOutcome::GuaranteedMiss);
        assert_eq!(rng, before, "infinite-stat checks must not consume RNG");
    }

    #[test]
    fn surprise_attack_guarantees_a_hit_without_consuming_rng() {
        let mut rng = RandomStack::new(123);
        let before = rng.clone();

        let outcome = resolve_hit(
            &mut rng,
            true,
            HitParameters {
                attack_skill: 1.0,
                defense_skill: INFINITE_EVASION - 1.0,
                accuracy_multiplier: 0.01,
                surprise_attack: true,
                defender_focus: false,
            },
            &[0.1, 0.2],
            &[9.0],
        );

        assert_eq!(outcome, HitOutcome::GuaranteedHit);
        assert_eq!(rng, before);
    }

    #[test]
    fn finite_rolls_match_legacy_random_order_and_multiplier_order() {
        let parameters = HitParameters {
            attack_skill: 80.0,
            defense_skill: 70.0,
            accuracy_multiplier: 1.5,
            surprise_attack: false,
            defender_focus: false,
        };
        let attacker_multipliers = [1.25, 0.8, 0.5, 1.1, 1.2];
        let defender_multipliers = [1.25, 0.8, 0.5, 0.9, 1.15, 1.04];

        let mut rng = RandomStack::new(0);
        let mut expected_rng = rng.clone();

        // Java Random.Float(max) is Random.Float() * max. Accuracy consumes
        // the first float and evasion consumes the second.
        let mut expected_accuracy = expected_rng.float(true) * parameters.attack_skill;
        for multiplier in attacker_multipliers {
            expected_accuracy *= multiplier;
        }
        expected_accuracy *= parameters.accuracy_multiplier;

        let mut expected_evasion = expected_rng.float(true) * parameters.defense_skill;
        for multiplier in defender_multipliers {
            expected_evasion *= multiplier;
        }

        let outcome = resolve_hit(
            &mut rng,
            true,
            parameters,
            &attacker_multipliers,
            &defender_multipliers,
        );

        assert_eq!(
            outcome,
            HitOutcome::Rolled {
                accuracy_roll: expected_accuracy,
                evasion_roll: expected_evasion,
                hit: expected_accuracy >= expected_evasion,
            }
        );
        assert_eq!(rng, expected_rng);
    }

    #[test]
    fn equality_counts_as_a_hit_and_zero_stats_are_deterministic() {
        let mut rng = RandomStack::new(7);
        let outcome = resolve_hit(
            &mut rng,
            true,
            HitParameters {
                attack_skill: 0.0,
                defense_skill: 0.0,
                accuracy_multiplier: 1.0,
                surprise_attack: false,
                defender_focus: false,
            },
            &[],
            &[],
        );

        assert_eq!(
            outcome,
            HitOutcome::Rolled {
                accuracy_roll: 0.0,
                evasion_roll: 0.0,
                hit: true,
            }
        );
    }

    #[test]
    fn base_rng_can_be_selected_without_consuming_the_generator_stack() {
        let mut rng = RandomStack::new(42);
        rng.push_generator(17);
        let mut expected_base = RandomStack::new(42);
        let mut expected_nested = RandomStack::new(42);
        expected_nested.push_generator(17);

        let outcome = resolve_hit(
            &mut rng,
            false,
            HitParameters {
                attack_skill: 60.0,
                defense_skill: 40.0,
                accuracy_multiplier: 1.0,
                surprise_attack: false,
                defender_focus: false,
            },
            &[],
            &[],
        );

        let expected_accuracy = expected_base.float(true) * 60.0;
        let expected_evasion = expected_base.float(true) * 40.0;
        assert_eq!(
            outcome,
            HitOutcome::Rolled {
                accuracy_roll: expected_accuracy,
                evasion_roll: expected_evasion,
                hit: expected_accuracy >= expected_evasion,
            }
        );

        // The active nested stream is untouched by use_generator_stack=false.
        assert_eq!(rng.active(), expected_nested.active());
    }
}
