//! JNI adapter for `levels/Patch.java`.
//!
//! Batch seeded draws. Keep the callback adapter for older clients and unknown streams.

use dungeon_core::{
    patch::{self, PatchBuffers, PatchRandom},
    rng::JavaRandom,
};
use jni::objects::{JBooleanArray, JClass, JValue};
use jni::sys::{jboolean, jbooleanArray, jfloat, jint, jlong};
use jni::JNIEnv;
use std::cell::RefCell;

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

thread_local! {
    static PATCH: RefCell<PatchBuffers> = RefCell::new(PatchBuffers::default());
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_Patch_nativeBatch(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    draws: jlong,
    w: jint,
    h: jint,
    fill: jfloat,
    clustering: jint,
    force: jboolean,
    output: JBooleanArray<'_>,
) -> jlong {
    let batch = |slot: &RefCell<PatchBuffers>| -> Option<i64> {
        let size = w.checked_mul(h).filter(|_| w >= 0 && h >= 0)?;
        if output.is_null() || size != env.get_array_length(&output).ok()? {
            return None;
        }
        let mut buffers = slot.try_borrow_mut().ok()?;
        buffers.reserve(size as usize).ok()?;
        let mut rng = JavaRandom::after_draws(seed, u64::try_from(draws).ok()?);
        let cells = buffers
            .generate(
                w as usize,
                h as usize,
                fill,
                clustering.max(0) as u32,
                force != 0,
                &mut rng,
            )
            .ok()?;
        if size != 0 {
            env.set_boolean_array_region(&output, 0, cells).ok()?;
        }
        Some(rng.resume_seed())
    };
    PATCH.with(batch).unwrap_or(-1)
}
