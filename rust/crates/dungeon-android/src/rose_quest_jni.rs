// SPDX-License-Identifier: GPL-3.0-or-later
//! Thin save-phase adapter for the Sad Ghost's surface reunion.

use dungeon_core::rose_quest::{is_restored_rose, reunion_cue, RoseQuestPhase};
use jni::{
    objects::{JClass, JFloatArray},
    sys::{jboolean, jfloat, jint, JNI_TRUE},
    JNIEnv,
};

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustRoseQuest_nativeIsRestoredRose(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    rose_level: jint,
    cursed: jboolean,
) -> jboolean {
    is_restored_rose(rose_level, cursed != 0).into()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustRoseQuest_nativeOnSurfaceArrival(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    phase: jint,
    completed_ascension: jboolean,
    ghost_quest_completed: jboolean,
    has_restored_uncursed_rose: jboolean,
) -> jint {
    RoseQuestPhase::from_saved(phase).map_or(phase, |state| {
        state
            .on_surface_arrival(
                completed_ascension == JNI_TRUE,
                ghost_quest_completed == JNI_TRUE,
                has_restored_uncursed_rose == JNI_TRUE,
            )
            .to_saved()
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustRoseQuest_nativeCanReunite(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    phase: jint,
    on_surface: jboolean,
    interacting_with_widow: jboolean,
    has_restored_uncursed_rose: jboolean,
) -> jboolean {
    RoseQuestPhase::from_saved(phase)
        .is_some_and(|state| {
            state.can_reunite(
                on_surface == JNI_TRUE,
                interacting_with_widow == JNI_TRUE,
                has_restored_uncursed_rose == JNI_TRUE,
            )
        })
        .into()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustRoseQuest_nativeReunite(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    phase: jint,
    on_surface: jboolean,
    interacting_with_widow: jboolean,
    has_restored_uncursed_rose: jboolean,
) -> jint {
    RoseQuestPhase::from_saved(phase).map_or(phase, |state| {
        state
            .reunite(
                on_surface == JNI_TRUE,
                interacting_with_widow == JNI_TRUE,
                has_restored_uncursed_rose == JNI_TRUE,
            )
            .to_saved()
    })
}

/// Returns completion; channels are copied into the caller's reusable array.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustRoseQuest_nativeSampleReunionCue(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    elapsed: jfloat,
    channels: JFloatArray<'_>,
) -> jboolean {
    let cue = reunion_cue(elapsed);
    if env
        .get_array_length(&channels)
        .map_or(true, |length| length < cue.channels.len() as jint)
        || env
            .set_float_array_region(&channels, 0, &cue.channels)
            .is_err()
    {
        return JNI_TRUE;
    }
    cue.finished.into()
}
