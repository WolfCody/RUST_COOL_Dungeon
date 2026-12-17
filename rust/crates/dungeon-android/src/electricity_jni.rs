// SPDX-License-Identifier: GPL-3.0-or-later

use dungeon_core::{electricity::ConductionScratch, geometry::RectI};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint, JNI_FALSE, JNI_TRUE},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    current: Vec<i32>,
    water: Vec<u8>,
    solver: ConductionScratch,
}
thread_local! {static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Electricity_nativeSpread(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    current: JIntArray<'_>,
    water: JBooleanArray<'_>,
    bounds: JIntArray<'_>,
) -> jboolean {
    let run = |cell: &RefCell<Scratch>| -> Option<()> {
        if current.is_null() || water.is_null() || bounds.is_null() {
            return None;
        }
        let len = env.get_array_length(&current).ok()?;
        if env.get_array_length(&water).ok()? != len
            || env.get_array_length(&bounds).ok()? != 4
            || env.is_same_object(&current, &bounds).ok()?
        {
            return None;
        }
        let len: usize = len.try_into().ok()?;
        let mut scratch = cell.try_borrow_mut().ok()?;
        let Scratch {
            current: values,
            water: wet,
            solver,
        } = &mut *scratch;
        values.try_reserve(len.saturating_sub(values.len())).ok()?;
        wet.try_reserve(len.saturating_sub(wet.len())).ok()?;
        values.resize(len, 0);
        wet.resize(len, 0);
        env.get_int_array_region(&current, 0, values).ok()?;
        env.get_boolean_array_region(&water, 0, wet).ok()?;
        let mut rect = [0; 4];
        env.get_int_array_region(&bounds, 0, &mut rect).ok()?;
        let area = solver.spread(
            width.try_into().ok()?,
            values,
            wet,
            RectI::new(rect[0], rect[1], rect[2], rect[3]),
        )?;
        env.set_int_array_region(&bounds, 0, &[area.left, area.top, area.right, area.bottom])
            .ok()?;
        env.set_int_array_region(&current, 0, values).ok()?;
        Some(())
    };
    if SCRATCH.with(run).is_some() {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}
