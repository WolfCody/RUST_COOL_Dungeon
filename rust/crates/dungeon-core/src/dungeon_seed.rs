// SPDX-License-Identifier: GPL-3.0-or-later
//
// Rust port of Shattered Pixel Dungeon DungeonSeed.java.
// Copyright (C) 2014-2026 Evan Debenham
//
// The implementation preserves the legacy 9-letter base-26 code and text
// hashing rules so Android-side seed strings can be migrated incrementally.

//! Shared dungeon seed parsing, formatting and deterministic generation.
//!
//! Seed codes use nine uppercase letters in base 26, displayed as
//! `AAA-AAA-AAA`. Text hashing intentionally uses UTF-16 code units and
//! wrapping signed-64-bit arithmetic to match Java String/long behavior.

use crate::rng::{scramble_seed, JavaRandom, RandomError, RandomStack};

/// Number of possible nine-letter A-Z seed codes: 26^9.
pub const TOTAL_SEEDS: i64 = 5_429_503_678_976;

const SEED_CODE_LENGTH: usize = 9;
const VOWELS: &[u8] = b"AEIOU";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeedError {
    InvalidCode,
    InvalidSeed,
    Random(RandomError),
}

impl core::fmt::Display for SeedError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidCode => f.write_str("seed codes must contain exactly 9 A-Z letters"),
            Self::InvalidSeed => f.write_str("seed must be within the range [0, TOTAL_SEEDS)"),
            Self::Random(error) => write!(f, "failed to generate a random seed: {error}"),
        }
    }
}

impl std::error::Error for SeedError {}

impl From<RandomError> for SeedError {
    fn from(value: RandomError) -> Self {
        Self::Random(value)
    }
}

/// Parse a seed code. Correctly formatted eleven-character codes are
/// uppercased first, matching the Java implementation. Dashes and ASCII
/// whitespace are ignored; the remaining nine characters must be A-Z.
pub fn convert_from_code(code: &str) -> Result<i64, SeedError> {
    // Java String.length() counts UTF-16 code units rather than UTF-8
    // bytes or Unicode scalar values. Match its formatted-code check before
    // applying Locale.ROOT-like uppercase conversion.
    let code_units: Vec<u16> = code.encode_utf16().collect();
    let is_formatted = code_units.len() == 11
        && code_units[3] == u16::from(b'-')
        && code_units[7] == u16::from(b'-');
    let normalized = if is_formatted {
        code.to_uppercase()
    } else {
        code.to_owned()
    };

    // Java's default regex \\s removes ASCII whitespace. Keep the parser in
    // UTF-16 code units so Unicode case mappings and surrogate pairs follow
    // the same length and A-Z validation rules as the original Java code.
    let compact: Vec<u16> = normalized
        .encode_utf16()
        .filter(|unit| *unit != u16::from(b'-') && !matches!(*unit, 0x09..=0x0D | 0x20))
        .collect();

    if compact.len() != SEED_CODE_LENGTH {
        return Err(SeedError::InvalidCode);
    }

    let mut value = 0_i64;
    for unit in compact {
        if !(u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
            return Err(SeedError::InvalidCode);
        }
        value = value * 26 + i64::from(unit - u16::from(b'A'));
    }

    Ok(value)
}

/// Convert a seed number to its canonical nine-letter base-26 code.
pub fn convert_to_code(seed: i64) -> Result<String, SeedError> {
    if !(0..TOTAL_SEEDS).contains(&seed) {
        return Err(SeedError::InvalidSeed);
    }

    let mut value = seed as u64;
    let mut letters = [b'A'; SEED_CODE_LENGTH];
    for index in (0..SEED_CODE_LENGTH).rev() {
        letters[index] = b'A' + (value % 26) as u8;
        value /= 26;
    }

    let raw = String::from_utf8(letters.to_vec()).expect("A-Z letters are valid UTF-8");
    Ok(format!("{}-{}-{}", &raw[0..3], &raw[3..6], &raw[6..9]))
}

