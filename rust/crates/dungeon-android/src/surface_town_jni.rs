// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_core::surface_town::{
    extend_legacy_town, new_town, surface_car_row, upper_inn_cells, TownTiles, GROCER_CELL,
    GROCER_FALLBACK, INN_CEILING, INN_CELLS, INN_FIRST_ROW, INN_FLOOR, INN_STAIR_RISE,
    LARGE_COURT_HEIGHT, LEGACY_HEIGHT, LEGACY_INN_HEIGHT, PREVIOUS_HEIGHT, SMALL_COURT_HEIGHT,
    WIDTH,
};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jboolean, jfloatArray, jint, jintArray},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeTownLayout(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    previous: JIntArray<'_>,
    tile_ids: JIntArray<'_>,
) -> jintArray {
    let result = (|| -> Result<Option<JIntArray<'_>>, String> {
        let mut ids = [0; 11];
        if env.get_array_length(&tile_ids).map_err(|e| e.to_string())? as usize != ids.len() {
            return Err("Wolf Haven requires the saved terrain IDs".to_owned());
        }
        env.get_int_array_region(&tile_ids, 0, &mut ids)
            .map_err(|e| e.to_string())?;
        let [wall, ground, grass, paving, indoors, door, statue, shelf, barricade, water, exit] =
            ids;
        let tiles = TownTiles {
            wall,
            ground,
            grass,
            paving,
            indoors,
            door,
            statue,
            shelf,
            barricade,
            water,
            exit,
        };
        let len = env.get_array_length(&previous).map_err(|e| e.to_string())? as usize;
        let layout = if len == 0 {
            new_town(tiles)
        } else {
            if ![
                LEGACY_HEIGHT,
                SMALL_COURT_HEIGHT,
                LARGE_COURT_HEIGHT,
                LEGACY_INN_HEIGHT,
                PREVIOUS_HEIGHT,
                dungeon_core::surface_town::HEIGHT,
            ]
            .into_iter()
            .any(|height| len == WIDTH * height)
            {
                return Ok(None);
            }
            let mut old = vec![0; len];
            env.get_int_array_region(&previous, 0, &mut old)
                .map_err(|e| e.to_string())?;
            let Some(layout) = extend_legacy_town(&old, tiles) else {
                return Ok(None);
            };
            layout
        };
        let output = env
            .new_int_array(layout.len() as jint)
            .map_err(|e| e.to_string())?;
        env.set_int_array_region(&output, 0, &layout)
            .map_err(|e| e.to_string())?;
        Ok(Some(output))
    })();
    match result {
        Ok(Some(output)) => output.into_raw(),
        Ok(None) => std::ptr::null_mut(),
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
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeSurfaceCarRow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
) -> jint {
    surface_car_row(width as usize, height as usize).map_or(-1, |y| y as jint)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeGrocerCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    fallback: jboolean,
) -> jint {
    (if fallback == 0 {
        GROCER_CELL
    } else {
        GROCER_FALLBACK
    }) as jint
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeInnElevations(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jfloatArray {
    let mut values = vec![
        (INN_FIRST_ROW * WIDTH) as f32,
        INN_FLOOR,
        INN_CEILING,
        INN_STAIR_RISE,
    ];
    // Explicit cell indices prevent elevating the connecting road and
    // all new districts south of the inn along with the upper rooms.
    values.extend(upper_inn_cells().map(|cell| cell as f32));
    let Ok(output) = env.new_float_array(values.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, &values).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeInnCells(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jintArray {
    let values = INN_CELLS.map(|cell| cell as jint);
    let Ok(output) = env.new_int_array(values.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&output, 0, &values).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeDzekCells(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jintArray {
    guest_cells(env, dungeon_core::surface_town::DZEK_CELLS)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeNewYearGuests(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jintArray {
    guest_cells(env, dungeon_core::surface_town::NEW_YEAR_GUESTS)
}

fn guest_cells<const N: usize>(env: JNIEnv<'_>, cells: [usize; N]) -> jintArray {
    let values = cells.map(|cell| cell as jint);
    let Ok(out) = env.new_int_array(values.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&out, 0, &values).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_SurfaceTownLevel_nativeHolidayDate(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    month: jint,
    day: jint,
) -> jboolean {
    dungeon_core::surface_town::set_holiday_date(month, day) as jboolean
}

// Reuse a bounded scratch stream. Only the used portion crosses JNI once per frame.
thread_local! {
    static SHOW: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_scenes_HolidayShow_nativeFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    kind: jint,
    elapsed: f32,
    dt: f32,
    out: jni::objects::JFloatArray<'_>,
) -> jint {
    use dungeon_render::world_mesh::holiday;
    if !dungeon_core::surface_town::festive() || out.is_null() {
        return 0;
    }
    SHOW.with(|scratch| {
        let Ok(mut v) = scratch.try_borrow_mut() else {
            return 0;
        };
        if !matches!(holiday::frame(&mut v, kind, elapsed, dt), Ok(true))
            || v.len() > holiday::HEADER + holiday::MAX_VERTICES * 12
            || (env.get_array_length(&out).unwrap_or(0) as usize) < v.len()
            || env.set_float_array_region(&out, 0, &v).is_err()
        {
            return 0;
        }
        (v.len() - holiday::HEADER) as jint
    })
}
