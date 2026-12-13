// SPDX-License-Identifier: GPL-3.0-or-later
//! JNI geometry adapter for all campaign room builders.

use dungeon_core::{
    geometry::PointI,
    room_layout::{neighbour_pairs, RoomBounds},
    room_placement::{
        angle_between_points, angle_between_rooms, find_free_space, find_placement_space,
        loop_branch_angle, loop_center, loop_target_angle, position_room_in_space,
    },
};
use jni::{
    objects::{JClass, JIntArray, JValue},
    sys::{jboolean, jfloat, jfloatArray, jint, jintArray},
    JNIEnv,
};

fn parse_bounds(data: &[jint]) -> Result<RoomBounds, String> {
    match data {
        [left, top, right, bottom] => Ok(RoomBounds::new(*left, *top, *right, *bottom)),
        _ => Err("Expected four room bounds".to_owned()),
    }
}

fn read_ints(env: &mut JNIEnv<'_>, array: &JIntArray<'_>) -> Result<Vec<jint>, String> {
    let len = env.get_array_length(array).map_err(|e| e.to_string())? as usize;
    let mut data = vec![0; len];
    env.get_int_array_region(array, 0, &mut data)
        .map_err(|e| e.to_string())?;
    Ok(data)
}

fn read_bounds(env: &mut JNIEnv<'_>, array: &JIntArray<'_>) -> Result<RoomBounds, String> {
    parse_bounds(&read_ints(env, array)?)
}

fn read_collisions(env: &mut JNIEnv<'_>, array: &JIntArray<'_>) -> Result<Vec<RoomBounds>, String> {
    let data = read_ints(env, array)?;
    if data.len() % 4 != 0 {
        return Err("Invalid room collision snapshot".to_owned());
    }
    data.chunks_exact(4).map(parse_bounds).collect()
}

fn bounds_payload(bounds: RoomBounds) -> [jint; 4] {
    [bounds.left, bounds.top, bounds.right, bounds.bottom]
}

fn return_bounds(env: &mut JNIEnv<'_>, result: Result<RoomBounds, String>) -> jintArray {
    let result = result.and_then(|bounds| {
        let array = env.new_int_array(4).map_err(|e| e.to_string())?;
        env.set_int_array_region(&array, 0, &bounds_payload(bounds))
            .map_err(|e| e.to_string())?;
        Ok(array.into_raw())
    });
    match result {
        Ok(array) => array,
        Err(error) => {
            report_error(env, error);
            std::ptr::null_mut()
        }
    }
}

fn report_error(env: &mut JNIEnv<'_>, error: String) {
    if !env.exception_check().unwrap_or(true) {
        super::throw_illegal_argument(env, error);
    }
}

