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
    flags: Vec<i32>,
    removed: Vec<i32>,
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
        let Scratch { map, input, .. } = &mut *scratch;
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

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_CaveTerrain_nativeDecorate(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    width: jint,
    terrain: JIntArray<'_>,
    room_data: JIntArray<'_>,
    used: jint,
    terrain_flags: JIntArray<'_>,
    gold: jni::sys::jboolean,
    mask: jlong,
) -> jlong {
    let run = |cell: &RefCell<Scratch>| -> Option<i64> {
        if terrain.is_null()
            || room_data.is_null()
            || terrain_flags.is_null()
            || env.get_array_length(&room_data).ok()? < 1
        {
            return None;
        }
        let mut scratch = cell.try_borrow_mut().ok()?;
        let Scratch {
            map,
            input,
            flags,
            removed,
        } = &mut *scratch;
        read(
            &env,
            &terrain,
            env.get_array_length(&terrain).ok()? as usize,
            map,
        )?;
        read(&env, &room_data, used.try_into().ok()?, input)?;
        read(
            &env,
            &terrain_flags,
            env.get_array_length(&terrain_flags).ok()? as usize,
            flags,
        )?;
        let pass = dungeon_core::cave_decoration::CavePass {
            width: width.try_into().ok()?,
            rooms: input,
            flags,
            floors: (gold != 0).then_some(mask as u64),
        };
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        pass.decorate(map, &mut rng, removed)?;
        // Every room record has at least five integers and produces at most
        // four removals. Reuse the private input array for the result.
        env.set_int_array_region(&room_data, 0, &[removed.len() as i32])
            .ok()?;
        if !removed.is_empty() {
            env.set_int_array_region(&room_data, 1, removed).ok()?;
        }
        env.set_int_array_region(&terrain, 0, map).ok()?;
        Some(rng.resume_seed())
    };
    SCRATCH.with(run).unwrap_or(-1)
}
