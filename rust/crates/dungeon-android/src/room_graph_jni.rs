// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_pathfinding::room_graph::{build_path, HiddenDoorGraph, HiddenDoorRequest, RoomGraph};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    graph: RoomGraph,
    hidden: HiddenDoorGraph,
    destinations: Vec<i32>,
    offsets: Vec<i32>,
    edges: Vec<i32>,
    costs: Vec<i32>,
    distances: Vec<i32>,
    result: Vec<i32>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

fn resize(buffer: &mut Vec<i32>, size: usize) -> Option<()> {
    buffer.try_reserve(size.saturating_sub(buffer.len())).ok()?;
    buffer.resize(size, 0);
    Some(())
}

fn fits(env: &JNIEnv<'_>, array: &JIntArray<'_>, count: usize) -> Option<()> {
    if array.is_null() || (env.get_array_length(array).ok()? as usize) < count {
        return None;
    }
    Some(())
}

fn read(
    env: &JNIEnv<'_>,
    array: &JIntArray<'_>,
    buffer: &mut Vec<i32>,
    count: usize,
) -> Option<()> {
    fits(env, array, count)?;
    resize(buffer, count)?;
    if count != 0 {
        env.get_int_array_region(array, 0, buffer).ok()?;
    }
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_Graph_nativeDistances(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    n: jint,
    m: jint,
    focus: jint,
    offsets: JIntArray<'_>,
    edges: JIntArray<'_>,
    costs: JIntArray<'_>,
    distances: JIntArray<'_>,
) -> jboolean {
    let run = |cell: &RefCell<Buffers>| -> Option<()> {
        let (n, m) = (usize::try_from(n).ok()?, usize::try_from(m).ok()?);
        fits(&env, &distances, n)?;
        let mut buffer = cell.try_borrow_mut().ok()?;
        let Buffers {
            graph,
            offsets: off,
            edges: links,
            costs: weights,
            distances: dist,
            ..
        } = &mut *buffer;
        read(&env, &offsets, off, n.checked_add(1)?)?;
        read(&env, &edges, links, m)?;
        read(&env, &costs, weights, n)?;
        resize(dist, n)?;
        graph.distances(off, links, weights, focus.try_into().ok()?, dist)?;
        env.set_int_array_region(&distances, 0, dist).ok()
    };
    jboolean::from(BUFFERS.with(run).is_some())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_Graph_nativePath(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    n: jint,
    m: jint,
    from: jint,
    to: jint,
    offsets: JIntArray<'_>,
    edges: JIntArray<'_>,
    distances: JIntArray<'_>,
    output: JIntArray<'_>,
) -> jint {
    let run = |cell: &RefCell<Buffers>| -> Option<i32> {
        let (n, m) = (usize::try_from(n).ok()?, usize::try_from(m).ok()?);
        fits(&env, &output, n)?;
        let mut buffer = cell.try_borrow_mut().ok()?;
        let Buffers {
            offsets: off,
            edges: links,
            distances: dist,
            result,
            ..
        } = &mut *buffer;
        read(&env, &offsets, off, n.checked_add(1)?)?;
        read(&env, &edges, links, m)?;
        read(&env, &distances, dist, n)?;
        if !build_path(
            off,
            links,
            dist,
            from.try_into().ok()?,
            to.try_into().ok()?,
            result,
        )? {
            return Some(-1);
        }
        if !result.is_empty() {
            env.set_int_array_region(&output, 0, result).ok()?;
        }
        i32::try_from(result.len()).ok()
    };
    BUFFERS.with(run).unwrap_or(-2)
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_Graph_nativeHiddenDoor(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    n: jint,
    m: jint,
    from: jint,
    to: jint,
    secrets: jboolean,
    offsets: JIntArray<'_>,
    edges: JIntArray<'_>,
    costs: JIntArray<'_>,
    destinations: JIntArray<'_>,
    output: JIntArray<'_>,
) -> jint {
    let run = |cell: &RefCell<Buffers>| -> Option<i32> {
        let (n, m) = (usize::try_from(n).ok()?, usize::try_from(m).ok()?);
        fits(&env, &output, n)?;
        let mut buffer = cell.try_borrow_mut().ok()?;
        let Buffers {
            hidden,
            offsets: off,
            edges: links,
            costs: weights,
            destinations: eligible,
            distances: dist,
            ..
        } = &mut *buffer;
        read(&env, &offsets, off, n.checked_add(1)?)?;
        read(&env, &edges, links, m)?;
        read(&env, &costs, weights, n)?;
        read(&env, &destinations, eligible, n)?;
        resize(dist, n)?;
        let reopen = hidden.evaluate(
            HiddenDoorRequest {
                offsets: off,
                edges: links,
                costs: weights,
                destinations: eligible,
                from: from.try_into().ok()?,
                to: to.try_into().ok()?,
                secrets: secrets != 0,
            },
            dist,
        )?;
        env.set_int_array_region(&output, 0, dist).ok()?;
        Some(i32::from(reopen))
    };
    BUFFERS.with(run).unwrap_or(-1)
}