fn with_java_tie(
    env: &mut JNIEnv<'_>,
    search: impl FnOnce(&mut dyn FnMut() -> bool) -> RoomBounds,
) -> Result<RoomBounds, String> {
    let mut failure = None;
    let bounds = search(&mut || {
        if failure.is_some() {
            return false;
        }
        let args = [JValue::Int(2)];
        match env
            .call_static_method("com/watabou/utils/Random", "Int", "(I)I", &args)
            .and_then(|value| value.i())
        {
            Ok(value) => value == 0,
            Err(error) => {
                failure = Some(error.to_string());
                false
            }
        }
    });
    failure.map_or(Ok(bounds), Err)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeFreeSpace(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    x: jint,
    y: jint,
    collisions: JIntArray<'_>,
    max_size: jint,
) -> jintArray {
    let result = (|| {
        let collisions = read_collisions(&mut env, &collisions)?;
        with_java_tie(&mut env, |tie| {
            find_free_space(PointI::new(x, y), &collisions, max_size, tie)
        })
    })();
    return_bounds(&mut env, result)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativePlacementSpace(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    prev: JIntArray<'_>,
    collisions: JIntArray<'_>,
    max_size: jint,
    angle: jfloat,
) -> jintArray {
    let result = (|| {
        let prev = read_bounds(&mut env, &prev)?;
        let collisions = read_collisions(&mut env, &collisions)?;
        with_java_tie(&mut env, |tie| {
            find_placement_space(prev, &collisions, max_size, angle, tie)
        })
    })();
    return_bounds(&mut env, result)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativePosition(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    prev: JIntArray<'_>,
    space: JIntArray<'_>,
    angle: jfloat,
    width: jint,
    height: jint,
) -> jintArray {
    let result = (|| {
        let prev = read_bounds(&mut env, &prev)?;
        let space = read_bounds(&mut env, &space)?;
        if width <= 0 || height <= 0 {
            return Err("Invalid room dimensions".to_owned());
        }
        Ok(position_room_in_space(prev, space, angle, width, height))
    })();
    return_bounds(&mut env, result)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeRoomAngle(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    from: JIntArray<'_>,
    to: JIntArray<'_>,
) -> jfloat {
    let result = (|| {
        let from = read_bounds(&mut env, &from)?;
        let to = read_bounds(&mut env, &to)?;
        Ok(angle_between_rooms(from, to))
    })();
    match result {
        Ok(angle) => angle,
        Err(error) => {
            report_error(&mut env, error);
            f32::NAN
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativePointAngle(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    from_x: jfloat,
    from_y: jfloat,
    to_x: jfloat,
    to_y: jfloat,
) -> jfloat {
    angle_between_points([from_x, from_y], [to_x, to_y])
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeNeighbourPairs(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    bounds: JIntArray<'_>,
) -> jintArray {
    let result = (|| -> Result<jintArray, String> {
        let bounds = read_collisions(&mut env, &bounds)?;
        let pairs: Vec<jint> = neighbour_pairs(&bounds)
            .flat_map(|(left, right)| [left as jint, right as jint])
            .collect();
        let len = jint::try_from(pairs.len()).map_err(|error| error.to_string())?;
        let array = env.new_int_array(len).map_err(|e| e.to_string())?;
        env.set_int_array_region(&array, 0, &pairs)
            .map_err(|e| e.to_string())?;
        Ok(array.into_raw())
    })();
    match result {
        Ok(array) => array,
        Err(error) => {
            report_error(&mut env, error);
            std::ptr::null_mut()
        }
    }
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_rooms_Room_nativeSharesNeighbourEdge(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    other_left: jint,
    other_top: jint,
    other_right: jint,
    other_bottom: jint,
) -> jboolean {
    RoomBounds::new(left, top, right, bottom)
        .shares_neighbour_edge(RoomBounds::new(
            other_left,
            other_top,
            other_right,
            other_bottom,
        ))
        .into()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeLoopTargetAngle(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    percent: jfloat,
    exponent: jint,
    intensity: jfloat,
    offset: jfloat,
) -> jfloat {
    loop_target_angle(percent, exponent, intensity, offset)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeLoopCenter(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    rooms: JIntArray<'_>,
) -> jfloatArray {
    let result = (|| -> Result<jfloatArray, String> {
        let rooms = read_collisions(&mut env, &rooms)?;
        let Some(center) = loop_center(&rooms) else {
            return Ok(std::ptr::null_mut());
        };
        let array = env.new_float_array(2).map_err(|e| e.to_string())?;
        env.set_float_array_region(&array, 0, &center)
            .map_err(|e| e.to_string())?;
        Ok(array.into_raw())
    })();
    match result {
        Ok(array) => array,
        Err(error) => {
            report_error(&mut env, error);
            std::ptr::null_mut()
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_Builder_nativeLoopBranchAngle(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    room: JIntArray<'_>,
    center_x: jfloat,
    center_y: jfloat,
) -> jfloat {
    let result = (|| -> Result<jfloat, String> {
        let room = read_bounds(&mut env, &room)?;
        let mut angles = [0.0; 5];
        for angle in &mut angles {
            *angle = env
                .call_static_method(
                    "com/watabou/utils/Random",
                    "Float",
                    "(F)F",
                    &[JValue::Float(360.0)],
                )
                .and_then(|value| value.f())
                .map_err(|error| error.to_string())?;
        }
        Ok(loop_branch_angle(room, [center_x, center_y], angles))
    })();
    match result {
        Ok(angle) => angle,
        Err(error) => {
            report_error(&mut env, error);
            f32::NAN
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_geometry_preserves_curvature_and_legacy_angle_selection() {
        assert_eq!(loop_target_angle(0.25, 0, 1.0, 0.0), 90.0);
        assert_eq!(loop_target_angle(0.25, 3, 0.0, 0.125), 90.0);
        assert_eq!(loop_target_angle(0.125, 1, 1.0, 0.0), 78.75);
        let rooms = [RoomBounds::new(-4, -2, 0, 2), RoomBounds::new(0, 2, 4, 6)];
        assert_eq!(loop_center(&rooms), Some([0.0, 2.0]));
        assert_eq!(loop_center(&[]), None);
        let room = RoomBounds::new(0, 0, 4, 4);
        assert_eq!(
            loop_branch_angle(room, [8.0, 2.0], [80.0, 100.0, 10.0, 180.0, 350.0]),
            80.0
        );
        assert_eq!(
            loop_branch_angle(room, [2.0, 0.0], [350.0, 20.0, 40.0, 90.0, 180.0]),
            20.0
        );
    }

    #[test]
    fn neighbour_batch_preserves_order_and_rejects_corner_contacts() {
        let bounds = [
            RoomBounds::new(-4, -4, 0, 0),
            RoomBounds::new(0, -4, 4, 0),
            RoomBounds::new(-4, 0, 0, 4),
            RoomBounds::new(0, 0, 4, 4),
            RoomBounds::new(20, 20, 24, 24),
        ];
        let pairs: Vec<_> = neighbour_pairs(&bounds).collect();
        assert_eq!(pairs, [(0, 1), (0, 2), (1, 3), (2, 3)]);
        assert_eq!(neighbour_pairs(&[]).count(), 0);
        assert_eq!(neighbour_pairs(&bounds[..1]).count(), 0);
        assert!(!bounds[0].shares_neighbour_edge(RoomBounds::new(-3, -3, 1, 1)));
        assert!(!bounds[0].shares_neighbour_edge(RoomBounds::new(0, -1, 4, 4)));
    }

    #[test]
    fn bounds_payload_preserves_negative_coordinates_and_rejects_short_arrays() {
        let bounds = parse_bounds(&[-7, -3, 0, 4]).unwrap();
        assert_eq!(bounds_payload(bounds), [-7, -3, 0, 4]);
        assert!(parse_bounds(&[0, 1, 2]).is_err());
    }

    #[test]
    fn two_phase_geometry_places_room_against_right_edge() {
        let prev = RoomBounds::new(0, 0, 6, 6);
        let space = find_placement_space(prev, &[prev], 7, 90.0, || false);
        let next = position_room_in_space(prev, space, 90.0, 5, 5);
        assert_eq!(bounds_payload(next), [6, 1, 10, 5]);
        assert_eq!(angle_between_rooms(prev, next), 90.0);
    }
}
