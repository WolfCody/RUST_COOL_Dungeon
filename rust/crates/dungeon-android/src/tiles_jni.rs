// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_render::tiles::{Projection, PALETTE};
use jni::{
    objects::{JByteArray, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

thread_local! {static WORK: RefCell<Projection> = RefCell::default();}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_fps_FpsLevelSnapshot_nativeProjectTiles(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    mining: jboolean,
    depth: jint,
    map: JIntArray<'_>,
    variance: JByteArray<'_>,
    palette: JIntArray<'_>,
    floors: JIntArray<'_>,
    walls: JIntArray<'_>,
) -> jint {
    WORK.with(|slot| {
        let mut work = slot.try_borrow_mut().ok()?;
        let n = env.get_array_length(&map).ok()?;
        if !(1..=1_048_576).contains(&n)
            || env.get_array_length(&floors).ok()? != n
            || env.get_array_length(&walls).ok()? != n
            || env.get_array_length(&palette).ok()? as usize != PALETTE
        {
            return None;
        }
        let count = if variance.is_null() {
            0
        } else {
            env.get_array_length(&variance).ok()?.min(n)
        };
        work.variance.resize(count as usize, 0);
        if count > 0 {
            env.get_byte_array_region(&variance, 0, &mut work.variance)
                .ok()?;
        }
        let read = |array: &JIntArray<'_>, dst: &mut Vec<i32>, len: usize| {
            dst.resize(len, 0);
            env.get_int_array_region(array, 0, dst).ok()
        };
        read(&map, &mut work.map, n as usize)?;
        read(&palette, &mut work.palette, PALETTE)?;
        read(&floors, &mut work.floors, n as usize)?;
        read(&walls, &mut work.walls, n as usize)?;
        let changed = work.project(width.try_into().ok()?, mining != 0, depth)?;
        if changed {
            env.set_int_array_region(&floors, 0, &work.floors).ok()?;
            env.set_int_array_region(&walls, 0, &work.walls).ok()?;
        }
        Some(i32::from(changed))
    })
    .unwrap_or(-1)
}
