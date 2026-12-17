// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{mine_gold::GoldScratch, rng::JavaRandom};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    map: Vec<i32>,
    rooms: Vec<i32>,
    output: Vec<i32>,
    gold: GoldScratch,
}
thread_local! {static SCRATCH:RefCell<Scratch>=RefCell::new(Scratch::default());}

fn resize(v: &mut Vec<i32>, size: usize) -> Option<()> {
    v.try_reserve(size.saturating_sub(v.len())).ok()?;
    v.resize(size, 0);
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_MineGold_nativePlace(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    width: jint,
    budget: jint,
    tiles: JIntArray<'_>,
    bounds: JIntArray<'_>,
    count: jint,
    result: JIntArray<'_>,
) -> jlong {
    let run = |cell: &RefCell<Scratch>| -> Option<i64> {
        if tiles.is_null() || bounds.is_null() || result.is_null() {
            return None;
        }
        let count = usize::try_from(count).ok()?;
        let size = count.checked_mul(5)?;
        if (env.get_array_length(&bounds).ok()? as usize) < size
            || (env.get_array_length(&result).ok()? as usize) <= count
        {
            return None;
        }
        let mut scratch = cell.try_borrow_mut().ok()?;
        let Scratch {
            map,
            rooms,
            output,
            gold,
        } = &mut *scratch;
        resize(map, env.get_array_length(&tiles).ok()? as usize)?;
        resize(rooms, size)?;
        resize(output, count + 1)?;
        if map.is_empty() {
            return None;
        }
        env.get_int_array_region(&tiles, 0, map).ok()?;
        if size != 0 {
            env.get_int_array_region(&bounds, 0, rooms).ok()?;
        }
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        gold.place(map, width.try_into().ok()?, rooms, budget, &mut rng, output)?;
        env.set_int_array_region(&result, 0, output).ok()?;
        env.set_int_array_region(&tiles, 0, map).ok()?;
        Some(rng.resume_seed())
    };
    SCRATCH.with(run).unwrap_or(-1)
}
