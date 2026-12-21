// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::heap_order::HeapOrder;
use jni::{
    objects::{JClass, JIntArray},
    sys::jint,
    JNIEnv,
};
use std::cell::RefCell;

thread_local! {static WORK: RefCell<(Vec<i32>,HeapOrder)> = RefCell::default();}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_fps_FpsLevelSnapshot_nativeHeapOrder(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    origin: jint,
    limit: jint,
    rows: JIntArray<'_>,
    size: jint,
) -> jint {
    if rows.is_null() || !(1..=1_048_576).contains(&size) {
        return -1;
    }
    WORK.with(|slot| {
        let mut temp = slot.try_borrow_mut().ok()?;
        let (data, order) = &mut *temp;
        let len = size * 3;
        if env.get_array_length(&rows).ok()? < len {
            return None;
        }
        data.resize(len as usize, 0);
        env.get_int_array_region(&rows, 0, data).ok()?;
        let count = order.select(width, origin, limit.try_into().ok()?, data)?;
        env.set_int_array_region(&rows, 0, &data[..count]).ok()?;
        Some(count as i32)
    })
    .unwrap_or(-1)
}
