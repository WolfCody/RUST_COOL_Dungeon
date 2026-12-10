//! JNI adapter for Rust-owned low-poly firearm viewmodel projection.

use dungeon_render::viewmodel::{
    ak47_viewmodel_triangle_count, render_ak47_viewmodel, ViewmodelPose,
};
use jni::objects::{JClass, JFloatArray};
use jni::sys::{jfloat, jint};
use jni::JNIEnv;

const FLOATS_PER_TRIANGLE: usize = 9;
const MAX_VIEWMODEL_FLOATS: usize = 32_768;

fn throw_viewmodel_error(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalStateException", message.as_ref());
}

/// Return the number of triangulated faces in the embedded original AK-pattern mesh.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeAk47TriangleCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jint {
    match ak47_viewmodel_triangle_count() {
        Ok(count) => match jint::try_from(count) {
            Ok(value) => value,
            Err(_) => {
                throw_viewmodel_error(&mut env, "AK viewmodel triangle count exceeds JNI limits");
                0
            }
        },
        Err(error) => {
            throw_viewmodel_error(&mut env, error.to_string());
            0
        }
    }
}

/// Project the full 3D OBJ mesh in Rust, including perspective, faceted material
/// shading, weapon sway and recoil. Android only rasterizes the returned triangles.
#[allow(clippy::too_many_arguments)]
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRenderAk47Viewmodel(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jfloat,
    height: jfloat,
    recoil: jfloat,
    bob_phase: jfloat,
    camera_pitch: jfloat,
    camera_yaw_sway: jfloat,
    reload_progress: jfloat,
    output: JFloatArray<'_>,
) -> jint {
    let output_len = match env.get_array_length(&output) {
        Ok(length) => length as usize,
        Err(_) => return -1,
    };
    if output_len == 0 || output_len % FLOATS_PER_TRIANGLE != 0 || output_len > MAX_VIEWMODEL_FLOATS
    {
        let _ = env.throw_new(
            "java/lang/IllegalArgumentException",
            "AK viewmodel buffer has an invalid length",
        );
        return -1;
    }

    let pose = ViewmodelPose {
        recoil,
        bob_phase,
        camera_pitch,
        camera_yaw_sway,
        reload_progress,
    };
    let mut vertices = vec![0.0_f32; output_len];
    let written = match render_ak47_viewmodel(width, height, pose, &mut vertices) {
        Ok(count) => count,
        Err(error) => {
            throw_viewmodel_error(&mut env, error.to_string());
            return -1;
        }
    };
    if env.set_float_array_region(&output, 0, &vertices).is_err() {
        return -1;
    }
    match jint::try_from(written) {
        Ok(count) => count,
        Err(_) => {
            throw_viewmodel_error(&mut env, "AK viewmodel output exceeds JNI limits");
            -1
        }
    }
}
