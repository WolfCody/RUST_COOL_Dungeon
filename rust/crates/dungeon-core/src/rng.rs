// SPDX-License-Identifier: GPL-3.0-or-later
//
// Adapted from Pixel Dungeon Random.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham
//
// The MX3 seed mixer was written by Jon Maiga and released under CC0.

//! Java-compatible deterministic random number generation.
//!
//! The primitive generator reproduces the 48-bit linear-congruential
//! algorithm used by `java.util.Random`. The stack deliberately requires an
//! explicit root seed: platform entropy belongs in the application adapter,
//! not in this platform-independent gameplay crate.
//!
//! Seeded child generators use the MX3 seed mixer from the legacy Java
//! wrapper before initializing `java.util.Random`. The API is instance-based
//! and requires `&mut self`, avoiding a hidden process-global RNG and making
//! deterministic tests and save/replay boundaries possible.

const JAVA_MULTIPLIER: u64 = 0x5DEECE66D;
const JAVA_ADDEND: u64 = 0xB;
const JAVA_MASK: u64 = (1_u64 << 48) - 1;
const FLOAT_DENOMINATOR: f32 = 16_777_216.0;
const MX3_MULTIPLIER: u64 = 0xBEA225F9EB34556D;

/// Failures from explicit generator-stack operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RandomError {
    /// The base generator is permanent and cannot be popped.
    CannotPopBaseGenerator,
    /// A bounded 64-bit random value requires a positive upper bound.
    NonPositiveLongBound,
}

impl core::fmt::Display for RandomError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::CannotPopBaseGenerator => {
                f.write_str("cannot pop the base random number generator")
            }
            Self::NonPositiveLongBound => {
                f.write_str("the upper bound for a random long must be positive")
            }
        }
    }
}

impl std::error::Error for RandomError {}

/// The 48-bit linear-congruential generator used by `java.util.Random`.
///
/// Seed initialization and all primitive outputs match the Java algorithm.
/// This type is useful when Rust code must reproduce an existing Java random
/// stream exactly, including bounded-integer rejection sampling.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    /// Initialize from a signed Java `long` seed.
    pub fn new(seed: i64) -> Self {
        Self {
            seed: ((seed as u64) ^ JAVA_MULTIPLIER) & JAVA_MASK,
        }
    }

    /// Resume after Java consumed a known number of calls to Random.next(bits).
    /// Square the affine transition modulo 2^48 to skip even long streams in O(log n).
    pub fn after_draws(seed: i64, mut draws: u64) -> Self {
        let mut rng = Self::new(seed);
        let (mut multiplier, mut increment) = (JAVA_MULTIPLIER, JAVA_ADDEND);
        while draws != 0 {
            if draws & 1 != 0 {
                rng.seed = rng.seed.wrapping_mul(multiplier).wrapping_add(increment) & JAVA_MASK;
            }
            increment = increment.wrapping_mul(multiplier + 1) & JAVA_MASK;
            multiplier = multiplier.wrapping_mul(multiplier) & JAVA_MASK;
            draws >>= 1;
        }
        rng
    }

    /// A nonnegative argument to java.util.Random.setSeed that resumes this exact stream.
    pub const fn resume_seed(&self) -> i64 {
        (self.seed ^ JAVA_MULTIPLIER) as i64
    }

    /// Advance the LCG and return the requested most-significant bits.
    ///
    /// This is the same state transition as `java.util.Random.next(bits)`.
    fn next_bits(&mut self, bits: u32) -> u32 {
        debug_assert!((1..=32).contains(&bits));
        self.seed = self
            .seed
            .wrapping_mul(JAVA_MULTIPLIER)
            .wrapping_add(JAVA_ADDEND)
            & JAVA_MASK;
        (self.seed >> (48 - bits)) as u32
    }

    /// Return a uniformly distributed signed 32-bit value.
    pub fn next_i32(&mut self) -> i32 {
        self.next_bits(32) as i32
    }

    /// Return a uniformly distributed integer in `[0, bound)`.
    ///
    /// The legacy Random wrapper returns zero for non-positive bounds instead
    /// of forwarding them to Java's throwing `nextInt(bound)` method.
    pub fn next_i32_bound(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }

        // java.util.Random uses a multiply-high fast path for powers of two.
        if (bound & -bound) == bound {
            return (((i64::from(bound)) * i64::from(self.next_bits(31))) >> 31) as i32;
        }

        // Rejection sampling avoids modulo bias. The wrapping arithmetic is
        // intentional: Java evaluates this overflow check as a signed int.
        loop {
            let bits = self.next_bits(31) as i32;
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    /// Return a uniformly distributed signed 64-bit value.
    ///
    /// The low 32-bit word is sign-extended before addition, matching the
    /// expression used by `java.util.Random.nextLong()`.
    pub fn next_i64(&mut self) -> i64 {
        let high = self.next_bits(32) as i32 as i64;
        let low = self.next_bits(32) as i32 as i64;
        (high << 32).wrapping_add(low)
    }

    /// Return a uniformly distributed `f32` in the half-open interval [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        self.next_bits(24) as f32 / FLOAT_DENOMINATOR
    }

    /// Return a uniformly distributed boolean.
    pub fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    /// Expose the internal 48-bit state for deterministic save/replay systems.
    ///
    /// The returned value is the LCG state, not the original constructor seed.
    pub const fn state(&self) -> u64 {
        self.seed
    }

    /// Restore a generator from a previously captured 48-bit LCG state.
    ///
    /// Values outside the Java 48-bit state range are masked, as Java masks
    /// every transition.
    pub const fn from_state(state: u64) -> Self {
        Self {
            seed: state & JAVA_MASK,
        }
    }
}

