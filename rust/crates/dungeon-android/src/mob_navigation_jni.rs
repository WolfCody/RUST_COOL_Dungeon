// SPDX-License-Identifier: GPL-3.0-or-later
//! One mob plan per call. No array is pinned across another JNI operation.
use dungeon_pathfinding::mob_pathing::{LiveMob, MobPathState, Navigation, TerrainRule};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Work {
    navigation: Navigation,
    pass: Vec<bool>,
    avoid: Vec<bool>,
    open: Vec<bool>,
    bytes: Vec<u8>,
    actors: Vec<i32>,
    terrain: Vec<i32>,
    path: Vec<usize>,
    transfer: Vec<i32>,
}

thread_local! {
    static WORK: RefCell<Work> = RefCell::new(Work::default());
}

fn size<T: Default + Copy>(v: &mut Vec<T>, n: usize) -> Option<()> {
    v.try_reserve(n.saturating_sub(v.len())).ok()?;
    v.resize(n, T::default());
    Some(())
}

fn load(
    env: &JNIEnv<'_>,
    src: &JBooleanArray<'_>,
    bytes: &mut [u8],
    out: &mut Vec<bool>,
) -> Option<()> {
    if src.is_null() || env.get_array_length(src).ok()? as usize != bytes.len() {
        return None;
    }
    env.get_boolean_array_region(src, 0, bytes).ok()?;
    size(out, bytes.len())?;
    for (dest, &b) in out.iter_mut().zip(bytes.iter()) {
        *dest = b != 0;
    }
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_mobs_MobNavigation_nativePlan(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    position: jint,
    target: jint,
    state: jint,
    path_length: jint,
    transfer: JIntArray<'_>,
    pass: JBooleanArray<'_>,
    avoid: JBooleanArray<'_>,
    open: JBooleanArray<'_>,
    visible: JBooleanArray<'_>,
    actors: JIntArray<'_>,
    flying: jboolean,
    amok: jboolean,
    large: jboolean,
    policy: jint,
    ai_target: jint,
    map: JIntArray<'_>,
    crystal: jint,
    distance: JIntArray<'_>,
) -> jboolean {
    let plan = |slot: &RefCell<Work>| -> Option<()> {
        let area = width
            .checked_mul(height)
            .filter(|_| width > 0 && height > 0)?;
        if transfer.is_null()
            || visible.is_null()
            || actors.is_null()
            || env.get_array_length(&visible).ok()? != area
            || path_length < -1
        {
            return None;
        }
        let cap = env.get_array_length(&transfer).ok()?;
        if cap < 2 || path_length > cap - 2 || env.get_array_length(&actors).ok()? < 1 {
            return None;
        }
        let mut work = slot.try_borrow_mut().ok()?;
        let work = &mut *work;
        let n = area as usize;
        size(&mut work.bytes, n)?;
        load(&env, &pass, &mut work.bytes, &mut work.pass)?;
        load(&env, &avoid, &mut work.bytes, &mut work.avoid)?;
        load(&env, &open, &mut work.bytes, &mut work.open)?;
        env.get_boolean_array_region(&visible, 0, &mut work.bytes)
            .ok()?;
        let mut count = [0];
        env.get_int_array_region(&actors, 0, &mut count).ok()?;
        if count[0] < 0 || count[0] >= env.get_array_length(&actors).ok()? {
            return None;
        }
        size(&mut work.actors, count[0] as usize)?;
        if count[0] != 0 {
            env.get_int_array_region(&actors, 1, &mut work.actors)
                .ok()?;
        }
        let path = if path_length < 0 {
            None
        } else {
            let len = path_length as usize;
            size(&mut work.transfer, len)?;
            size(&mut work.path, len)?;
            if len != 0 {
                env.get_int_array_region(&transfer, 2, &mut work.transfer)
                    .ok()?;
            }
            for (cell, &value) in work.path.iter_mut().zip(&work.transfer) {
                *cell = value.try_into().ok()?;
            }
            Some(work.path.as_slice())
        };
        let state = match state {
            0 => MobPathState::Hunting,
            1 => MobPathState::Investigating,
            2 => MobPathState::Wandering,
            _ => MobPathState::Other,
        };
        let terrain = match policy {
            1 => TerrainRule::Normal,
            3 if state != MobPathState::Hunting || ai_target == -1 => TerrainRule::Normal,
            2 | 3 => {
                if map.is_null() || env.get_array_length(&map).ok()? != area {
                    return None;
                }
                size(&mut work.terrain, n)?;
                env.get_int_array_region(&map, 0, &mut work.terrain).ok()?;
                if policy == 2 {
                    TerrainRule::Wisp {
                        map: &work.terrain,
                        crystal,
                    }
                } else {
                    if distance.is_null() || env.get_array_length(&distance).ok()? != area {
                        return None;
                    }
                    TerrainRule::Guardian {
                        map: &work.terrain,
                        crystal,
                        target: ai_target.try_into().ok()?,
                    }
                }
            }
            _ => return None,
        };
        let result = work.navigation.plan(&LiveMob {
            width: width as usize,
            height: height as usize,
            position: position.try_into().ok()?,
            target: target.try_into().ok()?,
            state,
            path,
            passable: &work.pass,
            avoid: &work.avoid,
            open_space: &work.open,
            visible: &work.bytes,
            positions: &work.actors,
            flying: flying != 0,
            amok: amok != 0,
            large: large != 0,
            terrain,
        })?;
        let remaining = result.remaining_path.as_deref();
        let len = remaining.map_or(0, <[usize]>::len);
        if len > (cap - 2) as usize {
            return None;
        }
        size(&mut work.transfer, len + 2)?;
        work.transfer[0] = result.next_step.map_or(-1, |i| i as i32);
        work.transfer[1] = if remaining.is_some() { len as i32 } else { -1 };
        for (cell, &i) in work.transfer[2..]
            .iter_mut()
            .zip(remaining.unwrap_or_default())
        {
            *cell = i as i32;
        }
        let scratch = work.navigation.guardian_distance();
        if !scratch.is_empty() {
            env.set_int_array_region(&distance, 0, scratch).ok()?;
        }
        env.set_int_array_region(&transfer, 0, &work.transfer).ok()
    };
    jboolean::from(WORK.with(plan).is_some())
}
