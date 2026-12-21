// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::dungeon_seed;
use jni::objects::{JClass, JLongArray};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_forDepth(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    depth: jint,
    branch: jint,
) -> jlong {
    dungeon_seed::for_depth(seed, depth, branch)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeAllowed(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
) -> jboolean {
    dungeon_seed::consonants_only(seed) as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeRandomSeed(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    origin: jlong,
    draws: jlong,
    result: JLongArray<'_>,
) -> jlong {
    if draws < 0 || result.is_null() || env.get_array_length(&result).ok() != Some(1) {
        return -1;
    }
    let (seed, next) = dungeon_seed::resume_random_seed(origin, draws as u64);
    if env.set_long_array_region(&result, 0, &[seed]).is_err() {
        return -1;
    }
    next
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_GamesInProgress_nativeCatalog(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    metadata: JLongArray<'_>,
    recent: jboolean,
) -> jlong {
    use dungeon_core::save_index::{catalog, MAX_SLOTS};
    let mut records = [0i64; MAX_SLOTS * 2];
    if metadata.is_null() {
        return 0;
    }
    let Ok(len) = env.get_array_length(&metadata) else {
        return 0;
    };
    let Some(data) = records.get_mut(..len as usize) else {
        return 0;
    };
    if env.get_long_array_region(&metadata, 0, data).is_err() {
        return 0;
    }
    catalog(data, recent != 0).unwrap_or(0) as jlong
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_Holiday_nativeHoliday(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    year: jint,
    ordinal: jint,
    leap: jboolean,
) -> jint {
    dungeon_core::holiday::for_date(year, ordinal, leap != 0) as jint
}
