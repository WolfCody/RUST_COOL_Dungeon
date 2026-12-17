// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Generator.java (Pixel Dungeon / Shattered Pixel Dungeon).
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham
//! Seeded and active-stream loot decks. The adapter owns legacy class IDs and
//! save fields, while Rust selects, refills and consumes the actual deck.

use crate::rng::{scramble_seed, weighted_index, JavaRandom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refill {
    None,
    First,
    Second,
}

pub struct Deck<'a> {
    pub current: &'a [f32],
    pub first: Option<&'a [f32]>,
    pub second: Option<&'a [f32]>,
    pub using_second: bool,
    pub refill: bool,
    pub consume: bool,
    /// Artifacts never refill and may legitimately run out.
    pub allow_empty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draw {
    pub index: Option<usize>,
    pub refill: Refill,
    pub remaining: f32,
}

/// Legacy category streams push an MX3-scrambled seed and discard one nextLong
/// per prior drop. Each nextLong consumes exactly two LCG transitions. Skip
/// the replay in logarithmic time, including very late loaded campaigns.
pub fn seeded_stream(seed: i64, dropped: i32) -> JavaRandom {
    JavaRandom::after_draws(scramble_seed(seed), u64::from(dropped.max(0) as u32) * 2)
}

/// On rejection the caller retains its Java deck and RNG. A successful refill
/// replaces the old array, not its contents, preserving public array aliases.
pub fn draw(deck: Deck<'_>, rng: &mut JavaRandom) -> Option<Draw> {
    let n = deck.current.len();
    let valid = |weights: &[f32]| {
        weights.len() == n
            && weights.iter().all(|x| x.is_finite())
            && weights
                .iter()
                .fold(0.0_f32, |sum, &w| sum + w.max(0.0))
                .is_finite()
    };
    if n == 0
        || !valid(deck.current)
        || deck.first.is_some_and(|w| !valid(w))
        || deck.second.is_some_and(|w| !valid(w))
        || (deck.second.is_some() && deck.first.is_none())
    {
        return None;
    }
    let mut next = rng.clone();
    let mut weights = deck.current;
    let mut refill = Refill::None;
    let mut index = weighted_index(weights, |sum| next.next_f32() * sum);
    if index.is_none() && deck.refill {
        if deck.using_second || deck.second.is_none() {
            weights = deck.first?;
            refill = Refill::First;
        } else {
            weights = deck.second?;
            refill = Refill::Second;
        }
        index = weighted_index(weights, |sum| next.next_f32() * sum);
    }
    let result = match index {
        Some(i) => Some(Draw {
            index,
            refill,
            remaining: if deck.consume {
                weights[i] - 1.0
            } else {
                weights[i]
            },
        }),
        None if deck.allow_empty => Some(Draw {
            index: None,
            refill,
            remaining: 0.0,
        }),
        None => None,
    };
    if result.is_some() {
        *rng = next;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_skip_matches_replaying_the_old_long_draws() {
        for seed in [0, 1, -1, 42, i64::MAX, i64::MIN] {
            for drops in [0, 1, 2, 17, 999, 20_000] {
                let mut old = JavaRandom::new(scramble_seed(seed));
                for _ in 0..drops {
                    old.next_i64();
                }
                let mut fast = seeded_stream(seed, drops);
                assert_eq!(old.next_f32().to_bits(), fast.next_f32().to_bits());
                assert_eq!(old.next_i64(), fast.next_i64());
            }
        }
    }

    #[test]
    fn malformed_or_empty_refill_is_transactional() {
        let mut rng = seeded_stream(7, i32::MAX);
        let expected = rng.clone();
        for weights in [&[f32::NAN, 1.0][..], &[f32::MAX, f32::MAX], &[0.0, 0.0]] {
            assert!(draw(
                Deck {
                    current: weights,
                    first: Some(&[0.0, 0.0]),
                    second: None,
                    using_second: false,
                    refill: true,
                    consume: true,
                    allow_empty: false,
                },
                &mut rng,
            )
            .is_none());
            assert_eq!(rng, expected);
        }
        assert_eq!(seeded_stream(7, -1), seeded_stream(7, 0));
    }

    #[test]
    fn alternate_deck_refills_consume_one_draw_and_artifacts_never_refill() {
        let mut rng = seeded_stream(91, 12);
        let mut expected = rng.clone();
        expected.next_f32();
        let result = draw(
            Deck {
                current: &[0.0, 0.0],
                first: Some(&[3.0, 0.0]),
                second: Some(&[0.0, 2.0]),
                using_second: false,
                refill: true,
                consume: true,
                allow_empty: false,
            },
            &mut rng,
        )
        .unwrap();
        assert_eq!(
            result,
            Draw {
                index: Some(1),
                refill: Refill::Second,
                remaining: 1.0
            }
        );
        assert_eq!(rng, expected);
        let empty = draw(
            Deck {
                current: &[0.0, 0.0],
                first: Some(&[1.0, 1.0]),
                second: None,
                using_second: false,
                refill: false,
                consume: true,
                allow_empty: true,
            },
            &mut rng,
        )
        .unwrap();
        assert_eq!(empty.index, None);
        assert_eq!(rng, expected);
    }
}
