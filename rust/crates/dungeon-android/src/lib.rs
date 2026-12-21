//! Narrow JNI boundary between the Android Java shell and Rust gameplay logic.
//!
//! Keep Android framework types and JNI references in this crate. The core
//! seed parser remains platform-independent and is exercised by its own
//! deterministic compatibility tests.

mod amulet_floor_jni;
mod ballistica_jni;
mod fog_jni;
mod fps_runtime;
mod frame_profile;
mod wall_blocking_jni;
mod web_jni;

mod regular_builder_jni;

mod biome_jni;
mod campaign_jni;
mod caves_arena_jni;
mod electricity_jni;
mod game_mode;
mod grass_overlay_jni;
mod grocery;
mod halls_arena_jni;
mod loot_deck_jni;
mod maze_jni;
mod mine_gold_jni;
mod mob_navigation_jni;
mod mob_rotation_jni;
mod patch_jni;
mod patch_room_jni;
mod prison_boss_jni;
mod red_moon_floor_jni;
mod room_graph_jni;
mod room_placement_jni;
mod rose_quest_jni;
mod shadow_jni;
mod surface_lighting_jni;
mod surface_town_jni;
mod tavern;
mod terrain_jni;
mod title_menu_jni;
mod town_jukebox_jni;
mod trap_placement_jni;
mod vertical_corridor_jni;
mod viewmodel_jni;
mod vision_jni;
mod water_overlay_jni;
mod wolf_lab;

mod regular_level_jni;

