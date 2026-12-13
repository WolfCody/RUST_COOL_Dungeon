// SPDX-License-Identifier: GPL-3.0-or-later
//! JNI bridge for seeded room classification and main-path selection.

use dungeon_core::{
    regular_builder::{
        draw_tunnel_count, select_branch_candidate, setup_regular_builder, RegularBuilderError,
        RegularRoomDescriptor,
    },
    rng::weighted_index,
    room_layout::{Room, RoomBounds, RoomGraph, RoomId},
    room_placement::RoomSizeLimits,
};
use jni::{
    objects::{JBooleanArray, JClass, JFloatArray, JIntArray, JValue},
    sys::{jboolean, jfloat, jint, jintArray},
    JNIEnv,
};
use std::cell::RefCell;

const RANDOM: &str = "com/watabou/utils/Random";
const ROOM_STRIDE: usize = 4;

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
            // Branch placement is still handled by Java, so setup does not use these.
            is_secret: false,
            is_connection_room: false,
            placement_limits: RoomSizeLimits::new(1, 1, 1, 1),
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

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_RegularBuilder_nativeSelectBranchCandidate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    connectors: JBooleanArray<'_>,
    secret: jboolean,
) -> jint {
    let result = (|| -> Result<jint, String> {
        let len = env
            .get_array_length(&connectors)
            .map_err(|e| e.to_string())? as usize;
        let connectors = super::read_boolean_array(&mut env, &connectors, len, "connectors")?;
        if connectors.is_empty() {
            return Ok(-1);
        }
        let mut failure = None;
        let selected = select_branch_candidate(
            len,
            |length| {
                let args = [JValue::Int(length as jint)];
                match env
                    .call_static_method(RANDOM, "Int", "(I)I", &args)
                    .and_then(|value| value.i())
                {
                    Ok(index) => Ok(index as usize),
                    Err(error) => {
                        failure = Some(error.to_string());
                        Err(RegularBuilderError::RandomIndexOutOfBounds {
                            index: length,
                            length,
                        })
                    }
                }
            },
            |index| Ok(secret == 0 || !connectors[index]),
        );
        if let Some(error) = failure {
            return Err(error);
        }
        selected
            .map(|index| index.map_or(-1, |index| index as jint))
            .map_err(|error| error.to_string())
    })();
    match result {
        Ok(index) => index,
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                super::throw_illegal_argument(&mut env, error);
            }
            -1
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_builders_RegularBuilder_nativeDrawTunnelCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    original: JFloatArray<'_>,
    remaining: JFloatArray<'_>,
) -> jint {
    let result = (|| -> Result<jint, String> {
        let len = env
            .get_array_length(&original)
            .map_err(|error| error.to_string())? as usize;
        if len
            != env
                .get_array_length(&remaining)
                .map_err(|e| e.to_string())? as usize
        {
            return Ok(-1);
        }
        let mut initial = vec![0.0; len];
        let mut weights = vec![0.0; len];
        env.get_float_array_region(&original, 0, &mut initial)
            .map_err(|e| e.to_string())?;
        env.get_float_array_region(&remaining, 0, &mut weights)
            .map_err(|e| e.to_string())?;
        if initial.iter().chain(&weights).any(|v| !v.is_finite()) {
            return Ok(-1);
        }
        let mut failure = None;
        let selected = draw_tunnel_count(&initial, &mut weights, |chances| {
            if failure.is_some() {
                return -1;
            }
            // Rust owns the weighted calculation. Only the existing seeded
            // float draw crosses back into Java, and only for a positive bag.
            weighted_index(chances, |total| {
                let args = [JValue::Float(total)];
                match env
                    .call_static_method(RANDOM, "Float", "(F)F", &args)
                    .and_then(|value| value.f())
                {
                    Ok(roll) => roll,
                    Err(error) => {
                        failure = Some(error.to_string());
                        f32::NAN
                    }
                }
            })
            .map_or(-1, |index| index as jint)
        });
        if let Some(error) = failure {
            return Err(error);
        }
        env.set_float_array_region(&remaining, 0, &weights)
            .map_err(|e| e.to_string())?;
        Ok(selected.map_or(-1, |index| index as jint))
    })();
    match result {
        Ok(index) => index,
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                super::throw_illegal_argument(&mut env, error);
            }
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_weight_selection_skips_depleted_draw_and_preserves_boundaries() {
        assert_eq!(weighted_index(&[0.0, -1.0], |_| panic!()), None);
        let weights = [2.0, -1.0, 1.0];
        assert_eq!(
            weighted_index(&weights, |sum| {
                assert_eq!(sum, 3.0);
                0.0
            }),
            Some(0)
        );
        assert_eq!(weighted_index(&weights, |_| 2.0), Some(2));
        assert_eq!(weighted_index(&weights, |_| 3.0), None);
    }

    #[test]
    fn tunnel_bag_consumes_and_resets_without_extra_draws() {
        let original = [2.0, 1.0, 0.0];
        let mut remaining = original;
        let mut seen = Vec::new();
        let count = draw_tunnel_count(&original, &mut remaining, |weights| {
            seen.push(weights.to_vec());
            1
        })
        .unwrap();
        assert_eq!(count, 1);
        assert_eq!(remaining, [2.0, 0.0, 0.0]);
        assert_eq!(seen, [original.to_vec()]);

        remaining = [0.0, -1.0, 0.0];
        seen.clear();
        let mut draws = [-1, 0].into_iter();
        let count = draw_tunnel_count(&original, &mut remaining, |weights| {
            seen.push(weights.to_vec());
            draws.next().unwrap()
        })
        .unwrap();
        assert_eq!(count, 0);
        assert_eq!(remaining, [1.0, 1.0, 0.0]);
        assert_eq!(seen, [vec![0.0, -1.0, 0.0], original.to_vec()]);
        assert!(draw_tunnel_count(&[], &mut [], |_| panic!()).is_err());
        assert!(draw_tunnel_count(&original, &mut remaining, |_| 3).is_err());
        assert!(draw_tunnel_count(&original, &mut remaining, |_| -1).is_err());
    }

    #[test]
    fn branch_selection_preserves_rejected_draws_and_bounds_retries() {
        let connectors = [true, false, true];
        let mut draws = [0, 2, 1].into_iter();
        let selected = select_branch_candidate(
            connectors.len(),
            |_| Ok(draws.next().unwrap()),
            |index| Ok(!connectors[index]),
        )
        .unwrap();
        assert_eq!(selected, Some(1));
        assert_eq!(draws.next(), None);

        let mut calls = 0;
        let selected = select_branch_candidate(
            1,
            |_| {
                calls += 1;
                Ok(0)
            },
            |_| Ok(false),
        )
        .unwrap();
        assert_eq!(selected, None);
        assert_eq!(calls, 101);
        assert!(select_branch_candidate(0, |_| panic!(), |_| panic!()).is_err());
    }

    #[test]
    fn setup_preserves_weighted_shuffle_order_and_room_identity() {
        let facts = [
            [1, 4, 1, 1],
            [2, 4, 1, 1],
            [4, 1, 1, 1],
            [8, 4, 2, 4],
            [8, 4, 1, 1],
            [0, 1, 1, 1],
        ]
        .concat();
        let mut calls = Vec::new();
        let result =
            setup_payload(&facts, 1.0, &[1.0], |ids| calls.push(ids.to_vec()), |_| 0).unwrap();
        assert_eq!(calls, [vec![3, 4, 3, 3, 3], vec![3, 4]]);
        assert_eq!(result, [0, 1, 2, 1, 3, 1, 4, 1, 5]);
    }

    #[test]
    fn invalid_snapshot_does_not_draw_random_numbers() {
        assert!(setup_payload(&[1], 0.5, &[1.0], |_| panic!(), |_| panic!()).is_err());
    }
}
