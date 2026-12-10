//! Optional API 26+ Android audio backend. The main gameplay JNI library
//! deliberately has no AAudio dependency so the app can still start on API 21–25.

#[cfg(target_os = "android")]
mod audio_engine;

/// Pick a small deterministic playback-rate variation for repeated firearm reports.
 ///
 /// Kira's playback rate changes both speed and pitch. Keep it within +/-3%
 /// so repeated takes do not sound like a different weapon or caliber.
#[inline]
pub fn next_shot_pitch_variation(state: &mut u32) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    let unit = f64::from(*state) / f64::from(u32::MAX);
    0.97 + unit * 0.06
}

/// Select a pre-decoded shot take without allocating or touching the audio mixer.
#[inline]
pub fn next_shot_variant(state: &mut u32, take_count: usize) -> Option<usize> {
    if take_count == 0 {
        return None;
    }
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    Some((*state as usize) % take_count)
}

#[cfg(test)]
mod tests {
    use super::{next_shot_pitch_variation, next_shot_variant};

    #[test]
    fn shot_selector_handles_empty_and_single_take_sets() {
        let mut state = 0xA341_316C;
        assert_eq!(next_shot_variant(&mut state, 0), None);
        assert_eq!(next_shot_variant(&mut state, 1), Some(0));
    }

    #[test]
    fn shot_selector_stays_in_range_and_changes_recordings() {
        let mut state = 0xA341_316C;
        let mut selected = [false; 4];
        for _ in 0..64 {
            let index = next_shot_variant(&mut state, selected.len()).unwrap();
            assert!(index < selected.len());
            selected[index] = true;
        }
        assert!(selected.iter().all(|seen| *seen));
    }


    #[test]
    fn shot_pitch_variation_stays_within_three_percent() {
        let mut state = 0x91A7_3D21;
        let mut minimum = f64::MAX;
        let mut maximum = f64::MIN;
        for _ in 0..10_000 {
            let rate = next_shot_pitch_variation(&mut state);
            assert!((0.97..=1.03).contains(&rate));
            minimum = minimum.min(rate);
            maximum = maximum.max(rate);
        }
        assert!(minimum < 0.985);
        assert!(maximum > 1.015);
    }

    #[test]
    fn shot_pitch_variation_is_deterministic() {
        let mut left = 0x1234_5678;
        let mut right = 0x1234_5678;
        for _ in 0..64 {
            assert_eq!(
                next_shot_pitch_variation(&mut left),
                next_shot_pitch_variation(&mut right)
            );
        }
    }

    #[test]
    fn shot_selector_is_deterministic_for_reproducible_tests() {
        let mut left = 0xA341_316C;
        let mut right = 0xA341_316C;
        for _ in 0..32 {
            assert_eq!(
                next_shot_variant(&mut left, 4),
                next_shot_variant(&mut right, 4)
            );
        }
    }
}