use dungeon_core::{
    bleeding,
    blob_effects::{
        self, FireCellInput, FireCellOutcome, FreezingCellOutcome, FreezingCharacterInput,
        FreezingCharacterOutcome,
    },
    blobs::{evolve_blob_buffers, BlobTick},
    buffs::{process_shields, ShieldBuff as CoreShieldBuff},
    burning::{BurningState, BurningTickInput},
    character_damage::{calculate_pre_shield_damage, DamageModifiers},
    combat_math::WeaponAugment,
    corrosion::{CorrosionState, CorrosionTickOutcome},
    dungeon_seed,
    geometry::PointI,
    geometry::RectI,
    grid::Grid,
    hero_combat::{
        self, HeroArmorEvasionAugment, HeroArmorEvasionInput, HeroAttackSkillInput,
        HeroAttackSkillResult, HeroDamageReductionInput, HeroDamageRollInput, HeroDamageRollSource,
        HeroDefenseRoll, HeroDefenseSkillInput, HeroDefenseSkillResult,
    },
    poison,
    stench_gas::{stench_gas_cell_effect, StenchGasCellInput},
};
use dungeon_pathfinding::{
    build_distance_map_into, build_distance_map_to_any_into, find_path_into, get_flee_step,
    get_step_back, get_step_into,
    mob_pathing::{get_closer as get_mob_closer, MobPathContext, MobPathState},
    DistanceMapRequest, FleeStepRequest,
};
use jni::objects::{JBooleanArray, JClass, JFloatArray, JIntArray, JString, ReleaseMode};
use jni::sys::{jboolean, jbyte, jbyteArray, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

fn pack_fire_cell_outcome(outcome: FireCellOutcome) -> jlong {
    let mut flags = 0_u64;
    flags |= outcome.clear_freezing as u64;
    flags |= (outcome.apply_burning as u64) << 1;
    flags |= (outcome.destroy_terrain as u64) << 2;
    flags |= (outcome.spread as u64) << 3;
    ((flags << 32) | u64::from(outcome.next_fire as u32)) as jlong
}

fn pack_freezing_cell_outcome(outcome: FreezingCellOutcome) -> jlong {
    let mut flags = 0_u64;
    flags |= outcome.clear_fire as u64;
    flags |= (outcome.apply_freezing as u64) << 1;
    ((flags << 32) | u64::from(outcome.next_freezing as u32)) as jlong
}

const CORROSION_HAS_DAMAGE: jint = 1 << 0;
const CORROSION_SPEND_TICK: jint = 1 << 1;
const CORROSION_DETACH: jint = 1 << 2;
const CORROSION_UPDATE_INCOMING_DOT: jint = 1 << 3;

fn pack_corrosion_tick(state: CorrosionState, outcome: CorrosionTickOutcome) -> [jint; 4] {
    let mut flags = 0;
    if outcome.damage.is_some() {
        flags |= CORROSION_HAS_DAMAGE | CORROSION_SPEND_TICK;
    }
    if outcome.detach {
        flags |= CORROSION_DETACH;
    }
    if outcome.needs_incoming_dot_update {
        flags |= CORROSION_UPDATE_INCOMING_DOT;
    }

    [
        state.damage().to_bits() as jint,
        state.remaining().to_bits() as jint,
        outcome.damage.unwrap_or(0),
        flags,
    ]
}

fn pack_optional_damage(damage: Option<i32>) -> jlong {
    match damage {
        Some(damage) => ((1_u64 << 32) | u64::from(damage as u32)) as jlong,
        None => 0,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HeroDamageRollSnapshot {
    unarmed: bool,
    base_damage: jint,
    ring_force_bonus: jint,
    augment_code: jint,
    has_physical_empowerment: bool,
    physical_empower_bonus: jint,
    weapon_recharging_points: jint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HeroDamageReductionSnapshot {
    base_damage_reduction: jint,
    has_armor_roll: bool,
    armor_roll: jint,
    armor_strength_requirement: jint,
    has_weapon_roll: bool,
    weapon_roll: jint,
    weapon_strength_requirement: jint,
    strength: jint,
    hold_fast_bonus: jint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HeroDefenseSkillSnapshot {
    base_defense_skill: jfloat,
    ring_evasion_multiplier: jfloat,
    parry_tracker: bool,
    guard_tracker: bool,
    can_attack_enemy: bool,
    charmed_by_enemy: bool,
    has_liquid_agility_tracker: bool,
    liquid_agility_points: jint,
    quarterstaff_defensive_stance: bool,
    paralyzed: bool,
    has_armor: bool,
    armor_strength_requirement: jint,
    hero_strength: jint,
    momentum_freerunning: bool,
    hero_level: jint,
    evasive_armor_talent_points: jint,
    armor_augment_code: jint,
    armor_buffed_level: jint,
    testing_no_armor_def_skill: bool,
    stone_glyph_guaranteed_hit: bool,
}

fn hero_damage_roll_from_snapshot(snapshot: HeroDamageRollSnapshot) -> Option<jint> {
    let weapon_augment = match snapshot.augment_code {
        -1 => None,
        0 => Some(WeaponAugment::Speed),
        1 => Some(WeaponAugment::Damage),
        2 => Some(WeaponAugment::None),
        _ => return None,
    };
    let weapon_recharging_points = match snapshot.weapon_recharging_points {
        -1 => None,
        points if points >= 0 => Some(points),
        _ => return None,
    };

    let source = if snapshot.unarmed {
        HeroDamageRollSource::Unarmed {
            ring_force_damage: snapshot.base_damage,
            weapon_augment,
        }
    } else {
        HeroDamageRollSource::EquippedWeapon {
            weapon_damage: snapshot.base_damage,
            ring_force_bonus: snapshot.ring_force_bonus,
            ring_force_bonus_augment: weapon_augment,
        }
    };

    Some(
        hero_combat::hero_damage_roll(HeroDamageRollInput {
            source,
            physical_empower_bonus: snapshot
                .has_physical_empowerment
                .then_some(snapshot.physical_empower_bonus),
            weapon_recharging_points,
        })
        .damage,
    )
}

fn hero_damage_reduction_from_snapshot(snapshot: HeroDamageReductionSnapshot) -> jint {
    hero_combat::hero_damage_reduction(HeroDamageReductionInput {
        base_damage_reduction: snapshot.base_damage_reduction,
        armor_roll: snapshot.has_armor_roll.then_some(HeroDefenseRoll {
            rolled_defense: snapshot.armor_roll,
            strength_requirement: snapshot.armor_strength_requirement,
        }),
        weapon_roll: snapshot.has_weapon_roll.then_some(HeroDefenseRoll {
            rolled_defense: snapshot.weapon_roll,
            strength_requirement: snapshot.weapon_strength_requirement,
        }),
        strength: snapshot.strength,
        hold_fast_bonus: snapshot.hold_fast_bonus,
    })
}

fn hero_defense_skill_from_snapshot(
    snapshot: HeroDefenseSkillSnapshot,
) -> Option<HeroDefenseSkillResult> {
    let armor = if snapshot.has_armor {
        let augment = match snapshot.armor_augment_code {
            0 => HeroArmorEvasionAugment::Evasion,
            1 => HeroArmorEvasionAugment::Defense,
            2 => HeroArmorEvasionAugment::None,
            _ => return None,
        };
        Some(HeroArmorEvasionInput {
            strength_requirement: snapshot.armor_strength_requirement,
            hero_strength: snapshot.hero_strength,
            momentum_freerunning: snapshot.momentum_freerunning,
            hero_level: snapshot.hero_level,
            evasive_armor_talent_points: snapshot.evasive_armor_talent_points,
            augment,
            buffed_level: snapshot.armor_buffed_level,
            testing_no_armor_def_skill: snapshot.testing_no_armor_def_skill,
        })
    } else {
        None
    };

    Some(hero_combat::hero_defense_skill(HeroDefenseSkillInput {
        base_defense_skill: snapshot.base_defense_skill,
        ring_evasion_multiplier: snapshot.ring_evasion_multiplier,
        parry_tracker: snapshot.parry_tracker,
        guard_tracker: snapshot.guard_tracker,
        can_attack_enemy: snapshot.can_attack_enemy,
        charmed_by_enemy: snapshot.charmed_by_enemy,
        liquid_agility_points: snapshot
            .has_liquid_agility_tracker
            .then_some(snapshot.liquid_agility_points),
        quarterstaff_defensive_stance: snapshot.quarterstaff_defensive_stance,
        paralyzed: snapshot.paralyzed,
        armor,
        stone_glyph_guaranteed_hit: snapshot.stone_glyph_guaranteed_hit,
    }))
}

fn pack_hero_defense_skill(result: HeroDefenseSkillResult) -> jlong {
    let flags = u64::from(result.schedule_riposte) | (u64::from(result.stone_forced_hit) << 1);
    ((flags << 32) | u64::from(result.defense_skill as u32)) as jlong
}

fn pack_hero_attack_skill(result: HeroAttackSkillResult) -> jlong {
    let consume_tracker = u64::from(result.consume_liquid_agility_use);
    ((consume_tracker << 32) | u64::from(result.attack_skill as u32)) as jlong
}

fn pack_freezing_effects(outcome: FreezingCharacterOutcome) -> jlong {
    let frost_bits = outcome.frost_duration.unwrap_or(0.0).to_bits();
    let chill_bits = outcome.chill_duration.unwrap_or(0.0).to_bits();
    ((u64::from(frost_bits) << 32) | u64::from(chill_bits)) as jlong
}

const BURNING_HAS_DAMAGE: u32 = 1 << 0;
const BURNING_IGNITE_FIRE: u32 = 1 << 1;
const BURNING_DETACH: u32 = 1 << 2;
const BURNING_INCREMENT_HERO_COUNTER: u32 = 1 << 3;

fn pack_burning_tick_outcome(outcome: dungeon_core::burning::BurningTickOutcome) -> jlong {
    let mut flags = 0_u32;
    if outcome.damage.is_some() {
        flags |= BURNING_HAS_DAMAGE;
    }
    if outcome.ignite_fire {
        flags |= BURNING_IGNITE_FIRE;
    }
    if outcome.detach {
        flags |= BURNING_DETACH;
    }
    if outcome.increment_hero_burn_counter {
        flags |= BURNING_INCREMENT_HERO_COUNTER;
    }

    let damage = outcome.damage.unwrap_or(0) as u32;
    ((u64::from(flags) << 32) | u64::from(damage)) as jlong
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

fn make_java_byte_array(env: &mut JNIEnv<'_>, value: &[u8]) -> jbyteArray {
    let Ok(length) = jint::try_from(value.len()) else {
        return std::ptr::null_mut();
    };
    let array = match env.new_byte_array(length) {
        Ok(array) => array,
        Err(_) => return std::ptr::null_mut(),
    };
    let bytes = value.iter().map(|byte| *byte as jbyte).collect::<Vec<_>>();
    if env.set_byte_array_region(&array, 0, &bytes).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}

/// Legacy JNI signature retained; the active FPS path supplies recorded Saiga-12 PCM.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeGenerateSaigaShot(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jbyteArray {
    make_java_byte_array(&mut env, &[])
}

/// Legacy JNI signature retained; unapproved procedural casing audio is intentionally silent.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeGenerateCasing(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    kind: jint,
) -> jbyteArray {
    let Ok(kind) = u8::try_from(kind) else {
        throw_illegal_argument(&mut env, "Casing kind must be 0 (rifle) or 1 (shotgun)");
        return std::ptr::null_mut();
    };
    if kind > 1 {
        throw_illegal_argument(&mut env, "Casing kind must be 0 (rifle) or 1 (shotgun)");
        return std::ptr::null_mut();
    }
    make_java_byte_array(&mut env, &[])
}

/// Legacy JNI signature retained; active footstep playback uses approved recordings.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeGenerateFootstep(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    variation: jint,
) -> jbyteArray {
    let Ok(variation) = u8::try_from(variation) else {
        throw_illegal_argument(&mut env, "Footstep variation must be 0, 1 or 2");
        return std::ptr::null_mut();
    };
    if variation > 2 {
        throw_illegal_argument(&mut env, "Footstep variation must be 0, 1 or 2");
        return std::ptr::null_mut();
    }
    make_java_byte_array(&mut env, &[])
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

/// Advance one Corrosion tick and return [damageBits, remainingBits, hitDamage, flags].
///
/// Java performs target.damage(), Actor.spend() and Buff.detach(); Rust owns
/// the deterministic damage ramp, duration decrement and side-effect decision.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Corrosion_nativeTick(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    damage: jfloat,
    remaining: jfloat,
    target_alive: jboolean,
    scaling_depth: jint,
    output: JIntArray<'_>,
) -> jboolean {
    if env.get_array_length(&output).unwrap_or(-1) != 4 {
        throw_illegal_argument(
            &mut env,
            "Corrosion tick output must contain exactly 4 integers",
        );
        return 0;
    }

    let mut state = CorrosionState::from_saved_state(damage, remaining);
    let outcome = state.tick(target_alive != 0, scaling_depth);
    let result = pack_corrosion_tick(state, outcome);
    if env.set_int_array_region(&output, 0, &result).is_err() {
        return 0;
    }
    1
}

/// Estimate Corrosion's remaining damage with the Rust legacy-compatible ramp.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Corrosion_nativeTotalIncomingDamage(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    damage: jfloat,
    remaining: jfloat,
    scaling_depth: jint,
) -> jint {
    CorrosionState::from_saved_state(damage, remaining).total_incoming_damage(scaling_depth)
}

/// Advance one Poison tick and return [remainingBits, damage, actionFlags].
///
/// Flag bit 0 means damage is present, bit 1 requests Actor.spend, and bit 2
/// requests Buff.detach. Java remains responsible for invoking those effects.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Poison_nativeAdvanceTick(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    remaining: jfloat,
    tick: jfloat,
    target_alive: jboolean,
    output: JIntArray<'_>,
) -> jboolean {
    if env.get_array_length(&output).unwrap_or(-1) != 3 {
        throw_illegal_argument(
            &mut env,
            "Poison tick output must contain exactly 3 integers",
        );
        return 0;
    }

    let outcome = poison::advance_tick(remaining, tick, target_alive != 0);
    let flags = (outcome.damage.is_some() as jint)
        | ((outcome.should_spend as jint) << 1)
        | ((outcome.should_detach as jint) << 2);
    let result = [
        outcome.remaining.to_bits() as jint,
        outcome.damage.unwrap_or(0),
        flags,
    ];
    if env.set_int_array_region(&output, 0, &result).is_err() {
        return 0;
    }
    1
}

/// Calculate Poison's complete incoming-damage estimate in constant time.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Poison_nativeTotalIncomingDamage(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    remaining: jfloat,
) -> jint {
    poison::total_incoming_damage(remaining)
}

/// Resolve one Burning actor tick; Java retains RNG and all game-world side effects.
#[allow(clippy::too_many_arguments)]
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Burning_nativeTick(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    left: jfloat,
    acted: jboolean,
    burn_increment: jint,
    next_hit: jint,
    target_alive: jboolean,
    immune: jboolean,
    in_water: jboolean,
    flying: jboolean,
    flammable: jboolean,
    fire_volume: jint,
    tracks_hero_items: jboolean,
    initial_damage_roll: jint,
    next_damage_roll: jint,
) -> jlong {
    let mut state = BurningState::from_saved_state(left, acted != 0, burn_increment, next_hit);
    let outcome = state.tick(BurningTickInput {
        target_alive: target_alive != 0,
        immune: immune != 0,
        in_water: in_water != 0,
        flying: flying != 0,
        flammable: flammable != 0,
        fire_volume,
        tracks_hero_items: tracks_hero_items != 0,
        initial_damage_roll,
        next_damage_roll,
    });
    pack_burning_tick_outcome(outcome)
}

