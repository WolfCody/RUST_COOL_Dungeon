// SPDX-License-Identifier: GPL-3.0-or-later
//! Upload buffers are requested once per town load, never during drawing.
use dungeon_core::surface_town::surface_car_row;
use dungeon_render::surface_lighting::{lightmap, material_atlas};
use jni::{
    objects::{JClass, JFloatArray, JIntArray},
    sys::{jbyteArray, jfloatArray, jint, jlong},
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

#[allow(clippy::too_many_arguments)]
fn dungeon_inputs(
    env: &JNIEnv<'_>,
    depth: jint,
    seed: jlong,
    width: jint,
    height: jint,
    terrain: &JIntArray<'_>,
    floors: &JFloatArray<'_>,
    ceilings: &JFloatArray<'_>,
) -> Option<(Vec<i32>, Vec<dungeon_render::dungeon_lighting::Torch>)> {
    if depth <= 0 || !(1..=256).contains(&width) || !(1..=256).contains(&height) {
        return None;
    }
    let area = (width * height) as usize;
    if env.get_array_length(terrain).ok()? != area as jint
        || env.get_array_length(floors).ok()? != area as jint
        || env.get_array_length(ceilings).ok()? != area as jint
    {
        return None;
    }
    let mut tiles = vec![0; area];
    let mut low = vec![0.0; area];
    let mut high = vec![0.0; area];
    env.get_int_array_region(terrain, 0, &mut tiles).ok()?;
    env.get_float_array_region(floors, 0, &mut low).ok()?;
    env.get_float_array_region(ceilings, 0, &mut high).ok()?;
    let fixtures = dungeon_render::dungeon_lighting::torches(
        depth,
        seed,
        width as usize,
        height as usize,
        &tiles,
        &low,
        &high,
    );
    Some((tiles, fixtures))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_FpsGpuRenderer_nativeDungeonLighting(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    seed: jlong,
    width: jint,
    height: jint,
    terrain: JIntArray<'_>,
    floors: JFloatArray<'_>,
    ceilings: JFloatArray<'_>,
) -> jbyteArray {
    let Some((tiles, fixtures)) = dungeon_inputs(
        &env, depth, seed, width, height, &terrain, &floors, &ceilings,
    ) else {
        return std::ptr::null_mut();
    };
    dungeon_render::dungeon_lighting::lightmap(width as usize, height as usize, &tiles, &fixtures)
        .map_or(std::ptr::null_mut(), |rgba| upload(&env, &rgba))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_FpsGpuRenderer_nativeDungeonTorches(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    seed: jlong,
    width: jint,
    height: jint,
    terrain: JIntArray<'_>,
    floors: JFloatArray<'_>,
    ceilings: JFloatArray<'_>,
) -> jfloatArray {
    let Some((_, fixtures)) = dungeon_inputs(
        &env, depth, seed, width, height, &terrain, &floors, &ceilings,
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(vertices) = dungeon_render::world_mesh::dungeon_torch_vertices(&fixtures) else {
        return std::ptr::null_mut();
    };
    let Ok(array) = env.new_float_array(vertices.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&array, 0, &vertices).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}
