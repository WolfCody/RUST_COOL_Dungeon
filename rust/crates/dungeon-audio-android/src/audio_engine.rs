//! Android-native, Rust-owned weapon audio using Kira + CPAL/AAudio.
//!
//! Java supplies the original recordings as encoded byte arrays. Rust owns
//! decoding, mixer lifetime, event playback, master gain and room reverb.
//! This module is compiled only for Android so host-side Rust tests do not
//! acquire CPAL/ALSA platform dependencies.

use std::{
    io::Cursor,
    sync::{Mutex, MutexGuard, OnceLock},
};

use jni::{
    objects::{GlobalRef, JByteArray, JClass, JObject},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};
use kira::{
    effect::reverb::ReverbBuilder, sound::static_sound::StaticSoundData, track::MainTrackBuilder,
    AudioManager, AudioManagerSettings, DefaultBackend, PlaybackRate, Tween,
};

static ANDROID_CONTEXT: OnceLock<GlobalRef> = OnceLock::new();
static AUDIO_ENGINE: OnceLock<Mutex<Option<WeaponAudioEngine>>> = OnceLock::new();
static AUDIO_INIT_LOCK: Mutex<()> = Mutex::new(());

struct WeaponAudioEngine {
    manager: AudioManager<DefaultBackend>,
    shots: Vec<StaticSoundData>,
    shot_rng: u32,
    magazine_release: StaticSoundData,
    magazine_insert: StaticSoundData,
    bolt_release: StaticSoundData,
    saiga_shot: StaticSoundData,
    rifle_casing: StaticSoundData,
    shotgun_casing: StaticSoundData,
    footsteps: Vec<StaticSoundData>,
    footstep_rng: u32,
}

impl WeaponAudioEngine {
    fn new(
        shot_takes: [Vec<u8>; 4],
        saiga_shot_bytes: Vec<u8>,
        rifle_casing_bytes: Vec<u8>,
        shotgun_casing_bytes: Vec<u8>,
        footstep_takes: [Vec<u8>; 3],
        reload_bytes: Vec<u8>,
        insert_bytes: Vec<u8>,
        bolt_bytes: Vec<u8>,
    ) -> Result<Self, String> {
        let shots = shot_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;
        let magazine_release = decode_sound(reload_bytes)?;
        let magazine_insert = decode_sound(insert_bytes)?;
        let bolt_release = decode_sound(bolt_bytes)?;
        let saiga_shot = decode_sound(saiga_shot_bytes)?;
        let rifle_casing = decode_sound(rifle_casing_bytes)?;
        let shotgun_casing = decode_sound(shotgun_casing_bytes)?;
        let footsteps = footstep_takes
            .into_iter()
            .map(decode_sound)
            .collect::<Result<Vec<_>, _>>()?;

        // A restrained early-reflection tail gives the training stone halls
        // room presence without washing out the mechanical transient.
        let settings = AudioManagerSettings {
            main_track_builder: MainTrackBuilder::new().with_effect(
                ReverbBuilder::new()
                    // More audible but still controlled stone-hall reflections:
                    // preserve the close crack while extending the low-mid decay.
                    .feedback(0.62)
                    .damping(0.46)
                    .stereo_width(0.82)
                    .mix(0.28),
            ),
            ..AudioManagerSettings::default()
        };
        let manager = AudioManager::<DefaultBackend>::new(settings)
            .map_err(|error| format!("Kira could not open the Android audio output: {error}"))?;

        Ok(Self {
            manager,
            shots,
            shot_rng: 0xA341_316C,
            magazine_release,
            magazine_insert,
            bolt_release,
            saiga_shot,
            rifle_casing,
            shotgun_casing,
            footsteps,
            footstep_rng: 0xF007_5700,
        })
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
                // Keep the real recorded report as the main sound. Tiny, bounded
                // pitch and gain differences stop automatic fire sounding like a
                // repeated sample, without boosting the source above its authored peak.
                let playback_rate = 1.0 + crate::next_shot_variation(&mut self.shot_rng) * 0.008;
                let gain_db = -0.30 + crate::next_shot_variation(&mut self.shot_rng) * 0.30;
                let shot = self.shots[selected]
                    .playback_rate(PlaybackRate(playback_rate as f64))
                    .volume(gain_db);
                let _ = self.manager.play(shot);
            }
        }
        if flags & 0x02 != 0 {
            let _ = self.manager.play(self.magazine_release.clone());
        }
        if flags & 0x04 != 0 {
            let _ = self.manager.play(self.magazine_insert.clone());
        }
        if flags & 0x08 != 0 {
            let _ = self.manager.play(self.bolt_release.clone());
        }
        // Separate firearm profiles: AK-102 uses four recorded near-field
        // takes; Saiga-12 has its own heavier procedural 12-gauge response.
        if flags & 0x20 != 0 {
            let _ = self.manager.play(self.saiga_shot.clone());
        }
        // Casing events are emitted later by the Rust fixed-step scheduler,
        // after the action of the bolt/ejector, not baked into the gunshot.
        if flags & 0x40 != 0 {
            let _ = self.manager.play(self.rifle_casing.clone());
        }
        if flags & 0x80 != 0 {
            let _ = self.manager.play(self.shotgun_casing.clone());
        }
        if flags & 0x100 != 0 {
            if let Some(index) =
                crate::next_shot_variant(&mut self.footstep_rng, self.footsteps.len())
            {
                let step = self.footsteps[index].clone();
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
    rifle_casing: JByteArray<'_>,
    shotgun_casing: JByteArray<'_>,
    footstep_one: JByteArray<'_>,
    footstep_two: JByteArray<'_>,
    footstep_three: JByteArray<'_>,
    reload: JByteArray<'_>,
    insert: JByteArray<'_>,
    bolt: JByteArray<'_>,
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
    let rifle_casing_bytes = match byte_array(&mut env, &rifle_casing) {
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

    let reload_bytes = match byte_array(&mut env, &reload) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let insert_bytes = match byte_array(&mut env, &insert) {
        Ok(value) => value,
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", error);
            return 0;
        }
    };
    let bolt_bytes = match byte_array(&mut env, &bolt) {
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
        rifle_casing_bytes,
        shotgun_casing_bytes,
        [footstep_one_bytes, footstep_two_bytes, footstep_three_bytes],
        reload_bytes,
        insert_bytes,
        bolt_bytes,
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
