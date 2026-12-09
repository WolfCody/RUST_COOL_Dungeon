//! Narrow JNI boundary between the Android Java shell and Rust gameplay logic.
//!
//! Keep Android framework types and JNI references in this crate. The core
//! seed parser remains platform-independent and is exercised by its own
//! deterministic compatibility tests.

use dungeon_core::{
    blob_effects::{
        self, FireCellInput, FireCellOutcome, FreezingCellOutcome, FreezingCharacterInput,
        FreezingCharacterOutcome,
    },
    dungeon_seed,
    stench_gas::{stench_gas_cell_effect, StenchGasCellInput},
};
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

fn pack_fire_cell_outcome(outcome: FireCellOutcome) -> jlong {
    let mut flags = 0_u64;
    flags |= u64::from(outcome.clear_freezing);
    flags |= u64::from(outcome.apply_burning) << 1;
    flags |= u64::from(outcome.destroy_terrain) << 2;
    flags |= u64::from(outcome.spread) << 3;
    ((flags << 32) | u64::from(outcome.next_fire as u32)) as jlong
}

fn pack_freezing_cell_outcome(outcome: FreezingCellOutcome) -> jlong {
    let mut flags = 0_u64;
    flags |= u64::from(outcome.clear_fire);
    flags |= u64::from(outcome.apply_freezing) << 1;
    ((flags << 32) | u64::from(outcome.next_freezing as u32)) as jlong
}

fn pack_optional_damage(damage: Option<i32>) -> jlong {
    match damage {
        Some(damage) => ((1_u64 << 32) | u64::from(damage as u32)) as jlong,
        None => 0,
    }
}

fn pack_freezing_effects(outcome: FreezingCharacterOutcome) -> jlong {
    let frost_bits = outcome.frost_duration.unwrap_or(0.0).to_bits();
    let chill_bits = outcome.chill_duration.unwrap_or(0.0).to_bits();
    ((u64::from(frost_bits) << 32) | u64::from(chill_bits)) as jlong
}

fn throw_illegal_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

#[derive(Debug)]
enum JavaStringError {
    Null,
    Jni(jni::errors::Error),
}

fn read_java_string<'local>(
    env: &mut JNIEnv<'local>,
    value: &JString<'local>,
) -> Result<String, JavaStringError> {
    if value.as_raw().is_null() {
        return Err(JavaStringError::Null);
    }

    env.get_string(value)
        .map(Into::into)
        .map_err(JavaStringError::Jni)
}

fn reject_java_string(env: &mut JNIEnv<'_>, error: JavaStringError) {
    match error {
        JavaStringError::Null => {
            let _ = env.throw_new(
                "java/lang/NullPointerException",
                "String argument must not be null",
            );
        }
        JavaStringError::Jni(error) => {
            // Preserve an exception already raised by the JVM instead of replacing it.
            if !matches!(env.exception_check(), Ok(true)) {
                let _ = env.throw_new("java/lang/IllegalStateException", error.to_string());
            }
        }
    }
}

fn make_java_string(env: &mut JNIEnv<'_>, value: &str) -> jstring {
    match env.new_string(value) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a nine-letter seed code using the Rust compatibility implementation.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertFromCode<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    code: JString<'local>,
) -> jlong {
    let code = match read_java_string(&mut env, &code) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return 0;
        }
    };

    match dungeon_seed::convert_from_code(&code) {
        Ok(seed) => seed,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            0
        }
    }
}

/// Format a numeric seed as the canonical AAA-AAA-AAA representation.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertToCode<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    seed: jlong,
) -> jstring {
    match dungeon_seed::convert_to_code(seed) {
        Ok(code) => make_java_string(&mut env, &code),
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            std::ptr::null_mut()
        }
    }
}

/// Convert user input with the legacy code, numeric, and Java-hash precedence.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeConvertFromText<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JString<'local>,
) -> jlong {
    let input = match read_java_string(&mut env, &input) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return -1;
        }
    };

    dungeon_seed::convert_from_text(&input)
}

/// Decide whether a ConfusionGas cell requests the legacy Vertigo duration.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_ConfusionGas_nativeDurationAtCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
) -> jfloat {
    dungeon_core::confusion_gas::confusion_gas_duration_at_cell(volume, immune != 0).unwrap_or(0.0)
}

/// Resolve the character-side Frost and Chill requests for one Freezing cell.
///
/// The two optional durations are packed into one primitive return value to
/// avoid allocating a Java array for every active gas cell.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Freezing_nativeCharacterEffect(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    already_frosted: jboolean,
    already_chilled: jboolean,
    chill_cooldown: jfloat,
    chill_resistance: jfloat,
    in_water: jboolean,
    frost_immune: jboolean,
) -> jlong {
    let outcome = blob_effects::freezing_character_effect(FreezingCharacterInput {
        already_frosted: already_frosted != 0,
        already_chilled: already_chilled != 0,
        chill_cooldown,
        chill_resistance,
        in_water: in_water != 0,
        frost_immune: frost_immune != 0,
    });
    pack_freezing_effects(outcome)
}

