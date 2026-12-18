// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::red_moon_floor::{terrain, CELLS, ENTRY_CELL, EXIT_CELL, HEIGHT, WIDTH};
use jni::{objects::JClass, sys::jintArray, JNIEnv};

/// Width, height, stair indices and contiguous terrain, once per new floor.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RedMoonLevel_nativeTerrain(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jintArray {
    let header = [
        WIDTH as i32,
        HEIGHT as i32,
        ENTRY_CELL as i32,
        EXIT_CELL as i32,
    ];
    let Ok(out) = env.new_int_array((header.len() + CELLS) as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&out, 0, &header).is_err()
        || env
            .set_int_array_region(&out, header.len() as i32, &terrain())
            .is_err()
    {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RedMoonLevel_nativeFreed(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    words: jni::objects::JIntArray<'_>,
) -> jni::sys::jboolean {
    let mut data = [0; 32];
    if env.get_array_length(&words).ok() != Some(32)
        || env.get_int_array_region(&words, 0, &mut data).is_err()
    {
        return 0;
    }
    dungeon_fps::red_moon_boss::RedMoonBoss::restore(&data).is_some_and(|boss| boss.freed())
        as jni::sys::jboolean
}
