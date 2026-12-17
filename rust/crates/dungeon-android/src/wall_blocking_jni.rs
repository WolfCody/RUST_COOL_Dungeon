// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_render::wall_blocking::{Update, Walls};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray},
    sys::{jboolean, jint, jlong},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    tiles: Vec<i32>,
    masks: [Vec<u8>; 3],
    data: Vec<i32>,
}
thread_local! {static SCRATCH:RefCell<Scratch>=RefCell::new(Scratch::default());}
fn resize<T: Default + Clone>(v: &mut Vec<T>, n: usize) -> Option<()> {
    v.try_reserve(n.saturating_sub(v.len())).ok()?;
    v.resize(n, T::default());
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_tiles_WallBlockingTilemap_nativeUpdate(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    map: JIntArray<'_>,
    visited: JBooleanArray<'_>,
    mapped: JBooleanArray<'_>,
    discoverable: JBooleanArray<'_>,
    mining: jboolean,
    boss: jboolean,
    output: JIntArray<'_>,
    mode: jint,
    x: jint,
    y: jint,
    dx: jint,
    dy: jint,
) -> jlong {
    let run = |slot: &RefCell<Scratch>| -> Option<i64> {
        if map.is_null() || output.is_null() || env.is_same_object(&map, &output).ok()? {
            return None;
        }
        let len = env.get_array_length(&map).ok()?;
        if env.get_array_length(&output).ok()? != len {
            return None;
        }
        let n: usize = len.try_into().ok()?;
        let width: usize = width.try_into().ok()?;
        if width == 0 || n == 0 || n % width != 0 {
            return None;
        }
        let request = match mode {
            0 => Update::Full,
            1 => Update::Cell(x.try_into().ok()?),
            2 => Update::Area {
                x: x.try_into().ok()?,
                y: y.try_into().ok()?,
                dx: dx.try_into().ok()?,
                dy: dy.try_into().ok()?,
            },
            _ => return None,
        };
        // Load only rows touched by the request and its visibility halo.
        // A wrapped area can touch an extra row. Include that row in the
        // output read so a dirty rectangle never writes stale gap cells.
        let height = n / width;
        let target = match request {
            Update::Full => 0..n,
            Update::Cell(i) if i < n => i..i + 1,
            Update::Area { x, y, dx, dy }
                if x < width && dx < width && y < height && dy < height =>
            {
                let rows = (y + dy + 1)
                    .saturating_add(usize::from(x + dx >= width))
                    .min(height);
                y * width..rows * width
            }
            _ => return None,
        };
        let start = target.start.saturating_sub(width + 1);
        let end = target.end.saturating_add(2 * width).min(n);
        let mut s = slot.try_borrow_mut().ok()?;
        let Scratch { tiles, masks, data } = &mut *s;
        resize(tiles, n)?;
        resize(data, n)?;
        env.get_int_array_region(&map, start as i32, &mut tiles[start..end])
            .ok()?;
        for (k, (src, v)) in [visited, mapped, discoverable]
            .iter()
            .zip(masks.iter_mut())
            .enumerate()
        {
            if src.is_null() || env.get_array_length(src).ok()? != len {
                return None;
            }
            resize(v, n)?;
            if mode == 0 || k < 2 {
                env.get_boolean_array_region(src, start as i32, &mut v[start..end])
                    .ok()?;
            }
        }
        let [visited, mapped, discoverable] = masks;
        let walls = Walls {
            width,
            tiles,
            visited,
            mapped,
            discoverable,
            mining: mining != 0,
            halls_boss: boss != 0,
        };
        if mode != 0 {
            env.get_int_array_region(&output, target.start as i32, &mut data[target])
                .ok()?;
        }
        let Some((first, last)) = walls.update(data, request).ok()? else {
            return Some(-2);
        };
        env.set_int_array_region(&output, first as i32, &data[first..=last])
            .ok()?;
        Some(((first as i64) << 32) | last as i64)
    };
    SCRATCH.with(run).unwrap_or(-1)
}
