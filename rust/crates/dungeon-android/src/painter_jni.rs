// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::painter::{paint, Shape};
use jni::{
    objects::{JClass, JIntArray, ReleaseMode},
    sys::{jboolean, jint},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_painters_Painter_nativePaint(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    map: JIntArray<'_>,
    stride: jint,
    kind: jint,
    x: jint,
    y: jint,
    a: jint,
    b: jint,
    value: jint,
) -> jboolean {
    let shape = match kind {
        0 => Shape::Line(a, b),
        1 => Shape::Ellipse(a, b),
        2 => Shape::Diamond(a, b),
        _ => return 0,
    };
    if map.is_null() || !matches!(env.get_array_length(&map), Ok(1..=1_048_576)) {
        return 0;
    }
    // SAFETY: generation exclusively owns level.map. The bounded painter performs
    // no allocation, blocking, callbacks or JNI calls before the guard drops.
    let Ok(mut cells) = (unsafe { env.get_array_elements_critical(&map, ReleaseMode::CopyBack) })
    else {
        return 0;
    };
    paint(&mut cells, stride as usize, x, y, shape, value) as jboolean
}
