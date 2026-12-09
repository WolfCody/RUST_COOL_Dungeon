//! Narrow JNI boundary between the Android Java shell and Rust gameplay logic.
//!
//! Keep Android framework types and JNI references in this crate. The core
//! seed parser remains platform-independent and is exercised by its own
//! deterministic compatibility tests.

use dungeon_core::{dungeon_seed, stench_gas};
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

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

fn encode_stench_gas_outcome(outcome: stench_gas::StenchGasCellOutcome) -> jlong {
    const QUEST_PENALTY_FLAG: u64 = 1_u64 << 63;

    let duration_millis = outcome
        .paralysis_duration
        .map(|duration| (duration * 1_000.0).round() as u64)
        .unwrap_or(0);
    let quest_penalty = if outcome.apply_quest_score_penalty {
        QUEST_PENALTY_FLAG
    } else {
        0
    };

    (duration_millis | quest_penalty) as jlong
}

/// Evaluate StenchGas cell effects in the Rust gameplay core.
///
/// The low 63 bits store the requested Paralysis duration in milliseconds;
/// the top bit requests the legacy Fetid Rat quest-score penalty.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_StenchGas_nativeCellEffect(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
    is_hero: jboolean,
    already_paralysed: jboolean,
    fetid_rat_present: jboolean,
) -> jlong {
    let outcome = stench_gas::stench_gas_cell_effect(stench_gas::StenchGasCellInput {
        volume,
        immune: immune != 0,
        is_hero: is_hero != 0,
        already_paralysed: already_paralysed != 0,
        fetid_rat_present: fetid_rat_present != 0,
    });
    encode_stench_gas_outcome(outcome)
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
    fn stench_gas_jni_encoding_preserves_paralysis_duration() {
        let encoded = encode_stench_gas_outcome(stench_gas::StenchGasCellOutcome {
            paralysis_duration: Some(2.0),
            apply_quest_score_penalty: false,
        });

        assert_eq!(encoded, 2_000);
    }

    #[test]
    fn stench_gas_jni_encoding_sets_the_quest_penalty_flag() {
        let encoded = encode_stench_gas_outcome(stench_gas::StenchGasCellOutcome {
            paralysis_duration: None,
            apply_quest_score_penalty: true,
        });

        assert_eq!(encoded as u64, 1_u64 << 63);
    }
}
