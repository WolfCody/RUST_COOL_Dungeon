// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    grass_overlay::{Candidates, GrassInput, GrassOverlay},
    grid::Grid,
    rng::JavaRandom,
};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    overlay: GrassOverlay,
    map: Vec<i32>,
    patch: Vec<u8>,
    occupied: Vec<u8>,
    candidates: Vec<i32>,
    neighbours: Vec<i32>,
}
thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

fn resize<T: Copy + Default>(buffer: &mut Vec<T>, size: usize) -> Option<()> {
    buffer.try_reserve(size.saturating_sub(buffer.len())).ok()?;
    buffer.resize(size, T::default());
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_GrassPainter_nativePaint(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    width: jint,
    height: jint,
    mode: jint,
    candidates: JIntArray<'_>,
    count: jint,
    patch: JBooleanArray<'_>,
    occupied: JBooleanArray<'_>,
    neighbours: JIntArray<'_>,
    map: JIntArray<'_>,
    empty: jint,
    grass: jint,
    high: jint,
) -> jlong {
    let run = |cell: &RefCell<Buffers>| -> Option<i64> {
        let grid = Grid::new(width.try_into().ok()?, height.try_into().ok()?).ok()?;
        let n = grid.area();
        let count = usize::try_from(count).ok()?;
        if patch.is_null()
            || occupied.is_null()
            || map.is_null()
            || candidates.is_null()
            || neighbours.is_null()
            || env.get_array_length(&patch).ok()? as usize != n
            || (env.get_array_length(&occupied).ok()? as usize) < n
            || env.get_array_length(&map).ok()? as usize != n
            || (env.get_array_length(&candidates).ok()? as usize) < count
        {
            return None;
        }
        let mut buffer = cell.try_borrow_mut().ok()?;
        let Buffers {
            overlay,
            map: tiles,
            patch: mask,
            occupied: blocked,
            candidates: cells,
            neighbours: offsets,
        } = &mut *buffer;
        resize(tiles, n)?;
        resize(mask, n)?;
        resize(blocked, n)?;
        resize(cells, count)?;
        resize(offsets, env.get_array_length(&neighbours).ok()? as usize)?;
        env.get_int_array_region(&map, 0, tiles).ok()?;
        env.get_boolean_array_region(&patch, 0, mask).ok()?;
        env.get_boolean_array_region(&occupied, 0, blocked).ok()?;
        if count != 0 {
            env.get_int_array_region(&candidates, 0, cells).ok()?;
        }
        if !offsets.is_empty() {
            env.get_int_array_region(&neighbours, 0, offsets).ok()?;
        }
        let candidates = match mode {
            0 => Candidates::WholeMap,
            1 => Candidates::Rooms(cells),
            2 => Candidates::Filtered(cells),
            _ => return None,
        };
        let mut rng = JavaRandom::after_draws(seed, draws.try_into().ok()?);
        overlay.paint(
            GrassInput {
                grid,
                candidates,
                patch: mask,
                occupied: blocked,
                neighbours: offsets,
                empty,
                grass,
                high_grass: high,
            },
            tiles,
            &mut rng,
        )?;
        env.set_int_array_region(&map, 0, tiles).ok()?;
        Some(rng.resume_seed())
    };
    BUFFERS.with(run).unwrap_or(-1)
}