/// Canonicalize valid seed codes while returning arbitrary text unchanged.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_DungeonSeed_nativeFormatText<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JString<'local>,
) -> jstring {
    let input = match read_java_string(&mut env, &input) {
        Ok(value) => value,
        Err(error) => {
            reject_java_string(&mut env, error);
            return std::ptr::null_mut();
        }
    };

    let formatted = dungeon_seed::format_text(&input);
    make_java_string(&mut env, &formatted)
}

/// Resolve ToxicGas damage and its active-cell/immunity gate in Rust.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_ToxicGas_nativeDamageAtCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
    scaling_depth: jint,
) -> jlong {
    let damage = blob_effects::toxic_gas_damage_at_cell(volume, immune != 0, scaling_depth);
    pack_optional_damage(damage)
}

/// Resolve the ParalyticGas duration and its active-cell/immunity gate in Rust.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_ParalyticGas_nativeDurationAtCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
) -> jfloat {
    blob_effects::paralytic_gas_duration_at_cell(volume, immune != 0).unwrap_or(0.0)
}

/// Return the StenchGas side effects selected by the Rust gameplay rules.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_StenchGas_nativeEffectFlagsAtCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    volume: jint,
    immune: jboolean,
    is_hero: jboolean,
    already_paralysed: jboolean,
    fetid_rat_present: jboolean,
) -> jint {
    let outcome = stench_gas_cell_effect(StenchGasCellInput {
        volume,
        immune: immune != 0,
        is_hero: is_hero != 0,
        already_paralysed: already_paralysed != 0,
        fetid_rat_present: fetid_rat_present != 0,
    });

    i32::from(outcome.effect_flags())
}

/// Evaluate one Fire.evolve cell in Rust. Low 32 bits are next volume;
/// high-word bits 0..3 are clear-freezing, burn, destroy-terrain, and spread.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Fire_nativeEvolveCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    fire: jint,
    freezing: jint,
    flammable: jboolean,
    north_fire: jint,
    west_fire: jint,
    east_fire: jint,
    south_fire: jint,
) -> jlong {
    let outcome = blob_effects::evolve_fire_cell(FireCellInput {
        fire,
        freezing,
        flammable: flammable != 0,
        orthogonal_fire: [north_fire, west_fire, east_fire, south_fire],
    });
    pack_fire_cell_outcome(outcome)
}

/// Evaluate one Freezing.evolve cell in Rust. Low 32 bits are next volume;
/// high-word bits 0..1 are clear-fire and apply-freezing.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Freezing_nativeEvolveCell(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    freezing: jint,
    fire: jint,
) -> jlong {
    let outcome = blob_effects::evolve_freezing_cell(freezing, fire);
    pack_freezing_cell_outcome(outcome)
}

fn toxic_gas_damage_for_depth(scaling_depth: jint) -> jint {
    blob_effects::toxic_gas_damage(scaling_depth)
}

/// Compute legacy ToxicGas damage once per blob evolution tick.
///
/// Cell selection, immunity checks and authoritative damage application stay
/// in the Android adapter; only deterministic depth scaling crosses JNI.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_ToxicGas_nativeDamageAtDepth(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    scaling_depth: jint,
) -> jint {
    toxic_gas_damage_for_depth(scaling_depth)
}

#[cfg(test)]
mod toxic_gas_jni_tests {
    use super::toxic_gas_damage_for_depth;

    #[test]
    fn toxic_gas_damage_bridge_preserves_legacy_depth_steps() {
        assert_eq!(toxic_gas_damage_for_depth(0), 1);
        assert_eq!(toxic_gas_damage_for_depth(4), 1);
        assert_eq!(toxic_gas_damage_for_depth(5), 2);
        assert_eq!(toxic_gas_damage_for_depth(14), 3);
        assert_eq!(toxic_gas_damage_for_depth(15), 4);
    }

    #[test]
    fn toxic_gas_damage_bridge_preserves_java_integer_division_for_negative_input() {
        assert_eq!(toxic_gas_damage_for_depth(-4), 1);
        assert_eq!(toxic_gas_damage_for_depth(-5), 0);
    }
}


#[cfg(test)]
mod fire_freezing_jni_tests {
    use super::{pack_fire_cell_outcome, pack_freezing_cell_outcome};
    use dungeon_core::blob_effects::{FireCellOutcome, FreezingCellOutcome};

    #[test]
    fn fire_packing_preserves_signed_volume_and_all_effect_flags() {
        let packed = pack_fire_cell_outcome(FireCellOutcome {
            next_fire: -7,
            clear_freezing: true,
            apply_burning: false,
            destroy_terrain: true,
            spread: true,
        }) as u64;

        assert_eq!(packed as u32, (-7_i32) as u32);
        assert_eq!(packed >> 32, 0b1101);
    }

    #[test]
    fn freezing_packing_preserves_signed_volume_and_effect_flags() {
        let packed = pack_freezing_cell_outcome(FreezingCellOutcome {
            next_freezing: i32::MIN,
            clear_fire: true,
            apply_freezing: true,
        }) as u64;

        assert_eq!(packed as u32, i32::MIN as u32);
        assert_eq!(packed >> 32, 0b11);
    }
}
