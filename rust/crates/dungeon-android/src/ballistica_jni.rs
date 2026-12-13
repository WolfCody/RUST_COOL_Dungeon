// SPDX-License-Identifier: GPL-3.0-or-later
//! JNI adapter for the campaign's canonical Rust Ballistica implementation.

use dungeon_core::{
    ballistics::{Ballistica, BallisticaParams, ProjectileMap},
    cone_aoe::ConeAoe,
    geometry::PointI,
    grid::GridSize,
};
use jni::{
    objects::{JBooleanArray, JClass},
    sys::{jfloat, jint, jintArray},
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

#[allow(clippy::too_many_arguments)]
fn build_cone_result(
    grid: GridSize,
    source: jint,
    collision: jint,
    max_dist: jfloat,
    degrees: jfloat,
    params: jint,
    map: ProjectileMap<'_>,
) -> Result<Vec<jint>, String> {
    cell_point(grid, source)?;
    cell_point(grid, collision)?;
    // Bound the half-degree scan; infinity is valid only for distance.
    if max_dist.is_nan() || max_dist < 0.0 || !(0.0..=360.0).contains(&degrees) {
        return Err("Invalid cone distance or angle".to_owned());
    }
    let params = BallisticaParams::from_bits(params as u8);
    let core = Ballistica {
        path: Vec::new(),
        source_pos: source as usize,
        collision_pos: collision as usize,
        collision_properties: params,
        distance: 0,
    };
    let cone = ConeAoe::build(grid, &core, max_dist, degrees, map, params)
        .map_err(|error| error.to_string())?;
    let mut result = vec![cone.rays.len() as jint];
    for (index, ray) in cone.rays.into_iter().enumerate() {
        result.push(jint::from(
            cone.outer_ray_indices.binary_search(&index).is_ok(),
        ));
        result.push(ray.collision_pos as jint);
        result.push(ray.distance as jint);
        result.push(ray.path.len() as jint);
        result.extend(ray.path.into_iter().map(|cell| cell as jint));
    }
    Ok(result)
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_mechanics_ConeAOE_nativeBuild(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    source: jint,
    collision: jint,
    max_dist: jfloat,
    degrees: jfloat,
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
        let data = build_cone_result(
            grid,
            source,
            collision,
            max_dist,
            degrees,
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
    fn cone_payload_preserves_ray_order_outer_membership_and_path() {
        let grid = checked_grid(11, 11).unwrap();
        let passable = [true; 121];
        let empty = [false; 121];
        let map = ProjectileMap::new(&passable, &empty, &empty, &empty);
        let data = build_cone_result(grid, 58, 62, f32::INFINITY, 60.0, 1, map).unwrap();
        let ray_count = data[0] as usize;
        let mut cursor = 1;
        let mut outer_count = 0;
        assert!(ray_count > 1);
        for _ in 0..ray_count {
            outer_count += data[cursor];
            let collision = data[cursor + 1];
            let dist = data[cursor + 2] as usize;
            let len = data[cursor + 3] as usize;
            cursor += 4;
            assert_eq!(data[cursor], 58);
            assert_eq!(data[cursor + dist], collision);
            cursor += len;
        }
        assert_eq!(cursor, data.len());
        assert!(outer_count > 0);
        assert!(build_cone_result(grid, 58, 62, 4.0, f32::INFINITY, 1, map).is_err());
    }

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
