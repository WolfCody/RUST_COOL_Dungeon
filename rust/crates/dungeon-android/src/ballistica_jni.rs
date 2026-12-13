// SPDX-License-Identifier: GPL-3.0-or-later
//! JNI adapter for the campaign's canonical Rust Ballistica implementation.

use dungeon_core::{
    ballistics::{Ballistica, BallisticaParams, ProjectileMap},
    geometry::PointI,
    grid::GridSize,
};
use jni::{
    objects::{JBooleanArray, JClass},
    sys::{jint, jintArray},
    JNIEnv,
};

fn checked_grid(width: jint, height: jint) -> Result<GridSize, String> {
    if width <= 0 || height <= 0 || width.checked_mul(height).is_none() {
        return Err("Invalid Ballistica grid dimensions".to_owned());
    }
    GridSize::new(width as usize, height as usize).map_err(|error| error.to_string())
}

fn cell_point(grid: GridSize, cell: jint) -> Result<PointI, String> {
    if cell < 0 || cell as usize >= grid.area() {
        return Err(format!("Ballistica cell {cell} is outside the map"));
    }
    let index = cell as usize;
    Ok(PointI::new(
        (index % grid.width()) as i32,
        (index / grid.width()) as i32,
    ))
}

fn build_result(
    grid: GridSize,
    from: jint,
    to: jint,
    params: jint,
    map: ProjectileMap<'_>,
) -> Result<Vec<jint>, String> {
    let ray = Ballistica::build(
        grid,
        cell_point(grid, from)?,
        cell_point(grid, to)?,
        map,
        BallisticaParams::from_bits(params as u8),
    )
    .map_err(|error| error.to_string())?;
    let mut result = Vec::with_capacity(ray.path.len() + 2);
    result.push(ray.collision_pos as jint);
    result.push(ray.distance as jint);
    result.extend(ray.path.into_iter().map(|cell| cell as jint));
    Ok(result)
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_mechanics_Ballistica_nativeBuild(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    from: jint,
    to: jint,
    params: jint,
    passable: JBooleanArray<'_>,
    avoid: JBooleanArray<'_>,
    solid: JBooleanArray<'_>,
    occupied: JBooleanArray<'_>,
) -> jintArray {
    let result = (|| -> Result<jintArray, String> {
        let grid = checked_grid(width, height)?;
        let area = grid.area();
        let passable = super::read_boolean_array(&mut env, &passable, area, "passable")?;
        let avoid = super::read_boolean_array(&mut env, &avoid, area, "avoid")?;
        let solid = super::read_boolean_array(&mut env, &solid, area, "solid")?;
        let occupied = super::read_boolean_array(&mut env, &occupied, area, "occupied")?;
        let data = build_result(
            grid,
            from,
            to,
            params,
            ProjectileMap::new(&passable, &avoid, &solid, &occupied),
        )?;
        let len = jint::try_from(data.len()).map_err(|error| error.to_string())?;
        let array = env.new_int_array(len).map_err(|error| error.to_string())?;
        env.set_int_array_region(&array, 0, &data)
            .map_err(|error| error.to_string())?;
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
    fn campaign_payload_preserves_full_path_and_first_character_collision() {
        let grid = checked_grid(7, 3).unwrap();
        let passable = [true; 21];
        let empty = [false; 21];
        let mut occupied = empty;
        occupied[10] = true;
        let map = ProjectileMap::new(&passable, &empty, &empty, &occupied);
        let result = build_result(grid, 8, 12, 7, map).unwrap();
        assert_eq!(result, [10, 2, 8, 9, 10, 11, 12]);
    }

    #[test]
    fn campaign_payload_rejects_invalid_input_and_keeps_border_fallback() {
        let grid = checked_grid(7, 3).unwrap();
        let passable = [true; 21];
        let empty = [false; 21];
        let map = ProjectileMap::new(&passable, &empty, &empty, &empty);
        assert_eq!(build_result(grid, 0, 12, 7, map).unwrap(), [0, 0, 0]);
        assert!(build_result(grid, -1, 12, 7, map).is_err());
        assert!(build_result(grid, 8, 21, 7, map).is_err());
        assert!(checked_grid(i32::MAX, 2).is_err());
    }
}
