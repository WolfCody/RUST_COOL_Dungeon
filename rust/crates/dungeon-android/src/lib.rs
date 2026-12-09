//! Narrow JNI boundary between the Android Java shell and Rust gameplay logic.
//!
//! Keep Android framework types and JNI references in this crate. The core
//! seed parser remains platform-independent and is exercised by its own
//! deterministic compatibility tests.

use dungeon_core::blob_effects::{self, FreezingCharacterInput, FreezingCharacterOutcome};
use dungeon_core::dungeon_seed;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

fn pack_freezing_effects(outcome: FreezingCharacterOutcome) -> jlong {
    let frost_bits = outcome.frost_duration.unwrap_or(0.0).to_bits();
    let chill_bits = outcome.chill_duration.unwrap_or(0.0).to_bits();
    ((u64::from(frost_bits) << 32) | u64::from(chill_bits)) as jlong
}

fn throw_illegal_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

#[derive(Debug)]
enum JavaStringError {
    Null,
    Jni(jni::errors::Error),
}

fn read_java_string<'local>(
    env: &mut JNIEnv<'local>,
    value: &JString<'local>,
) -> Result<String, JavaStringError> {
    if value.as_raw().is_null() {
        return Err(JavaStringError::Null);
    }

    env.get_string(value)
        .map(Into::into)
        .map_err(JavaStringError::Jni)
}

fn reject_java_string(env: &mut JNIEnv<'_>, error: JavaStringError) {
    match error {
        JavaStringError::Null => {
            let _ = env.throw_new(
                "java/lang/NullPointerException",
                "String argument must not be null",
            );
        }
        JavaStringError::Jni(error) => {
            // Preserve an exception already raised by the JVM instead of replacing it.
            if !matches!(env.exception_check(), Ok(true)) {
                let _ = env.throw_new("java/lang/IllegalStateException", error.to_string());
            }
        }
    }
}

fn make_java_string(env: &mut JNIEnv<'_>, value: &str) -> jstring {
    match env.new_string(value) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a nine-letter seed code using the Rust compatibility implementation.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertFromCode<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    code: JString<'local>,
) -> jlong {
    let code = match read_java_string(&mut env, &code) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return 0;
        }
    };

    match dungeon_seed::convert_from_code(&code) {
        Ok(seed) => seed,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            0
        }
    }
}

/// Format a numeric seed as the canonical AAA-AAA-AAA representation.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertToCode<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    seed: jlong,
) -> jstring {
    match dungeon_seed::convert_to_code(seed) {
        Ok(code) => make_java_string(&mut env, &code),
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            std::ptr::null_mut()
        }
    }
}

/// Convert user input with the legacy code, numeric, and Java-hash precedence.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertFromText<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JString<'local>,
) -> jlong {
    let input = match read_java_string(&mut env, &input) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return -1;
        }
    };

    dungeon_seed::convert_from_text(&input)
}

/// Decide whether a ConfusionGas cell requests the legacy Vertigo duration.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_ConfusionGas_nativeDurationAtCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
) -> jfloat {
    dungeon_core::confusion_gas::confusion_gas_duration_at_cell(volume, immune != 0).unwrap_or(0.0)
}

/// Resolve the character-side Frost and Chill requests for one Freezing cell.
///
/// The two optional durations are packed into one primitive return value to
/// avoid allocating a Java array for every active gas cell.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Freezing_nativeCharacterEffect(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    already_frosted: jboolean,
    already_chilled: jboolean,
    chill_cooldown: jfloat,
    chill_resistance: jfloat,
    in_water: jboolean,
    frost_immune: jboolean,
) -> jlong {
    let outcome = blob_effects::freezing_character_effect(FreezingCharacterInput {
        already_frosted: already_frosted != 0,
        already_chilled: already_chilled != 0,
        chill_cooldown,
        chill_resistance,
        in_water: in_water != 0,
        frost_immune: frost_immune != 0,
    });
    pack_freezing_effects(outcome)
}

/// Canonicalize valid seed codes while returning arbitrary text unchanged.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeFormatText<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JString<'local>,
) -> jstring {
    let input = match read_java_string(&mut env, &input) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return std::ptr::null_mut();
        }
    };

    let formatted = dungeon_seed::format_text(&input);
    make_java_string(&mut env, &formatted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_freezing_effects_decode_into_java_float_durations() {
        let packed = pack_freezing_effects(FreezingCharacterOutcome {
            frost_duration: Some(2.0),
            chill_duration: Some(3.0),
        }) as u64;

        assert_eq!(f32::from_bits((packed >> 32) as u32), 2.0);
        assert_eq!(f32::from_bits(packed as u32), 3.0);
    }

    #[test]
    fn absent_freezing_effects_use_zero_duration_sentinels() {
        let packed = pack_freezing_effects(FreezingCharacterOutcome {
            frost_duration: None,
            chill_duration: None,
        }) as u64;

        assert_eq!(f32::from_bits((packed >> 32) as u32), 0.0);
        assert_eq!(f32::from_bits(packed as u32), 0.0);
    }
}
