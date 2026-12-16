// SPDX-License-Identifier: GPL-3.0-or-later
//! One RNG handoff covers every retry. Painting takes a fresh copy of the
//! Java-owned mask because individual rooms may edit it after generation.

use dungeon_core::{grid::Grid, rng::JavaRandom};
use dungeon_pathfinding::patch_room::{self, Kind, RoomBuffers};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    rooms: RoomBuffers,
    ints: Vec<i32>,
    mask: Vec<u8>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

fn grid_for(env: &JNIEnv<'_>, width: i32, height: i32, mask: &JBooleanArray<'_>) -> Option<Grid> {
    let grid = Grid::new(width.try_into().ok()?, height.try_into().ok()?).ok()?;
    if mask.is_null() || grid.area() != env.get_array_length(mask).ok()? as usize {
        return None;
    }
    Some(grid)
}

fn resize<T: Copy + Default>(buffer: &mut Vec<T>, size: usize) -> Option<()> {
    buffer.try_reserve(size.saturating_sub(buffer.len())).ok()?;
    buffer.resize(size, T::default());
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_rooms_standard_PatchRoom_nativeSetup(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    kind: jint,
    width: jint,
    height: jint,
    doors: JIntArray<'_>,
    output: JBooleanArray<'_>,
) -> jlong {
    let run = |cell: &RefCell<Buffers>| -> Option<i64> {
        let grid = grid_for(&env, width, height, &output)?;
        let kind = Kind::from_id(kind)?;
        let mut borrow = cell.try_borrow_mut().ok()?;
        let Buffers { rooms, ints, .. } = &mut *borrow;
        let count = env.get_array_length(&doors).ok()? as usize;
        resize(ints, count)?;
        if count != 0 {
            env.get_int_array_region(&doors, 0, ints).ok()?;
        }
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        let result = rooms.generate(grid, kind, ints, &mut rng)?;
        env.set_boolean_array_region(&output, 0, result).ok()?;
        Some(rng.resume_seed())
    };
    BUFFERS.with(run).unwrap_or(-1)
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_rooms_standard_PatchRoom_nativePaint(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    patch: JBooleanArray<'_>,
    map: JIntArray<'_>,
    left: jint,
    top: jint,
    stride: jint,
    terrain: jint,
) -> jboolean {
    let run = |cell: &RefCell<Buffers>| -> Option<()> {
        let grid = grid_for(&env, width, height, &patch)?;
        if left < 0 || top < 0 || left.checked_add(width)? > stride || map.is_null() {
            return None;
        }
        let first = top.checked_mul(stride)?.checked_add(left)?;
        let span = (height - 1).checked_mul(stride)?.checked_add(width)?;
        if first.checked_add(span)? > env.get_array_length(&map).ok()? {
            return None;
        }
        let mut borrow = cell.try_borrow_mut().ok()?;
        let Buffers { mask, ints, .. } = &mut *borrow;
        resize(mask, grid.area())?;
        resize(ints, span as usize)?;
        env.get_boolean_array_region(&patch, 0, mask).ok()?;
        env.get_int_array_region(&map, first, ints).ok()?;
        patch_room::paint(grid, mask, ints, stride as usize, terrain)?;
        env.set_int_array_region(&map, first, ints).ok()
    };
    jboolean::from(BUFFERS.with(run).is_some())
}