/// Estimate Burning's future damage using the adapter's already-resolved next hit.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Burning_nativeTotalIncomingDamage(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    left: jfloat,
    scaling_depth: jint,
    next_hit: jint,
) -> jint {
    let mut state = BurningState::from_saved_state(left, false, 0, next_hit);
    state.total_incoming_damage(scaling_depth, 0)
}

/// Resolve the positive damage from one Bleeding tick using Java rounding.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Bleeding_nativeTickDamage(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    level: jfloat,
) -> jint {
    bleeding::tick_damage(level).unwrap_or(0)
}

/// Check the post-random-roll Bleeding expiry threshold using Java rounding.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Bleeding_nativeShouldDetach(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    next_level: jfloat,
) -> jboolean {
    bleeding::should_detach_after_tick(next_level) as jboolean
}

/// Calculate Bleeding's average incoming damage with legacy multiply/round order.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_Bleeding_nativeTotalIncomingDamage(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    level: jfloat,
) -> jint {
    bleeding::total_incoming_damage(level)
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

/// Resolve Hero.damageRoll after Java has performed all legacy RNG rolls.
///
/// Rust applies the correct Ring of Force augment scope, Physical Empower
/// addition, Weapon Recharging multiplier and final non-negative clamp.
/// Java retains weapon/ring RNG, buff lifecycle and audio side effects.
#[allow(clippy::too_many_arguments, unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_hero_Hero_nativeDamageRoll(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    unarmed: jboolean,
    base_damage: jint,
    ring_force_bonus: jint,
    augment_code: jint,
    has_physical_empowerment: jboolean,
    physical_empower_bonus: jint,
    weapon_recharging_points: jint,
) -> jint {
    match hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
        unarmed: unarmed != 0,
        base_damage,
        ring_force_bonus,
        augment_code,
        has_physical_empowerment: has_physical_empowerment != 0,
        physical_empower_bonus,
        weapon_recharging_points,
    }) {
        Some(damage) => damage,
        None => {
            throw_illegal_argument(&mut env, "Invalid Hero damage-roll adapter snapshot");
            0
        }
    }
}

/// Resolve Hero.defenseSkill from Android-owned state through the Rust combat kernel.
#[allow(clippy::too_many_arguments, unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_hero_Hero_nativeDefenseSkill(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    base_defense_skill: jfloat,
    ring_evasion_multiplier: jfloat,
    parry_tracker: jboolean,
    guard_tracker: jboolean,
    can_attack_enemy: jboolean,
    charmed_by_enemy: jboolean,
    has_liquid_agility_tracker: jboolean,
    liquid_agility_points: jint,
    quarterstaff_defensive_stance: jboolean,
    paralyzed: jboolean,
    has_armor: jboolean,
    armor_strength_requirement: jint,
    hero_strength: jint,
    momentum_freerunning: jboolean,
    hero_level: jint,
    evasive_armor_talent_points: jint,
    armor_augment_code: jint,
    armor_buffed_level: jint,
    testing_no_armor_def_skill: jboolean,
    stone_glyph_guaranteed_hit: jboolean,
) -> jlong {
    let snapshot = HeroDefenseSkillSnapshot {
        base_defense_skill,
        ring_evasion_multiplier,
        parry_tracker: parry_tracker != 0,
        guard_tracker: guard_tracker != 0,
        can_attack_enemy: can_attack_enemy != 0,
        charmed_by_enemy: charmed_by_enemy != 0,
        has_liquid_agility_tracker: has_liquid_agility_tracker != 0,
        liquid_agility_points,
        quarterstaff_defensive_stance: quarterstaff_defensive_stance != 0,
        paralyzed: paralyzed != 0,
        has_armor: has_armor != 0,
        armor_strength_requirement,
        hero_strength,
        momentum_freerunning: momentum_freerunning != 0,
        hero_level,
        evasive_armor_talent_points,
        armor_augment_code,
        armor_buffed_level,
        testing_no_armor_def_skill: testing_no_armor_def_skill != 0,
        stone_glyph_guaranteed_hit: stone_glyph_guaranteed_hit != 0,
    };

    match hero_defense_skill_from_snapshot(snapshot) {
        Some(result) => pack_hero_defense_skill(result),
        None => {
            throw_illegal_argument(&mut env, "Invalid Hero defense-skill armor augment code");
            0
        }
    }
}

/// Apply Hero.drRoll arithmetic to already-rolled equipment contributions.
#[allow(clippy::too_many_arguments, unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_hero_Hero_nativeDamageReductionRoll(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    base_damage_reduction: jint,
    has_armor_roll: jboolean,
    armor_roll: jint,
    armor_strength_requirement: jint,
    has_weapon_roll: jboolean,
    weapon_roll: jint,
    weapon_strength_requirement: jint,
    strength: jint,
    hold_fast_bonus: jint,
) -> jint {
    hero_damage_reduction_from_snapshot(HeroDamageReductionSnapshot {
        base_damage_reduction,
        has_armor_roll: has_armor_roll != 0,
        armor_roll,
        armor_strength_requirement,
        has_weapon_roll: has_weapon_roll != 0,
        weapon_roll,
        weapon_strength_requirement,
        strength,
        hold_fast_bonus,
    })
}