/// Reproduce the MX3 seed scrambling used by the original Java wrapper.
///
/// All multiplication is modulo 2^64 and all right shifts are logical, which
/// matches Java's unsigned `>>>` and signed-long overflow behavior.
pub fn scramble_seed(seed: i64) -> i64 {
    let mut value = seed as u64;
    value ^= value >> 32;
    value = value.wrapping_mul(MX3_MULTIPLIER);
    value ^= value >> 29;
    value = value.wrapping_mul(MX3_MULTIPLIER);
    value ^= value >> 32;
    value = value.wrapping_mul(MX3_MULTIPLIER);
    value ^= value >> 29;
    value as i64
}

/// Instance-based equivalent of the legacy stack of Java random generators.
///
/// The first entry is the permanent base generator. Seeded generators are
/// pushed and popped in LIFO order. The top generator is used by default;
/// callers can explicitly request the base generator for effects that should
/// not consume the current gameplay stream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RandomStack {
    generators: Vec<JavaRandom>,
}

impl RandomStack {
    /// Create a stack with a deterministic base generator.
    ///
    /// The legacy Java implementation seeded its base generator from system
    /// entropy. The Rust core intentionally requires the caller to supply
    /// that seed so the adapter can own entropy and replay policy.
    pub fn new(base_seed: i64) -> Self {
        Self {
            generators: vec![JavaRandom::new(base_seed)],
        }
    }

    /// Discard all nested generators and reset the permanent base stream.
    pub fn reset_generators(&mut self, base_seed: i64) {
        self.generators.clear();
        self.generators.push(JavaRandom::new(base_seed));
    }

    /// Push a child generator seeded through the legacy MX3 mixer.
    pub fn push_generator(&mut self, seed: i64) {
        self.generators.push(JavaRandom::new(scramble_seed(seed)));
    }

    /// Remove the top generator, refusing to remove the permanent base.
    pub fn pop_generator(&mut self) -> Result<(), RandomError> {
        if self.generators.len() == 1 {
            return Err(RandomError::CannotPopBaseGenerator);
        }
        self.generators.truncate(self.generators.len() - 1);
        Ok(())
    }

    /// Number of active generators, including the permanent base.
    pub fn generator_count(&self) -> usize {
        self.generators.len()
    }

    /// Return the active top generator.
    pub fn active(&self) -> &JavaRandom {
        self.generators
            .last()
            .expect("RandomStack always contains a base generator")
    }

    /// Borrow the top or base generator mutably, following the Java flag.
    fn selected_mut(&mut self, use_generator_stack: bool) -> &mut JavaRandom {
        if use_generator_stack {
            self.generators
                .last_mut()
                .expect("RandomStack always contains a base generator")
        } else {
            self.generators
                .first_mut()
                .expect("RandomStack always contains a base generator")
        }
    }

    /// Return a random signed integer from the selected stream.
    pub fn int(&mut self, use_generator_stack: bool) -> i32 {
        self.selected_mut(use_generator_stack).next_i32()
    }

    /// Return a random integer in [0, max), or zero when max is non-positive.
    pub fn int_below(&mut self, max: i32, use_generator_stack: bool) -> i32 {
        self.selected_mut(use_generator_stack).next_i32_bound(max)
    }

    /// Return a random integer in [min, max), using Java wrapping arithmetic.
    ///
    /// As in the wrapper, an empty or reversed interval returns `min`.
    pub fn int_between(&mut self, min: i32, max: i32, use_generator_stack: bool) -> i32 {
        min.wrapping_add(self.int_below(max.wrapping_sub(min), use_generator_stack))
    }

