//! JNI adapter for `levels/Patch.java`.
//!
//! Random draws call back into Java so seeded levels use the same stream.

use dungeon_core::patch::{self, PatchRandom};
use jni::objects::{JClass, JValue};
use jni::sys::{jboolean, jbooleanArray, jfloat, jint};
use jni::JNIEnv;

const RANDOM: &str = "com/watabou/utils/Random";

struct JavaGameRandom<'a, 'local>(&'a mut JNIEnv<'local>);

impl PatchRandom for JavaGameRandom<'_, '_> {
    type Error = jni::errors::Error;

    fn float(&mut self) -> jni::errors::Result<f32> {
        self.0.call_static_method(RANDOM, "Float", "()F", &[])?.f()
    }

    fn int_between(&mut self, min: i32, max: i32) -> jni::errors::Result<i32> {
        let args = [JValue::Int(min), JValue::Int(max)];
        self.0
            .call_static_method(RANDOM, "Int", "(II)I", &args)?
            .i()
    }
}

fn generate(
    env: &mut JNIEnv<'_>,
    w: usize,
    h: usize,
    fill: f32,
    clustering: u32,
    force: bool,
) -> jni::errors::Result<jbooleanArray> {
    let cells = patch::generate(w, h, fill, clustering, force, &mut JavaGameRandom(env))?;
    let cells: Vec<jboolean> = cells.into_iter().map(jboolean::from).collect();
    let array = env.new_boolean_array(cells.len() as jint)?;
    env.set_boolean_array_region(&array, 0, &cells)?;
    Ok(array.into_raw())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_Patch_nativeGenerate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    w: jint,
    h: jint,
    fill: jfloat,
    clustering: jint,
    force_fill_rate: jboolean,
) -> jbooleanArray {
    let size = w.checked_mul(h).filter(|_| w >= 0 && h >= 0);
    if size.is_none() {
        let _ = env.throw_new("java/lang/IllegalArgumentException", "Invalid patch size");
        return std::ptr::null_mut();
    }
    let result = generate(
        &mut env,
        w as usize,
        h as usize,
        fill,
        clustering.max(0) as u32,
        force_fill_rate != 0,
    );
    result.unwrap_or_else(|error| {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new("java/lang/IllegalStateException", error.to_string());
        }
        std::ptr::null_mut()
    })
}
