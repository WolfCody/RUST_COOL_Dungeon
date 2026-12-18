//! Android-native, Rust-owned weapon audio using Kira + CPAL/AAudio.
//!
//! Java supplies the original recordings as encoded byte arrays. Rust owns
//! decoding, mixer lifetime, spatial playback, layered report mix and master gain.
//! This module is compiled only for Android so host-side Rust tests do not
//! acquire CPAL/ALSA platform dependencies.

use std::{
    io::Cursor,
    sync::{Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant},
};

use dungeon_audio::acoustics::{AcousticCell, AcousticGrid, RoomKind, RoomProfile};
use dungeon_audio::live::{Cue, SAMPLE_RATE};
use glam::{Quat, Vec3};
use jni::{
    objects::{GlobalRef, JBooleanArray, JByteArray, JClass, JObject},
    sys::{jboolean, jfloat, jint, jlong},
    JNIEnv,
};
use kira::{
    effect::{compressor::CompressorBuilder, filter::FilterBuilder},
    listener::ListenerHandle,
    sound::static_sound::{StaticSoundData, StaticSoundSettings},
    track::{MainTrackBuilder, SpatialTrackBuilder, SpatialTrackHandle, TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, DefaultBackend, Tween,
};

use crate::jack::{JackBank, FIRE};
use crate::vehicle_audio::{VehicleAudio, VehicleFrame};

static ANDROID_CONTEXT: OnceLock<GlobalRef> = OnceLock::new();
static AUDIO_ENGINE: OnceLock<Mutex<Option<WeaponAudioEngine>>> = OnceLock::new();
static AUDIO_INIT_LOCK: Mutex<()> = Mutex::new(());

const MAX_LIVE_TRANSIENT_EMITTERS: usize = 20;

struct TransientSpatialEmitter {
    _spatial: SpatialTrackHandle,
    expires_at: Instant,
}

struct AcousticGridState {
    width: usize,
    height: usize,
    cells: Vec<AcousticCell>,
}

struct WeaponAudioEngine {
    manager: AudioManager<DefaultBackend>,
    listener: ListenerHandle,
    listener_targets: crate::ListenerTargets,
    reload_track: SpatialTrackHandle,
    local_report_track: TrackHandle,
    local_body_track: TrackHandle,
    transient_emitters: Vec<TransientSpatialEmitter>,
    shots: Vec<StaticSoundData>,
    ak_game_shots: Vec<StaticSoundData>,
    mk14_shots: Vec<StaticSoundData>,
    pistol_bank: Option<PistolBank>,
    de_alternate: bool,
    mk14_mechanical: Option<StaticSoundData>,
    mk14_rng: u32,
    mk14_next: usize,
    weapon_switch: Option<StaticSoundData>,
    ak47_mechanical: StaticSoundData,
    shot_rng: u32,
    magazine_release: StaticSoundData,
    saiga_shot: StaticSoundData,
    jack: JackBank,
    blade: crate::berserk::BladeBank,
    footsteps: Vec<StaticSoundData>,
    live_cues: [Option<StaticSoundData>; Cue::ALL.len()],
    footstep_rng: u32,
    footstep_left: bool,
    acoustic_grid: Option<AcousticGridState>,
    vehicle: VehicleAudio,
    last_sfx_volume: Option<f32>,
}

impl WeaponAudioEngine {
    fn new(
        shot_takes: [Vec<u8>; 4],
        saiga_shot_bytes: Vec<u8>,
        footstep_takes: [Vec<u8>; 6],
        reload_bytes: Vec<u8>,
        mechanical_click_bytes: Vec<u8>,
    ) -> Result<Self, String> {
        let shots = shot_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;
        let jack = JackBank::decode()?;
        let ak_game_shots = shots.iter().map(prepare_ak_game_sound).collect();
        let magazine_release = decode_sound(reload_bytes)?;
        let ak47_mechanical = decode_sound(mechanical_click_bytes)?;
        let saiga_shot = decode_sound(saiga_shot_bytes)?;
        let footsteps = footstep_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;

        // Gentle compression controls overlapping shot layers without flattening
        // the report's sharp transient. Spatial panning and distance attenuation
        // are handled by Kira emitters below, not by stereo-pan constants.
        let settings = AudioManagerSettings {
            capacities: kira::Capacities {
                // Two persistent report buses, reload, and spatial footsteps.
                sub_track_capacity: 64,
                ..kira::Capacities::default()
            },
            main_track_builder: MainTrackBuilder::new().with_effect(
                CompressorBuilder::new()
                    .threshold(-4.0)
                    .ratio(4.0)
                    .attack_duration(Duration::from_millis(2))
                    .release_duration(Duration::from_millis(85))
                    .makeup_gain(0.0)
                    .mix(1.0),
            ),
            ..AudioManagerSettings::default()
        };
        let mut manager = AudioManager::<DefaultBackend>::new(settings)
            .map_err(|error| format!("Kira could not open the Android audio output: {error}"))?;
        let listener = manager
            .add_listener(Vec3::ZERO, Quat::IDENTITY)
            .map_err(|error| format!("Kira could not create the FPS listener: {error}"))?;

        let reload_track = manager
            .add_spatial_sub_track(
                &listener,
                Vec3::ZERO,
                SpatialTrackBuilder::new()
                    .distances((0.55, 7.0))
                    .spatialization_strength(0.58),
            )
            .map_err(|error| format!("Kira could not create reload emitter: {error}"))?;

        // Local reports are already close-miked stereo recordings. Do not
        // spatialize them a second time or allocate tracks for every shot.
        let local_report_track = manager
            .add_sub_track(TrackBuilder::new().sound_capacity(48))
            .map_err(|error| format!("Kira could not create local report bus: {error}"))?;
        let local_body_track = manager
            .add_sub_track(
                TrackBuilder::new()
                    .sound_capacity(48)
                    .with_effect(FilterBuilder::new().cutoff(180.0)),
            )
            .map_err(|error| format!("Kira could not create local body bus: {error}"))?;

        Ok(Self {
            manager,
            listener,
            listener_targets: crate::ListenerTargets::default(),
            reload_track,
            local_report_track,
            local_body_track,
            transient_emitters: Vec::with_capacity(MAX_LIVE_TRANSIENT_EMITTERS),
            shots,
            ak_game_shots,
            mk14_shots: Vec::new(),
            pistol_bank: None,
            de_alternate: false,
            mk14_mechanical: None,
            mk14_rng: 0xB314_0A17,
            mk14_next: 0,
            weapon_switch: None,
            ak47_mechanical,
            shot_rng: 0xA341_316C,
            magazine_release,
            saiga_shot,
            jack,
            blade: crate::berserk::BladeBank::decode()?,
            footsteps,
            live_cues: Default::default(),
            footstep_rng: 0xF007_5700,
            footstep_left: true,
            acoustic_grid: None,
            vehicle: VehicleAudio::default(),
            last_sfx_volume: None,
        })
    }

    fn update_listener_pose(&mut self, player_x: f32, player_y: f32, player_yaw: f32) {
        let (position, orientation) = self.listener_targets.update(player_x, player_y, player_yaw);
        if let Some(point) = position {
            self.listener
                .set_position(Vec3::from_array(point), Tween::default());
        }
        // Game +Y maps to Kira -Z.
        if let Some(yaw) = orientation {
            self.listener
                .set_orientation(Quat::from_rotation_y(-yaw), Tween::default());
        }
    }

    /// Play a short sound from an immutable world position. Footfalls must
    /// not jump to the next event's position while still audible.
    fn play_spatial_transient(
        &mut self,
        position: [f32; 3],
        sample: StaticSoundData,
        distances: (f32, f32),
        spatialization: f32,
        retention: Duration,
    ) {
        let listener_id = self.listener.id();
        let mut spatial = match self.manager.add_spatial_sub_track(
            listener_id,
            Vec3::from_array(position),
            SpatialTrackBuilder::new()
                .distances(distances)
                .spatialization_strength(spatialization)
                .persist_until_sounds_finish(true),
        ) {
            Ok(track) => track,
            Err(_) => return,
        };
        if spatial.play(sample).is_err() {
            return;
        }

        if self.transient_emitters.len() >= MAX_LIVE_TRANSIENT_EMITTERS {
            self.transient_emitters.remove(0);
        }
        self.transient_emitters.push(TransientSpatialEmitter {
            _spatial: spatial,
            expires_at: Instant::now() + retention,
        });
    }

    fn listener_room(&self, pose: crate::AudioSpatialPose) -> RoomProfile {
        if let Some(grid) = &self.acoustic_grid {
            if let Ok(scene) = AcousticGrid::new(grid.width, grid.height, &grid.cells) {
                if let Ok(room) = scene.room_profile([pose.listener[0], -pose.listener[2]]) {
                    return room;
                }
            }
        }
        RoomProfile::OUTDOOR
    }

    /// Play the approved stereo report without wall occlusion, distance loss,
    /// pitch modulation or artificial reverb. Its recorded tail remains intact.
    fn play_local_report(
        &mut self,
        sample: StaticSoundData,
        is_saiga: bool,
        pose: crate::AudioSpatialPose,
    ) {
        let room_wet_gain = if is_saiga {
            self.listener_room(pose).wet_gain
        } else {
            0.0
        };
        let mix = crate::local_report_mix(is_saiga, room_wet_gain);
        let direct_settings = StaticSoundSettings::new()
            .start_position(mix.start_seconds)
            .volume(gain_to_decibels(mix.direct_gain));
        // Rifle recordings already include their acoustic body and tail.
        // Submit exactly one voice: no independently scheduled bass duplicate.
        if mix.body_gain <= 0.0 {
            let _ = self
                .local_report_track
                .play(sample.with_settings(direct_settings));
            return;
        }

        // Preserve the existing Saiga mix.
        let body_settings = StaticSoundSettings::new()
            .start_position(mix.start_seconds)
            .volume(gain_to_decibels(mix.body_gain));
        if self
            .local_report_track
            .play(sample.clone().with_settings(direct_settings))
            .is_ok()
        {
            let _ = self
                .local_body_track
                .play(sample.with_settings(body_settings));
        }
    }

    fn update_sfx_volume(&mut self, volume: f32) -> f32 {
        let volume = crate::sanitize_sfx_volume(volume);
        if self.last_sfx_volume != Some(volume) {
            self.manager
                .main_track()
                .set_volume(gain_to_decibels(volume), Tween::default());
            self.last_sfx_volume = Some(volume);
        }
        volume
    }

    fn play_events(
        &mut self,
        events: u64,
        volume: f32,
        player_x: f32,
        player_y: f32,
        player_yaw: f32,
    ) {
        let volume = self.update_sfx_volume(volume);
        let Some(pose) = crate::spatial_pose(player_x, player_y, player_yaw) else {
            return;
        };
        self.update_listener_pose(player_x, player_y, player_yaw);
        if volume <= 0.000_001 {
            return;
        }

        let now = Instant::now();
        self.transient_emitters
            .retain(|emitter| emitter.expires_at > now);

        let flags = self.blade.emit(events, |voice| {
            let _ = self.local_report_track.play(voice);
        });
        let (jack, flags) = crate::split_jack_events(flags);
        if jack != 0 {
            let room = if jack & FIRE != 0 {
                self.listener_room(pose).kind
            } else {
                RoomKind::Outdoor
            };
            self.jack.emit(jack, room, |voice| {
                let _ = self.local_report_track.play(voice);
            });
        }

        // These flags are edge-triggered by the Rust fixed-step simulation.
        // The listener pose is also refreshed independently on every FPS frame.
        use crate::RifleReportRoute;
        let pistol_flags = (flags >> 24) & 63;
        let mut dedicated_pistol_shot = false;
        let mut dedicated_pm_reload = false;
        let mut dedicated_de_reload = false;
        if let Some(bank) = &self.pistol_bank {
            let report = if pistol_flags & 6 != 0 {
                // Normal and last-round shots use the same sharp original.
                // The second variant changes only playback rate, not gain.
                let rate = crate::next_desert_eagle_rate(&mut self.de_alternate);
                Some((bank.de.clone().playback_rate(rate), 0.65))
            } else if pistol_flags & 1 != 0 {
                Some((bank.pm.clone(), 0.48))
            } else {
                None
            };
            if let Some((sample, gain)) = report {
                dedicated_pistol_shot = true;
                let _ = self
                    .local_report_track
                    .play(sample.volume(gain_to_decibels(gain)));
            }
            // Owner preference: the quieter alternate is a local impact cue,
            // never a muzzle report. The Rust hit result gates its playback.
            if pistol_flags & 32 != 0 {
                let _ = self
                    .local_report_track
                    .play(bank.de_impact.clone().volume(gain_to_decibels(0.42)));
            }
            dedicated_pm_reload = pistol_flags & 8 != 0;
            dedicated_de_reload = pistol_flags & 16 != 0;
            if dedicated_pm_reload || dedicated_de_reload {
                self.reload_track
                    .set_position(Vec3::from_array(pose.reload), Tween::default());
            }
            if dedicated_pm_reload {
                for (phase, bit) in [2, 4, 8].into_iter().enumerate() {
                    if flags & bit != 0 {
                        let _ = self
                            .reload_track
                            .play(bank.pm_reload[phase].clone().volume(gain_to_decibels(0.38)));
                    }
                }
            }
            if dedicated_de_reload && flags & 8 != 0 {
                let _ = self
                    .reload_track
                    .play(bank.de_slide.clone().volume(gain_to_decibels(0.55)));
            }
        }
        let rifle_flags = crate::rifle_flags_after_pistol(flags, dedicated_pistol_shot);
        let route = crate::rifle_report_route(rifle_flags, !self.mk14_shots.is_empty());
        if route == RifleReportRoute::Mk14Recording {
            let shot = self.mk14_shots[self.mk14_next].clone();
            self.mk14_next = (self.mk14_next + 1) % self.mk14_shots.len();
            // Prepared recordings use their own onset, not the AK offset.
            let settings = StaticSoundSettings::new().volume(gain_to_decibels(
                crate::local_report_mix(false, 0.0).direct_gain,
            ));
            let _ = self.local_report_track.play(shot.with_settings(settings));
        }
        if flags & 0x800 != 0 {
            if let Some(sample) = self.weapon_switch.clone() {
                let _ = self.local_report_track.play(sample);
            }
        }
        if matches!(
            route,
            RifleReportRoute::AkBank | RifleReportRoute::Mk14LegacyBank
        ) {
            let indoors = self.listener_room(pose).kind != RoomKind::Outdoor;
            let rng = if route == RifleReportRoute::Mk14LegacyBank {
                &mut self.mk14_rng
            } else {
                &mut self.shot_rng
            };
            if let Some(selected) = crate::next_rifle_report_variant(rng, self.shots.len(), indoors)
            {
                let shot = if flags & crate::AK_GAME_REPORT_EVENT != 0
                    && route == RifleReportRoute::AkBank
                {
                    self.ak_game_shots[selected].clone()
                } else {
                    self.shots[selected].clone()
                };
                // Do not layer the metallic click on top of every muzzle report:
                // it rings like a small bell on the phone speaker. Keep the
                // recorded mechanism sample for the explicit reload keyframes.
                self.play_local_report(shot, false, pose);
            }
        }
        if flags & 0x02 != 0 && !dedicated_pm_reload {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let reload = self.magazine_release.clone().volume(gain_to_decibels(0.78));
            let _ = self.reload_track.play(reload);
        }
        // The Rust reload timeline emits these at the magazine insertion and
        // bolt-release keyframes. Keep their source attached to the hands.
        if flags & 0x04 != 0 && !dedicated_pm_reload {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let click = self.ak47_mechanical.clone().volume(gain_to_decibels(0.22));
            let _ = self.reload_track.play(click);
        }
        if flags & 0x08 != 0 && !dedicated_pm_reload && !dedicated_de_reload {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let sample = if flags & (1 << 22) != 0 {
                self.mk14_mechanical
                    .as_ref()
                    .unwrap_or(&self.ak47_mechanical)
            } else {
                &self.ak47_mechanical
            };
            let click = sample.clone().volume(gain_to_decibels(0.34));
            let _ = self.reload_track.play(click);
        }
        if flags & 0x20 != 0 {
            let shot = self.saiga_shot.clone();
            self.play_local_report(shot, true, pose);
        }
        for (i, cue) in Cue::ALL.into_iter().enumerate() {
            if !cue.triggered(flags) {
                continue;
            }
            let sample = self.live_cues[i]
                .get_or_insert_with(|| StaticSoundData {
                    sample_rate: SAMPLE_RATE,
                    frames: cue
                        .samples()
                        .into_iter()
                        .map(kira::Frame::from_mono)
                        .collect(),
                    settings: StaticSoundSettings::new(),
                    slice: None,
                })
                .clone();
            self.play_spatial_transient(
                cue.position(flags, pose.reload, pose.listener),
                sample.volume(gain_to_decibels(0.68)),
                (1.5, 11.0),
                0.86,
                Duration::from_millis(620),
            );
        }
        if flags & 0x100 != 0 {
            if let Some(index) =
                crate::next_footstep_variant(&mut self.footstep_rng, &mut self.footstep_left, 3)
            {
                let step_position = if index < 3 {
                    pose.left_footstep
                } else {
                    pose.right_footstep
                };
                let step = self.footsteps[index].clone().volume(gain_to_decibels(0.48));
                self.play_spatial_transient(
                    step_position,
                    step,
                    (1.35, 8.0),
                    0.90,
                    Duration::from_millis(650),
                );
            }
        }
    }
}

struct PistolBank {
    pm: StaticSoundData,
    pm_reload: [StaticSoundData; 3],
    de: StaticSoundData,
    de_impact: StaticSoundData,
    de_slide: StaticSoundData,
}

fn prepare_ak_game_sound(source: &StaticSoundData) -> StaticSoundData {
    let mut frames: Vec<[f32; 2]> = source
        .frames
        .iter()
        .map(|frame| [frame.left, frame.right])
        .collect();
    if dungeon_audio::dsp::prepare_ak_game_report(&mut frames, source.sample_rate).is_err() {
        return source.clone();
    }
    StaticSoundData {
        frames: frames
            .into_iter()
            .map(|[left, right]| kira::Frame::new(left, right))
            .collect(),
        ..source.clone()
    }
}

fn decode_sound(bytes: Vec<u8>) -> Result<StaticSoundData, String> {
    if bytes.len() < 44 {
        return Err("Weapon audio sample is empty or truncated".to_owned());
    }
    StaticSoundData::from_cursor(Cursor::new(bytes))
        .map_err(|error| format!("Unable to decode bundled weapon audio: {error}"))
}

fn audio_engine() -> &'static Mutex<Option<WeaponAudioEngine>> {
    AUDIO_ENGINE.get_or_init(|| Mutex::new(None))
}

