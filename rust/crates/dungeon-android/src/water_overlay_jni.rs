// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{
    grid::Grid,
    water_overlay::{WaterCells, WaterPlan},
};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    map: Vec<i32>,
    lake: Vec<u8>,
    cells: Vec<i32>,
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
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_WaterPainter_nativePaint(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    mode: jint,
    cells: JIntArray<'_>,
    count: jint,
    lake: JBooleanArray<'_>,
    map: JIntArray<'_>,
    empty: jint,
    water: jint,
) -> jboolean {
    let run = |cell: &RefCell<Buffers>| -> Option<()> {
        let grid = Grid::new(width.try_into().ok()?, height.try_into().ok()?).ok()?;
        let n = grid.area();
        let count = usize::try_from(count).ok()?;
        if lake.is_null()
            || map.is_null()
            || cells.is_null()
            || env.get_array_length(&lake).ok()? as usize != n
            || env.get_array_length(&map).ok()? as usize != n
            || (env.get_array_length(&cells).ok()? as usize) < count
        {
            return None;
        }
        let mut buffer = cell.try_borrow_mut().ok()?;
        let Buffers {
            map: tiles,
            lake: mask,
            cells: candidates,
        } = &mut *buffer;
        resize(candidates, count)?;
        if count != 0 {
            env.get_int_array_region(&cells, 0, candidates).ok()?;
        }
        let cells = match mode {
            0 => WaterCells::All,
            1 => WaterCells::Rectangles(candidates),
            2 => WaterCells::Points(candidates),
            _ => return None,
        };
        let plan = WaterPlan::new(grid, cells)?;
        let span = plan.span();
        if span.is_empty() {
            return Some(());
        }
        let start = i32::try_from(span.start).ok()?;
        resize(tiles, span.len())?;
        resize(mask, span.len())?;
        env.get_int_array_region(&map, start, tiles).ok()?;
        env.get_boolean_array_region(&lake, start, mask).ok()?;
        plan.paint(mask, tiles, empty, water)?;
        env.set_int_array_region(&map, start, tiles).ok()
    };
    jboolean::from(BUFFERS.with(run).is_some())
}