/// Calculate Hero.attackSkill from a resolved Android equipment/talent snapshot.
#[allow(clippy::too_many_arguments, unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_hero_Hero_nativeAttackSkill(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    base_attack_skill: jint,
    ring_accuracy_multiplier: jfloat,
    weapon_accuracy_factor: jfloat,
    weapon_is_missile: jboolean,
    fighting_unarmed: jboolean,
    ability_weapon_is_current: jboolean,
    monk_unarmed_ability_active: jboolean,
    duelist: jboolean,
    has_precise_assault: jboolean,
    precise_assault_points: jint,
    has_liquid_agility: jboolean,
    liquid_agility_points: jint,
    precise_assault_tracker: jboolean,
    liquid_agility_tracker: jboolean,
    flail_spin_active: jboolean,
    crossbow_charged_shot_active: jboolean,
    momentum_free_running: jboolean,
    projectile_momentum_points: jint,
    sword_dance_active: jboolean,
) -> jlong {
    let result = hero_combat::hero_attack_skill(HeroAttackSkillInput {
        base_attack_skill,
        ring_accuracy_multiplier,
        weapon_accuracy_factor,
        weapon_is_missile: weapon_is_missile != 0,
        fighting_unarmed: fighting_unarmed != 0,
        ability_weapon_is_current: ability_weapon_is_current != 0,
        monk_unarmed_ability_active: monk_unarmed_ability_active != 0,
        duelist: duelist != 0,
        has_precise_assault: has_precise_assault != 0,
        precise_assault_points,
        has_liquid_agility: has_liquid_agility != 0,
        liquid_agility_points,
        precise_assault_tracker: precise_assault_tracker != 0,
        liquid_agility_tracker: liquid_agility_tracker != 0,
        flail_spin_active: flail_spin_active != 0,
        crossbow_charged_shot_active: crossbow_charged_shot_active != 0,
        momentum_free_running: momentum_free_running != 0,
        projectile_momentum_points,
        sword_dance_active: sword_dance_active != 0,
    });
    pack_hero_attack_skill(result)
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
mod burning_jni_tests {
    use super::*;

    fn base_input() -> BurningTickInput {
        BurningTickInput {
            target_alive: true,
            immune: false,
            in_water: false,
            flying: false,
            flammable: true,
            fire_volume: 0,
            tracks_hero_items: true,
            initial_damage_roll: 2,
            next_damage_roll: 3,
        }
    }

    #[test]
    fn burning_tick_packs_damage_fire_and_hero_counter_flags() {
        let mut state = BurningState::from_saved_state(8.0, false, 0, 0);
        let packed = pack_burning_tick_outcome(state.tick(base_input())) as u64;

        assert_eq!(packed as u32, 2);
        assert_eq!(
            (packed >> 32) as u32,
            BURNING_HAS_DAMAGE | BURNING_IGNITE_FIRE | BURNING_INCREMENT_HERO_COUNTER
        );
    }

    #[test]
    fn burning_tick_packs_water_detach_without_consuming_a_damage_roll() {
        let mut state = BurningState::from_saved_state(8.0, true, 1, 3);
        let packed = pack_burning_tick_outcome(state.tick(BurningTickInput {
            in_water: true,
            ..base_input()
        })) as u64;

        assert_eq!(packed as u32, 0);
        assert_eq!((packed >> 32) as u32, BURNING_IGNITE_FIRE | BURNING_DETACH);
        assert_eq!(state.next_hit(), 3);
    }

    #[test]
    fn burning_total_incoming_damage_reuses_java_precomputed_next_hit() {
        let mut state = BurningState::from_saved_state(8.0, false, 0, 2);
        assert_eq!(state.total_incoming_damage(8, 0), 23);
        assert_eq!(state.next_hit(), 2);
    }
}

#[cfg(test)]
mod gas_effect_jni_tests {
    use super::pack_optional_damage;

    #[test]
    fn optional_damage_packing_preserves_presence_and_signed_damage() {
        for damage in [i32::MIN, -7, -1, 0, 1, i32::MAX] {
            let packed = pack_optional_damage(Some(damage)) as u64;
            assert_eq!(packed >> 32, 1);
            assert_eq!(packed as u32 as i32, damage);
        }
    }

    #[test]
    fn absent_damage_packing_uses_a_zero_presence_flag() {
        assert_eq!(pack_optional_damage(None), 0);
    }
}

fn blob_tick_metadata(tick: BlobTick) -> [jint; 5] {
    [
        tick.volume,
        tick.area.left,
        tick.area.top,
        tick.area.right,
        tick.area.bottom,
    ]
}

/// Evolve a complete Blob field in Rust over the Java-owned buffers.
///
/// Primitive array elements are borrowed for the duration of this synchronous
/// simulation-thread call. The core kernel does not allocate or copy map vectors;
/// only the five-int metadata is copied back into the reusable Java result array.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_blobs_Blob_nativeEvolveField<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    width: jint,
    height: jint,
    current: JIntArray<'_>,
    next: JIntArray<'_>,
    blocking: JBooleanArray<'_>,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    metadata: JIntArray<'_>,
) -> jboolean {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "Blob grid dimensions must be positive");
        return 0;
    }

    let grid = match Grid::new(width as usize, height as usize) {
        Ok(grid) => grid,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return 0;
        }
    };
    if grid.area() > jint::MAX as usize {
        throw_illegal_argument(&mut env, "Blob grid exceeds JNI array limits");
        return 0;
    }
    let expected_len = grid.area() as jint;

    let current_len = match env.get_array_length(&current) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let next_len = match env.get_array_length(&next) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let blocking_len = match env.get_array_length(&blocking) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let metadata_len = match env.get_array_length(&metadata) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    if current_len != expected_len
        || next_len != expected_len
        || blocking_len != expected_len
        || metadata_len != 5
    {
        throw_illegal_argument(
            &mut env,
            "Blob JNI arrays do not match the level dimensions",
        );
        return 0;
    }

    // The primitive-array guards create Rust slices. Reject object aliases first
    // so current is never mutably aliased by next or metadata.
    let arrays_alias = match (
        env.is_same_object(&current, &next),
        env.is_same_object(&current, &metadata),
        env.is_same_object(&next, &metadata),
    ) {
        (Ok(current_next), Ok(current_metadata), Ok(next_metadata)) => {
            current_next || current_metadata || next_metadata
        }
        _ => return 0,
    };
    if arrays_alias {
        throw_illegal_argument(
            &mut env,
            "Blob current, next, and metadata arrays must be distinct",
        );
        return 0;
    }

    // SAFETY: Actor.act() invokes this method synchronously on the simulation
    // thread, and current/next/metadata are distinct arrays as checked above.
    // No JNI calls occur until all guards have been dropped.
    let current_elements =
        match unsafe { env.get_array_elements(&current, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };
    let mut next_elements = match unsafe { env.get_array_elements(&next, ReleaseMode::CopyBack) } {
        Ok(elements) => elements,
        Err(_) => return 0,
    };
    let blocking_elements =
        match unsafe { env.get_array_elements(&blocking, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };

    let tick_result = {
        // SAFETY: the guards own live JNI array element pointers for their
        // respective lengths; object identity checks prevent overlapping int arrays.
        let current_slice = unsafe {
            std::slice::from_raw_parts(current_elements.as_ptr(), current_elements.len())
        };
        // SAFETY: next is a distinct Java array with exclusive mutable access
        // through its CopyBack guard for this entire scope.
        let next_slice =
            unsafe { std::slice::from_raw_parts_mut(next_elements.as_ptr(), next_elements.len()) };
        // SAFETY: the boolean array has a separate primitive type and its JNI
        // guard remains alive until after the core kernel returns.
        let blocking_slice = unsafe {
            std::slice::from_raw_parts(blocking_elements.as_ptr(), blocking_elements.len())
        };

        evolve_blob_buffers(
            grid,
            current_slice,
            next_slice,
            blocking_slice,
            RectI::new(left, top, right, bottom),
        )
    };

    drop(blocking_elements);
    drop(current_elements);
    if tick_result.is_err() {
        // Do not copy a partially written destination back if the core rejects it.
        next_elements.discard();
    }
    drop(next_elements);

    let tick = match tick_result {
        Ok(tick) => tick,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return 0;
        }
    };

    let result = blob_tick_metadata(tick);
    match env.set_int_array_region(&metadata, 0, &result) {
        Ok(()) => 1,
        Err(_) => 0,
    }
}

/// Build one legacy distance map directly into PathFinder's shared arrays.
///
/// `stop_at = -1` means build the complete map; non-negative values are
/// flattened cell indices for the existing Java path-to-destination query.
/// `i32::MAX` is the no-limit sentinel used by the Java overload.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeBuildDistanceMap(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    destination: jint,
    stop_at: jint,
    passable: JBooleanArray<'_>,
    distances: JIntArray<'_>,
    queue: JIntArray<'_>,
    limit: jint,
) -> jboolean {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "PathFinder dimensions must be positive");
        return 0;
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "PathFinder grid dimensions overflow");
        return 0;
    };
    if area > i32::MAX as usize || destination < 0 || destination as usize >= area {
        throw_illegal_argument(&mut env, "PathFinder destination is outside the grid");
        return 0;
    }
    if stop_at < -1 || stop_at >= area as jint {
        throw_illegal_argument(&mut env, "PathFinder stop cell is outside the grid");
        return 0;
    }

    let passable_len = match env.get_array_length(&passable) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let distances_len = match env.get_array_length(&distances) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let queue_len = match env.get_array_length(&queue) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    if passable_len != area || distances_len != area || queue_len != area {
        throw_illegal_argument(&mut env, "PathFinder arrays must each match width * height");
        return 0;
    }
    match env.is_same_object(&distances, &queue) {
        Ok(true) => {
            throw_illegal_argument(
                &mut env,
                "PathFinder distance and queue arrays must be distinct",
            );
            return 0;
        }
        Err(_) => return 0,
        Ok(false) => {}
    }

    let passable_elements =
        match unsafe { env.get_array_elements(&passable, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };
    let mut distance_elements =
        match unsafe { env.get_array_elements(&distances, ReleaseMode::CopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };
    let mut queue_elements = match unsafe { env.get_array_elements(&queue, ReleaseMode::CopyBack) }
    {
        Ok(elements) => elements,
        Err(_) => {
            distance_elements.discard();
            return 0;
        }
    };

    // SAFETY: each guard owns a valid primitive-array pointer for its length.
    // The distance and queue Java arrays were checked to be distinct, and
    // passability is read-only. No JNI calls occur while these slices exist.
    let result = unsafe {
        let passable_slice =
            std::slice::from_raw_parts(passable_elements.as_ptr(), passable_elements.len());
        let distance_slice =
            std::slice::from_raw_parts_mut(distance_elements.as_mut_ptr(), distance_elements.len());
        let queue_slice =
            std::slice::from_raw_parts_mut(queue_elements.as_mut_ptr(), queue_elements.len());
        let destination = PointI::new(destination % width, destination / width);
        let stop = if stop_at < 0 {
            None
        } else {
            Some(PointI::new(stop_at % width, stop_at / width))
        };

        build_distance_map_into(
            DistanceMapRequest {
                width: width_usize,
                height: height_usize,
                destination,
                limit: (limit != i32::MAX).then_some(limit),
                stop_at: stop,
            },
            passable_slice,
            distance_slice,
            queue_slice,
        )
    };

    drop(passable_elements);
    if result.is_err() {
        distance_elements.discard();
        queue_elements.discard();
    }
    drop(distance_elements);
    drop(queue_elements);

    match result {
        Ok(found) => found as jboolean,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            0
        }
    }
}

