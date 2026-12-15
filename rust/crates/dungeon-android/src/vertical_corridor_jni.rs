// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::{terrain_height::StairDirection, vertical_corridor::raised_corridor};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jfloatArray, jint, jlong},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_fps_FpsLevelSnapshot_nativeCorridorElevations(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    seed: jlong,
    depth: jint,
    width: jint,
    height: jint,
    tiles: JIntArray<'_>,
) -> jfloatArray {
    if !(3..=256).contains(&width) || !(3..=256).contains(&height) {
        return std::ptr::null_mut();
    }
    let area = (width * height) as usize;
    if env.get_array_length(&tiles).ok() != Some(area as jint) {
        return std::ptr::null_mut();
    }
    let mut terrain = vec![0; area];
    if env.get_int_array_region(&tiles, 0, &mut terrain).is_err() {
        return std::ptr::null_mut();
    }
    let Some(patch) = raised_corridor(seed, depth, width as usize, height as usize, &terrain)
    else {
        return std::ptr::null_mut();
    };
    let mut rows = vec![0.0; patch.len() * 6];
    for (row, elevation) in rows.chunks_exact_mut(6).zip(patch) {
        row[0] = elevation.cell as f32;
        row[1] = elevation.floor;
        row[2] = elevation.ceiling;
        row[3] = -1.0;
        if let Some(stairs) = elevation.stairs {
            row[3] = match stairs.direction {
                StairDirection::PositiveX => 0.0,
                StairDirection::NegativeX => 1.0,
                StairDirection::PositiveY => 2.0,
                StairDirection::NegativeY => 3.0,
            };
            row[4] = stairs.step_count as f32;
            row[5] = stairs.rise_per_step;
        }
    }
    let Ok(output) = env.new_float_array(rows.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, &rows).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}
