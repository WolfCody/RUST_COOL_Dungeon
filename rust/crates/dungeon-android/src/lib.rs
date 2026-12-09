//! Narrow JNI boundary between the Android Java shell and Rust gameplay logic.
//!
//! Keep Android framework types and JNI references in this crate. The core
//! seed parser remains platform-independent and is exercised by its own
//! deterministic compatibility tests.

use dungeon_core::dungeon_seed;
use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;

fn throw_illegal_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

fn read_java_string<'local>(
    env: &JNIEnv<'local>,
    value: &JString<'local>,
) -> Result<String, jni::errors::Error> {
    Ok(env.get_string(value)?.into())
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
    let code = match read_java_string(&env, &code) {
        Ok(value) => value,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return 0;
        }
    };

    match dungeon_seed::convert_from_code(&code) {
        Ok(seed) => seed as jlong,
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
    match dungeon_seed::convert_to_code(seed as i64) {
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
    let input = match read_java_string(&env, &input) {
        Ok(value) => value,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return -1;
        }
    };

    dungeon_seed::convert_from_text(&input) as jlong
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
    let input = match read_java_string(&env, &input) {
        Ok(value) => value,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return std::ptr::null_mut();
        }
    };

    let formatted = dungeon_seed::format_text(&input);
    make_java_string(&mut env, &formatted)
}