/// Build a multi-source distance map for the legacy retreat/escape helper.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeBuildDistanceMapToAny(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    stop_at: jint,
    goals: JBooleanArray<'_>,
    passable: JBooleanArray<'_>,
    distances: JIntArray<'_>,
    queue: JIntArray<'_>,
) -> jboolean {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "PathFinder dimensions must be positive");
        return 0;
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "PathFinder grid dimensions overflow");
        return 0;
    };
    if area > i32::MAX as usize || stop_at < 0 || stop_at as usize >= area {
        throw_illegal_argument(&mut env, "PathFinder stop cell is outside the grid");
        return 0;
    }

    let goals_len = match env.get_array_length(&goals) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let passable_len = match env.get_array_length(&passable) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let distances_len = match env.get_array_length(&distances) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let queue_len = match env.get_array_length(&queue) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    if goals_len != area || passable_len != area || distances_len != area || queue_len != area {
        throw_illegal_argument(
            &mut env,
            "PathFinder goal, passability, and work arrays must match width * height",
        );
        return 0;
    }
    match env.is_same_object(&distances, &queue) {
        Ok(true) => {
            throw_illegal_argument(
                &mut env,
                "PathFinder distance and queue arrays must be distinct",
            );
            return 0;
        }
        Err(_) => return 0,
        Ok(false) => {}
    }

    let goals_elements = match unsafe { env.get_array_elements(&goals, ReleaseMode::NoCopyBack) } {
        Ok(elements) => elements,
        Err(_) => return 0,
    };
    let passable_elements =
        match unsafe { env.get_array_elements(&passable, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };
    let mut distance_elements =
        match unsafe { env.get_array_elements(&distances, ReleaseMode::CopyBack) } {
            Ok(elements) => elements,
            Err(_) => return 0,
        };
    let mut queue_elements = match unsafe { env.get_array_elements(&queue, ReleaseMode::CopyBack) }
    {
        Ok(elements) => elements,
        Err(_) => {
            distance_elements.discard();
            return 0;
        }
    };

    // SAFETY: the three read/write JNI guards expose distinct Java objects;
    // immutable goal/passability slices may safely be read during the BFS.
    let result = unsafe {
        let goals_slice = std::slice::from_raw_parts(goals_elements.as_ptr(), goals_elements.len());
        let passable_slice =
            std::slice::from_raw_parts(passable_elements.as_ptr(), passable_elements.len());
        let distance_slice =
            std::slice::from_raw_parts_mut(distance_elements.as_mut_ptr(), distance_elements.len());
        let queue_slice =
            std::slice::from_raw_parts_mut(queue_elements.as_mut_ptr(), queue_elements.len());

        build_distance_map_to_any_into(
            width_usize,
            height_usize,
            passable_slice,
            goals_slice,
            distance_slice,
            queue_slice,
            Some(PointI::new(stop_at % width, stop_at / width)),
        )
    };

    drop(goals_elements);
    drop(passable_elements);
    if result.is_err() {
        distance_elements.discard();
        queue_elements.discard();
    }
    drop(distance_elements);
    drop(queue_elements);

    match result {
        Ok(found) => found as jboolean,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            0
        }
    }
}

#[cfg(test)]
mod hero_attack_skill_jni_tests {
    use super::pack_hero_attack_skill;
    use dungeon_core::hero_combat::HeroAttackSkillResult;

    #[test]
    fn attack_skill_packing_preserves_value_and_tracker_consumption() {
        let packed = pack_hero_attack_skill(HeroAttackSkillResult {
            attack_skill: 37,
            accuracy_multiplier: 2.5,
            consume_liquid_agility_use: true,
        }) as u64;

        assert_eq!(packed as u32, 37);
        assert_eq!(packed >> 32, 1);
    }

    #[test]
    fn attack_skill_packing_leaves_tracker_unchanged_when_not_consumed() {
        let packed = pack_hero_attack_skill(HeroAttackSkillResult {
            attack_skill: 1,
            accuracy_multiplier: f32::INFINITY,
            consume_liquid_agility_use: false,
        }) as u64;

        assert_eq!(packed as u32, 1);
        assert_eq!(packed >> 32, 0);
    }
}

#[cfg(test)]
mod blob_field_jni_tests {
    use super::blob_tick_metadata;
    use dungeon_core::blobs::BlobTick;
    use dungeon_core::geometry::RectI;

    #[test]
    fn metadata_keeps_volume_and_half_open_active_area_order() {
        let metadata = blob_tick_metadata(BlobTick {
            volume: 91,
            area: RectI::new(2, 3, 11, 17),
            cleared: false,
        });
        assert_eq!(metadata, [91, 2, 3, 11, 17]);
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

/// Select the next retreat tile using the Rust legacy-compatible escape-distance algorithm.
///
/// The passability array is written back because the original Java implementation marks
/// cells that approach the threat as blocked when `can_approach_from_pos` is false.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeGetStepBack(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    current: jint,
    from: jint,
    lookahead: jint,
    passable: JBooleanArray<'_>,
    can_approach_from_pos: jboolean,
) -> jint {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "PathFinder dimensions must be positive");
        return -1;
    }
    if current < 0 || from < 0 || lookahead < 0 {
        throw_illegal_argument(
            &mut env,
            "PathFinder retreat indices and lookahead must be non-negative",
        );
        return -1;
    }

    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "PathFinder grid dimensions overflow");
        return -1;
    };
    if area > i32::MAX as usize || current as usize >= area || from as usize >= area {
        throw_illegal_argument(&mut env, "PathFinder retreat index is outside the grid");
        return -1;
    }

    let passable_len = match env.get_array_length(&passable) {
        Ok(length) => length as usize,
        Err(_) => return -1,
    };
    if passable_len != area {
        throw_illegal_argument(
            &mut env,
            "PathFinder passability array must match width * height",
        );
        return -1;
    }

    let mut raw_passable = vec![0_u8; area];
    if env
        .get_boolean_array_region(&passable, 0, &mut raw_passable)
        .is_err()
    {
        return -1;
    }
    let mut passable_values = raw_passable
        .into_iter()
        .map(|value| value != 0)
        .collect::<Vec<_>>();

    let result = get_step_back(
        width_usize,
        height_usize,
        &mut passable_values,
        PointI::new(current % width, current / width),
        PointI::new(from % width, from / width),
        lookahead as u32,
        can_approach_from_pos != 0,
    );

    let updated_passable = passable_values
        .iter()
        .map(|value| u8::from(*value))
        .collect::<Vec<_>>();
    if env
        .set_boolean_array_region(&passable, 0, &updated_passable)
        .is_err()
    {
        return -1;
    }

    match result {
        Ok(Some(point)) => point.y * width + point.x,
        Ok(None) => -1,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            -1
        }
    }
}

/// Select one flee step and retry occupied candidates entirely within Rust.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeFleeStep(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    current: jint,
    from: jint,
    lookahead: jint,
    passable: JBooleanArray<'_>,
    occupied: JBooleanArray<'_>,
    can_approach_from_pos: jboolean,
    chars: jboolean,
) -> jint {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "Flee grid dimensions must be positive");
        return -1;
    }
    if current < 0 || from < 0 || lookahead < 0 {
        throw_illegal_argument(&mut env, "Flee indices and lookahead must be non-negative");
        return -1;
    }

    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "Flee grid dimensions overflow");
        return -1;
    };
    if area > i32::MAX as usize || current as usize >= area || from as usize >= area {
        throw_illegal_argument(&mut env, "Flee index is outside the grid");
        return -1;
    }

    let mut passable_values =
        match read_boolean_array(&mut env, &passable, area, "Flee passability") {
            Ok(values) => values,
            Err(error) => {
                throw_illegal_argument(&mut env, error);
                return -1;
            }
        };
    let occupied_values = match read_boolean_array(&mut env, &occupied, area, "Flee occupancy") {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return -1;
        }
    };

    let result = get_flee_step(
        FleeStepRequest {
            width: width_usize,
            height: height_usize,
            current: PointI::new(current % width, current / width),
            from: PointI::new(from % width, from / width),
            lookahead: lookahead as u32,
            can_approach_from_pos: can_approach_from_pos != 0,
            chars: chars != 0,
        },
        &mut passable_values,
        &occupied_values,
    );

    let updated_passable = passable_values
        .iter()
        .map(|value| u8::from(*value))
        .collect::<Vec<_>>();
    if env
        .set_boolean_array_region(&passable, 0, &updated_passable)
        .is_err()
    {
        return -1;
    }

    match result {
        Ok(Some(point)) => point.y * width + point.x,
        Ok(None) => -1,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            -1
        }
    }
}

#[cfg(test)]
mod corrosion_jni_tests {
    use super::{
        pack_corrosion_tick, CorrosionState, CorrosionTickOutcome, CORROSION_DETACH,
        CORROSION_HAS_DAMAGE, CORROSION_SPEND_TICK, CORROSION_UPDATE_INCOMING_DOT,
    };

    #[test]
    fn alive_corrosion_tick_packs_ramped_state_damage_and_engine_actions() {
        let mut state = CorrosionState::from_saved_state(5.5, 1.0);
        let outcome = state.tick(true, 8);
        let packed = pack_corrosion_tick(state, outcome);

        assert_eq!(packed[0] as u32, 6.5_f32.to_bits());
        assert_eq!(packed[1] as u32, 0.0_f32.to_bits());
        assert_eq!(packed[2], 5);
        assert_eq!(
            packed[3],
            CORROSION_HAS_DAMAGE
                | CORROSION_SPEND_TICK
                | CORROSION_DETACH
                | CORROSION_UPDATE_INCOMING_DOT
        );
    }