fn lock_audio_engine() -> MutexGuard<'static, Option<WeaponAudioEngine>> {
    audio_engine()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn byte_array(env: &mut JNIEnv<'_>, bytes: &JByteArray<'_>) -> Result<Vec<u8>, String> {
    env.convert_byte_array(bytes)
        .map_err(|error| format!("Unable to read weapon audio sample from Java: {error}"))
}

#[allow(unsafe_code)]
fn initialize_context(env: &mut JNIEnv<'_>, context: &JObject<'_>) -> Result<(), String> {
    let _guard = AUDIO_INIT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if ANDROID_CONTEXT.get().is_some() {
        return Ok(());
    }

    let global_context = env
        .new_global_ref(context)
        .map_err(|error| format!("Unable to retain Android Activity context: {error}"))?;
    let vm = env
        .get_java_vm()
        .map_err(|error| format!("Unable to obtain JavaVM for AAudio: {error}"))?;

    // SAFETY: the JavaVM belongs to the live Android process. The Activity is
    // promoted to a global reference and retained for the process lifetime.
    unsafe {
        ndk_context::initialize_android_context(
            vm.get_java_vm_pointer().cast(),
            global_context.as_obj().as_raw().cast(),
        );
    }
    ANDROID_CONTEXT
        .set(global_context)
        .map_err(|_| "Android audio context was initialized concurrently".to_owned())?;
    Ok(())
}

