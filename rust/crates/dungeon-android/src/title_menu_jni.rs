//! JNI adapter for the title renderer and managed procedural textures.
use dungeon_render::title_menu::{
    advance, fps_only_layout, front_page_layout, hit, layout, raster, terminal_layout,
    valid_packet, welcome_layout, PACKET, UPLOAD,
};
use jni::objects::{JByteArray, JByteBuffer, JClass, JFloatArray};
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
    let Ok(len) = env.get_array_length(&input) else {
        return 0;
    };
    if !matches!(len, 6 | 7) || env.get_array_length(&output).ok() != Some(PACKET as i32) {
        return 0;
    }
    let mut data = [0.0; 7];
    if env
        .get_float_array_region(&input, 0, &mut data[..len as usize])
        .is_err()
    {
        return 0;
    }
    let view = [data[0], data[1], data[2], data[3], data[4], data[5]];
    let result = if len == 7 {
        match data[6] {
            mode if mode.fract() == 0. && (8.0..=17.0).contains(&mode) => {
                dungeon_render::title_menu::roster(view, mode as u8)
            }
            2.0 => fps_only_layout(view, false),
            3.0 => fps_only_layout(view, true),
            4.0 | 5.0 => terminal_layout(view, data[6] == 5.0),
            6.0 | 7.0 => front_page_layout(view, data[6] == 7.0),
            0.0 | 1.0 => welcome_layout(view, data[6] == 1.0),
            _ => None,
        }
    } else {
        layout(view)
    };
    let Some(p) = result else {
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

/// Synchronous raster into the render thread's RGBA8888 Pixmap. A negative
/// result requests the array fallback. Unchanged frames never borrow pixels.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustTitleBridge_nativeFrameDirect(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    input: JFloatArray<'_>,
    width: jint,
    height: jint,
    state: jlong,
    elapsed: jfloat,
    hidden: jboolean,
    output: JByteBuffer<'_>,
) -> jlong {
    if !matches!((width, height), (256, 144) | (144, 256)) || output.is_null() || input.is_null() {
        return -1;
    }
    let next = advance(state as u64, elapsed, -1, -1, false, hidden != 0);
    if next & UPLOAD == 0 {
        return next as jlong;
    }
    let len = (width * height * 4) as usize;
    if !writable(&mut env, &output, len) {
        return -1;
    }
    let Some(p) = packet(&env, &input) else {
        return -1;
    };
    let Ok(address) = env.get_direct_buffer_address(&output) else {
        return -1;
    };
    if address.is_null() {
        return -1;
    }
    // SAFETY: the Java render thread owns the live writable direct ByteBuffer,
    // its capacity is exactly len bytes, and this synchronous call retains
    // neither the address nor the borrowed slice. i8 needs no alignment.
    let pixels = unsafe { std::slice::from_raw_parts_mut(address.cast::<i8>(), len) };
    if raster(&p, width as usize, height as usize, next, pixels) {
        next as jlong
    } else {
        -1
    }
}

fn writable(env: &mut JNIEnv<'_>, output: &JByteBuffer<'_>, len: usize) -> bool {
    !output.is_null()
        && env.get_direct_buffer_capacity(output).ok() == Some(len)
        && matches!(
            env.call_method(output, "isReadOnly", "()Z", &[])
                .and_then(|v| v.z()),
            Ok(false)
        )
}

/// Fill a LibGDX RGBA8888 Pixmap once per cache lifetime.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustTitleBridge_nativePaint(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    night: jboolean,
    output: JByteBuffer<'_>,
) -> jboolean {
    use dungeon_render::window_skin as skin;
    let len = if night != 0 {
        skin::NIGHT_BYTES
    } else {
        skin::SKIN_BYTES
    };
    fill_pixels(
        &mut env,
        output,
        len,
        if night != 0 { skin::night } else { skin::atlas },
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_BladeAtlas_nativePaint(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    output: JByteBuffer<'_>,
) -> jboolean {
    use dungeon_render::blade_atlas;
    fill_pixels(&mut env, output, blade_atlas::BYTES, blade_atlas::paint)
}

#[allow(unsafe_code)]
fn fill_pixels(
    env: &mut JNIEnv<'_>,
    output: JByteBuffer<'_>,
    len: usize,
    paint: fn(&mut [u8]) -> bool,
) -> jboolean {
    if !writable(env, &output, len) {
        return 0;
    }
    let Ok(address) = env.get_direct_buffer_address(&output) else {
        return 0;
    };
    if address.is_null() {
        return 0;
    }
    // SAFETY: the render thread owns the fresh Pixmap exclusively until return.
    // Capacity and writability checked above. No address escapes this call.
    let pixels = unsafe { std::slice::from_raw_parts_mut(address, len) };
    paint(pixels) as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_effects_BadgeBanner_nativePaint(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    output: JByteBuffer<'_>,
) -> jboolean {
    use dungeon_render::insignia;
    fill_pixels(&mut env, output, insignia::BYTES, insignia::paint)
}