    #[test]
    fn dead_corrosion_target_packs_detach_without_spending_or_mutating_state() {
        let mut state = CorrosionState::from_saved_state(4.25, 2.5);
        let outcome = state.tick(false, 10);
        let packed = pack_corrosion_tick(state, outcome);

        assert_eq!(packed[0] as u32, 4.25_f32.to_bits());
        assert_eq!(packed[1] as u32, 2.5_f32.to_bits());
        assert_eq!(packed[2], 0);
        assert_eq!(packed[3], CORROSION_DETACH | CORROSION_UPDATE_INCOMING_DOT);
    }

    #[test]
    fn corrosion_outcome_contract_remains_explicit_for_jni_adapter() {
        let outcome = CorrosionTickOutcome {
            damage: Some(0),
            detach: false,
            needs_incoming_dot_update: true,
        };
        let state = CorrosionState::from_saved_state(2.5, 3.0);
        let packed = pack_corrosion_tick(state, outcome);
        assert_eq!(packed[2], 0);
        assert_eq!(
            packed[3],
            CORROSION_HAS_DAMAGE | CORROSION_SPEND_TICK | CORROSION_UPDATE_INCOMING_DOT
        );
    }
}

/// Build the legacy distance map and select the first lower-distance neighbour in Rust.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeGetStep(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    from: jint,
    to: jint,
    passable: JBooleanArray<'_>,
    distances: JIntArray<'_>,
    queue: JIntArray<'_>,
) -> jint {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "PathFinder dimensions must be positive");
        return -1;
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "PathFinder grid dimensions overflow");
        return -1;
    };
    if area > i32::MAX as usize
        || from < 0
        || to < 0
        || from as usize >= area
        || to as usize >= area
    {
        throw_illegal_argument(
            &mut env,
            "PathFinder start or destination is outside the grid",
        );
        return -1;
    }

    let passable_len = match env.get_array_length(&passable) {
        Ok(length) => length as usize,
        Err(_) => return -1,
    };
    let distances_len = match env.get_array_length(&distances) {
        Ok(length) => length as usize,
        Err(_) => return -1,
    };
    let queue_len = match env.get_array_length(&queue) {
        Ok(length) => length as usize,
        Err(_) => return -1,
    };
    if passable_len != area || distances_len != area || queue_len != area {
        throw_illegal_argument(&mut env, "PathFinder arrays must each match width * height");
        return -1;
    }
    match env.is_same_object(&distances, &queue) {
        Ok(true) => {
            throw_illegal_argument(
                &mut env,
                "PathFinder distance and queue arrays must be distinct",
            );
            return -1;
        }
        Err(_) => return -1,
        Ok(false) => {}
    }

    let passable_elements =
        match unsafe { env.get_array_elements(&passable, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return -1,
        };
    let mut distance_elements =
        match unsafe { env.get_array_elements(&distances, ReleaseMode::CopyBack) } {
            Ok(elements) => elements,
            Err(_) => return -1,
        };
    let mut queue_elements = match unsafe { env.get_array_elements(&queue, ReleaseMode::CopyBack) }
    {
        Ok(elements) => elements,
        Err(_) => {
            distance_elements.discard();
            return -1;
        }
    };

    // SAFETY: each guard owns a valid primitive-array pointer for its length.
    // The distance and queue Java arrays were checked to be distinct; passability is read-only.
    let result = unsafe {
        let passable_slice =
            std::slice::from_raw_parts(passable_elements.as_ptr(), passable_elements.len());
        let distance_slice =
            std::slice::from_raw_parts_mut(distance_elements.as_mut_ptr(), distance_elements.len());
        let queue_slice =
            std::slice::from_raw_parts_mut(queue_elements.as_mut_ptr(), queue_elements.len());

        get_step_into(
            width_usize,
            height_usize,
            passable_slice,
            PointI::new(from % width, from / width),
            PointI::new(to % width, to / width),
            distance_slice,
            queue_slice,
        )
    };

    drop(passable_elements);
    if result.is_err() {
        distance_elements.discard();
        queue_elements.discard();
    }
    drop(distance_elements);
    drop(queue_elements);

    match result {
        Ok(Some(point)) => point.y * width + point.x,
        Ok(None) => -1,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            -1
        }
    }
}

/// Build the legacy distance map and return the complete path as flattened cell indices.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeFindPath(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    from: jint,
    to: jint,
    passable: JBooleanArray<'_>,
    distances: JIntArray<'_>,
    queue: JIntArray<'_>,
) -> jni::sys::jintArray {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "PathFinder dimensions must be positive");
        return std::ptr::null_mut();
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "PathFinder grid dimensions overflow");
        return std::ptr::null_mut();
    };
    if area > i32::MAX as usize
        || from < 0
        || to < 0
        || from as usize >= area
        || to as usize >= area
    {
        throw_illegal_argument(
            &mut env,
            "PathFinder start or destination is outside the grid",
        );
        return std::ptr::null_mut();
    }

    let passable_len = match env.get_array_length(&passable) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    let distances_len = match env.get_array_length(&distances) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    let queue_len = match env.get_array_length(&queue) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    if passable_len != area || distances_len != area || queue_len != area {
        throw_illegal_argument(&mut env, "PathFinder arrays must each match width * height");
        return std::ptr::null_mut();
    }
    match env.is_same_object(&distances, &queue) {
        Ok(true) => {
            throw_illegal_argument(
                &mut env,
                "PathFinder distance and queue arrays must be distinct",
            );
            return std::ptr::null_mut();
        }
        Err(_) => return std::ptr::null_mut(),
        Ok(false) => {}
    }

    let passable_elements =
        match unsafe { env.get_array_elements(&passable, ReleaseMode::NoCopyBack) } {
            Ok(elements) => elements,
            Err(_) => return std::ptr::null_mut(),
        };
    let mut distance_elements =
        match unsafe { env.get_array_elements(&distances, ReleaseMode::CopyBack) } {
            Ok(elements) => elements,
            Err(_) => return std::ptr::null_mut(),
        };
    let mut queue_elements = match unsafe { env.get_array_elements(&queue, ReleaseMode::CopyBack) }
    {
        Ok(elements) => elements,
        Err(_) => {
            distance_elements.discard();
            return std::ptr::null_mut();
        }
    };

    // SAFETY: each guard owns a valid primitive-array pointer for its length.
    // The distance and queue Java arrays were checked to be distinct; passability is read-only.
    let result = unsafe {
        let passable_slice =
            std::slice::from_raw_parts(passable_elements.as_ptr(), passable_elements.len());
        let distance_slice =
            std::slice::from_raw_parts_mut(distance_elements.as_mut_ptr(), distance_elements.len());
        let queue_slice =
            std::slice::from_raw_parts_mut(queue_elements.as_mut_ptr(), queue_elements.len());

        find_path_into(
            width_usize,
            height_usize,
            passable_slice,
            PointI::new(from % width, from / width),
            PointI::new(to % width, to / width),
            distance_slice,
            queue_slice,
        )
    };

    drop(passable_elements);
    if result.is_err() {
        distance_elements.discard();
        queue_elements.discard();
    }
    drop(distance_elements);
    drop(queue_elements);

    match result {
        Ok(Some(path)) => {
            let flattened = path
                .into_iter()
                .map(|point| point.y * width + point.x)
                .collect::<Vec<jint>>();
            let path_array = match env.new_int_array(flattened.len() as jint) {
                Ok(array) => array,
                Err(_) => return std::ptr::null_mut(),
            };
            if env
                .set_int_array_region(&path_array, 0, &flattened)
                .is_err()
            {
                return std::ptr::null_mut();
            }
            path_array.into_raw() as jni::sys::jintArray
        }
        Ok(None) => std::ptr::null_mut(),
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            std::ptr::null_mut()
        }
    }
}

fn read_boolean_array(
    env: &mut JNIEnv<'_>,
    array: &JBooleanArray<'_>,
    expected_len: usize,
    name: &str,
) -> Result<Vec<bool>, String> {
    let actual_len = env
        .get_array_length(array)
        .map_err(|error| format!("{name} array length could not be read: {error}"))?
        as usize;
    if actual_len != expected_len {
        return Err(format!(
            "{name} contains {actual_len} cells; expected {expected_len}"
        ));
    }

    let mut raw = vec![0_u8; expected_len];
    env.get_boolean_array_region(array, 0, &mut raw)
        .map_err(|error| format!("{name} array could not be read: {error}"))?;
    Ok(raw.into_iter().map(|value| value != 0).collect())
}

