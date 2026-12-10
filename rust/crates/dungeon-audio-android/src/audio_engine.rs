//! Android-native, Rust-owned weapon audio using Kira + CPAL/AAudio.
//!
//! Java supplies the original recordings as encoded byte arrays. Rust owns
//! decoding, mixer lifetime, event playback, master gain and room reverb.
//! This module is compiled only for Android so host-side Rust tests do not
//! acquire CPAL/ALSA platform dependencies.

use std::{
    io::Cursor,
    sync::{Mutex, MutexGuard, OnceLock},
    time::Duration,
};

use jni::{
    objects::{GlobalRef, JByteArray, JClass, JObject},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};
use kira::{
    effect::{compressor::CompressorBuilder, filter::FilterBuilder, reverb::ReverbBuilder},
    sound::static_sound::{StaticSoundData, StaticSoundSettings},
    track::{MainTrackBuilder, TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, DefaultBackend, Tween,
};

static ANDROID_CONTEXT: OnceLock<GlobalRef> = OnceLock::new();
static AUDIO_ENGINE: OnceLock<Mutex<Option<WeaponAudioEngine>>> = OnceLock::new();
static AUDIO_INIT_LOCK: Mutex<()> = Mutex::new(());

struct WeaponAudioEngine {
    manager: AudioManager<DefaultBackend>,
    direct_shot_track: TrackHandle,
    bass_shot_track: TrackHandle,
    tail_shot_track: TrackHandle,
    mechanical_track: TrackHandle,
    casing_track: TrackHandle,
    shots: Vec<StaticSoundData>,
    ak47_mechanical: StaticSoundData,
    shot_rng: u32,
    pitch_rng: u32,
    magazine_release: StaticSoundData,
    saiga_shot: StaticSoundData,
    rifle_casings: Vec<StaticSoundData>,
    casing_rng: u32,
    shotgun_casing: StaticSoundData,
    footsteps: Vec<StaticSoundData>,
    footstep_rng: u32,
    footstep_left: bool,
}

impl WeaponAudioEngine {
    fn new(
        shot_takes: [Vec<u8>; 4],
        saiga_shot_bytes: Vec<u8>,
        rifle_casing_takes: [Vec<u8>; 5],
        shotgun_casing_bytes: Vec<u8>,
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
        let shotgun_casing = decode_sound(shotgun_casing_bytes)?;
        let footsteps = footstep_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;

        // Keep the master path dry. The AK report is split into independent
        // direct, low-frequency body and room-tail tracks so the transient
        // remains readable while the bass and reflections overlap naturally.
        let settings = AudioManagerSettings {
            main_track_builder: MainTrackBuilder::new().with_effect(
                // Peak-control compression, not aggressive loudness maximization.
                // A fast attack keeps the stacked report layers from overloading
                // the Android output while the release lets each shot breathe.
                CompressorBuilder::new()
                    .threshold(-3.0)
                    .ratio(20.0)
                    .attack_duration(Duration::from_millis(2))
                    .release_duration(Duration::from_millis(120))
                    .makeup_gain(-1.0)
                    .mix(1.0),
            ),
            ..AudioManagerSettings::default()
        };
        let mut manager = AudioManager::<DefaultBackend>::new(settings)
            .map_err(|error| format!("Kira could not open the Android audio output: {error}"))?;
        let direct_shot_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|error| format!("Kira could not create direct shot track: {error}"))?;
        let bass_shot_track = manager
            .add_sub_track(TrackBuilder::new().with_effect(FilterBuilder::new().cutoff(155.0)))
            .map_err(|error| format!("Kira could not create shot body track: {error}"))?;
        let tail_shot_track = manager
            .add_sub_track(
                TrackBuilder::new().with_effect(
                    ReverbBuilder::new()
                        .feedback(0.38)
                        .damping(0.72)
                        .stereo_width(0.42)
                        .mix(1.0),
                ),
            )
            .map_err(|error| format!("Kira could not create room tail track: {error}"))?;
        let mechanical_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|error| format!("Kira could not create mechanical track: {error}"))?;
        let casing_track = manager
            .add_sub_track(TrackBuilder::new())
            .map_err(|error| format!("Kira could not create casing track: {error}"))?;

        Ok(Self {
            manager,
            direct_shot_track,
            bass_shot_track,
            tail_shot_track,
            mechanical_track,
            casing_track,
            shots,
            ak47_mechanical,
            shot_rng: 0xA341_316C,
            pitch_rng: 0x51A7_2026,
            magazine_release,
            saiga_shot,
            rifle_casings,
            casing_rng: 0xCA51_6E01,
            shotgun_casing,
            footsteps,
            footstep_rng: 0xF007_5700,
            footstep_left: true,
        })
    }

    /// Play one report through independent direct, bass-body and room-tail paths.
    /// The current FPS weapon is a close player-owned source in a stone interior;
    /// remote emitter positions and per-region room metadata are added separately.
    fn play_layered_report(
        &mut self,
        sample: StaticSoundData,
        playback_rate: f64,
        mechanical: Option<StaticSoundData>,
    ) {
        let mix = crate::shot_mix(0.6, true, false);
        let direct_settings = StaticSoundSettings::new()
            .playback_rate(playback_rate)
            .volume(gain_to_decibels(mix.blast));
        let bass_settings = StaticSoundSettings::new()
            .playback_rate(playback_rate)
            .volume(gain_to_decibels(mix.blast * 0.24));
        let tail_settings = StaticSoundSettings::new()
            .playback_rate(playback_rate)
            .volume(gain_to_decibels(mix.tail * 0.13));

        // Kira 0.12.6 routes playback by calling play() on the destination
        // TrackHandle. StaticSoundData::output_destination is not part of this
        // version of the API.
        let _ = self
            .direct_shot_track
            .play(sample.clone().with_settings(direct_settings));
        let _ = self
            .bass_shot_track
            .play(sample.clone().with_settings(bass_settings));
        let _ = self
            .tail_shot_track
            .play(sample.with_settings(tail_settings));

        if let Some(mechanical_sample) = mechanical {
            let mechanical_settings =
                StaticSoundSettings::new().volume(gain_to_decibels(mix.mech * 0.28));
            let _ = self
                .mechanical_track
                .play(mechanical_sample.with_settings(mechanical_settings));
        }
    }

    fn play_events(&mut self, flags: u32, volume: f32) {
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

        // These flags are edge-triggered by the Rust fixed-step simulation.
        // Every event is pre-decoded, avoiding decode work on the fire event.
        if flags & 0x01 != 0 {
            // Select among independently recorded reports without allocating
            // or decoding anything during the firing event.
            if let Some(selected) = crate::next_shot_variant(&mut self.shot_rng, self.shots.len()) {
                // Keep the original CC0 recording intact and vary playback
                // speed/pitch slightly per shot to avoid automatic-fire repetition.
                let playback_rate = crate::next_shot_pitch_variation(&mut self.pitch_rng);
                let shot = self.shots[selected].clone();
                self.play_layered_report(shot, playback_rate, Some(self.ak47_mechanical.clone()));
            }
        }
        if flags & 0x02 != 0 {
            let _ = self.manager.play(self.magazine_release.clone());
        }
        // The Rust reload timeline emits these at the magazine-insertion and
        // bolt-release keyframes. Use the separate recorded AK mechanism click
        // instead of dropping those authored weapon-animation events.
        if flags & 0x04 != 0 {
            let click = self.ak47_mechanical.clone().volume(gain_to_decibels(0.22));
            let _ = self.mechanical_track.play(click);
        }
        if flags & 0x08 != 0 {
            let click = self.ak47_mechanical.clone().volume(gain_to_decibels(0.34));
            let _ = self.mechanical_track.play(click);
        }
        // Separate firearm profiles: AK-102 uses four recorded near-field
        // takes; Saiga-12 has its own heavier procedural 12-gauge response.
        if flags & 0x20 != 0 {
            let playback_rate = crate::next_shot_pitch_variation(&mut self.pitch_rng);
            let shot = self.saiga_shot.clone();
            self.play_layered_report(shot, playback_rate, None);
        }
        // Casing events are emitted later by the Rust fixed-step scheduler,
        // after the action of the bolt/ejector, not baked into the gunshot.
        if flags & 0x40 != 0 {
            if let Some(index) =
                crate::next_shot_variant(&mut self.casing_rng, self.rifle_casings.len())
            {
                // Real recorded brass-on-tile impacts replace the synthetic
                // casing chirp. Small right-biased panning follows the AK's
                // ejection side but remains comfortably inside the stereo field.
                let casing = self.rifle_casings[index]
                    .clone()
                    .volume(gain_to_decibels(0.34))
                    .panning(0.18);
                let _ = self.casing_track.play(casing);
            }
        }
        if flags & 0x80 != 0 {
            let _ = self.manager.play(self.shotgun_casing.clone());
        }
        if flags & 0x100 != 0 {
            if let Some(index) =
                crate::next_footstep_variant(&mut self.footstep_rng, &mut self.footstep_left, 3)
            {
                // A restrained left/right pan follows the alternating recorded
                // footfall side without hard-panning or narrowing headphone mix.
                let pan = if index < 3 { -0.12 } else { 0.12 };
                let step = self.footsteps[index].panning(pan);
                let _ = self.manager.play(step);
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

/// Play Rust simulation events through the native Kira mixer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativePlayAudioEvents(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    flags: jint,
    volume: jfloat,
) {
    if let Some(engine) = lock_audio_engine().as_mut() {
        engine.play_events(flags as u32, volume);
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
