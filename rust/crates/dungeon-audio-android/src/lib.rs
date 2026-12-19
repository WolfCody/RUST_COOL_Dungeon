//! Optional API 26+ Android audio backend. The main gameplay JNI library
//! deliberately has no AAudio dependency so the app can still start on API 21–25.

#[cfg(target_os = "android")]
mod audio_engine;
#[cfg(any(target_os = "android", test))]
mod berserk;
#[cfg(any(target_os = "android", test))]
mod boots;
#[cfg(any(target_os = "android", test))]
mod jack;
#[cfg(any(target_os = "android", test))]
mod signature;
#[cfg(target_os = "android")]
mod vehicle_audio;
#[cfg(any(target_os = "android", test))]
mod wf516;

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

/// Two game-audio takes from the same approved Desert Eagle recording.
pub fn next_desert_eagle_rate(alternate: &mut bool) -> f64 {
    let rate = if *alternate { 0.985 } else { 1.0 };
    *alternate = !*alternate;
    rate
}

#[test]
fn desert_eagle_variants_alternate_without_large_pitch_changes() {
    let mut alternate = false;
    for expected in [1.0, 0.985, 1.0, 0.985] {
        assert_eq!(next_desert_eagle_rate(&mut alternate), expected);
    }
}

/// Close-miked player reports must stay audible even when the visual muzzle
/// intersects a wall. The original stereo take supplies the natural tail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalReportMix {
    pub direct_gain: f32,
    pub body_gain: f32,
    pub start_seconds: f64,
}

pub fn local_report_mix(is_saiga: bool, room_wet_gain: f32) -> LocalReportMix {
    let room = sanitize_sfx_volume(room_wet_gain);
    LocalReportMix {
        direct_gain: 0.94,
        body_gain: if is_saiga { 0.16 + room * 0.06 } else { 0.0 },
        // AK WAVs have 76-82 ms before the measured report transient.
        // Skip only 65 ms of lead-in, leaving the onset and tail intact.
        // The Saiga MP3 has not been onset-aligned; preserve its full playback.
        start_seconds: if is_saiga { 0.0 } else { 0.065 },
    }
}

/// The current runtime sends mutually exclusive report bits. Prefer the dedicated route if both are present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RifleReportRoute {
    None,
    AkBank,
    Mk14Recording,
    Mk14LegacyBank,
}

pub const AK_GAME_REPORT_EVENT: u32 = 1 << 23;

/// Extract the three cues routed to Jack's track. Keep simultaneous non-weapon
/// events and do not replay the generic rifle or magazine sound for this slot.
#[cfg(any(target_os = "android", test))]
fn split_jack_events(flags: u32) -> (u32, u32) {
    const TAG: u32 = dungeon_audio::live::JACK_AUDIO << 24;
    const CUES: u32 = 1 | 4 | 8;
    if flags & TAG == 0 {
        return (0, flags);
    }
    let mut rest = flags & !(TAG | CUES);
    if flags & AK_GAME_REPORT_EVENT != 0 {
        rest |= flags & 1;
    }
    (flags & CUES, rest)
}

#[test]
fn jack_has_distinct_cues_and_does_not_absorb_other_frame_events() {
    let tag = dungeon_audio::live::JACK_AUDIO << 24;
    let other = 0x800 | 0x100 | (1 << 13) | (7 << 15);
    for cue in [1, 4, 8] {
        assert_eq!(split_jack_events(tag | cue | other), (cue, other));
        assert_eq!(split_jack_events(cue | other), (0, cue | other));
    }
    let ak = AK_GAME_REPORT_EVENT | 1;
    assert_eq!(split_jack_events(tag | ak | 8), (9, ak));
    assert_eq!(split_jack_events(0x3fff_ffff), (0, 0x3fff_ffff));
}

// A rendered frame can contain shots from both sides of a weapon switch.
// Only strip the generic pistol fallback if it was not also an AK event.
pub fn rifle_flags_after_pistol(flags: u32, dedicated_pistol_shot: bool) -> u32 {
    if dedicated_pistol_shot && flags & AK_GAME_REPORT_EVENT == 0 {
        flags & !1
    } else {
        flags
    }
}

#[test]
fn dedicated_pistol_does_not_hide_a_same_frame_ak_report() {
    assert_eq!(
        rifle_report_route(rifle_flags_after_pistol(1, true), false),
        RifleReportRoute::None
    );
    let flags = 1 | AK_GAME_REPORT_EVENT | (1 << 24);
    assert_eq!(rifle_flags_after_pistol(flags, true), flags);
    assert_eq!(
        rifle_report_route(rifle_flags_after_pistol(flags, true), false),
        RifleReportRoute::AkBank
    );
}

pub fn rifle_report_route(flags: u32, has_mk14_recording: bool) -> RifleReportRoute {
    if flags & 1024 == 0 {
        if flags & 1 != 0 {
            RifleReportRoute::AkBank
        } else {
            RifleReportRoute::None
        }
    } else if has_mk14_recording {
        RifleReportRoute::Mk14Recording
    } else {
        RifleReportRoute::Mk14LegacyBank
    }
}