/// Run the complete legacy Mob.getCloser cached-path decision in Rust.
/// The Java side supplies live actor/buff facts and passability snapshots; the
/// returned tuple is [next_step, remaining_path_length, remaining_path...].
/// A remaining-path length of -1 preserves Java's null Path, while zero
/// preserves an allocated-but-empty Path.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_watabou_utils_PathFinder_nativeMobGetCloser(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    position: jint,
    target: jint,
    rooted: jboolean,
    state: jint,
    current_path: JIntArray<'_>,
    full_passable: JBooleanArray<'_>,
    ignore_characters_passable: JBooleanArray<'_>,
    passable: JBooleanArray<'_>,
    avoid: JBooleanArray<'_>,
    open_space: JBooleanArray<'_>,
    occupied: JBooleanArray<'_>,
    flying: jboolean,
    amok: jboolean,
    large: jboolean,
) -> jni::sys::jintArray {
    if width <= 0 || height <= 0 {
        throw_illegal_argument(&mut env, "Mob path grid dimensions must be positive");
        return std::ptr::null_mut();
    }
    let width_usize = width as usize;
    let height_usize = height as usize;
    let Some(area) = width_usize.checked_mul(height_usize) else {
        throw_illegal_argument(&mut env, "Mob path grid dimensions overflow");
        return std::ptr::null_mut();
    };
    if area > i32::MAX as usize
        || position < 0
        || target < 0
        || position as usize >= area
        || target as usize >= area
    {
        throw_illegal_argument(&mut env, "Mob path position or target is outside the grid");
        return std::ptr::null_mut();
    }

    let cached_path = if current_path.as_raw().is_null() {
        None
    } else {
        let length = match env.get_array_length(&current_path) {
            Ok(length) => length as usize,
            Err(_) => return std::ptr::null_mut(),
        };
        let mut raw = vec![0_i32; length];
        if env
            .get_int_array_region(&current_path, 0, &mut raw)
            .is_err()
        {
            return std::ptr::null_mut();
        }
        let mut cells = Vec::with_capacity(length);
        for cell in raw {
            let Ok(cell) = usize::try_from(cell) else {
                throw_illegal_argument(&mut env, "Cached mob path contains a negative cell");
                return std::ptr::null_mut();
            };
            if cell >= area {
                throw_illegal_argument(&mut env, "Cached mob path contains an out-of-grid cell");
                return std::ptr::null_mut();
            }
            cells.push(cell);
        }
        Some(cells)
    };

    let full_passable = match read_boolean_array(&mut env, &full_passable, area, "Full passability")
    {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return std::ptr::null_mut();
        }
    };
    let ignore_characters_passable = match read_boolean_array(
        &mut env,
        &ignore_characters_passable,
        area,
        "Character-ignoring passability",
    ) {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return std::ptr::null_mut();
        }
    };
    let passable = match read_boolean_array(&mut env, &passable, area, "Terrain passability") {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return std::ptr::null_mut();
        }
    };
    let avoid = match read_boolean_array(&mut env, &avoid, area, "Avoid map") {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return std::ptr::null_mut();
        }
    };
    let open_space =
        match read_boolean_array(&mut env, &open_space, area, "Large-mob open-space map") {
            Ok(values) => values,
            Err(error) => {
                throw_illegal_argument(&mut env, error);
                return std::ptr::null_mut();
            }
        };
    let occupied = match read_boolean_array(&mut env, &occupied, area, "Character occupancy map") {
        Ok(values) => values,
        Err(error) => {
            throw_illegal_argument(&mut env, error);
            return std::ptr::null_mut();
        }
    };

    let state = match state {
        0 => MobPathState::Hunting,
        1 => MobPathState::Investigating,
        2 => MobPathState::Wandering,
        _ => MobPathState::Other,
    };
    let context = MobPathContext {
        width: width_usize,
        height: height_usize,
        position: position as usize,
        target: target as usize,
        rooted: rooted != 0,
        state,
        current_path: cached_path.as_deref(),
        full_passable: &full_passable,
        ignore_characters_passable: &ignore_characters_passable,
        passable: &passable,
        avoid: &avoid,
        open_space: &open_space,
        occupied: &occupied,
        flying: flying != 0,
        amok: amok != 0,
        large: large != 0,
    };

    let plan = match get_mob_closer(&context) {
        Ok(plan) => plan,
        Err(error) => {
            throw_illegal_argument(&mut env, error.to_string());
            return std::ptr::null_mut();
        }
    };

    let next_step = match plan.next_step {
        Some(cell) => match jint::try_from(cell) {
            Ok(cell) => cell,
            Err(_) => {
                throw_illegal_argument(
                    &mut env,
                    "Mob next-step cell exceeds the JNI integer range",
                );
                return std::ptr::null_mut();
            }
        },
        None => -1,
    };
    let path_length = match plan.remaining_path.as_ref() {
        Some(path) => match jint::try_from(path.len()) {
            Ok(length) => length,
            Err(_) => {
                throw_illegal_argument(&mut env, "Remaining mob path exceeds the JNI array range");
                return std::ptr::null_mut();
            }
        },
        None => -1,
    };
    let Some(output_len) = usize::try_from(path_length.max(0))
        .ok()
        .and_then(|length| length.checked_add(2))
        .filter(|length| *length <= i32::MAX as usize)
    else {
        throw_illegal_argument(&mut env, "Mob path result is too large");
        return std::ptr::null_mut();
    };
    let mut output = Vec::with_capacity(output_len);
    output.push(next_step);
    output.push(path_length);
    if let Some(path) = plan.remaining_path {
        for cell in path {
            let Ok(cell) = jint::try_from(cell) else {
                throw_illegal_argument(
                    &mut env,
                    "Remaining mob path cell exceeds the JNI integer range",
                );
                return std::ptr::null_mut();
            };
            output.push(cell);
        }
    }

    let result = match env.new_int_array(output.len() as jint) {
        Ok(array) => array,
        Err(_) => return std::ptr::null_mut(),
    };
    if env.set_int_array_region(&result, 0, &output).is_err() {
        return std::ptr::null_mut();
    }
    result.into_raw() as jni::sys::jintArray
}

/// Apply the ordered numeric pre-shield damage modifiers used by `Char.damage`.
///
/// Java resolves live buffs and consumes random rolls; Rust performs the float
/// multiplication order, Java-compatible rounding, champion ceilings and reductions.
#[allow(clippy::too_many_arguments, unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_Char_nativeCalculatePreShieldDamage(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    raw_damage: jint,
    pre_resistance_multipliers: JFloatArray<'_>,
    pre_resistance_count: jint,
    immune: jboolean,
    resistance_multiplier: jfloat,
    champion_damage_factors: JFloatArray<'_>,
    post_champion_reductions: JIntArray<'_>,
    reduction_count: jint,
) -> jint {
    if pre_resistance_count < 0 || reduction_count < 0 {
        throw_illegal_argument(&mut env, "Damage modifier counts must be non-negative");
        return 0;
    }

    let pre_len = match env.get_array_length(&pre_resistance_multipliers) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let champion_len = match env.get_array_length(&champion_damage_factors) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let reduction_len = match env.get_array_length(&post_champion_reductions) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    if pre_resistance_count as usize > pre_len || reduction_count as usize > reduction_len {
        throw_illegal_argument(&mut env, "Damage modifier count exceeds its array length");
        return 0;
    }

    let mut pre_resistance = vec![0.0_f32; pre_resistance_count as usize];
    if env
        .get_float_array_region(&pre_resistance_multipliers, 0, &mut pre_resistance)
        .is_err()
    {
        return 0;
    }
    let mut champion_factors = vec![0.0_f32; champion_len];
    if env
        .get_float_array_region(&champion_damage_factors, 0, &mut champion_factors)
        .is_err()
    {
        return 0;
    }
    let mut reductions = vec![0_i32; reduction_count as usize];
    if env
        .get_int_array_region(&post_champion_reductions, 0, &mut reductions)
        .is_err()
    {
        return 0;
    }

    calculate_pre_shield_damage(
        raw_damage,
        DamageModifiers {
            pre_resistance_multipliers: &pre_resistance,
            immune: immune != 0,
            resistance_multiplier,
            champion_damage_factors: &champion_factors,
            post_champion_reductions: &reductions,
            post_armor_multipliers: &[],
        },
    )
}

#[cfg(test)]
mod hero_damage_roll_jni_tests {
    use super::{hero_damage_roll_from_snapshot, HeroDamageRollSnapshot};

    fn snapshot(unarmed: bool, base_damage: i32) -> HeroDamageRollSnapshot {
        HeroDamageRollSnapshot {
            unarmed,
            base_damage,
            ring_force_bonus: 0,
            augment_code: -1,
            has_physical_empowerment: false,
            physical_empower_bonus: 0,
            weapon_recharging_points: -1,
        }
    }