/// Convert arbitrary input into a dungeon seed using the legacy precedence:
/// seed code, then signed decimal number with whitespace removed, then the
/// Java-compatible 64-bit String hash modulo TOTAL_SEEDS.
///
/// An empty input returns -1, as the original Java implementation does.
/// Negative decimal inputs retain Java's signed remainder behavior.
pub fn convert_from_text(input: &str) -> i64 {
    if input.is_empty() {
        return -1;
    }

    if let Ok(seed) = convert_from_code(input) {
        return seed;
    }

    let compact_numeric: String = input
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect();
    if let Ok(value) = compact_numeric.parse::<i64>() {
        return value % TOTAL_SEEDS;
    }

    // Java String iteration exposes UTF-16 code units, not Unicode scalar
    // values. Wrapping arithmetic reproduces signed long overflow.
    let mut hash = 0_i64;
    for unit in input.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i64::from(unit));
    }
    if hash < 0 {
        hash = hash.wrapping_add(i64::MAX);
    }
    hash % TOTAL_SEEDS
}

/// Format valid seed-code input canonically. Non-code text is returned
/// unchanged, matching DungeonSeed.formatText.
pub fn format_text(input: &str) -> String {
    match convert_from_code(input).and_then(convert_to_code) {
        Ok(code) => code,
        Err(_) => input.to_owned(),
    }
}

/// A legacy branch reserves 30 floors. nextLong uses two primitive draws.
/// Java's int arithmetic wraps and a negative loop count performs no skips.
pub fn for_depth(seed: i64, depth: i32, branch: i32) -> i64 {
    let skips = depth.wrapping_add(branch.wrapping_mul(30)).max(0) as u64;
    JavaRandom::after_draws(scramble_seed(seed), 2 * skips).next_i64()
}

pub fn consonants_only(mut seed: i64) -> bool {
    if !(0..TOTAL_SEEDS).contains(&seed) {
        return false;
    }
    for _ in 0..SEED_CODE_LENGTH {
        if VOWELS.contains(&(b'A' + (seed % 26) as u8)) {
            return false;
        }
        seed /= 26;
    }
    true
}

/// Continue the caller's exact stream including rejected candidates. Return
/// a Java setSeed argument only after a valid candidate has been selected.
pub fn resume_random_seed(origin: i64, draws: u64) -> (i64, i64) {
    let mut stream = JavaRandom::after_draws(origin, draws);
    loop {
        let raw = stream.next_i64();
        let adjusted = if raw < 0 { raw + i64::MAX } else { raw };
        let seed = adjusted.rem_euclid(TOTAL_SEEDS);
        if consonants_only(seed) {
            return (seed, stream.resume_seed());
        }
    }
}