pub fn sanitize_sfx_volume(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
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

fn listener_position(x: f32, y: f32) -> [f32; 3] {
    [x, 1.52, -y]
}

// The frame and event JNI paths share the same Kira listener. Cache targets
// on that engine only, so recreating the mixer always sends both commands.
#[cfg(any(target_os = "android", test))]
#[derive(Default)]
struct ListenerTargets {
    last: Option<[f32; 3]>,
}

#[cfg(any(target_os = "android", test))]
impl ListenerTargets {
    fn update(&mut self, x: f32, y: f32, yaw: f32) -> (Option<[f32; 3]>, Option<f32>) {
        if !x.is_finite() || !y.is_finite() || !yaw.is_finite() {
            return (None, None);
        }
        let previous = self.last.replace([x, y, yaw]);
        let position =
            (previous.map(|[a, b, _]| [a, b]) != Some([x, y])).then(|| listener_position(x, y));
        let orientation = (previous.map(|p| p[2]) != Some(yaw)).then_some(yaw);
        (position, orientation)
    }
}

/// Listener and player-attached emitter positions in Kira's Y-up coordinate system.
///
/// The gameplay grid uses X/Y as its horizontal plane and +Z as up. Kira's
/// spatial listener faces -Z, so map coordinates are converted to (X, Z, -Y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSpatialPose {
    pub listener: [f32; 3],
    pub muzzle: [f32; 3],
    pub reload: [f32; 3],
    pub casing: [f32; 3],
    pub left_footstep: [f32; 3],
    pub right_footstep: [f32; 3],
}

/// Build one event-time spatial snapshot. It is sent only when Rust emits a
/// one-shot event, never once per rendered frame.
pub fn spatial_pose(player_x: f32, player_y: f32, yaw_radians: f32) -> Option<AudioSpatialPose> {
    if !player_x.is_finite() || !player_y.is_finite() || !yaw_radians.is_finite() {
        return None;
    }

    // Rust controller convention: yaw zero faces +Y and positive yaw turns +X.
    let (sin_yaw, cos_yaw) = yaw_radians.sin_cos();
    let forward = (sin_yaw, cos_yaw);
    let right = (cos_yaw, -sin_yaw);
    let point = |forward_offset: f32, right_offset: f32, height: f32| {
        let x = player_x + forward.0 * forward_offset + right.0 * right_offset;
        let y = player_y + forward.1 * forward_offset + right.1 * right_offset;
        [x, height, -y]
    };

    Some(AudioSpatialPose {
        listener: listener_position(player_x, player_y),
        // AK/Saiga emitter is placed at the forward barrel, slightly right of
        // the listener, rather than at an arbitrary fixed 0.6-unit distance.
        muzzle: point(1.72, 0.42, 1.16),
        reload: point(0.42, 0.28, 1.02),
        // Ejected brass starts right of the weapon and lower than the muzzle.
        casing: point(0.55, 0.72, 0.62),
        // Footfalls originate on alternating sides close to floor height.
        left_footstep: point(0.0, -0.18, 0.05),
        right_footstep: point(0.0, 0.18, 0.05),
    })
}