    #[test]
    fn equipped_weapon_augments_only_ring_force_bonus() {
        let result = hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
            ring_force_bonus: 4,
            augment_code: 1,
            ..snapshot(false, 10)
        });
        assert_eq!(result, Some(16));
    }

    #[test]
    fn unarmed_weapon_augment_applies_to_complete_ring_force_roll() {
        let result = hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
            augment_code: 0,
            ..snapshot(true, 11)
        });
        assert_eq!(result, Some(8));
    }

    #[test]
    fn physical_empower_is_added_before_weapon_recharging() {
        let result = hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
            has_physical_empowerment: true,
            physical_empower_bonus: 5,
            weapon_recharging_points: 2,
            ..snapshot(false, 10)
        });
        assert_eq!(result, Some(16));
    }

    #[test]
    fn no_augment_and_no_recharging_keep_weapon_damage_unchanged() {
        assert_eq!(
            hero_damage_roll_from_snapshot(snapshot(false, 10)),
            Some(10)
        );
    }

    #[test]
    fn invalid_augment_and_recharging_values_are_rejected() {
        assert_eq!(
            hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
                augment_code: 3,
                ..snapshot(false, 10)
            }),
            None
        );
        assert_eq!(
            hero_damage_roll_from_snapshot(HeroDamageRollSnapshot {
                weapon_recharging_points: -2,
                ..snapshot(false, 10)
            }),
            None
        );
    }

    #[test]
    fn negative_final_damage_is_clamped_to_zero() {
        assert_eq!(
            hero_damage_roll_from_snapshot(snapshot(false, -10)),
            Some(0)
        );
    }
}

#[cfg(test)]
mod hero_damage_reduction_jni_tests {
    use super::{hero_damage_reduction_from_snapshot, HeroDamageReductionSnapshot};

    fn snapshot() -> HeroDamageReductionSnapshot {
        HeroDamageReductionSnapshot {
            base_damage_reduction: 2,
            has_armor_roll: true,
            armor_roll: 8,
            armor_strength_requirement: 14,
            has_weapon_roll: true,
            weapon_roll: 6,
            weapon_strength_requirement: 12,
            strength: 10,
            hold_fast_bonus: 3,
        }
    }

    #[test]
    fn equipment_strength_penalties_and_hold_fast_match_the_core_kernel() {
        // Armor: 8 - 2*(14-10) = 0; weapon: 6 - 2*(12-10) = 2.
        assert_eq!(hero_damage_reduction_from_snapshot(snapshot()), 7);
    }

    #[test]
    fn absent_equipment_rolls_are_not_applied() {
        let result = hero_damage_reduction_from_snapshot(HeroDamageReductionSnapshot {
            has_armor_roll: false,
            armor_roll: 50,
            has_weapon_roll: false,
            weapon_roll: 70,
            base_damage_reduction: 4,
            hold_fast_bonus: 3,
            ..snapshot()
        });
        assert_eq!(result, 7);
    }

    #[test]
    fn non_positive_strength_adjusted_rolls_do_not_reduce_base_value() {
        let result = hero_damage_reduction_from_snapshot(HeroDamageReductionSnapshot {
            base_damage_reduction: 4,
            has_armor_roll: true,
            armor_roll: 2,
            armor_strength_requirement: 15,
            has_weapon_roll: true,
            weapon_roll: -1,
            weapon_strength_requirement: 10,
            strength: 5,
            hold_fast_bonus: 0,
        });
        assert_eq!(result, 4);
    }
}

/// Apply shield priorities and absorption using the shared Rust gameplay model.
///
/// Mutates `shielding` in place and returns `[remaining_damage, processed_index...]`
/// so Java can apply detach, UI and Provoked Anger side effects in the same order.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_buffs_ShieldBuff_nativeProcessDamage(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    damage: jint,
    shielding: JIntArray<'_>,
    priorities: JIntArray<'_>,
    detaches_at_zero: JBooleanArray<'_>,
) -> jni::sys::jintArray {
    let shielding_len = match env.get_array_length(&shielding) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    let priorities_len = match env.get_array_length(&priorities) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    let detaches_len = match env.get_array_length(&detaches_at_zero) {
        Ok(length) => length as usize,
        Err(_) => return std::ptr::null_mut(),
    };
    if shielding_len != priorities_len || shielding_len != detaches_len {
        throw_illegal_argument(&mut env, "Shield arrays must have matching lengths");
        return std::ptr::null_mut();
    }
    if shielding_len > i32::MAX as usize {
        throw_illegal_argument(&mut env, "Shield array length exceeds JNI index capacity");
        return std::ptr::null_mut();
    }

    let mut shielding_values = vec![0_i32; shielding_len];
    if env
        .get_int_array_region(&shielding, 0, &mut shielding_values)
        .is_err()
    {
        return std::ptr::null_mut();
    }
    let mut priority_values = vec![0_i32; shielding_len];
    if env
        .get_int_array_region(&priorities, 0, &mut priority_values)
        .is_err()
    {
        return std::ptr::null_mut();
    }
    let mut raw_detaches = vec![0_u8; shielding_len];
    if env
        .get_boolean_array_region(&detaches_at_zero, 0, &mut raw_detaches)
        .is_err()
    {
        return std::ptr::null_mut();
    }

    let mut shields = (0..shielding_len)
        .map(|index| {
            CoreShieldBuff::new(
                shielding_values[index],
                priority_values[index],
                raw_detaches[index] != 0,
            )
        })
        .collect::<Vec<_>>();
    let outcome = process_shields(&mut shields, damage, false);

    for (index, shield) in shields.iter().enumerate() {
        shielding_values[index] = shield.shielding();
    }
    if env
        .set_int_array_region(&shielding, 0, &shielding_values)
        .is_err()
    {
        return std::ptr::null_mut();
    }

    let mut result = Vec::<jint>::with_capacity(outcome.processed_shields.len() + 1);
    result.push(outcome.remaining_damage);
    for index in outcome.processed_shields {
        let Ok(index) = jint::try_from(index) else {
            throw_illegal_argument(&mut env, "Processed shield index exceeds JNI capacity");
            return std::ptr::null_mut();
        };
        result.push(index);
    }

    let result_array = match env.new_int_array(result.len() as jint) {
        Ok(array) => array,
        Err(_) => return std::ptr::null_mut(),
    };
    if env.set_int_array_region(&result_array, 0, &result).is_err() {
        return std::ptr::null_mut();
    }
    result_array.into_raw() as jni::sys::jintArray
}

#[cfg(test)]
mod hero_defense_skill_jni_tests {
    use super::{
        hero_defense_skill_from_snapshot, pack_hero_defense_skill, HeroDefenseSkillSnapshot,
    };

    fn snapshot() -> HeroDefenseSkillSnapshot {
        HeroDefenseSkillSnapshot {
            base_defense_skill: 10.0,
            ring_evasion_multiplier: 1.125,
            parry_tracker: false,
            guard_tracker: false,
            can_attack_enemy: false,
            charmed_by_enemy: false,
            has_liquid_agility_tracker: true,
            liquid_agility_points: 1,
            quarterstaff_defensive_stance: true,
            paralyzed: true,
            has_armor: true,
            armor_strength_requirement: 11,
            hero_strength: 10,
            momentum_freerunning: true,
            hero_level: 11,
            evasive_armor_talent_points: 3,
            armor_augment_code: 0,
            armor_buffed_level: 0,
            testing_no_armor_def_skill: false,
            stone_glyph_guaranteed_hit: false,
        }
    }

    #[test]
    fn defense_snapshot_runs_the_production_kernel_with_legacy_armor_order() {
        let result = hero_defense_skill_from_snapshot(snapshot()).unwrap();
        assert_eq!(result.defense_skill, 43);
        assert!(!result.schedule_riposte);
        assert!(!result.stone_forced_hit);
    }

    #[test]
    fn parry_result_packs_the_riposte_side_effect_for_java() {
        let result = hero_defense_skill_from_snapshot(HeroDefenseSkillSnapshot {
            parry_tracker: true,
            can_attack_enemy: true,
            ..snapshot()
        })
        .unwrap();

        let packed = pack_hero_defense_skill(result) as u64;
        assert_eq!(packed as u32 as i32, 1_000_000);
        assert_eq!(packed >> 32, 1);
    }

    #[test]
    fn invalid_armor_augment_codes_are_rejected_only_when_armor_is_present() {
        assert!(hero_defense_skill_from_snapshot(HeroDefenseSkillSnapshot {
            armor_augment_code: 99,
            ..snapshot()
        })
        .is_none());

        assert!(hero_defense_skill_from_snapshot(HeroDefenseSkillSnapshot {
            has_armor: false,
            armor_augment_code: 99,
            ..snapshot()
        })
        .is_some());
    }
}
