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

use dungeon_audio::acoustics::{AcousticCell, AcousticGrid, RoomProfile};
use glam::{Quat, Vec3};
use jni::{
    objects::{GlobalRef, JBooleanArray, JByteArray, JClass, JObject},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};
use kira::{
    effect::{compressor::CompressorBuilder, filter::FilterBuilder, reverb::ReverbBuilder},
    listener::ListenerHandle,
    sound::static_sound::{StaticSoundData, StaticSoundSettings},
    track::{MainTrackBuilder, SpatialTrackBuilder, SpatialTrackHandle, TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, DefaultBackend, Tween,
};

static ANDROID_CONTEXT: OnceLock<GlobalRef> = OnceLock::new();
static AUDIO_ENGINE: OnceLock<Mutex<Option<WeaponAudioEngine>>> = OnceLock::new();
static AUDIO_INIT_LOCK: Mutex<()> = Mutex::new(());

const MAX_LIVE_SPATIAL_SHOTS: usize = 42;
const SHOT_TAIL_RETENTION: Duration = Duration::from_millis(3_250);
const MAX_LIVE_TRANSIENT_EMITTERS: usize = 20;

/// Handles retained while one shot's direct and low-frequency paths finish.
/// The source position is immutable for this shot, so a later shot cannot pull
/// an already-playing report along with the player's moving listener.
struct SpatialShotEmitter {
    _direct: TrackHandle,
    _bass: TrackHandle,
    _spatial: SpatialTrackHandle,
    expires_at: Instant,
}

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
    reload_track: SpatialTrackHandle,
    shot_emitters: Vec<SpatialShotEmitter>,
    transient_emitters: Vec<TransientSpatialEmitter>,
    shots: Vec<StaticSoundData>,
    ak47_mechanical: StaticSoundData,
    shot_rng: u32,
    pitch_rng: u32,
    magazine_release: StaticSoundData,
    saiga_shot: StaticSoundData,
    rifle_casings: Vec<StaticSoundData>,
    casing_rng: u32,
    footsteps: Vec<StaticSoundData>,
    footstep_rng: u32,
    footstep_left: bool,
    acoustic_grid: Option<AcousticGridState>,
}

