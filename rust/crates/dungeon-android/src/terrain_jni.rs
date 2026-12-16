// SPDX-License-Identifier: GPL-3.0-or-later
//! Array-region copies keep Java arrays unpinned across blob callbacks.
//! Re-read affected layers after callbacks, even on nested level updates.

use dungeon_core::{
    grid::Grid,
    terrain_masks::{cell_flags, last_cell, update_open, Floor, Masks},
};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    masks: Masks,
    map: Vec<i32>,
    flags: Vec<i32>,
}

thread_local! {
    static BUFFERS: RefCell<Scratch> = RefCell::new(Scratch::default());
}

fn with_buffers(run: impl FnOnce(&mut Scratch) -> Option<()>) -> jboolean {
    BUFFERS.with(|buffers| {
        let Ok(mut scratch) = buffers.try_borrow_mut() else {
            return 0;
        };
        jboolean::from(run(&mut scratch).is_some())
    })
}

fn grid(width: jint, len: jint) -> Option<Grid> {
    if width <= 0 || len <= 0 || len % width != 0 {
        return None;
    }
    Grid::new(width as usize, (len / width) as usize).ok()
}

fn read(env: &JNIEnv<'_>, array: &JBooleanArray<'_>, len: usize, dst: &mut Vec<u8>) -> Option<()> {
    if array.is_null() || env.get_array_length(array).ok()? as usize != len {
        return None;
    }
    dst.resize(len, 0);
    env.get_boolean_array_region(array, 0, dst).ok()
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeDecode(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    map: JIntArray<'_>,
    table: JIntArray<'_>,
    pass: JBooleanArray<'_>,
    los: JBooleanArray<'_>,
    fire: JBooleanArray<'_>,
    secret: JBooleanArray<'_>,
    solid: JBooleanArray<'_>,
    avoid: JBooleanArray<'_>,
    water: JBooleanArray<'_>,
    pit: JBooleanArray<'_>,
) -> jboolean {
    with_buffers(|s| {
        let len = env.get_array_length(&map).ok()?;
        let outputs = [pass, los, fire, secret, solid, avoid, water, pit];
        if len == 0 {
            return None;
        }
        for array in &outputs {
            if array.is_null() || env.get_array_length(array).ok()? != len {
                return None;
            }
        }
        s.map.resize(len as usize, 0);
        env.get_int_array_region(&map, 0, &mut s.map).ok()?;
        s.flags
            .resize(env.get_array_length(&table).ok()? as usize, 0);
        env.get_int_array_region(&table, 0, &mut s.flags).ok()?;
        s.masks.decode(&s.map, &s.flags)?;
        for (array, values) in outputs.iter().zip(&s.masks.layers) {
            env.set_boolean_array_region(array, 0, values).ok()?;
        }
        Some(())
    })
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeFinish(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    sewer_map: JIntArray<'_>,
    room_top: jint,
    pass: JBooleanArray<'_>,
    los: JBooleanArray<'_>,
    fire: JBooleanArray<'_>,
    solid: JBooleanArray<'_>,
    avoid: JBooleanArray<'_>,
    pit: JBooleanArray<'_>,
    open: JBooleanArray<'_>,
) -> jboolean {
    with_buffers(|s| {
        let grid = grid(width, env.get_array_length(&open).ok()?)?;
        let n = grid.area();
        let layers = &mut s.masks.layers;
        for (i, array) in [(0, &pass), (1, &los), (4, &solid), (5, &avoid)] {
            read(&env, array, n, &mut layers[i])?;
        }
        let floor = if !sewer_map.is_null() {
            if env.get_array_length(&sewer_map).ok()? as usize != n {
                return None;
            }
            s.map.resize(n, 0);
            env.get_int_array_region(&sewer_map, 0, &mut s.map).ok()?;
            read(&env, &fire, n, &mut layers[2])?;
            Floor::Sewer
        } else if room_top > 0 {
            read(&env, &pit, n, &mut layers[7])?;
            Floor::Last {
                room_top: room_top as usize,
            }
        } else {
            Floor::Regular
        };
        s.masks.finish(grid, floor, &s.map)?;
        for (i, array) in [(0, &pass), (1, &los), (4, &solid), (5, &avoid)] {
            env.set_boolean_array_region(array, 0, &s.masks.layers[i])
                .ok()?;
        }
        if floor == Floor::Sewer {
            env.set_boolean_array_region(&fire, 0, &s.masks.layers[2])
                .ok()?;
        }
        env.set_boolean_array_region(&open, 0, &s.masks.open).ok()
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeDiscover(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    map: JIntArray<'_>,
    room_top: jint,
    discoverable: JBooleanArray<'_>,
    visited: JBooleanArray<'_>,
) -> jboolean {
    with_buffers(|s| {
        let grid = grid(width, env.get_array_length(&map).ok()?)?;
        if env.get_array_length(&discoverable).ok()? as usize != grid.area() {
            return None;
        }
        s.map.resize(grid.area(), 0);
        env.get_int_array_region(&map, 0, &mut s.map).ok()?;
        if room_top > 0 {
            read(&env, &visited, grid.area(), &mut s.masks.visited)?;
        }
        s.masks
            .clean_walls(grid, &s.map, (room_top > 0).then_some(room_top as usize))?;
        if room_top > 0 {
            env.set_boolean_array_region(&visited, 0, &s.masks.visited)
                .ok()?;
        }
        env.set_boolean_array_region(&discoverable, 0, &s.masks.discoverable)
            .ok()
    })
}

// Transfer only the clipped rows around the edit. Scratch indices retain their
// original positions within a 5x5 or 3x3 square even at the corners.
fn window(
    grid: Grid,
    x: usize,
    y: usize,
    radius: usize,
) -> impl Iterator<Item = (jint, std::ops::Range<usize>)> {
    let left = x.saturating_sub(radius);
    let count = (x + radius + 1).min(grid.width()) - left;
    (y.saturating_sub(radius)..(y + radius + 1).min(grid.height())).map(move |row| {
        let first = (row + radius - y) * (2 * radius + 1) + (left + radius - x);
        ((row * grid.width() + left) as jint, first..first + count)
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeOpen(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    cell: jint,
    solid: JBooleanArray<'_>,
    open: JBooleanArray<'_>,
) -> jboolean {
    let run = || -> Option<()> {
        let grid = grid(width, env.get_array_length(&open).ok()?)?;
        if env.get_array_length(&solid).ok()? as usize != grid.area() {
            return None;
        }
        let cell = usize::try_from(cell).ok()?;
        let (x, y) = grid.coordinates_of(cell)?;
        let mut walls = [1; 25];
        let mut space = [0; 9];
        for (start, range) in window(grid, x, y, 2) {
            env.get_boolean_array_region(&solid, start, &mut walls[range])
                .ok()?;
        }
        for (start, range) in window(grid, x, y, 1) {
            env.get_boolean_array_region(&open, start, &mut space[range])
                .ok()?;
        }
        update_open(grid, cell, &walls, &mut space)?;
        for (start, range) in window(grid, x, y, 1) {
            env.set_boolean_array_region(&open, start, &space[range])
                .ok()?;
        }
        Some(())
    };
    jboolean::from(run().is_some())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeLastCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    len: jint,
    room_top: jint,
    cell: jint,
    pit: jboolean,
) -> jint {
    let Some(change) =
        grid(width, len).and_then(|g| last_cell(g, room_top as usize, cell as usize, pit != 0))
    else {
        return -1;
    };
    i32::from(change.wall)
        | match change.discovery {
            None => 0,
            Some(false) => 2,
            Some(true) => 4,
        }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_TerrainMasks_nativeCellFlags(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    tile: jint,
    flags: jint,
    sewer: jboolean,
) -> jint {
    cell_flags(tile, flags, sewer != 0)
}
