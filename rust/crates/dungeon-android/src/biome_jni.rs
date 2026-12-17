// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    biome::{decorate, Region},
    rng::JavaRandom,
};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    map: Vec<i32>,
    input: Vec<i32>,
}
thread_local! {static SCRATCH:RefCell<Scratch>=RefCell::new(Scratch::default());}

fn read(env: &JNIEnv<'_>, array: &JIntArray<'_>, len: usize, target: &mut Vec<i32>) -> Option<()> {
    if array.is_null() || (env.get_array_length(array).ok()? as usize) < len {
        return None;
    }
    target.try_reserve(len.saturating_sub(target.len())).ok()?;
    target.resize(len, 0);
    if len != 0 {
        env.get_int_array_region(array, 0, target).ok()?;
    }
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_BiomePainter_nativeDecorate(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    kind: jint,
    width: jint,
    depth: jint,
    terrain: JIntArray<'_>,
    data: JIntArray<'_>,
    used: jint,
) -> jlong {
    let run = |cell: &RefCell<Scratch>| -> Option<i64> {
        let mut scratch = cell.try_borrow_mut().ok()?;
        let Scratch { map, input } = &mut *scratch;
        if terrain.is_null() {
            return None;
        }
        let len = env.get_array_length(&terrain).ok()? as usize;
        read(&env, &terrain, len, map)?;
        read(&env, &data, used.try_into().ok()?, input)?;
        let region = match kind {
            1 => Region::Sewer,
            2 => Region::Prison(input),
            4 => Region::City(depth),
            5 => Region::Halls(input),
            _ => return None,
        };
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        decorate(map, width.try_into().ok()?, region, &mut rng)?;
        env.set_int_array_region(&terrain, 0, map).ok()?;
        Some(rng.resume_seed())
    };
    SCRATCH.with(run).unwrap_or(-1)
}
