// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign field-of-view adapter. All geometry stays in dungeon-core.

use dungeon_core::{
    geometry::PointI,
    grid::GridSize,
    shadow_casting::{cast_shadow, circular_row_limit, MAX_SHADOW_DISTANCE},
};
use jni::{
    objects::{JBooleanArray, JClass},
    sys::{jint, jintArray},
    JNIEnv,
};

fn rounding_payload() -> Vec<jint> {
    (1..=MAX_SHADOW_DISTANCE)
        .flat_map(|distance| (0..=distance).map(move |row| circular_row_limit(distance, row)))
        .collect()
}

fn compute_mask(
    x: jint,
    y: jint,
    width: jint,
    distance: jint,
    blocking: &[bool],
) -> Result<Vec<u8>, String> {
    let width = usize::try_from(width)
        .ok()
        .filter(|&width| width != 0)
        .ok_or("Invalid shadow grid width")?;
    if blocking.len() % width != 0 {
        return Err("Invalid shadow grid length".to_owned());
    }
    let grid = GridSize::new(width, blocking.len() / width).map_err(|error| error.to_string())?;
    let mut visible = vec![false; grid.area()];
    cast_shadow(grid, PointI::new(x, y), &mut visible, blocking, distance)
        .map_err(|error| error.to_string())?;
    Ok(visible.into_iter().map(u8::from).collect())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_mechanics_ShadowCaster_nativeRounding(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jintArray {
    let result = (|| -> jni::errors::Result<jintArray> {
        let data = rounding_payload();
        let array = env.new_int_array(data.len() as jint)?;
        env.set_int_array_region(&array, 0, &data)?;
        Ok(array.into_raw())
    })();
    match result {
        Ok(array) => array,
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                super::throw_illegal_argument(&mut env, error.to_string());
            }
            std::ptr::null_mut()
        }
    }
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_mechanics_ShadowCaster_nativeCast(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    x: jint,
    y: jint,
    width: jint,
    field_of_view: JBooleanArray<'_>,
    blocking: JBooleanArray<'_>,
    distance: jint,
) {
    let result = (|| -> Result<(), String> {
        let len = env
            .get_array_length(&field_of_view)
            .map_err(|error| error.to_string())? as usize;
        let blocking = super::read_boolean_array(&mut env, &blocking, len, "blocking")?;
        let visible = compute_mask(x, y, width, distance, &blocking)?;
        env.set_boolean_array_region(&field_of_view, 0, &visible)
            .map_err(|error| error.to_string())
    })();
    if let Err(error) = result {
        if !env.exception_check().unwrap_or(true) {
            super::throw_illegal_argument(&mut env, error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_payload_matches_legacy_table_without_corner_override() {
        let table = rounding_payload();
        assert_eq!(table.len(), 230);
        assert_eq!(&table[..5], &[0, 1, 0, 1, 1]);
        assert_eq!(table.last(), Some(&4));
    }

    #[test]
    fn mask_payload_preserves_wall_visibility_and_range_two_corners() {
        let mut blocking = [false; 49];
        blocking[25] = true;
        let visible = compute_mask(3, 3, 7, 3, &blocking).unwrap();
        assert_eq!(visible[24], 1);
        assert_eq!(visible[25], 1);
        assert_eq!(visible[26], 0);
        let clear = compute_mask(3, 3, 7, 2, &[false; 49]).unwrap();
        assert_eq!(clear[40], 1);
    }

    #[test]
    fn malformed_grid_and_origin_are_rejected() {
        assert!(compute_mask(0, 0, 0, 3, &[false; 9]).is_err());
        assert!(compute_mask(0, 0, 4, 3, &[false; 9]).is_err());
        assert!(compute_mask(3, 0, 3, 3, &[false; 9]).is_err());
    }
}