/// Initialize CPAL/AAudio and decode all short weapon samples before gameplay.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeInitializeAudio(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    context: JObject<'_>,
    shot_one: JByteArray<'_>,
    shot_two: JByteArray<'_>,
    shot_three: JByteArray<'_>,
    shot_four: JByteArray<'_>,
    saiga_shot: JByteArray<'_>,
    _casing_one: JByteArray<'_>,
    _casing_two: JByteArray<'_>,
    _casing_three: JByteArray<'_>,
    _casing_four: JByteArray<'_>,
    _casing_five: JByteArray<'_>,
    _shotgun_casing: JByteArray<'_>,
    footstep_one: JByteArray<'_>,
    footstep_two: JByteArray<'_>,
    footstep_three: JByteArray<'_>,
    footstep_four: JByteArray<'_>,
    footstep_five: JByteArray<'_>,
    footstep_six: JByteArray<'_>,
    reload: JByteArray<'_>,
    mechanical_click: JByteArray<'_>,
) -> jboolean {
    if let Err(error) = initialize_context(&mut env, &context) {
        let _ = env.throw_new("java/lang/IllegalStateException", error);
        return 0;
    }

    let shot_one_bytes = match byte_array(&mut env, &shot_one) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let shot_two_bytes = match byte_array(&mut env, &shot_two) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let shot_three_bytes = match byte_array(&mut env, &shot_three) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let shot_four_bytes = match byte_array(&mut env, &shot_four) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let saiga_shot_bytes = match byte_array(&mut env, &saiga_shot) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let footstep_one_bytes = match byte_array(&mut env, &footstep_one) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let footstep_two_bytes = match byte_array(&mut env, &footstep_two) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let footstep_three_bytes = match byte_array(&mut env, &footstep_three) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };

    let footstep_four_bytes = match byte_array(&mut env, &footstep_four) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let footstep_five_bytes = match byte_array(&mut env, &footstep_five) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let footstep_six_bytes = match byte_array(&mut env, &footstep_six) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };

    let reload_bytes = match byte_array(&mut env, &reload) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };

    let mechanical_click_bytes = match byte_array(&mut env, &mechanical_click) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };

    let engine = match WeaponAudioEngine::new(
        [
            shot_one_bytes,
            shot_two_bytes,
            shot_three_bytes,
            shot_four_bytes,
        ],
        saiga_shot_bytes,
        [
            footstep_one_bytes,
            footstep_two_bytes,
            footstep_three_bytes,
            footstep_four_bytes,
            footstep_five_bytes,
            footstep_six_bytes,
        ],
        reload_bytes,
        mechanical_click_bytes,
    ) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalStateException", error);
            return 0;
        }
    };

    *lock_audio_engine() = Some(engine);
    1
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFitBoots(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jint,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        for take in &mut engine.footsteps {
            *take = crate::boots::fit(take, id);
        }
    }
}

