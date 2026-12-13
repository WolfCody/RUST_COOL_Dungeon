// SPDX-License-Identifier: GPL-3.0-or-later
//! Live campaign generation-count and scheduled-loot rules.

use dungeon_core::regular_level::{
    cached_rations_due, dried_rose_petals_needed, extra_spyglass_loot_count,
    guide_page_drop_chance, region_lore_target_floor, regular_item_drop_count, regular_mob_limit,
    regular_room_counts,
};
use jni::{
    objects::{JClass, JValue},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};

fn room_count(count: jint, kind: jint, bonus: bool) -> Result<jint, String> {
    let count = usize::try_from(count).map_err(|error| error.to_string())?;
    // Calls remain separate because the Java factories can consume RNG between
    // standard, special and secret room count selection.
    let adjusted = match kind {
        0 => regular_room_counts(count, 0, 0, bonus, false).standard,
        1 => regular_room_counts(0, count, 0, bonus, false).special,
        2 => regular_room_counts(0, 0, count, false, bonus).secret,
        _ => return Err("Unknown campaign room kind".to_owned()),
    };
    jint::try_from(adjusted).map_err(|error| error.to_string())
}

fn return_count(env: &mut JNIEnv<'_>, result: Result<jint, String>) -> jint {
    match result {
        Ok(count) => count,
        Err(error) => {
            if !env.exception_check().unwrap_or(true) {
                super::throw_illegal_argument(env, error);
            }
            0
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeRoomCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    count: jint,
    kind: jint,
    bonus: jboolean,
) -> jint {
    return_count(&mut env, room_count(count, kind, bonus != 0))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeMobLimit(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    amulet: jboolean,
    large: jboolean,
) -> jint {
    let mut failure = None;
    let count = regular_mob_limit(depth, amulet != 0, large != 0, || {
        // Rust decides whether to draw; floors <= 1 never advance the RNG.
        let args = [JValue::Int(3)];
        match env
            .call_static_method("com/watabou/utils/Random", "Int", "(I)I", &args)
            .and_then(|value| value.i())
        {
            Ok(roll) => roll,
            Err(error) => {
                failure = Some(error.to_string());
                0
            }
        }
    });
    return_count(&mut env, failure.map_or(Ok(count), Err))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeItemCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    large: jboolean,
    roll: jint,
) -> jint {
    let result = usize::try_from(roll)
        .ok()
        .and_then(|roll| regular_item_drop_count(large != 0, roll))
        .map(|count| count as jint)
        .ok_or_else(|| "Invalid weighted item count roll".to_owned());
    return_count(&mut env, result)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeRosePetals(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    already_dropped: jint,
) -> jint {
    dried_rose_petals_needed(depth, already_dropped)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeGuideChance(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
) -> jfloat {
    guide_page_drop_chance(depth)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeSpyglassCount(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    roll: jfloat,
    chance: jfloat,
) -> jint {
    extra_spyglass_loot_count(roll, chance)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeCachedRationsDue(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    depth: jint,
    dropped_count: jfloat,
    talent_points: jint,
) -> jboolean {
    cached_rations_due(depth, dropped_count, talent_points).into()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_levels_RegularLevel_nativeLoreTargetFloor(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    region: jint,
    pages_found: jint,
    total_pages: jint,
) -> jint {
    if !(1..=5).contains(&region)
        || pages_found < 0
        || total_pages <= 0
        || pages_found > total_pages
    {
        return -1;
    }
    region_lore_target_floor(region, pages_found as usize, total_pages as usize).unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_counts_are_independent_of_factory_draw_order() {
        assert_eq!(room_count(5, 0, true), Ok(8));
        assert_eq!(room_count(5, 1, true), Ok(6));
        assert_eq!(room_count(5, 2, true), Ok(6));
        for kind in 0..=2 {
            assert_eq!(room_count(5, kind, false), Ok(5));
        }
        assert!(room_count(5, 3, true).is_err());
        assert!(room_count(-1, 0, false).is_err());
    }
}
