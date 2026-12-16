use dungeon_fps::title_menu as menu;
use jni::objects::{JByteArray, JClass, JFloatArray};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_WolfTitleBridge_nativeLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jfloat,
    height: jfloat,
    left: jfloat,
    top: jfloat,
    right: jfloat,
    bottom: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    if env.get_array_length(&output).ok() != Some((menu::BOXES * 4) as i32) {
        return 0;
    }
    let Some(boxes) = menu::layout([width, height], [left, top, right, bottom]) else {
        return 0;
    };
    let packet: [f32; menu::BOXES * 4] = core::array::from_fn(|i| boxes[i / 4].0[i % 4]);
    env.set_float_array_region(&output, 0, &packet).is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_WolfTitleBridge_nativeFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    clock: jlong,
    dt: jfloat,
    aspect: jfloat,
    force: jboolean,
    pulse: jboolean,
    output: JByteArray<'_>,
) -> jlong {
    let next = menu::advance_pulse(clock as u64, dt, pulse != 0);
    if force == 0 && pulse == 0 && next >> 32 == (clock as u64) >> 32 {
        return next as jlong;
    }
    let len = menu::WIDTH * menu::HEIGHT * 4;
    if env.get_array_length(&output).ok() != Some(len as i32) {
        return clock;
    }
    let mut rgba = vec![0; len];
    menu::background_pulse(
        (next >> 32) as u32,
        aspect,
        menu::pulse_ticks(next),
        &mut rgba,
    );
    // JNI bytes preserve the exact unsigned RGBA bit pattern.
    let bytes: Vec<i8> = rgba.into_iter().map(|v| v as i8).collect();
    if env.set_byte_array_region(&output, 0, &bytes).is_err() {
        return clock;
    }
    next as jlong
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_WolfTitleBridge_nativeSkins(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    output: JByteArray<'_>,
) -> jboolean {
    let len = menu::SKIN_W * menu::SKIN_H * 4;
    if env.get_array_length(&output).ok() != Some(len as i32) {
        return 0;
    }
    let mut rgba = vec![0; len];
    menu::skins(&mut rgba);
    let bytes: Vec<i8> = rgba.into_iter().map(|v| v as i8).collect();
    env.set_byte_array_region(&output, 0, &bytes).is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_WolfTitleBridge_nativeRelease(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    pressed: jint,
    released: jint,
) -> jboolean {
    menu::release(pressed, released) as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_WolfTitleBridge_nativeSkinRow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    primary: jboolean,
    pressed: jboolean,
    hovered: jboolean,
) -> jint {
    menu::skin_row(primary != 0, pressed != 0, hovered != 0)
}