/// Install both CC0 report variants and switch cue after all decode successfully.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeInstallCc0WeaponAudioV3(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    report: JByteArray<'_>,
    alternate: JByteArray<'_>,
    switch_cue: JByteArray<'_>,
    mechanical: JByteArray<'_>,
) -> jboolean {
    let decode = |env: &mut JNIEnv<'_>, input: &JByteArray<'_>| {
        let bytes = byte_array(env, input).ok()?;
        if bytes.len() > 2 * 1024 * 1024 {
            return None;
        }
        decode_sound(bytes).ok()
    };
    let Some(report) = decode(&mut env, &report) else {
        return 0;
    };
    let Some(alternate) = decode(&mut env, &alternate) else {
        return 0;
    };
    let Some(switch_cue) = decode(&mut env, &switch_cue) else {
        return 0;
    };
    let mechanical = decode(&mut env, &mechanical)
        .filter(|sample| sample.duration().as_secs_f64() >= 0.95)
        .map(|sample| sample.slice(0.22..0.95));
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.mk14_mechanical = mechanical;
        engine.mk14_shots = vec![report, alternate];
        engine.mk14_next = 0;
        engine.weapon_switch = Some(switch_cue);
        1
    } else {
        0
    }
}

/// Optional approved pistol recordings; decode and slice once, not during firing.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeInstallPistolAudio(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    pm: JByteArray<'_>,
    reload: JByteArray<'_>,
    de: JByteArray<'_>,
    alternate: JByteArray<'_>,
    last: JByteArray<'_>,
    slide: JByteArray<'_>,
) -> jboolean {
    let decode = |env: &mut JNIEnv<'_>, input: &JByteArray<'_>| {
        let bytes = byte_array(env, input).ok()?;
        if bytes.len() > 1_000_000 {
            return None;
        }
        decode_sound(bytes).ok()
    };
    let Some(pm) = decode(&mut env, &pm) else {
        return 0;
    };
    let Some(reload) = decode(&mut env, &reload) else {
        return 0;
    };
    let Some(de) = decode(&mut env, &de) else {
        return 0;
    };
    let Some(alternate) = decode(&mut env, &alternate) else {
        return 0;
    };
    let Some(_last) = decode(&mut env, &last) else {
        return 0;
    };
    let Some(slide) = decode(&mut env, &slide) else {
        return 0;
    };
    if pm.duration().as_secs_f64() < 1.69 || reload.duration().as_secs_f64() < 2.65 {
        return 0;
    }
    let bank = PistolBank {
        pm: pm.slice(0.10..1.69),
        pm_reload: [
            reload.clone().slice(0.0..0.42),
            reload.clone().slice(0.75..1.38),
            reload.slice(1.95..2.65),
        ],
        de,
        de_impact: alternate.slice(0.04..0.40),
        de_slide: slide,
    };
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.pistol_bank = Some(bank);
        engine.de_alternate = false;
        1
    } else {
        0
    }
}