    /// Return a random integer in the inclusive interval [min, max].
    pub fn int_range_inclusive(&mut self, min: i32, max: i32, use_generator_stack: bool) -> i32 {
        let width = max.wrapping_sub(min).wrapping_add(1);
        min.wrapping_add(self.int_below(width, use_generator_stack))
    }

    /// Return a uniform float in [0, 1) from the selected stream.
    pub fn float(&mut self, use_generator_stack: bool) -> f32 {
        self.selected_mut(use_generator_stack).next_f32()
    }

    /// Return a uniform float in [0, max).
    pub fn float_below(&mut self, max: f32, use_generator_stack: bool) -> f32 {
        self.float(use_generator_stack) * max
    }

    /// Return a uniform float in [min, max).
    pub fn float_between(&mut self, min: f32, max: f32, use_generator_stack: bool) -> f32 {
        min + self.float_below(max - min, use_generator_stack)
    }

    /// Return a triangularly distributed float, with density peaking at center.
    pub fn normal_float(&mut self, min: f32, max: f32, use_generator_stack: bool) -> f32 {
        let range = max - min;
        min + (self.float_below(range, use_generator_stack)
            + self.float_below(range, use_generator_stack))
            / 2.0
    }

    /// Return a triangularly distributed integer in the inclusive interval.
    pub fn normal_int_range(&mut self, min: i32, max: i32, use_generator_stack: bool) -> i32 {
        let width = max.wrapping_sub(min).wrapping_add(1);
        let roll = (self.float(use_generator_stack) + self.float(use_generator_stack))
            * (width as f32)
            / 2.0;
        min.wrapping_add(roll as i32)
    }

    /// Return an inverse-triangular integer, favoring the interval's extremes.
    pub fn inverse_normal_int_range(
        &mut self,
        min: i32,
        max: i32,
        use_generator_stack: bool,
    ) -> i32 {
        let roll1 = self.float(use_generator_stack);
        let roll2 = self.float(use_generator_stack);
        let roll = if (roll1 - 0.5).abs() >= (roll2 - 0.5).abs() {
            roll1
        } else {
            roll2
        };
        let width = max.wrapping_sub(min).wrapping_add(1);
        min.wrapping_add((roll * width as f32) as i32)
    }

    /// Return a signed long from the selected stream.
    pub fn long(&mut self, use_generator_stack: bool) -> i64 {
        self.selected_mut(use_generator_stack).next_i64()
    }

    /// Return the legacy mostly-uniform non-negative long modulo a positive max.
    ///
    /// This intentionally preserves the Java wrapper's `Long.MAX_VALUE`
    /// adjustment rather than introducing a new distribution.
    pub fn long_below(&mut self, max: i64, use_generator_stack: bool) -> Result<i64, RandomError> {
        if max <= 0 {
            return Err(RandomError::NonPositiveLongBound);
        }
        let mut value = self.long(use_generator_stack);
        if value < 0 {
            value = value.wrapping_add(i64::MAX);
        }
        Ok(value % max)
    }

    /// Choose an index proportionally to non-negative weights.
    ///
    /// Returns `None` for an empty slice or when the total usable weight is
    /// zero/non-finite. NaN weights propagate to an invalid total and produce
    /// `None`, rather than silently altering the caller's probabilities.
    pub fn chances(&mut self, weights: &[f32], use_generator_stack: bool) -> Option<usize> {
        weighted_index(weights, |total| {
            self.float_below(total, use_generator_stack)
        })
    }

    /// In-place Fisher-Yates shuffle matching the legacy int-array overload.
    pub fn shuffle<T>(&mut self, values: &mut [T], use_generator_stack: bool) {
        for index in 0..values.len().saturating_sub(1) {
            let remaining = (values.len() - index) as i32;
            let offset = self.int_below(remaining, use_generator_stack) as usize;
            values.swap(index, index + offset);
        }
    }
}

