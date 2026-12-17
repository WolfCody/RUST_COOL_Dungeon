// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{amulet_floor, rng::JavaRandom};
use jni::{
    objects::{JClass, JIntArray},
    sys::jlong,
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_LastLevel_nativeTerrain(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    terrain: JIntArray<'_>,
) -> jlong {
    if draws < 0
        || terrain.is_null()
        || env.get_array_length(&terrain).ok() != Some(amulet_floor::CELLS as i32)
    {
        return -1;
    }
    let mut map = [0; amulet_floor::CELLS];
    let mut rng = JavaRandom::after_draws(seed, draws as u64);
    amulet_floor::generate(&mut map, &mut rng);
    if env.set_int_array_region(&terrain, 0, &map).is_err() {
        return -1;
    }
    rng.resume_seed()
}
