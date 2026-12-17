// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    rng::weighted_index,
    trap_placement::{Candidates, Input, TrapPlacement},
};
use jni::{
    objects::{JBooleanArray, JClass, JFloatArray, JIntArray, JObject, JValue},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    planner: TrapPlacement,
    map: Vec<i32>,
    flags: Vec<i32>,
    cells: Vec<i32>,
    weights: Vec<f32>,
}
thread_local! { static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default()); }

fn read(env: &JNIEnv<'_>, a: &JIntArray<'_>, out: &mut Vec<i32>, n: usize) -> Option<()> {
    if a.is_null() || (env.get_array_length(a).ok()? as usize) < n {
        return None;
    }
    out.try_reserve(n.saturating_sub(out.len())).ok()?;
    out.resize(n, 0);
    if n != 0 {
        env.get_int_array_region(a, 0, out).ok()?;
    }
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_TrapPainter_nativePaint(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    mode: jint,
    cells: JIntArray<'_>,
    count: jint,
    map: JIntArray<'_>,
    flags: JIntArray<'_>,
    passable: JBooleanArray<'_>,
    circle: JIntArray<'_>,
    empty: jint,
    passable_flag: jint,
    requested: jint,
    extra: jboolean,
    weights: JFloatArray<'_>,
    bridge: JObject<'_>,
) -> jboolean {
    let mut started = false;
    let run = |cell: &RefCell<Buffers>| -> Option<()> {
        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        let n = w.checked_mul(h)?;
        if map.is_null()
            || flags.is_null()
            || weights.is_null()
            || circle.is_null()
            || passable.is_null()
            || bridge.is_null()
            || env.get_array_length(&map).ok()? as usize != n
            || env.get_array_length(&passable).ok()? as usize != n
            || env.get_array_length(&circle).ok()? != 4
        {
            return None;
        }
        let mut b = cell.try_borrow_mut().ok()?;
        let Buffers {
            planner,
            map: tiles,
            flags: table,
            cells: coords,
            weights: chances,
        } = &mut *b;
        let flag_count = env.get_array_length(&flags).ok()? as usize;
        read(&env, &map, tiles, n)?;
        read(&env, &flags, table, flag_count)?;
        read(&env, &cells, coords, count.try_into().ok()?)?;
        let mut offsets = [0; 4];
        env.get_int_array_region(&circle, 0, &mut offsets).ok()?;
        let count = env.get_array_length(&weights).ok()? as usize;
        chances
            .try_reserve(count.saturating_sub(chances.len()))
            .ok()?;
        chances.resize(count, 0.0);
        if count != 0 {
            env.get_float_array_region(&weights, 0, chances).ok()?;
        }
        let sum = chances.iter().fold(0.0_f32, |s, &v| s + v.max(0.0));
        if chances.iter().any(|x| !x.is_finite()) || !sum.is_finite() || sum <= 0.0 {
            return None;
        }
        let candidates = match mode {
            0 => Candidates::All,
            1 => Candidates::Rectangles(coords),
            2 => Candidates::Explicit(coords),
            _ => return None,
        };
        planner.prepare(Input {
            width: w,
            height: h,
            map: tiles,
            flags: table,
            circle: &offsets,
            empty,
            passable_flag,
            candidates,
            requested,
        })?;
        // This is the commit point. Never replay the Java body after callbacks
        // have started (they can consume RNG, mutate inventory or throw).
        started = true;
        env.set_boolean_array_region(&passable, 0, planner.passable())
            .ok()?;
        let reveal = env
            .call_method(&bridge, "begin", "(I)F", &[JValue::Int(planner.base())])
            .ok()?
            .f()
            .ok()?;
        for iteration in 0..planner.count(extra != 0) {
            let unit = env
                .call_method(&bridge, "unit", "()F", &[])
                .ok()?
                .f()
                .ok()?;
            let kind = weighted_index(chances, |sum| unit * sum).map_or(-1, |i| i as i32);
            let (all, open) = planner.lengths();
            let choice = env
                .call_method(
                    &bridge,
                    "select",
                    "(III)I",
                    &[
                        JValue::Int(kind),
                        JValue::Int(all.try_into().ok()?),
                        JValue::Int(open.try_into().ok()?),
                    ],
                )
                .ok()?
                .i()
                .ok()?;
            let prefer_open = choice < 0;
            let rank = (choice as u32 & 0x7fff_ffff) as usize;
            let pos = planner.take(prefer_open, rank)?;
            let visible = planner.reveal(iteration, reveal);
            env.call_method(
                &bridge,
                "place",
                "(IZ)V",
                &[
                    JValue::Int(pos.try_into().ok()?),
                    JValue::Bool(u8::from(visible)),
                ],
            )
            .ok()?;
        }
        Some(())
    };
    let result = BUFFERS.with(run);
    if result.is_none() && started {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new(
                "java/lang/IllegalStateException",
                "Trap placement callback failed",
            );
        }
        return 1;
    }
    jboolean::from(result.is_some())
}
