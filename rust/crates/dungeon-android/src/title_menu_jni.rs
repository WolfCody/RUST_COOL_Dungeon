//! Narrow JNI adapter for the independent title renderer.
use dungeon_render::title_menu::{advance, hit, layout, raster, valid_packet, PACKET, UPLOAD};
use jni::objects::{JByteArray, JClass, JFloatArray};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;

fn packet(env: &JNIEnv<'_>, input: &JFloatArray<'_>) -> Option<[f32; PACKET]> {
    if env.get_array_length(input).ok()? != PACKET as i32 {
        return None;
    }
    let mut p = [0.0; PACKET];
    env.get_float_array_region(input, 0, &mut p).ok()?;
    valid_packet(&p).then_some(p)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustTitleBridge_nativeLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    input: JFloatArray<'_>,
    output: JFloatArray<'_>,
) -> jboolean {
    if env.get_array_length(&input).ok() != Some(6)
        || env.get_array_length(&output).ok() != Some(PACKET as i32)
    {
        return 0;
    }
    let mut view = [0.0; 6];
    if env.get_float_array_region(&input, 0, &mut view).is_err() {
        return 0;
    }
    let Some(p) = layout(view) else {
        return 0;
    };
    env.set_float_array_region(&output, 0, &p).is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustTitleBridge_nativeHit(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    input: JFloatArray<'_>,
    x: jfloat,
    y: jfloat,
    hidden: jboolean,
) -> jint {
    packet(&env, &input).map_or(-1, |p| hit(&p, x, y, hidden != 0))
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustTitleBridge_nativeFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    input: JFloatArray<'_>,
    width: jint,
    height: jint,
    state: jlong,
    elapsed: jfloat,
    pressed: jint,
    hovered: jint,
    tap: jboolean,
    hidden: jboolean,
    output: JByteArray<'_>,
) -> jlong {
    if !matches!((width, height), (256, 144) | (144, 256))
        || env.get_array_length(&output).ok() != Some(width * height * 4)
    {
        return state;
    }
    let next = advance(
        state as u64,
        elapsed,
        pressed,
        hovered,
        tap != 0,
        hidden != 0,
    );
    if next & UPLOAD == 0 {
        return next as jlong;
    }
    let Some(p) = packet(&env, &input) else {
        return state;
    };
    let mut pixels = vec![0; (width * height * 4) as usize];
    if !raster(&p, width as usize, height as usize, next, &mut pixels)
        || env.set_byte_array_region(&output, 0, &pixels).is_err()
    {
        return state;
    }
    next as jlong
}
