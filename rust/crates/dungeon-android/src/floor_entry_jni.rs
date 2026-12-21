// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::floor_entry;
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::jint,
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_fps_FpsLevelSnapshot_nativeFloorEntry(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    hero: jint,
    entrance: jint,
    solid: JBooleanArray<'_>,
    positions: JIntArray<'_>,
    count: jint,
) -> jint {
    let read = || {
        if solid.is_null() || positions.is_null() || !(0..=1_048_576).contains(&count) {
            return None;
        }
        let n = env.get_array_length(&solid).ok()?;
        if !(1..=65536).contains(&n) || count > env.get_array_length(&positions).ok()? {
            return None;
        }
        let mut mask = vec![0; n as usize];
        env.get_boolean_array_region(&solid, 0, &mut mask).ok()?;
        let mut actors = vec![0; count as usize];
        if count > 0 {
            env.get_int_array_region(&positions, 0, &mut actors).ok()?;
        }
        let spawn = floor_entry::plan(width, &mask, hero, entrance, &mut actors)?;
        if count > 0 {
            env.set_int_array_region(&positions, 0, &actors).ok()?;
        }
        Some(spawn)
    };
    read().unwrap_or(-1)
}