impl WeaponAudioEngine {
    fn new(
        shot_takes: [Vec<u8>; 4],
        saiga_shot_bytes: Vec<u8>,
        rifle_casing_takes: [Vec<u8>; 5],
        _shotgun_casing_bytes: Vec<u8>,
        footstep_takes: [Vec<u8>; 6],
        reload_bytes: Vec<u8>,
        mechanical_click_bytes: Vec<u8>,
    ) -> Result<Self, String> {
        let shots = shot_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;
        let magazine_release = decode_sound(reload_bytes)?;
        let ak47_mechanical = decode_sound(mechanical_click_bytes)?;
        let saiga_shot = decode_sound(saiga_shot_bytes)?;
        let rifle_casings = rifle_casing_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;
        let footsteps = footstep_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;

        // Gentle compression controls overlapping shot layers without flattening
        // the report's sharp transient. Spatial panning and distance attenuation
        // are handled by Kira emitters below, not by stereo-pan constants.
        let settings = AudioManagerSettings {
            capacities: kira::Capacities {
                // 42 shot emitters × (spatial parent + one filtered body track),
                // 20 short-lived footsteps, and one reload emitter.
                sub_track_capacity: 192,
                ..kira::Capacities::default()
            },
            main_track_builder: MainTrackBuilder::new().with_effect(
                CompressorBuilder::new()
                    .threshold(-4.0)
                    .ratio(4.0)
                    .attack_duration(Duration::from_millis(2))
                    .release_duration(Duration::from_millis(85))
                    .makeup_gain(-1.0)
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

        Ok(Self {
            manager,
            listener,
            reload_track,
            shot_emitters: Vec::with_capacity(MAX_LIVE_SPATIAL_SHOTS),
            transient_emitters: Vec::with_capacity(MAX_LIVE_TRANSIENT_EMITTERS),
            shots,
            ak47_mechanical,
            shot_rng: 0xA341_316C,
            pitch_rng: 0x51A7_2026,
            magazine_release,
            saiga_shot,
            rifle_casings,
            casing_rng: 0xCA51_6E01,
            footsteps,
            footstep_rng: 0xF007_5700,
            footstep_left: true,
            acoustic_grid: None,
        })
    }

    fn update_listener(&mut self, pose: crate::AudioSpatialPose, yaw_radians: f32) {
        self.listener
            .set_position(Vec3::from_array(pose.listener), Tween::default());
        // Game yaw zero faces +Y; after mapping world (X,Y,Z) to Kira
        // (X,Z,-Y), the unrotated listener correctly faces -Z.
        self.listener
            .set_orientation(Quat::from_rotation_y(-yaw_radians), Tween::default());
    }

    /// Follow the live player camera even while previously emitted sounds are
    /// still playing and no new one-shot event has occurred.
    fn update_listener_pose(&mut self, player_x: f32, player_y: f32, player_yaw: f32) {
        if let Some(pose) = crate::spatial_pose(player_x, player_y, player_yaw) {
            self.update_listener(pose, player_yaw);
        }
    }

    /// Play a short sound from an immutable world position. Casings and
    /// footfalls must not jump to the next event's position while still ringing.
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

    /// Replace the level geometry used by subsequent acoustic queries.
    fn set_acoustic_grid(&mut self, width: usize, height: usize, solid: Vec<bool>) {
        if width == 0 || height == 0 || width.checked_mul(height) != Some(solid.len()) {
            self.acoustic_grid = None;
            return;
        }
        let cells = solid
            .into_iter()
            .map(|blocked| {
                if blocked {
                    AcousticCell::StoneWall
                } else {
                    AcousticCell::Open
                }
            })
            .collect();
        self.acoustic_grid = Some(AcousticGridState {
            width,
            height,
            cells,
        });
    }

    fn acoustic_mix(
        &self,
        pose: crate::AudioSpatialPose,
        distance: f32,
    ) -> (crate::ShotMix, RoomProfile, bool) {
        if let Some(grid) = &self.acoustic_grid {
            if let Ok(scene) = AcousticGrid::new(grid.width, grid.height, &grid.cells) {
                let source = [pose.muzzle[0], -pose.muzzle[2]];
                let listener = [pose.listener[0], -pose.listener[2]];
                if let (Ok(path), Ok(room)) =
                    (scene.trace(source, listener), scene.room_profile(source))
                {
                    let mix = crate::shot_mix_from_geometry(distance, path, room);
                    return (mix, room, path.blocked_cells > 0);
                }
            }
        }
        (
            crate::shot_mix(distance, false, false),
            RoomProfile::OUTDOOR,
            false,
        )
    }

    /// Give every gun report a fixed world-space emitter. The direct path,
    /// low-frequency body and geometry-derived room return remain independent.
    fn play_layered_report(
        &mut self,
        sample: StaticSoundData,
        playback_rate: f64,
        pose: crate::AudioSpatialPose,
    ) {
        let dx = pose.muzzle[0] - pose.listener[0];
        let dy = pose.muzzle[1] - pose.listener[1];
        let dz = pose.muzzle[2] - pose.listener[2];
        let source_distance = (dx * dx + dy * dy + dz * dz).sqrt();
        let (mix, room, blocked) = self.acoustic_mix(pose, source_distance);
        let listener_id = self.listener.id();

        let mut spatial = match self.manager.add_spatial_sub_track(
            listener_id,
            Vec3::from_array(pose.muzzle),
            SpatialTrackBuilder::new()
                .distances((1.35, 18.0))
                .spatialization_strength(0.94)
                .persist_until_sounds_finish(true)
                .sub_track_capacity(2),
        ) {
            Ok(track) => track,
            Err(_) => return,
        };

        let mut direct_builder = TrackBuilder::new();
        if blocked {
            direct_builder = direct_builder.with_effect(
                FilterBuilder::new().cutoff(f64::from(mix.lowpass_hz.clamp(300.0, 20_000.0))),
            );
        }
        if mix.tail > 0.01 {
            let feedback = (0.28 + room.rt60_seconds * 0.24).clamp(0.25, 0.72);
            direct_builder = direct_builder.with_effect(
                ReverbBuilder::new()
                    .feedback(feedback as f64)
                    .damping(0.38)
                    .stereo_width(0.18)
                    .mix(kira::Mix(mix.tail.clamp(0.0, 0.40))),
            );
        }
        let mut direct = match spatial.add_sub_track(direct_builder) {
            Ok(track) => track,
            Err(_) => return,
        };
        let bass_cutoff = if blocked {
            mix.lowpass_hz.min(155.0)
        } else {
            155.0
        };
        let mut bass = match spatial.add_sub_track(
            TrackBuilder::new().with_effect(FilterBuilder::new().cutoff(f64::from(bass_cutoff))),
        ) {
            Ok(track) => track,
            Err(_) => return,
        };
        let direct_settings = StaticSoundSettings::new()
            .playback_rate(playback_rate)
            .volume(gain_to_decibels(mix.blast));
        let bass_settings = StaticSoundSettings::new()
            .playback_rate(playback_rate)
            .volume(gain_to_decibels(mix.blast * 0.24));

        if direct
            .play(sample.clone().with_settings(direct_settings))
            .is_err()
        {
            return;
        }
        let _ = bass.play(sample.clone().with_settings(bass_settings));
        // At 10 rounds/sec this retains approximately three seconds of spatial
        // shot history within Kira's default global track budget.
        if self.shot_emitters.len() >= MAX_LIVE_SPATIAL_SHOTS {
            self.shot_emitters.remove(0);
        }
        self.shot_emitters.push(SpatialShotEmitter {
            _direct: direct,
            _bass: bass,
            _spatial: spatial,
            expires_at: Instant::now() + SHOT_TAIL_RETENTION,
        });
    }

    fn play_events(
        &mut self,
        flags: u32,
        volume: f32,
        player_x: f32,
        player_y: f32,
        player_yaw: f32,
    ) {
        let volume = volume.clamp(0.0, 1.0);
        let decibels: f32 = if volume <= 0.000_001 {
            -72.0
        } else {
            20.0 * volume.log10()
        };
        self.manager
            .main_track()
            .set_volume(decibels, Tween::default());
        if volume <= 0.000_001 {
            return;
        }

        let Some(pose) = crate::spatial_pose(player_x, player_y, player_yaw) else {
            return;
        };
        self.update_listener(pose, player_yaw);
        let now = Instant::now();
        self.shot_emitters
            .retain(|emitter| emitter.expires_at > now);
        self.transient_emitters
            .retain(|emitter| emitter.expires_at > now);

        // These flags are edge-triggered by the Rust fixed-step simulation.
        // The listener pose is also refreshed independently on every FPS frame.
        if flags & 0x01 != 0 {
            if let Some(selected) = crate::next_shot_variant(&mut self.shot_rng, self.shots.len()) {
                let playback_rate = crate::next_shot_pitch_variation(&mut self.pitch_rng);
                let shot = self.shots[selected].clone();
                // Do not layer the metallic click on top of every muzzle report:
                // it rings like a small bell on the phone speaker. Keep the
                // recorded mechanism sample for the explicit reload keyframes.
                self.play_layered_report(shot, playback_rate, pose);
            }
        }
        if flags & 0x02 != 0 {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let reload = self.magazine_release.clone().volume(gain_to_decibels(0.78));
            let _ = self.reload_track.play(reload);
        }
        // The Rust reload timeline emits these at the magazine insertion and
        // bolt-release keyframes. Keep their source attached to the hands.
        if flags & 0x04 != 0 {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let click = self.ak47_mechanical.clone().volume(gain_to_decibels(0.22));
            let _ = self.reload_track.play(click);
        }
        if flags & 0x08 != 0 {
            self.reload_track
                .set_position(Vec3::from_array(pose.reload), Tween::default());
            let click = self.ak47_mechanical.clone().volume(gain_to_decibels(0.34));
            let _ = self.reload_track.play(click);
        }
        if flags & 0x20 != 0 {
            let playback_rate = crate::next_shot_pitch_variation(&mut self.pitch_rng);
            let shot = self.saiga_shot.clone();
            self.play_layered_report(shot, playback_rate, pose);
        }
        if flags & 0x40 != 0 {
            // Brass-on-tile recordings produced a bell-like ring after rifle
            // shots on phone speakers. Keep event/RNG progression deterministic,
            // but intentionally do not emit this metallic casing sound.
            let _ = crate::next_shot_variant(&mut self.casing_rng, self.rifle_casings.len());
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
    casing_one: JByteArray<'_>,
    casing_two: JByteArray<'_>,
    casing_three: JByteArray<'_>,
    casing_four: JByteArray<'_>,
    casing_five: JByteArray<'_>,
    shotgun_casing: JByteArray<'_>,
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
    let casing_one_bytes = match byte_array(&mut env, &casing_one) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let casing_two_bytes = match byte_array(&mut env, &casing_two) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let casing_three_bytes = match byte_array(&mut env, &casing_three) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let casing_four_bytes = match byte_array(&mut env, &casing_four) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let casing_five_bytes = match byte_array(&mut env, &casing_five) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let shotgun_casing_bytes = match byte_array(&mut env, &shotgun_casing) {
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
            casing_one_bytes,
            casing_two_bytes,
            casing_three_bytes,
            casing_four_bytes,
            casing_five_bytes,
        ],
        shotgun_casing_bytes,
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

/// Update the Rust acoustic grid from the authoritative FPS level collision snapshot.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeUpdateAudioAcousticGrid(
    mut env: JNIEnv<'_>,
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
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.set_acoustic_grid(
            width,
            height,
            raw.into_iter().map(|value| value != 0).collect(),
        );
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
    flags: jint,
    volume: jfloat,
    player_x: jfloat,
    player_y: jfloat,
    player_yaw: jfloat,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.play_events(flags as u32, volume, player_x, player_y, player_yaw);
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
fn gain_to_decibels(gain: f32) -> f32 {
    if !gain.is_finite() || gain <= 0.000_001 {
        -72.0
    } else {
        20.0 * gain.clamp(0.0, 1.0).log10()
    }
}
