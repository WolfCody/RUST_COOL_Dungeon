// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_render::fog::Fog;
use jni::{
    objects::{JBooleanArray, JByteBuffer, JClass, JIntArray},
    sys::{jboolean, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Scratch {
    tiles: Vec<i32>,
    masks: [Vec<u8>; 4],
    rects: Vec<i32>,
}
thread_local! { static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default()); }

fn resize<T: Default + Clone>(v: &mut Vec<T>, n: usize) -> Option<()> {
    v.try_reserve(n.saturating_sub(v.len())).ok()?;
    v.resize(n, T::default());
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_tiles_FogOfWar_nativePaint(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    tiles: JIntArray<'_>,
    visible: JBooleanArray<'_>,
    visited: JBooleanArray<'_>,
    mapped: JBooleanArray<'_>,
    discoverable: JBooleanArray<'_>,
    rects: JIntArray<'_>,
    words: jint,
    bright: jboolean,
    stride: jint,
    buffer: JByteBuffer<'_>,
) -> jboolean {
    let run = |slot: &RefCell<Scratch>| -> Option<()> {
        if tiles.is_null()
            || rects.is_null()
            || buffer.is_null()
            || words <= 0
            || words % 4 != 0
            || env.get_array_length(&rects).ok()? < words
        {
            return None;
        }
        let mut scratch = slot.try_borrow_mut().ok()?;
        let Scratch {
            tiles: map,
            masks,
            rects: regions,
        } = &mut *scratch;
        let n = env.get_array_length(&tiles).ok()? as usize;
        resize(map, n)?;
        resize(regions, words as usize)?;
        env.get_int_array_region(&tiles, 0, map).ok()?;
        env.get_int_array_region(&rects, 0, regions).ok()?;
        for (array, mask) in [visible, visited, mapped, discoverable]
            .iter()
            .zip(masks.iter_mut())
        {
            if array.is_null() || env.get_array_length(array).ok()? as usize != n {
                return None;
            }
            resize(mask, n)?;
            env.get_boolean_array_region(array, 0, mask).ok()?;
        }
        let [visible, visited, mapped, discoverable] = masks;
        let fog = Fog {
            width: width.try_into().ok()?,
            tiles: map,
            visible,
            visited,
            mapped,
            discoverable,
        };
        let capacity = env.get_direct_buffer_capacity(&buffer).ok()?;
        let address = env.get_direct_buffer_address(&buffer).ok()?;
        if capacity > isize::MAX as usize || address.is_null() {
            return None;
        }
        // SAFETY: the private caller owns the writable direct Pixmap on the GL thread.
        // No Java calls or pointer retention while the mutable slice is live.
        let pixels = unsafe { std::slice::from_raw_parts_mut(address, capacity) };
        fog.paint(regions, bright != 0, stride.try_into().ok()?, pixels)
    };
    u8::from(SCRATCH.with(run).is_some())
}
