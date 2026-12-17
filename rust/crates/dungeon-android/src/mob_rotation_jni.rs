// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{mob_rotation, rng::JavaRandom};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jfloat, jint, jlong},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_mobs_MobRotation_nativeRotation(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    depth: jint,
    multiplier: jfloat,
    output: JIntArray<'_>,
) -> jlong {
    let run = || -> Option<i64> {
        if output.is_null()
            || env.get_array_length(&output).ok()? < (mob_rotation::CAPACITY + 1) as i32
        {
            return None;
        }
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        let mut ids = [0; mob_rotation::CAPACITY];
        let count = mob_rotation::rotation(depth, multiplier, &mut rng, &mut ids);
        env.set_int_array_region(&output, 0, &[count as i32]).ok()?;
        env.set_int_array_region(&output, 1, &ids[..count]).ok()?;
        Some(rng.resume_seed())
    };
    run().unwrap_or(-1)
}