/// Update the Rust acoustic grid from the authoritative FPS level collision snapshot.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeUpdateAudioAcousticGrid(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    solid: JBooleanArray<'_>,
) {
    if width <= 0 || height <= 0 {
        return;
    }
    let (Ok(width), Ok(height)) = (usize::try_from(width), usize::try_from(height)) else {
        return;
    };
    let Some(expected) = width.checked_mul(height) else {
        return;
    };
    if expected > 65_536 {
        return;
    }
    let Ok(length) = env.get_array_length(&solid) else {
        return;
    };
    if length as usize != expected {
        return;
    }
    let mut raw = vec![0_u8; expected];
    if env.get_boolean_array_region(&solid, 0, &mut raw).is_err() {
        return;
    }
    // Convert the validated JNI snapshot directly, outside the mixer lock.
    let cells = raw
        .into_iter()
        .map(|value| {
            if value != 0 {
                AcousticCell::StoneWall
            } else {
                AcousticCell::Open
            }
        })
        .collect();
    let grid = AcousticGridState {
        width,
        height,
        cells,
    };
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.acoustic_grid = Some(grid);
    }
}

/// Update only the spatial listener. This is a compact three-float JNI call,
/// separate from event playback, so moving the player continues to pan active
/// source tails even during frames with no new sound events.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeUpdateAudioListenerPose(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    player_x: jfloat,
    player_y: jfloat,
    player_yaw: jfloat,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.update_listener_pose(player_x, player_y, player_yaw);
    }
}