/// Estimate a firearm report mix from source distance and broad environment flags.
///
/// Distance is measured in the caller's chosen world-distance unit. Gain and
/// cutoff curves are unitless tuning inputs; they still need calibration against
/// the game's map scale before being described as metres. `delay_s` is only a
/// physically meaningful estimate when the supplied distance has been converted
/// to metres. The player's own muzzle remains immediate and must not be delayed.
pub fn shot_mix(distance: f32, indoor: bool, blocked: bool) -> ShotMix {
    let distance = if distance.is_finite() {
        distance.max(0.0)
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

/// Derive gains and filtering from the live level grid and its measured room profile.
/// Distance remains in game units; Kira handles spatial attenuation and no
/// propagation delay is scheduled until the grid-to-metre scale is calibrated.
pub fn shot_mix_from_geometry(
    distance: f32,
    path: dungeon_audio::acoustics::SoundPath,
    room: dungeon_audio::acoustics::RoomProfile,
) -> ShotMix {
    let distance = if distance.is_finite() {
        distance.max(0.0)
    } else {
        0.0
    };
    let distance_gain = 1.0 / (1.0 + distance / 25.0);
    let transmission = path.attenuation.clamp(0.0, 1.0);
    ShotMix {
        // Weapon mechanics are emitted only by explicit reload keyframes.
        mech: 0.0,
        blast: distance_gain * transmission,
        tail: room.wet_gain.clamp(0.0, 0.45) * transmission,
        lowpass_hz: path.low_pass_hz.clamp(300.0, 20_000.0),
        delay_s: 0.0,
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

/// The approved bank is ordered indoor 1/2, range 1/2. Never mix
/// acoustic families within an unchanged room. The legacy four takes are
/// from one source, so either pair is still coherent when the bank is absent.
pub fn next_rifle_report_variant(
    state: &mut u32,
    take_count: usize,
    indoors: bool,
) -> Option<usize> {
    if take_count != 4 {
        return next_shot_variant(state, take_count);
    }
    next_shot_variant(state, 2).map(|index| index + if indoors { 0 } else { 2 })
}

#[cfg(test)]
mod tests {
    #[test]
    fn listener_sends_only_changed_targets_and_restarts_after_recreation() {
        let mut targets = super::ListenerTargets::default();
        let first = (Some([1.0, 1.52, -2.0]), Some(0.0));
        assert_eq!(targets.update(1.0, 2.0, 0.0), first);
        for _ in 0..120 {
            assert_eq!(targets.update(1.0, 2.0, 0.0), (None, None));
        }
        assert_eq!(targets.update(1.0, 2.0, 0.25), (None, Some(0.25)));
        assert_eq!(targets.update(3.0, 2.0, f32::NAN), (None, None));
        let event = super::spatial_pose(3.0, 2.0, 0.25).expect("valid event");
        assert_eq!(targets.update(3.0, 2.0, 0.25), (Some(event.listener), None));
        assert_eq!(targets.update(3.0, 2.0, 0.25), (None, None));
        assert_eq!(
            super::ListenerTargets::default().update(1.0, 2.0, 0.0),
            first
        );
    }

    use super::{next_footstep_variant, next_shot_pitch_variation, next_shot_variant};

    #[test]
    fn local_reports_keep_full_direct_gain_in_every_room() {
        for wet in [0.0, 0.4, 1.0, f32::NAN, f32::INFINITY] {
            let rifle = super::local_report_mix(false, wet);
            let shotgun = super::local_report_mix(true, wet);
            assert_eq!(rifle.direct_gain, 0.94);
            assert_eq!(shotgun.direct_gain, rifle.direct_gain);
            assert_eq!(rifle.body_gain, 0.0);
            assert!(shotgun.body_gain > rifle.body_gain);
            assert!(shotgun.body_gain <= 0.22);
            assert_eq!(rifle.start_seconds, 0.065);
            assert_eq!(shotgun.start_seconds, 0.0);
        }
    }

    #[test]
    fn rifle_reports_stay_in_the_same_acoustic_family() {
        for indoors in [false, true] {
            let mut state = 0xA341_316C;
            let mut seen = [false; 4];
            for _ in 0..128 {
                let index = super::next_rifle_report_variant(&mut state, 4, indoors).unwrap();
                assert_eq!(index < 2, indoors);
                seen[index] = true;
            }
            assert_eq!(seen, [indoors, indoors, !indoors, !indoors]);
        }
        let mut state = 1;
        assert_eq!(super::next_rifle_report_variant(&mut state, 0, true), None);
        assert_eq!(
            super::next_rifle_report_variant(&mut state, 1, false),
            Some(0)
        );
    }

    #[test]
    fn mk14_report_routing_is_exclusive_and_has_explicit_legacy_path() {
        use super::{rifle_report_route, RifleReportRoute::*};
        assert_eq!(rifle_report_route(0, true), None);
        assert_eq!(rifle_report_route(1024, true), Mk14Recording);
        assert_eq!(rifle_report_route(1, true), AkBank);
        assert_eq!(rifle_report_route(1 | 1024, true), Mk14Recording);
        assert_eq!(rifle_report_route(1 | 1024, false), Mk14LegacyBank);
        assert_eq!(rifle_report_route(32, true), None);
    }

    #[test]
    fn invalid_sfx_volume_is_silent() {
        assert_eq!(super::sanitize_sfx_volume(f32::NAN), 0.0);
        assert_eq!(super::sanitize_sfx_volume(f32::INFINITY), 0.0);
        assert_eq!(super::sanitize_sfx_volume(-1.0), 0.0);
        assert_eq!(super::sanitize_sfx_volume(2.0), 1.0);
    }

    #[test]
    fn spatial_pose_maps_forward_right_and_footsteps_to_kira_axes() {
        let facing_north = super::spatial_pose(10.0, 20.0, 0.0).unwrap();
        assert_eq!(facing_north.listener, [10.0, 1.52, -20.0]);
        assert!((facing_north.muzzle[0] - 10.42).abs() < 0.0001);
        assert!((facing_north.muzzle[2] + 21.72).abs() < 0.0001);
        assert!(facing_north.right_footstep[0] > facing_north.listener[0]);
        assert!(facing_north.left_footstep[0] < facing_north.listener[0]);

        let facing_east = super::spatial_pose(10.0, 20.0, core::f32::consts::FRAC_PI_2).unwrap();
        assert!((facing_east.muzzle[0] - 11.72).abs() < 0.0001);
        assert!((facing_east.muzzle[2] + 19.58).abs() < 0.0001);
        assert!(facing_east.left_footstep[2] < facing_east.listener[2]);
        assert!(facing_east.right_footstep[2] > facing_east.listener[2]);
    }

    #[test]
    fn spatial_pose_rejects_non_finite_listener_input() {
        assert!(super::spatial_pose(f32::NAN, 0.0, 0.0).is_none());
        assert!(super::spatial_pose(0.0, f32::INFINITY, 0.0).is_none());
        assert!(super::spatial_pose(0.0, 0.0, f32::NEG_INFINITY).is_none());
    }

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