/// Generate a random seed whose displayed code contains no A/E/I/O/U.
///
/// The selected RandomStack stream remains controlled by the caller. A
/// Euclidean normalization protects the public seed range even for the
/// legacy long-below edge case where the source wrapper can return a negative
/// remainder for i64::MIN.
pub fn random_seed(random: &mut RandomStack) -> Result<i64, SeedError> {
    loop {
        let value = random.long_below(TOTAL_SEEDS, true)?;
        let seed = value.rem_euclid(TOTAL_SEEDS);
        if consonants_only(seed) {
            return Ok(seed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_and_draw_continuation_match_sequential_streams() {
        for seed in [0, 7, -37, i64::MIN, i64::MAX] {
            let mut reference = JavaRandom::new(scramble_seed(seed));
            for step in 0..180 {
                assert_eq!(for_depth(seed, step % 30, step / 30), reference.next_i64());
            }
            assert_eq!(for_depth(seed, -1, 0), for_depth(seed, 0, 0));
            let mut stack = RandomStack::new(seed);
            for count in 0..64 {
                let (code, next) = resume_random_seed(seed, count);
                let mut expected = stack.clone();
                assert_eq!(code, random_seed(&mut expected).unwrap());
                assert_eq!(next, expected.active().resume_seed());
                stack.int(true);
            }
        }
    }

    #[test]
    fn known_base_26_values_round_trip() {
        let fixtures = [
            (0, "AAA-AAA-AAA"),
            (1, "AAA-AAA-AAB"),
            (26, "AAA-AAA-ABA"),
            (676, "AAA-AAA-BAA"),
            (TOTAL_SEEDS - 1, "ZZZ-ZZZ-ZZZ"),
        ];

        for (seed, code) in fixtures {
            assert_eq!(convert_to_code(seed).unwrap(), code);
            assert_eq!(convert_from_code(code).unwrap(), seed);
        }
    }

    #[test]
    fn formatted_lowercase_codes_are_uppercased_and_whitespace_is_ignored() {
        assert_eq!(
            convert_from_code("abc-def-ghi").unwrap(),
            convert_from_code("ABC-DEF-GHI").unwrap()
        );
        assert_eq!(convert_from_code("A A A-AAA-AAA").unwrap(), 0);
        assert_eq!(format_text("abc-def-ghi"), "ABC-DEF-GHI");
    }

    #[test]
    fn formatted_code_uppercase_uses_java_utf16_length_and_unicode_mapping() {
        assert_eq!(
            convert_from_code("abc-ıef-ghi"),
            convert_from_code("ABC-IEF-GHI")
        );
        assert_eq!(convert_from_code("abcıdefghi"), Err(SeedError::InvalidCode));
    }

    #[test]
    fn formatted_code_uppercase_expansion_keeps_java_length_validation() {
        assert_eq!(
            convert_from_code("abß-def-ghi"),
            Err(SeedError::InvalidCode)
        );
    }

    #[test]
    fn unformatted_lowercase_code_is_not_silently_uppercased() {
        assert_eq!(convert_from_code("abcdefghi"), Err(SeedError::InvalidCode));
        assert_eq!(format_text("abcdefghi"), "abcdefghi");
    }

    #[test]
    fn rejects_invalid_code_characters_and_lengths() {
        for invalid in ["", "ABCDEFGH", "ABCDEFGHIJ", "ABC-DEF-GH1", "ABC-DEF-GH "] {
            assert_eq!(convert_from_code(invalid), Err(SeedError::InvalidCode));
        }
    }

    #[test]
    fn maximum_and_negative_seed_values_are_checked() {
        assert_eq!(convert_to_code(TOTAL_SEEDS), Err(SeedError::InvalidSeed));
        assert_eq!(convert_to_code(-1), Err(SeedError::InvalidSeed));
    }

    #[test]
    fn text_input_prefers_codes_then_numbers_then_java_hash() {
        assert_eq!(convert_from_text("AAA-AAA-AAB"), 1);
        assert_eq!(convert_from_text("  -123 \n"), -123);
        assert_eq!(convert_from_text("abc"), 96_354);
        assert_eq!(convert_from_text(""), -1);
    }

    #[test]
    fn non_bmp_text_hashes_java_utf16_surrogate_units() {
        let expected = (0xD83D_i64 * 31 + 0xDE00) % TOTAL_SEEDS;
        assert_eq!(convert_from_text("😀"), expected);
    }

    #[test]
    fn overflow_hashing_matches_wrapping_java_long_arithmetic() {
        let input = "x".repeat(64);
        let mut expected = 0_i64;
        for unit in input.encode_utf16() {
            expected = expected.wrapping_mul(31).wrapping_add(i64::from(unit));
        }
        if expected < 0 {
            expected = expected.wrapping_add(i64::MAX);
        }
        expected %= TOTAL_SEEDS;
        assert_eq!(convert_from_text(&input), expected);
    }

    #[test]
    fn random_seed_codes_exclude_vowels() {
        let mut random = RandomStack::new(123_456);
        for _ in 0..100 {
            let seed = random_seed(&mut random).unwrap();
            assert!((0..TOTAL_SEEDS).contains(&seed));
            let code = convert_to_code(seed).unwrap();
            assert!(!code.bytes().any(|letter| VOWELS.contains(&letter)));
        }
    }
}