/// Shared legacy weighted selection with an injected RNG draw.
/// Empty/depleted bags do not consume a random number.
pub fn weighted_index(weights: &[f32], mut draw_below: impl FnMut(f32) -> f32) -> Option<usize> {
    let mut total = 0.0_f32;
    for &weight in weights {
        if weight.is_nan() {
            return None;
        }
        total += weight.max(0.0);
    }

    if total <= 0.0 || !total.is_finite() {
        return None;
    }

    let roll = draw_below(total);
    let mut cumulative = 0.0_f32;
    for (index, &weight) in weights.iter().enumerate() {
        cumulative += weight.max(0.0);
        if roll < cumulative {
            return Some(index);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batched_draws_match_scalar_draws_and_survive_multiple_handoffs() {
        for seed in [0, 712, -1, i64::MIN, i64::MAX] {
            let mut scalar = JavaRandom::new(seed);
            for n in 0..=65536 {
                if n < 128 || n % 513 == 0 || n == 65536 {
                    let batch = JavaRandom::after_draws(seed, n);
                    assert_eq!(scalar, batch);
                    assert_eq!(JavaRandom::new(batch.resume_seed()), scalar);
                }
                scalar.next_i32();
            }
            assert_eq!(
                JavaRandom::new(seed),
                JavaRandom::after_draws(seed, 1 << 48)
            );
        }
    }

    #[test]
    fn java_random_matches_openjdk_seed_zero_integer_sequence() {
        let mut random = JavaRandom::new(0);
        assert_eq!(random.next_i32(), -1_155_484_576);
        assert_eq!(random.next_i32(), -723_955_400);
        assert_eq!(random.next_i32(), 1_033_096_058);
        assert_eq!(random.next_i32(), -1_690_734_402);
    }

    #[test]
    fn java_random_matches_openjdk_float_and_long_vectors() {
        let mut float_rng = JavaRandom::new(0);
        assert_eq!(float_rng.next_f32(), 0.730_967_76);

        let mut long_rng = JavaRandom::new(0);
        assert_eq!(long_rng.next_i64(), -4_962_768_465_676_381_896);
    }

    #[test]
    fn bounded_integer_matches_java_rejection_and_power_of_two_paths() {
        let mut random = JavaRandom::new(0);
        assert_eq!(random.next_i32_bound(100), 60);

        let mut power_of_two = JavaRandom::new(0);
        assert_eq!(power_of_two.next_i32_bound(16), 11);

        assert_eq!(power_of_two.next_i32_bound(0), 0);
        assert_eq!(power_of_two.next_i32_bound(-5), 0);
    }

    #[test]
    fn java_long_seed_scrambler_matches_mx3_vectors() {
        assert_eq!(scramble_seed(0), 0);
        assert_eq!(scramble_seed(1), 511_322_238_924_462_111);
        assert_eq!(scramble_seed(42), -2_796_647_739_722_329_790);
        assert_eq!(scramble_seed(-1), -7_581_867_460_419_221_002);
    }

    #[test]
    fn random_stack_uses_lifo_streams_and_preserves_the_base() {
        let mut stack = RandomStack::new(0);
        let expected_base_first = JavaRandom::new(0).next_i32();
        let mut expected_base = JavaRandom::new(0);

        stack.push_generator(42);
        assert_eq!(stack.generator_count(), 2);
        let nested_first = stack.int(true);
        assert_ne!(nested_first, expected_base_first);

        // Selecting the base does not consume the nested generator.
        let base_value = stack.int(false);
        assert_eq!(base_value, expected_base.next_i32());
        assert_eq!(stack.generator_count(), 2);

        stack.pop_generator().unwrap();
        assert_eq!(stack.generator_count(), 1);
        assert_eq!(stack.int(true), expected_base.next_i32());
        assert_eq!(
            stack.pop_generator(),
            Err(RandomError::CannotPopBaseGenerator)
        );
    }

    #[test]
    fn generator_state_can_be_saved_and_restored() {
        let mut original = JavaRandom::new(1234);
        let _ = original.next_i32();
        let _ = original.next_f32();
        let restored = JavaRandom::from_state(original.state());
        assert_eq!(original, restored);
        assert_eq!(original.next_i32(), restored.clone().next_i32());
    }

    #[test]
    fn inclusive_and_exclusive_ranges_stay_within_their_contract() {
        let mut stack = RandomStack::new(7);
        for _ in 0..100 {
            let exclusive = stack.int_between(-3, 5, true);
            let inclusive = stack.int_range_inclusive(-3, 5, true);
            assert!((-3..5).contains(&exclusive));
            assert!((-3..=5).contains(&inclusive));
        }
    }

    #[test]
    fn weighted_choice_ignores_negative_weights_and_handles_empty_input() {
        let mut stack = RandomStack::new(17);
        assert_eq!(stack.chances(&[], true), None);
        assert_eq!(stack.chances(&[-1.0, 0.0], true), None);
        assert_eq!(stack.chances(&[0.0, 10.0, 0.0], true), Some(1));
    }

    #[test]
    fn shuffle_preserves_all_values_exactly_once() {
        let mut stack = RandomStack::new(123);
        let mut values = [1, 2, 3, 4, 5, 6];
        stack.shuffle(&mut values, true);
        values.sort_unstable();
        assert_eq!(values, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn invalid_long_bounds_return_an_error() {
        let mut stack = RandomStack::new(1);
        assert_eq!(
            stack.long_below(0, true),
            Err(RandomError::NonPositiveLongBound)
        );
        assert_eq!(
            stack.long_below(-1, true),
            Err(RandomError::NonPositiveLongBound)
        );
    }
}
