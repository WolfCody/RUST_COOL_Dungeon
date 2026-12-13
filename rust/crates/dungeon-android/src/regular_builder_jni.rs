// SPDX-License-Identifier: GPL-3.0-or-later
//! JNI bridge for seeded room classification and main-path selection.

use dungeon_core::{
    regular_builder::{setup_regular_builder, RegularRoomDescriptor},
    room_layout::{Room, RoomBounds, RoomGraph, RoomId},
    room_placement::RoomSizeLimits,
};
use jni::{
    objects::{JClass, JFloatArray, JIntArray, JValue},
    sys::{jfloat, jint, jintArray},
    JNIEnv,
};
use std::cell::RefCell;

const RANDOM: &str = "com/watabou/utils/Random";
const ROOM_STRIDE: usize = 8;

fn setup_payload(
    facts: &[jint],
    path_length: f32,
    jitter: &[f32],
    shuffle: impl FnMut(&mut [RoomId]),
    choose_chances: impl FnMut(&[f32]) -> i32,
) -> Result<Vec<jint>, String> {
    if facts.len() % ROOM_STRIDE != 0 || !path_length.is_finite() {
        return Err("Invalid room setup snapshot".to_owned());
    }
    let mut graph = RoomGraph::new();
    let mut descriptors = Vec::with_capacity(facts.len() / ROOM_STRIDE);
    for (index, row) in facts.chunks_exact(ROOM_STRIDE).enumerate() {
        let id = RoomId::try_from(index).map_err(|error| error.to_string())?;
        let flags = row[0];
        let mut room = Room::new(id, RoomBounds::default());
        room.is_entrance = flags & 1 != 0;
        room.is_exit = flags & 2 != 0;
        if !graph.add_room(room) {
            return Err("Duplicate room ID".to_owned());
        }
        descriptors.push(RegularRoomDescriptor {
            id,
            is_shop: flags & 4 != 0,
            max_connections: row[1],
            is_standard: flags & 8 != 0,
            size_factor: row[2],
            connection_weight: usize::try_from(row[3]).map_err(|error| error.to_string())?,
            is_secret: flags & 16 != 0,
            is_connection_room: flags & 32 != 0,
            placement_limits: RoomSizeLimits::new(row[4], row[5], row[6], row[7]),
        });
    }
    let setup = setup_regular_builder(
        &mut graph,
        &descriptors,
        path_length,
        jitter,
        shuffle,
        choose_chances,
    )
    .map_err(|error| error.to_string())?;
    let index = |id: Option<RoomId>| id.map_or(-1, |id| id as jint);
    let mut result = vec![index(setup.entrance), index(setup.exit), index(setup.shop)];
    for list in [
        setup.main_path_rooms,
        setup.multi_connections,
        setup.single_connections,
    ] {
        result.push(list.len() as jint);
        result.extend(list.into_iter().map(|id| id as jint));
    }
    Ok(result)
}

fn shuffle_java_stream(env: &mut JNIEnv<'_>, ids: &mut [RoomId]) -> jni::errors::Result<()> {
    // Collections.shuffle on an ArrayList draws nextInt(i) for i=n..2.
    // Use the existing Java RNG stack, not an independently seeded stream.
    for i in (2..=ids.len()).rev() {
        let args = [JValue::Int(i as jint)];
        let selected = env.call_static_method(RANDOM, "Int", "(I)I", &args)?.i()?;
        if selected < 0 || selected as usize >= i {
            return Err(jni::errors::Error::JavaException);
        }
        ids.swap(i - 1, selected as usize);
    }
    Ok(())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_RegularBuilder_nativeSetupRooms(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    facts: JIntArray<'_>,
    path_length: jfloat,
    jitter: JFloatArray<'_>,
) -> jintArray {
    let result = (|| -> Result<jintArray, String> {
        let len = env.get_array_length(&facts).map_err(|e| e.to_string())? as usize;
        let mut rows = vec![0; len];
        env.get_int_array_region(&facts, 0, &mut rows)
            .map_err(|e| e.to_string())?;
        let jitter_len = env.get_array_length(&jitter).map_err(|e| e.to_string())? as usize;
        let mut chances = vec![0.0; jitter_len];
        env.get_float_array_region(&jitter, 0, &mut chances)
            .map_err(|e| e.to_string())?;
        let data = {
            let env = RefCell::new(&mut env);
            let failure = RefCell::new(None);
            let data = setup_payload(
                &rows,
                path_length,
                &chances,
                |ids| {
                    if failure.borrow().is_none() {
                        if let Err(error) = shuffle_java_stream(&mut env.borrow_mut(), ids) {
                            *failure.borrow_mut() = Some(error.to_string());
                        }
                    }
                },
                |_| {
                    if failure.borrow().is_some() {
                        return -1;
                    }
                    let args = [JValue::Object(jitter.as_ref())];
                    match env
                        .borrow_mut()
                        .call_static_method(RANDOM, "chances", "([F)I", &args)
                        .and_then(|value| value.i())
                    {
                        Ok(index) => index,
                        Err(error) => {
                            *failure.borrow_mut() = Some(error.to_string());
                            -1
                        }
                    }
                },
            );
            if let Some(error) = failure.into_inner() {
                return Err(error);
            }
            data?
        };
        let len = jint::try_from(data.len()).map_err(|error| error.to_string())?;
        let array = env.new_int_array(len).map_err(|e| e.to_string())?;
        env.set_int_array_region(&array, 0, &data)
            .map_err(|e| e.to_string())?;
        Ok(array.into_raw())
    })();
    match result {
        Ok(array) => array,
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                super::throw_illegal_argument(&mut env, error);
            }
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_preserves_weighted_shuffle_order_and_room_identity() {
        let facts = [
            [1, 4, 1, 1, 4, 8, 4, 8],
            [2, 4, 1, 1, 4, 8, 4, 8],
            [4, 1, 1, 1, 4, 8, 4, 8],
            [8, 4, 2, 4, 4, 8, 4, 8],
            [8, 4, 1, 1, 4, 8, 4, 8],
            [16, 1, 1, 1, 4, 8, 4, 8],
        ]
        .concat();
        let mut calls = Vec::new();
        let result = setup_payload(
            &facts,
            1.0,
            &[1.0],
            |ids| calls.push(ids.to_vec()),
            |_| 0,
        )
        .unwrap();
        assert_eq!(calls, [vec![3, 4, 3, 3, 3], vec![3, 4]]);
        assert_eq!(result, [0, 1, 2, 1, 3, 1, 4, 1, 5]);
    }

    #[test]
    fn invalid_snapshot_does_not_draw_random_numbers() {
        assert!(setup_payload(&[1], 0.5, &[1.0], |_| panic!(), |_| panic!()).is_err());
    }
}
