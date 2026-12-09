//! JNI bridge for the Rust-projected low-poly AK-47 viewmodel.
use dungeon_render::viewmodel::{
    ak47_viewmodel_triangle_count, camera_pose_from_fps, render_ak47_viewmodel, ViewmodelPose,
};
use jni::objects::{JClass, JFloatArray};
use jni::sys::{jfloat, jint};
use jni::JNIEnv;

const FLOATS_PER_TRIANGLE: usize = 9;

fn throw_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

fn throw_state(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalStateException", message.as_ref());
}

/// Returns the stable triangle count for the embedded AK mesh.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeViewmodelTriangleCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jint {
    match ak47_viewmodel_triangle_count() {
        Ok(count) => match jint::try_from(count) {
            Ok(value) => value,
            Err(_) => {
                throw_state(&mut env, "AK viewmodel triangle count exceeds JNI range");
                0
            }
        },
        Err(error) => {
            throw_state(&mut env, error.to_string());
            0
        }
    }
}

/// Projects the OBJ mesh using Rust camera/viewmodel transforms and fills a
/// reusable Java float buffer. Nine floats per triangle: 6 screen coordinates
/// followed by 3 flat-shaded material color components.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeRenderViewmodel(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jfloat,
    height: jfloat,
    recoil: jfloat,
    bob_phase: jfloat,
    camera_pitch: jfloat,
    camera_yaw: jfloat,
    output: JFloatArray<'_>,
) -> jint {
    let triangle_count = match ak47_viewmodel_triangle_count() {
        Ok(value) => value,
        Err(error) => {
            throw_state(&mut env, error.to_string());
            return 0;
        }
    };
    let required = match triangle_count.checked_mul(FLOATS_PER_TRIANGLE) {
        Some(value) => value,
        None => {
            throw_state(&mut env, "AK viewmodel output size overflowed");
            return 0;
        }
    };
    let output_len = match env.get_array_length(&output) {
        Ok(value) => value as usize,
        Err(_) => return 0,
    };
    if output_len != required {
        throw_argument(&mut env, "AK viewmodel output buffer has the wrong length");
        return 0;
    }

    // Reuse the shared Rust camera rules to reject invalid pitch/yaw values.
    let camera = match camera_pose_from_fps([0.0, 0.0, 1.62], camera_yaw, camera_pitch) {
        Ok(value) => value,
        Err(error) => {
            throw_argument(&mut env, error.to_string());
            return 0;
        }
    };
    let pose = ViewmodelPose {
        recoil,
        bob_phase,
        camera_pitch: camera.pitch_radians,
        camera_yaw_sway: camera.yaw_radians,
    };

    let mut data = vec![0.0_f32; required];
    let written = match render_ak47_viewmodel(width, height, pose, &mut data) {
        Ok(value) => value,
        Err(error) => {
            throw_argument(&mut env, error.to_string());
            return 0;
        }
    };
    if env.set_float_array_region(&output, 0, &data).is_err() {
        return 0;
    }
    written as jint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_ak_mesh_exposes_a_fixed_reusable_output_size() {
        let triangles = ak47_viewmodel_triangle_count().unwrap();
        assert!(triangles > 500);
        assert_eq!(triangles * FLOATS_PER_TRIANGLE, triangles * 9);
    }
}
