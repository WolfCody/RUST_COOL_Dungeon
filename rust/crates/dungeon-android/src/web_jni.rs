// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    geometry::RectI,
    web::{self, WebArea},
};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    current: Vec<i32>,
    next: Vec<i32>,
    expired: Vec<i32>,
    solid: Vec<u8>,
    fire: Vec<u8>,
}
thread_local! {static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());}

fn resize<T: Clone + Default>(v: &mut Vec<T>, n: usize) -> Option<()> {
    v.try_reserve(n.saturating_sub(v.len())).ok()?;
    v.resize(n, T::default());
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Web_nativeDecay(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    current: JIntArray<'_>,
    next: JIntArray<'_>,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    events: JIntArray<'_>,
) -> jint {
    let run = |slot: &RefCell<Scratch>| -> Option<i32> {
        if current.is_null()
            || next.is_null()
            || events.is_null()
            || env.is_same_object(&current, &next).ok()?
            || env.is_same_object(&current, &events).ok()?
            || env.is_same_object(&next, &events).ok()?
        {
            return None;
        }
        let len = env.get_array_length(&current).ok()?;
        if env.get_array_length(&next).ok()? != len || env.get_array_length(&events).ok()? <= len {
            return None;
        }
        let area = WebArea::new(
            len.try_into().ok()?,
            width.try_into().ok()?,
            RectI::new(left, top, right, bottom),
        )?;
        let span = area.span();
        let start = span.start as i32;
        let mut scratch = slot.try_borrow_mut().ok()?;
        let Scratch {
            current: src,
            next: dst,
            expired,
            ..
        } = &mut *scratch;
        resize(src, span.len())?;
        resize(dst, span.len())?;
        resize(expired, span.len() + 1)?;
        env.get_int_array_region(&current, start, src).ok()?;
        env.get_int_array_region(&next, start, dst).ok()?;
        let (volume, count) = area.tick(src, dst, &mut expired[1..])?;
        expired[0] = volume;
        env.set_int_array_region(&events, 0, &expired[..=count])
            .ok()?;
        env.set_int_array_region(&next, start, dst).ok()?;
        Some(count as i32)
    };
    SCRATCH.with(run).unwrap_or(-1)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Web_nativeOverlay(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    current: JIntArray<'_>,
    solid: JBooleanArray<'_>,
    fire: JBooleanArray<'_>,
) -> jboolean {
    let run = |slot: &RefCell<Scratch>| -> Option<()> {
        if current.is_null()
            || solid.is_null()
            || fire.is_null()
            || env.is_same_object(&solid, &fire).ok()?
        {
            return None;
        }
        let len = env.get_array_length(&current).ok()?;
        if env.get_array_length(&solid).ok()? != len || env.get_array_length(&fire).ok()? != len {
            return None;
        }
        let n = len.try_into().ok()?;
        let mut scratch = slot.try_borrow_mut().ok()?;
        let Scratch {
            current: src,
            solid: s,
            fire: f,
            ..
        } = &mut *scratch;
        resize(src, n)?;
        resize(s, n)?;
        resize(f, n)?;
        env.get_int_array_region(&current, 0, src).ok()?;
        env.get_boolean_array_region(&solid, 0, s).ok()?;
        env.get_boolean_array_region(&fire, 0, f).ok()?;
        web::overlay(src, s, f)?;
        env.set_boolean_array_region(&solid, 0, s).ok()?;
        env.set_boolean_array_region(&fire, 0, f).ok()?;
        Some(())
    };
    SCRATCH.with(run).is_some() as jboolean
}
