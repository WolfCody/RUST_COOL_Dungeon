// SPDX-License-Identifier: GPL-3.0-or-later
//! One campaign stream handoff per maze. A negative reply leaves Java RNG state intact.
use dungeon_core::{grid::Grid, maze::Maze, rng::JavaRandom};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray, JObjectArray},
    sys::{jboolean, jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    maze: Maze,
    input: Vec<i32>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_features_Maze_nativeGenerate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    diagonals: jboolean,
    columns: JObjectArray<'_>,
    height: jint,
    doors: JIntArray<'_>,
    terrain: JIntArray<'_>,
    left: jint,
    top: jint,
    stride: jint,
    wall: jint,
) -> jlong {
    let generate = |buffers: &RefCell<Buffers>| -> Option<i64> {
        let mut borrow = buffers.try_borrow_mut().ok()?;
        let Buffers { maze, input } = &mut *borrow;
        let width = env.get_array_length(&columns).ok()? as usize;
        let grid = Grid::new(width, usize::try_from(height).ok()?).ok()?;
        maze.reset(grid)?;
        let existing = doors.is_null() && terrain.is_null();
        for x in 0..width {
            let col = JBooleanArray::from(env.get_object_array_element(&columns, x as jint).ok()?);
            let col = env.auto_local(col);
            if col.is_null() || env.get_array_length(&*col).ok()? != height {
                return None;
            }
            if existing {
                env.get_boolean_array_region(&col, 0, maze.column_mut(x)?)
                    .ok()?;
            }
        }
        if !existing {
            let source = if doors.is_null() { &terrain } else { &doors };
            let count = env.get_array_length(source).ok()? as usize;
            input.clear();
            input.try_reserve(count).ok()?;
            input.resize(count, 0);
            if count != 0 {
                env.get_int_array_region(source, 0, input).ok()?;
            }
            if !doors.is_null() {
                maze.room(input)?;
            } else {
                maze.terrain(
                    input,
                    usize::try_from(left).ok()?,
                    usize::try_from(top).ok()?,
                    usize::try_from(stride).ok()?,
                    wall,
                )?;
            }
        }
        let mut rng = JavaRandom::after_draws(seed, u64::try_from(draws).ok()?);
        maze.grow(&mut rng, diagonals != 0);
        for x in 0..width {
            let col = JBooleanArray::from(env.get_object_array_element(&columns, x as jint).ok()?);
            let col = env.auto_local(col);
            env.set_boolean_array_region(&col, 0, maze.column_mut(x)?)
                .ok()?;
        }
        Some(rng.resume_seed())
    };
    BUFFERS.with(generate).unwrap_or(-1)
}
