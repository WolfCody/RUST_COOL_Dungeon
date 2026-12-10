//! Optional API 26+ Android audio backend. The main gameplay JNI library
//! deliberately has no AAudio dependency so the app can still start on API 21–25.

#[cfg(target_os = "android")]
mod audio_engine;

/// Pick a small deterministic playback-rate variation for repeated firearm reports.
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

/// Per-shot gains and propagation data for a source in the 3D world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotMix {
    pub mech: f32,
    pub blast: f32,
    pub tail: f32,
    pub lowpass_hz: f32,
    pub delay_s: f32,
}

/// Estimate a firearm report mix from source distance and broad environment flags.
///
/// Distance is measured in metres. The player's own muzzle is close to the
/// listener and should be passed as a small real distance, not clamped to 1 m.
/// The propagation delay is intended for remote sources; local muzzle events
/// should remain immediate to preserve input/weapon synchronization.
pub fn shot_mix(distance_m: f32, indoor: bool, blocked: bool) -> ShotMix {
    let distance = if distance_m.is_finite() {
        distance_m.max(0.0)
    } else {
        0.0
    };
    let far = (distance / 150.0).clamp(0.0, 1.0);
    let wall_gain = if blocked { 0.42 } else { 1.0 };
    let distance_cutoff = 18_000.0 * (1.0 - far) + 1_200.0 * far;
    let cutoff = if blocked {
        distance_cutoff.min(900.0)
    } else {
        distance_cutoff
    };

    ShotMix {
        mech: (1.0 - distance / 10.0).clamp(0.0, 1.0) * wall_gain,
        blast: (1.0 / (1.0 + distance / 25.0)) * wall_gain,
        tail: if indoor { 0.8 } else { 0.4 + 0.4 * far } * wall_gain,
        lowpass_hz: cutoff,
        delay_s: distance / 343.0,
    }
}

/// Select one of three variants while alternating left/right footfall recordings.
#[inline]
pub fn next_footstep_variant(
    state: &mut u32,
    left_step: &mut bool,
    takes_per_side: usize,
) -> Option<usize> {
    if takes_per_side == 0 {
        return None;
    }
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    let variation = (*state as usize) % takes_per_side;
    let side_offset = if *left_step { 0 } else { takes_per_side };
    *left_step = !*left_step;
    Some(side_offset + variation)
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
    use super::{
        next_footstep_variant, next_shot_pitch_variation, next_shot_variant,
    };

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
    fn spatial_shot_mix_keeps_local_muzzle_immediate_and_full_range() {
        let mix = super::shot_mix(0.6, true, false);
        assert!(mix.mech > 0.9);
        assert!(mix.blast > 0.9);
        assert!(mix.lowpass_hz > 17_000.0);
        assert!(mix.delay_s < 0.002);
    }

    #[test]
    fn spatial_shot_mix_muffles_and_attenuates_distant_blocked_sources() {
        let clear = super::shot_mix(343.0, false, false);
        let blocked = super::shot_mix(343.0, false, true);
        assert!((clear.delay_s - 1.0).abs() < 0.001);
        assert!(blocked.blast < clear.blast);
        assert!(blocked.lowpass_hz <= 900.0);
        assert!(blocked.tail < clear.tail);
        assert_eq!(clear.mech, 0.0);
    }

    #[test]
    fn spatial_shot_mix_changes_room_tail_for_indoor_and_outdoor() {
        let indoor = super::shot_mix(20.0, true, false);
        let outdoor = super::shot_mix(20.0, false, false);
        assert!(indoor.tail > outdoor.tail);
        assert!(indoor.delay_s > 0.0);
    }

    #[test]
    fn footsteps_alternate_left_and_right_and_stay_in_their_variant_groups() {
        let mut state = 0xA341_316C;
        let mut left_step = true;
        let mut side_sequence = Vec::new();
        for _ in 0..24 {
            let index = next_footstep_variant(&mut state, &mut left_step, 3).unwrap();
            assert!(index < 6);
            side_sequence.push(index / 3);
        }
        for pair in side_sequence.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
    }

    #[test]
    fn footsteps_handle_empty_variant_groups() {
        let mut state = 0xA341_316C;
        let mut left_step = true;
        assert_eq!(next_footstep_variant(&mut state, &mut left_step, 0), None);
        assert!(left_step);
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
