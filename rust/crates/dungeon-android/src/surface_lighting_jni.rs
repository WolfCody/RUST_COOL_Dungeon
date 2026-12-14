// SPDX-License-Identifier: GPL-3.0-or-later
//! Upload buffers are requested once per town load, never during drawing.
use dungeon_core::surface_town::surface_car_row;
use dungeon_render::surface_lighting::{lightmap, material_atlas};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jbyteArray, jint},
    JNIEnv,
};

fn upload(env: &JNIEnv<'_>, rgba: &[u8]) -> jbyteArray {
    env.byte_array_from_slice(rgba)
        .map(|bytes| bytes.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_FpsGpuRenderer_nativeSurfaceAtlas(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jbyteArray {
    upload(&env, &material_atlas())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_FpsGpuRenderer_nativeSurfaceLighting(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    width: jint,
    height: jint,
    terrain: JIntArray<'_>,
) -> jbyteArray {
    let (w, h) = (width as usize, height as usize);
    if depth != 0
        || surface_car_row(w, h).is_none()
        || env.get_array_length(&terrain).ok() != Some((w * h) as jint)
    {
        return std::ptr::null_mut();
    }
    let mut tiles = vec![0; w * h];
    if env.get_int_array_region(&terrain, 0, &mut tiles).is_err() {
        return std::ptr::null_mut();
    }
    lightmap(w, h, &tiles).map_or(std::ptr::null_mut(), |rgba| upload(&env, &rgba))
}
