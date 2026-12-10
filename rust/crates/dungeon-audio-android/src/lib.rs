//! Optional API 26+ Android audio backend. The main gameplay JNI library
//! deliberately has no AAudio dependency so the app can still start on API 21–25.

#[cfg(target_os = "android")]
mod audio_engine;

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

/// Deterministic [-1, 1] variation for subtle sample-to-sample shot differences.
#[inline]
pub fn next_shot_variation(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    let unit = (*state as f64 / u32::MAX as f64) as f32;
    unit.mul_add(2.0, -1.0)
}

#[cfg(test)]
mod tests {
    use super::{next_shot_variant, next_shot_variation};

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

    #[test]
    fn shot_variation_is_deterministic_and_bounded() {
        let mut left = 0xA341_316C;
        let mut right = 0xA341_316C;
        for _ in 0..128 {
            let value = next_shot_variation(&mut left);
            assert!((-1.0..=1.0).contains(&value));
            assert_eq!(value, next_shot_variation(&mut right));
        }
    }
}