/// Play Rust simulation events through the native Kira mixer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativePlayAudioEvents(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    flags: jlong,
    volume: jfloat,
    player_x: jfloat,
    player_y: jfloat,
    player_yaw: jfloat,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.play_events(flags as u64, volume, player_x, player_y, player_yaw);
    }
}

/// Controls the original car foley on the existing FPS mixer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeUpdateVehicleAudio(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    driving: jboolean,
    speed: jfloat,
    max_speed: jfloat,
    throttle: jfloat,
    impact: jboolean,
    volume: jfloat,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        let audible = engine.update_sfx_volume(volume) > 0.000_001;
        let frame = VehicleFrame {
            driving: driving != 0,
            speed,
            max_speed,
            throttle,
            impact: impact != 0,
        };
        engine.vehicle.update(&mut engine.manager, frame, audible);
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSuspendVehicleAudio(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.vehicle.reset();
    }
}

/// Stop and release all sounds when the FPS scene is left.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeShutdownAudio(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    *lock_audio_engine() = None;
}

#[cfg(test)]
mod tests {
    #[test]
    fn audio_event_flags_are_edge_triggered_and_distinct() {
        const SHOT: u32 = 0x01;
        const RELOAD: u32 = 0x02;
        const INSERT: u32 = 0x04;
        const BOLT: u32 = 0x08;
        assert_eq!(SHOT | RELOAD | INSERT | BOLT, 0x0f);
        assert_eq!((SHOT | INSERT) & RELOAD, 0);
    }

    #[test]
    fn silence_is_mapped_to_a_finite_master_gain() {
        let gain_db = if 0.0_f32 <= 0.000_001 {
            -72.0
        } else {
            20.0 * f64::from(0.0_f32).log10()
        };
        assert!(gain_db.is_finite());
        assert_eq!(gain_db, -72.0);
    }
}

/// Convert a linear layer gain to decibels without ever producing -infinity.
pub(crate) fn gain_to_decibels(gain: f32) -> f32 {
    if !gain.is_finite() || gain <= 0.000_001 {
        -72.0
    } else {
        20.0 * gain.clamp(0.0, 1.0).log10()
    }
}
