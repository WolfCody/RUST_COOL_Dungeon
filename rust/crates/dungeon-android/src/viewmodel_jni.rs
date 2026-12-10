//! JNI adapter for Rust-owned low-poly firearm viewmodel projection.

use dungeon_render::viewmodel::{fps_viewmodel_triangle_count, MAX_VIEWMODEL_TRIANGLES};
use jni::objects::JClass;
use jni::sys::jint;
use jni::JNIEnv;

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
    match fps_viewmodel_triangle_count() {
        Ok(count) if count <= MAX_VIEWMODEL_TRIANGLES => match jint::try_from(count) {
            Ok(value) => value,
            Err(_) => {
                throw_viewmodel_error(&mut env, "FPS viewmodel triangle count exceeds JNI limits");
                0
            }
        },
        Ok(count) => {
            throw_viewmodel_error(
                &mut env,
                format!(
                    "FPS viewmodel has {count} triangles; Android buffer budget is {MAX_VIEWMODEL_TRIANGLES}"
                ),
            );
            0
        }
        Err(error) => {
            throw_viewmodel_error(&mut env, error.to_string());
            0
        }
    }
}
