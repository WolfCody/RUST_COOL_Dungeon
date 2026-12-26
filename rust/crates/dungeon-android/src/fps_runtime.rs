//! Android-owned handles for the Rust real-time first-person simulation.
//!
//! A single JNI call advances a bounded group of fixed simulation steps. The
//! Android layer supplies controls and the static map snapshot; Rust owns the
//! controller, weapon/projectile entities, enemy brains, health and damage resolution.

use dungeon_audio::live::{BladeSound, BLADE_COUNTER, JACK_AUDIO};
use dungeon_core::ballistics::{Ballistica, BallisticaParams, ProjectileMap};
use dungeon_core::character_damage::CharacterVitals;
use dungeon_core::geometry::PointI;
use dungeon_core::grid::GridSize;
use dungeon_core::grocery_lab::{DEBRIS_CAPACITY, DEBRIS_STRIDE};
use dungeon_core::surface_town::{self, GROCERY_SHELVES};
use dungeon_core::terrain_height::{HeightField, StairDirection, StairProfile};
use dungeon_fps::clock::FixedStepClock;
use dungeon_fps::drink_fx::DrinkFx;
use dungeon_fps::hitscan::HitscanError;
use dungeon_fps::rune_fx::{AshParticle, RuneCell, RuneFx};
use dungeon_fps::runtime::{BladeEvent, FpsStepBuffers, ParryEvent, BERSERK_HEAVY_REACH};
use dungeon_fps::weapon::{
    AK102_GAMEPLAY_PROFILE, DESERT_EAGLE_GAMEPLAY_PROFILE, JACK_THE_RIPPER_GAMEPLAY_PROFILE,
    MAKAROV_GAMEPLAY_PROFILE, MK14_GAMEPLAY_PROFILE, SAIGA12_GAMEPLAY_PROFILE,
};
use dungeon_fps::{
    AimRay, CombatProfile, ControlInput, ControllerConfig, EnemyAttackStyle, EnemyBrain,
    EnemyConfig, EnemyMode, EnemyStatusEffect, FpsEnemySense, FpsEnemyUnit, FpsRuntime,
    FpsStepInput, FpsTargetState, GridCollision, PlayerController, Vec2, Vec3, WeaponInput,
    WeaponState,
};
use dungeon_render::billboard::{
    rat_billboard_vertices, rat_shadow_vertices, BILLBOARD_VERTEX_FLOATS,
};
use dungeon_render::camera::{CameraEffects, CameraPose, Vec3 as CameraVec3};
use dungeon_render::door_fracture_world::{frame_distance, FracturedPanel, PanelPose};
mod field_unit;
mod moon;
mod waygate;
mod yog_gate;
use dungeon_render::dzek_inspector::{self, DzekInspector};
use dungeon_render::fracture_debris::FractureDebris;
use dungeon_render::raycast::{GridRaycaster, RaycastError};
use dungeon_render::viewmodel::drink::DrinkVisual;
use dungeon_render::viewmodel::scroll::{Ash, PaperCell, ScrollVisual};
use dungeon_render::viewmodel::{
    bodycam_viewmodel_transform_for, fps_viewmodel_triangle_count, render_drink_viewmodel_gpu,
    render_scroll_viewmodel_gpu, render_selected_viewmodel_gpu, update_berserk_palette,
    update_jack_palette, BodycamViewmodelLag, DzekMotion, ViewmodelAvatar, ViewmodelKind,
    ViewmodelLagOffsets, ViewmodelPose, GPU_VIEWMODEL_METADATA_FLOATS, GPU_VIEWMODEL_VERTEX_STRIDE,
    MAX_VIEWMODEL_TRIANGLES,
};
use dungeon_render::wood_props::WoodenProp;
use dungeon_render::world_mesh::{build_campaign_grid_mesh_for_storey, DoorPanel, WorldMesh};
use jni::objects::{
    JBooleanArray, JByteBuffer, JClass, JFloatArray, JIntArray, JLongArray, JString,
};
use jni::sys::{jboolean, jfloat, jfloatArray, jint, jintArray, jlong};
use jni::JNIEnv;
use std::collections::HashMap;
use std::mem;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

#[path = "corrosive_cloud.rs"]
mod corrosive_cloud;
#[path = "expedition.rs"]
mod expedition;
#[path = "surface_vehicle.rs"]
mod surface_vehicle;
#[path = "world_darts.rs"]
mod world_darts;

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeBeginSurfaceVehicle(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    blocked: JBooleanArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let Some(car_row) = dungeon_core::surface_town::surface_car_row(session.width, session.height)
    else {
        return 0;
    };
    if session.depth != 0
        || session.surface_vehicle.is_some()
        || session.throw_busy()
        || !(car_row..car_row + 2).all(|y| {
            (10..14).all(|x| {
                let cell = y * session.width + x;
                session.solid[cell] && session.tile_types[cell] == 23
            })
        })
    {
        return 0;
    }
    let area = session.width * session.height;
    if env.get_array_length(&blocked).ok() != Some(area as i32) {
        return 0;
    }
    let mut obstacles = vec![0; area];
    if env
        .get_boolean_array_region(&blocked, 0, &mut obstacles)
        .is_err()
    {
        return 0;
    }
    session.surface_vehicle =
        surface_vehicle::SurfaceVehicle::new(obstacles, session.width, session.height, car_row);
    session.surface_vehicle.is_some() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeStepSurfaceVehicle(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    seconds: jfloat,
    pedal: jfloat,
    steer: jfloat,
    brake: jboolean,
    hood: jboolean,
    output: JFloatArray<'_>,
) -> jboolean {
    let extended = match env.get_array_length(&output) {
        Ok(n) if n == surface_vehicle::FRAME_LEN as i32 => false,
        Ok(n) if n == surface_vehicle::EXTENDED_LEN as i32 => true,
        _ => return 0,
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let Some(vehicle) = session.surface_vehicle.as_mut() else {
        return 0;
    };
    let Some(vehicle) = vehicle.prepare(session.live && session.branch == 0, extended) else {
        return 0;
    };
    let Some(frame) = vehicle.advance(seconds, pedal, steer, brake != 0, hood != 0) else {
        return 0;
    };
    if !extended {
        return env.set_float_array_region(&output, 0, &frame).is_ok() as jboolean;
    }
    let mut data = [0.; surface_vehicle::EXTENDED_LEN];
    let count = vehicle.write_frame(frame, &mut data);
    env.set_float_array_region(&output, 0, &data[..count])
        .is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeEndSurfaceVehicle(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    if let Some(session) = sessions().get_mut(&handle) {
        session.surface_vehicle = None;
    }
}

const SHOT_TRACER_MUZZLE_VIEW_DEPTH: f32 = 0.14;
const SIMULATION_HZ: u32 = 120;
const MAX_FRAME_SECONDS: f64 = 0.25;
const MAX_STEPS_PER_FRAME: u32 = 8;
const MAX_MAP_CELLS: usize = 65_536;
const MAX_RAY_DISTANCE: f32 = 64.0;
const VERTICAL_SURFACE_SAMPLE_STEP: f32 = 0.025;
const ENEMY_SIGHT_RANGE: f32 = 10.0;
const ENEMY_RADIUS: f32 = 0.4;
const MAX_RENDERED_ENEMIES: usize = 32;
const MAX_RENDERED_ITEMS: usize = 64;
const ENEMY_COUNT_INDEX: usize = 31;
const ENEMY_DATA_START: usize = 32;
const ENEMY_DATA_STRIDE: usize = 5;
const VERSIONED_ENEMY_STRIDE: usize = 6;
const ENEMY_MAX_HP_MARKER: i32 = -1;

fn enemy_packet_lengths(len: usize, expected: Option<usize>) -> bool {
    let legacy = len % ENEMY_DATA_STRIDE == 0 && len / ENEMY_DATA_STRIDE <= MAX_RENDERED_ENEMIES;
    let versioned = len > 0
        && (len - 1) % VERSIONED_ENEMY_STRIDE == 0
        && (len - 1) / VERSIONED_ENEMY_STRIDE <= MAX_RENDERED_ENEMIES;
    match expected {
        Some(count) => {
            (legacy && len == count * ENEMY_DATA_STRIDE)
                || (versioned && len == 1 + count * VERSIONED_ENEMY_STRIDE)
        }
        None => legacy || versioned,
    }
}

fn enemy_packet(raw: &[i32], expected: Option<usize>) -> Option<(&[i32], usize)> {
    if !enemy_packet_lengths(raw.len(), expected) {
        return None;
    }
    let (records, stride) = if raw.first() == Some(&ENEMY_MAX_HP_MARKER) {
        (&raw[1..], VERSIONED_ENEMY_STRIDE)
    } else {
        (raw, ENEMY_DATA_STRIDE)
    };
    let count = records.len() / stride;
    (records.len() % stride == 0
        && count <= MAX_RENDERED_ENEMIES
        && expected.map_or(true, |size| count == size))
    .then_some((records, stride))
}

fn enemy_record_max_hp(record: &[i32]) -> Option<i32> {
    let max = record.get(5).copied().unwrap_or(record[2].max(1));
    (max > 0 && max >= record[2]).then_some(max)
}
const ITEM_COUNT_INDEX: usize = ENEMY_DATA_START + MAX_RENDERED_ENEMIES * ENEMY_DATA_STRIDE;
const ITEM_DATA_START: usize = ITEM_COUNT_INDEX + 1;
const ITEM_DATA_STRIDE: usize = 4;
const ITEM_SNAPSHOT_STRIDE: usize = 5;
const BOLT_CYCLE_INDEX: usize = ITEM_DATA_START + MAX_RENDERED_ITEMS * ITEM_DATA_STRIDE;
const MUZZLE_FLASH_INDEX: usize = BOLT_CYCLE_INDEX + 1;
const WORLD_MESH_REVISION_INDEX: usize = MUZZLE_FLASH_INDEX + 1;
const FLASHLIGHT_ENABLED_INDEX: usize = WORLD_MESH_REVISION_INDEX + 1;
const BACKPACK_CAPACITY_INDEX: usize = FLASHLIGHT_ENABLED_INDEX + 1;
const BACKPACK_ITEM_COUNT_INDEX: usize = BACKPACK_CAPACITY_INDEX + 1;
const BACKPACK_ITEMS_START: usize = BACKPACK_ITEM_COUNT_INDEX + 1;
const BACKPACK_ITEM_STRIDE: usize = 3;
const BACKPACK_MAX_SLOTS: usize = 32;
const BACKPACK_INPUT_STRIDE: usize = 8;
const LEGACY_BACKPACK_BASE_CAPACITY: usize = 20;
/// Must stay in sync with FpsEnemySpriteCatalog's stable IDs (1..=82).
const MAX_ENEMY_VISUAL_KIND: i32 = 82;
/// 8 is Scorpio; 9 suppresses movement/attacks during the King's throne phase.
const MAX_ENEMY_PROFILE: i32 = 9;
const CAMPAIGN_ALLY_PROFILE_FLAG: i32 = 1 << 16;

// Conservative organic roster; bosses, machinery and unrecognized variants
// are never disabled by the experimental fear spell.
fn terror_vulnerable_kind(kind: i32) -> bool {
    matches!(
        kind,
        1 | 2
            | 4
            | 5
            | 6
            | 7
            | 8
            | 10
            | 11
            | 12
            | 13
            | 21
            | 22
            | 25
            | 26
            | 28
            | 30
            | 32
            | 33
            | 34
            | 35
            | 49
            | 50
            | 65
            | 66
    )
}

fn is_supported_enemy_visual_kind(kind: i32) -> bool {
    (0..=MAX_ENEMY_VISUAL_KIND).contains(&kind)
}

fn is_supported_enemy_profile(profile: i32) -> bool {
    profile >= 0 && (0..=MAX_ENEMY_PROFILE).contains(&(profile & !CAMPAIGN_ALLY_PROFILE_FLAG))
}
const ACTIVE_WEAPON_INDEX: usize = BACKPACK_ITEMS_START + BACKPACK_MAX_SLOTS * BACKPACK_ITEM_STRIDE;
const PLAYER_FLOOR_HEIGHT_INDEX: usize = ACTIVE_WEAPON_INDEX + 1;
const TRACER_END_X_INDEX: usize = PLAYER_FLOOR_HEIGHT_INDEX + 1;
const TRACER_END_Y_INDEX: usize = TRACER_END_X_INDEX + 1;
const TRACER_END_Z_INDEX: usize = TRACER_END_Y_INDEX + 1;
const TRACER_INTENSITY_INDEX: usize = TRACER_END_Z_INDEX + 1;
const ENEMY_RENDER_DATA_START: usize = TRACER_INTENSITY_INDEX + 1;
const ENEMY_RENDER_DATA_STRIDE: usize = 5;
const IMPACT_FX_DATA_START: usize =
    ENEMY_RENDER_DATA_START + MAX_RENDERED_ENEMIES * ENEMY_RENDER_DATA_STRIDE;
const IMPACT_FX_DATA_STRIDE: usize = 4;
/// Per visible heap: sampled floor elevation and typed prop archetype.
const ITEM_RENDER_DATA_START: usize = IMPACT_FX_DATA_START + IMPACT_FX_DATA_STRIDE;
const ITEM_RENDER_DATA_STRIDE: usize = 2;
const RAT_BILLBOARD_DATA_START: usize =
    ITEM_RENDER_DATA_START + MAX_RENDERED_ITEMS * ITEM_RENDER_DATA_STRIDE;
const RAT_SHADOW_DATA_START: usize =
    RAT_BILLBOARD_DATA_START + MAX_RENDERED_ENEMIES * BILLBOARD_VERTEX_FLOATS;
const VIEWMODEL_MATRIX_START: usize =
    RAT_SHADOW_DATA_START + MAX_RENDERED_ENEMIES * BILLBOARD_VERTEX_FLOATS;
const VIEWMODEL_MATRIX_FLOATS: usize = 16;
const MAX_PROJECTILE_VISUALS: usize = 16;
const PROJECTILE_RENDER_DATA_STRIDE: usize = 8;
const PROJECTILE_RENDER_DATA_START: usize = VIEWMODEL_MATRIX_START + VIEWMODEL_MATRIX_FLOATS;
const RENDER_CAMERA_POSITION_X_INDEX: usize =
    PROJECTILE_RENDER_DATA_START + MAX_PROJECTILE_VISUALS * PROJECTILE_RENDER_DATA_STRIDE;
const RENDER_CAMERA_POSITION_Y_INDEX: usize = RENDER_CAMERA_POSITION_X_INDEX + 1;
const RENDER_CAMERA_POSITION_Z_INDEX: usize = RENDER_CAMERA_POSITION_Y_INDEX + 1;
const RENDER_CAMERA_YAW_INDEX: usize = RENDER_CAMERA_POSITION_Z_INDEX + 1;
const RENDER_CAMERA_PITCH_INDEX: usize = RENDER_CAMERA_YAW_INDEX + 1;
const RENDER_CAMERA_ROLL_INDEX: usize = RENDER_CAMERA_PITCH_INDEX + 1;
const RENDER_CAMERA_OFFSET_X_INDEX: usize = RENDER_CAMERA_ROLL_INDEX + 1;
const STATUS_WEAKNESS_INDEX: usize = RENDER_CAMERA_OFFSET_X_INDEX + 1;
const STATUS_VULNERABLE_INDEX: usize = STATUS_WEAKNESS_INDEX + 1;
const STATUS_HEX_INDEX: usize = STATUS_VULNERABLE_INDEX + 1;
const STATUS_DEGRADE_INDEX: usize = STATUS_HEX_INDEX + 1;
const STATUS_CRIPPLE_INDEX: usize = STATUS_DEGRADE_INDEX + 1;
/// Appended player tracer data preserves every existing JNI offset.
const SHOT_TRACER_DATA_START: usize = STATUS_CRIPPLE_INDEX + 1;
const SHOT_TRACER_DATA_STRIDE: usize = 8;
/// Compact world-space shell visuals are appended without moving legacy JNI fields.
const MAX_RENDERED_CASINGS: usize = 12;
const CASING_RENDER_DATA_START: usize = SHOT_TRACER_DATA_START + SHOT_TRACER_DATA_STRIDE;
const CASING_RENDER_DATA_STRIDE: usize = 8;
// Append only: all existing Android frame offsets stay unchanged.
const WEAPON_GEOMETRY_REVISION_INDEX: usize =
    CASING_RENDER_DATA_START + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE;
const PLAYER_GROUNDED_INDEX: usize = WEAPON_GEOMETRY_REVISION_INDEX + 1;
const PLAYER_LANDING_X_INDEX: usize = PLAYER_GROUNDED_INDEX + 1;
const PLAYER_LANDING_Y_INDEX: usize = PLAYER_LANDING_X_INDEX + 1;
const CHASM_DARKNESS_INDEX: usize = PLAYER_LANDING_Y_INDEX + 1;
const CHASM_DESTINATION_INDEX: usize = CHASM_DARKNESS_INDEX + 1;
const FLASHLIGHT_ORIGIN: usize = CHASM_DESTINATION_INDEX + 1;
const FLASHLIGHT_RANGE: usize = FLASHLIGHT_ORIGIN + 3;
const GROCERY_ACTION_INDEX: usize = FLASHLIGHT_RANGE + 1;
const GROCERY_MASK_INDEX: usize = GROCERY_ACTION_INDEX + 1;
const GROCERY_SAFE_CELL_INDEX: usize = GROCERY_MASK_INDEX + 1;
const GROCERY_CLEARED_INDEX: usize = GROCERY_SAFE_CELL_INDEX + 1;
const PARRY_STATUS_INDEX: usize = GROCERY_CLEARED_INDEX + 1;
const LIFT_ACTION_INDEX: usize = PARRY_STATUS_INDEX + 1;
const LIFT_HEIGHT_INDEX: usize = LIFT_ACTION_INDEX + 1;
const LIFT_GATE: usize = LIFT_HEIGHT_INDEX + 1;
const COUNTER_STREAK: usize = LIFT_GATE + 1;
const EXTRA_AUDIO_FLAGS_INDEX: usize = COUNTER_STREAK + 1;
const DEBRIS_COUNT: usize = EXTRA_AUDIO_FLAGS_INDEX + 1;
const DEBRIS_START: usize = DEBRIS_COUNT + 1;
const MAX_PELLET_IMPACTS: usize = JACK_THE_RIPPER_GAMEPLAY_PROFILE.pellets_per_shot as usize;
const PELLET_FX_HEADER: usize = 2; // Count and shared remaining life.
const PELLET_FX_STRIDE: usize = 3; // World XYZ for each real contact.
const OUTPUT_FLOATS: usize = DEBRIS_START
    + DEBRIS_CAPACITY * DEBRIS_STRIDE
    + PELLET_FX_HEADER
    + MAX_PELLET_IMPACTS * PELLET_FX_STRIDE;
// Optional fixed tail, beyond the maximum historical variable-length frame.
const REALTIME_STATUS_FLOATS: usize = 5;
const EXTENDED_OUTPUT_FLOATS: usize = OUTPUT_FLOATS + REALTIME_STATUS_FLOATS;
const LULLABY_OUTPUT_FLOATS: usize = EXTENDED_OUTPUT_FLOATS + 2;
const SCANNER_OUTPUT_FLOATS: usize = LULLABY_OUTPUT_FLOATS + 1 + MAX_RENDERED_ENEMIES;

const SECRET_DOOR_OUTPUT_FLOATS: usize = SCANNER_OUTPUT_FLOATS + 1;
const PROXIMITY_OUTPUT_FLOATS: usize = SECRET_DOOR_OUTPUT_FLOATS + 1;
const BLINDNESS_OUTPUT_FLOATS: usize = PROXIMITY_OUTPUT_FLOATS + 1;
const POTION_OUTPUT_FLOATS: usize = BLINDNESS_OUTPUT_FLOATS + 5;
const RAGE_OUTPUT_FLOATS: usize = POTION_OUTPUT_FLOATS + MAX_RENDERED_ENEMIES;
const EXOTIC_OUTPUT_FLOATS: usize = RAGE_OUTPUT_FLOATS + 1;
const MIRROR_OUTPUT_FLOATS: usize = EXOTIC_OUTPUT_FLOATS + 2 * 4;
const AQUATIC_OUTPUT_FLOATS: usize = MIRROR_OUTPUT_FLOATS + 1;
const MIRROR_POSE_OUTPUT_FLOATS: usize = AQUATIC_OUTPUT_FLOATS + 2 * 2;
const PRISM_OUTPUT_FLOATS: usize = MIRROR_POSE_OUTPUT_FLOATS + 7;
const CLEANSING_OUTPUT_FLOATS: usize = PRISM_OUTPUT_FLOATS + 1;
const MAGICAL_SIGHT_OUTPUT_FLOATS: usize = CLEANSING_OUTPUT_FLOATS + 1;
const BARKSKIN_OUTPUT_FLOATS: usize = MAGICAL_SIGHT_OUTPUT_FLOATS + 1;
const ARCANE_ARMOR_OUTPUT_FLOATS: usize = BARKSKIN_OUTPUT_FLOATS + 2;
const BARRIER_OUTPUT_FLOATS: usize = ARCANE_ARMOR_OUTPUT_FLOATS + 2;
const ANTI_MAGIC_OUTPUT_FLOATS: usize = BARRIER_OUTPUT_FLOATS + 1;
const DREAD_OUTPUT_FLOATS: usize = ANTI_MAGIC_OUTPUT_FLOATS + MAX_RENDERED_ENEMIES;
const ICY_TOUCH_OUTPUT_FLOATS: usize = DREAD_OUTPUT_FLOATS + 1;
const SIGHT_OUTPUT_FLOATS: usize = ICY_TOUCH_OUTPUT_FLOATS + 1;
const SCORE_OUTPUT_FLOATS: usize = SIGHT_OUTPUT_FLOATS + 2;
const SIGHT_INPUT: i32 = 32;

fn nearby_secret_door(tiles: &[i32], width: usize, height: usize, pos: Vec2) -> Option<usize> {
    const SECRET_DOOR: i32 = 16; // Legacy campaign Terrain.SECRET_DOOR.
    const REACH: f32 = 0.40;
    if !pos.x.is_finite() || !pos.y.is_finite() || pos.x < 0.0 || pos.y < 0.0 {
        return None;
    }
    let (x, y) = (pos.x as usize, pos.y as usize);
    if x >= width || y >= height {
        return None;
    }
    let (dx, dy) = (pos.x - x as f32, pos.y - y as f32);
    let mut closest = REACH;
    let mut door = None;
    // Check only shared edges: never discover a diagonal door through a corner.
    for (nx, ny, distance) in [
        (x.wrapping_sub(1), y, dx),
        (x + 1, y, 1.0 - dx),
        (x, y.wrapping_sub(1), dy),
        (x, y + 1, 1.0 - dy),
    ] {
        if nx < width && ny < height && distance <= closest {
            let cell = ny * width + nx;
            if tiles.get(cell) == Some(&SECRET_DOOR) {
                closest = distance;
                door = Some(cell);
            }
        }
    }
    door
}

fn underfoot_pickup_cell(solid: &[bool], width: usize, height: usize, pos: Vec2) -> Option<usize> {
    if !pos.x.is_finite() || !pos.y.is_finite() || pos.x < 0.0 || pos.y < 0.0 {
        return None;
    }
    let (x, y) = (pos.x as usize, pos.y as usize);
    if x >= width || y >= height {
        return None;
    }
    let cell = y * width + x;
    (solid.get(cell) == Some(&false)).then_some(cell)
}

fn valid_output_len(len: usize) -> bool {
    len == OUTPUT_FLOATS
        || len == EXTENDED_OUTPUT_FLOATS
        || len == LULLABY_OUTPUT_FLOATS
        || len == SCANNER_OUTPUT_FLOATS
        || len == SECRET_DOOR_OUTPUT_FLOATS
        || len == PROXIMITY_OUTPUT_FLOATS
        || len == BLINDNESS_OUTPUT_FLOATS
        || len == POTION_OUTPUT_FLOATS
        || len == RAGE_OUTPUT_FLOATS
        || len == EXOTIC_OUTPUT_FLOATS
        || len == MIRROR_OUTPUT_FLOATS
        || len == AQUATIC_OUTPUT_FLOATS
        || len == MIRROR_POSE_OUTPUT_FLOATS
        || len == PRISM_OUTPUT_FLOATS
        || len == CLEANSING_OUTPUT_FLOATS
        || len == MAGICAL_SIGHT_OUTPUT_FLOATS
        || len == BARKSKIN_OUTPUT_FLOATS
        || len == ARCANE_ARMOR_OUTPUT_FLOATS
        || len == BARRIER_OUTPUT_FLOATS
        || len == ANTI_MAGIC_OUTPUT_FLOATS
        || len == DREAD_OUTPUT_FLOATS
        || len == ICY_TOUCH_OUTPUT_FLOATS
        || len == SIGHT_OUTPUT_FLOATS
        || len == SCORE_OUTPUT_FLOATS
}

fn effect_hud_tail(session: &AndroidFpsSession) -> [f32; SCORE_OUTPUT_FLOATS - OUTPUT_FLOATS] {
    use dungeon_fps::status_effects::StatusKind;
    let mut tail = [0.0; SCORE_OUTPUT_FLOATS - OUTPUT_FLOATS];
    tail[..REALTIME_STATUS_FLOATS].copy_from_slice(&StatusKind::ALL.map(|kind| {
        session
            .runtime
            .player_realtime_status()
            .remaining_seconds(kind)
    }));
    tail[REALTIME_STATUS_FLOATS..REALTIME_STATUS_FLOATS + 2]
        .copy_from_slice(&session.runtime.lullaby_timers());
    tail[REALTIME_STATUS_FLOATS + 2] = session.runtime.scanner_remaining();
    if let Some(frame) = &session.last_frame {
        for (index, (unit, contact)) in session
            .runtime
            .enemies()
            .iter()
            .zip(&frame.enemies)
            .take(MAX_RENDERED_ENEMIES)
            .enumerate()
        {
            if unit.id() != contact.enemy_id || !unit.health().vitals().is_alive() {
                continue;
            }
            tail[REALTIME_STATUS_FLOATS + 3 + index] = if contact.visible {
                1.0
            } else if contact.scanned && session.runtime.scanner_remaining() > 0.0 {
                2.0
            } else {
                0.0
            };
        }
    }
    let controller = session.runtime.player_controller();
    let can_interact = controller.grounded()
        && session.runtime.player_health().vitals().is_alive()
        && !session.runtime.incapacitated();
    tail[SCANNER_OUTPUT_FLOATS - OUTPUT_FLOATS] = -1.0;
    tail[SECRET_DOOR_OUTPUT_FLOATS - OUTPUT_FLOATS] = -1.0;
    if can_interact {
        let position = controller.position();
        tail[SCANNER_OUTPUT_FLOATS - OUTPUT_FLOATS] =
            nearby_secret_door(&session.tile_types, session.width, session.height, position)
                .map_or(-1.0, |cell| cell as f32);
        tail[SECRET_DOOR_OUTPUT_FLOATS - OUTPUT_FLOATS] =
            underfoot_pickup_cell(&session.solid, session.width, session.height, position)
                .map_or(-1.0, |cell| cell as f32);
    }
    tail[PROXIMITY_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.player_blindness_remaining();
    use dungeon_fps::consumable::PotionTimer;
    let timers = [
        PotionTimer::MindVision,
        PotionTimer::Levitation,
        PotionTimer::Paralysis,
        PotionTimer::Purity,
        PotionTimer::Confusion,
    ];
    for (seconds, timer) in tail
        [BLINDNESS_OUTPUT_FLOATS - OUTPUT_FLOATS..POTION_OUTPUT_FLOATS - OUTPUT_FLOATS]
        .iter_mut()
        .zip(timers)
    {
        *seconds = session.runtime.potion_remaining(timer);
    }
    for (slot, enemy) in tail
        [POTION_OUTPUT_FLOATS - OUTPUT_FLOATS..RAGE_OUTPUT_FLOATS - OUTPUT_FLOATS]
        .iter_mut()
        .zip(session.runtime.enemies())
    {
        // Native campaign enemy IDs are stable 7 + enemyRefs index.
        if let Some(id) = enemy.last_rival_damage_source() {
            *slot = id.saturating_sub(6) as f32;
        }
    }
    tail[RAGE_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.exotic_stamina_remaining();
    for (words, position) in tail[EXOTIC_OUTPUT_FLOATS - OUTPUT_FLOATS..]
        .chunks_exact_mut(4)
        .zip(session.runtime.mirror_render_positions())
    {
        if let Some(position) = position {
            let height = session
                .height_field
                .floor_at(position.x, position.y)
                .map_or(0.0, |sample| sample.height);
            words.copy_from_slice(&[position.x, position.y, height, 1.0]);
        }
    }
    tail[MIRROR_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.aquatic_healing_budget() as f32;
    for (words, pose) in tail[AQUATIC_OUTPUT_FLOATS - OUTPUT_FLOATS..]
        .chunks_exact_mut(2)
        .zip(session.runtime.mirror_render_poses())
    {
        if let Some((yaw, animation)) = pose {
            words.copy_from_slice(&[yaw, animation]);
        }
    }
    let (health, prism) = session.runtime.prism_render();
    let prism_words = &mut tail[MIRROR_POSE_OUTPUT_FLOATS - OUTPUT_FLOATS..];
    prism_words[6] = health;
    if let Some((position, yaw, animation)) = prism {
        let height = session
            .height_field
            .floor_at(position.x, position.y)
            .map_or(0.0, |sample| sample.height);
        prism_words[..6].copy_from_slice(&[position.x, position.y, height, 1.0, yaw, animation]);
    }
    tail[PRISM_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.cleansing_remaining();
    tail[CLEANSING_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.magical_sight_remaining();
    tail[MAGICAL_SIGHT_OUTPUT_FLOATS - OUTPUT_FLOATS] = f32::from(session.runtime.barkskin_level());
    let (level, remaining) = session.runtime.arcane_armor();
    tail[BARKSKIN_OUTPUT_FLOATS - OUTPUT_FLOATS] = f32::from(level);
    tail[BARKSKIN_OUTPUT_FLOATS + 1 - OUTPUT_FLOATS] = remaining;
    tail[ARCANE_ARMOR_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.barrier() as f32;
    tail[ARCANE_ARMOR_OUTPUT_FLOATS + 1 - OUTPUT_FLOATS] = session.runtime.barrier_loss();
    tail[BARRIER_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.anti_magic_remaining();
    write_dread_readout(
        session,
        &mut tail[ANTI_MAGIC_OUTPUT_FLOATS - OUTPUT_FLOATS..DREAD_OUTPUT_FLOATS - OUTPUT_FLOATS],
    );
    tail[DREAD_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.runtime.icy_touch_remaining();
    tail[ICY_TOUCH_OUTPUT_FLOATS - OUTPUT_FLOATS] = session.sight;
    let cue = session.score();
    tail[SIGHT_OUTPUT_FLOATS - OUTPUT_FLOATS] = cue as f32;
    tail[SIGHT_OUTPUT_FLOATS + 1 - OUTPUT_FLOATS] = dungeon_fps::score::gain(cue);
    tail
}

// Append the marks after the live debris, preserving every existing JNI offset.
// Java reuses its array, so both counts are always sent, even on empty frames.
fn write_dread_readout(session: &AndroidFpsSession, output: &mut [f32]) {
    for (word, enemy) in output.iter_mut().zip(session.runtime.enemies()) {
        *word = enemy.dread_readout();
    }
}

fn pellet_fx_header(snapshot: &[jfloat; OUTPUT_FLOATS]) -> usize {
    let count = (snapshot[DEBRIS_COUNT] as usize).min(DEBRIS_CAPACITY);
    DEBRIS_START + count * DEBRIS_STRIDE
}

fn snapshot_prefix(snapshot: &[jfloat; OUTPUT_FLOATS]) -> &[jfloat] {
    let header = pellet_fx_header(snapshot);
    let count = (snapshot[header] as usize).min(MAX_PELLET_IMPACTS);
    &snapshot[..header + PELLET_FX_HEADER + count * PELLET_FX_STRIDE]
}
// Keep the V2 layout. When no entity uses the dedicated rat mesh, the two
// large vertex banks are unreachable. Transfer the UI and camera ranges only.
// The first frame after a visual-kind change always rewrites both banks.
fn write_snapshot<E>(
    snapshot: &[jfloat; OUTPUT_FLOATS],
    kinds: &[i32],
    mut write: impl FnMut(jint, &[jfloat]) -> Result<(), E>,
) -> Result<usize, E> {
    let data = snapshot_prefix(snapshot);
    if kinds.contains(&1) {
        write(0, data)?;
        return Ok(data.len());
    }
    let head = &data[..RAT_BILLBOARD_DATA_START];
    let tail = &data[VIEWMODEL_MATRIX_START..];
    write(0, head)?;
    write(VIEWMODEL_MATRIX_START as jint, tail)?;
    Ok(head.len() + tail.len())
}

// Reserve 0 for "no geometry yet" and keep revisions exactly representable as f32.
const MAX_WEAPON_GEOMETRY_REVISION: u32 = 1 << f32::MANTISSA_DIGITS;
const TRACER_LIFETIME_SECONDS: f32 = 0.075;
const IMPACT_FX_LIFETIME_SECONDS: f32 = 0.12;
const PELLET_FX_LIFETIME_SECONDS: f32 = 0.50;
const CASING_LIFETIME_SECONDS: f32 = 1.35;
const CASING_GRAVITY: f32 = 9.81;
const BOLT_CYCLE_SECONDS: f32 = 0.05;
const MUZZLE_FLASH_SECONDS: f32 = 0.045;
const DOOR_TILE: i32 = 5;
const OPEN_DOOR_TILE: i32 = 6;
const DOOR_OPEN_RADIUS: f32 = 1.65;
const DOOR_OPEN_SECONDS: f32 = 0.20;
const DOOR_PANEL_FLOAT_STRIDE: usize = 6;
const MAX_FRACTURE_RECORDS: usize = 16;
const FRACTURE_RECORD_WORDS: usize = 7;
const MAX_FRACTURE_WORDS: usize = MAX_FRACTURE_RECORDS * FRACTURE_RECORD_WORDS;
const EXIT_EVENT_RADIUS: f32 = 0.62;
const LOOK_SENSITIVITY_RADIANS_PER_PIXEL: f32 = 0.0040;

const EVENT_SHOT: u32 = 1;
const EVENT_RELOAD_STARTED: u32 = 2;
const EVENT_MAGAZINE_INSERTED: u32 = 4;
const EVENT_BOLT_RELEASED: u32 = 8;
const EVENT_EXIT_REACHED: u32 = 16;
const EVENT_SAIGA_SHOT: u32 = 32;
const EVENT_RIFLE_CASING: u32 = 64;
const EVENT_SHOTGUN_HULL: u32 = 128;
const EVENT_FOOTSTEP: u32 = 256;
const EVENT_WEAPON_JAMMED: u32 = 512;
const EVENT_PARRY: u32 = 1 << 20;
const EVENT_COUNTER: u32 = 1 << 21;
const EVENT_SHELF_HIT: u32 = 1 << 12;
const EVENT_SHELF_BREAK: u32 = 1 << 13;
const EVENT_LIFT_ARRIVE: u32 = 1 << 14;
// Bits 15..18 locate the latest impact for native audio. All bits fit
// exactly in the float snapshot and are cleared before the next frame.
const SHELF_SOURCE_SHIFT: u32 = 15;
const EVENT_PERFECT_COUNTER: u32 = 1 << 19;
const EVENT_MK14_SHOT: u32 = 1024;
const EVENT_WEAPON_SWITCH: u32 = 2048;
const EVENT_MK14_RELOAD_END: u32 = 1 << 22;
// Java packs these six bits and JACK_AUDIO above the 24-bit legacy mask.
const PISTOL_PM_SHOT: u32 = 1;
const PISTOL_DE_SHOT: u32 = 2;
const PISTOL_DE_LAST: u32 = 4;
const PISTOL_PM_RELOAD: u32 = 8;
const PISTOL_DE_RELOAD: u32 = 16;
const PISTOL_DE_IMPACT: u32 = 32;

fn weapon_reload_flag(weapon: ViewmodelKind) -> u32 {
    match weapon {
        ViewmodelKind::Ak102 => dungeon_audio::live::WF516_RELOAD,
        ViewmodelKind::Makarov => PISTOL_PM_RELOAD,
        ViewmodelKind::DesertEagle => PISTOL_DE_RELOAD,
        _ => 0,
    }
}
// Last exactly representable integer bit in the legacy f32 event mask.
const EVENT_AK_GAME_REPORT: u32 = 1 << 23;
const MAGAZINE_INSERT_PROGRESS: f32 = 0.52;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnemyAnimation {
    Idle,
    Run,
    Attack,
    Death,
}

impl EnemyAnimation {
    fn kind(self) -> f32 {
        match self {
            Self::Idle => 0.0,
            Self::Run => 1.0,
            Self::Attack => 2.0,
            Self::Death => 3.0,
        }
    }

    fn frame(self, elapsed: f32) -> u32 {
        const IDLE: &[u32] = &[0, 0, 0, 1];
        const RUN: &[u32] = &[6, 7, 8, 9, 10];
        const ATTACK: &[u32] = &[2, 3, 4, 5, 0];
        const DEATH: &[u32] = &[11, 12, 13, 14];
        let (frames, fps, looped) = match self {
            Self::Idle => (IDLE, 2.0, true),
            Self::Run => (RUN, 10.0, true),
            Self::Attack => (ATTACK, 15.0, false),
            Self::Death => (DEATH, 10.0, false),
        };
        let index = (elapsed.max(0.0) * fps).floor() as usize;
        let index = if looped {
            index % frames.len()
        } else {
            index.min(frames.len() - 1)
        };
        frames[index]
    }
}

static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);
static SESSIONS: OnceLock<Mutex<HashMap<jlong, AndroidFpsSession>>> = OnceLock::new();

struct FpsSessionConfig {
    width: usize,
    height: usize,
    world_seed: i64,
    depth: i32,
    branch: i32,
    entrance_cell: usize,
    exit_cell: Option<usize>,
    solid: Vec<bool>,
    tile_types: Vec<i32>,
    height_field: HeightField,
    player_position: Vec2,
    player_yaw: f32,
    enemy_spawns: Vec<(u64, Vec2, i32, EnemyConfig)>,
    enemy_visual_kinds: Vec<i32>,
    item_snapshots: Vec<FpsItemSnapshot>,
    backpack_items: Vec<FpsBackpackItemSnapshot>,
    backpack_capacity: Option<usize>,
    player_hp: i32,
    player_max_hp: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FpsItemSnapshot {
    cell_x: i32,
    cell_y: i32,
    kind: i32,
    count: i32,
    visual: i32,
}

#[derive(Default)]
struct CampaignSyncSnapshot {
    player_position: Vec2,
    player_hp: i32,
    player_alive: bool,
    tile_types: Vec<i32>,
    solid: Vec<bool>,
    enemy_states: Vec<(Vec2, i32, bool)>,
    enemy_profiles: Vec<i32>,
    enemy_visual_kinds: Vec<i32>,
    item_snapshots: Vec<FpsItemSnapshot>,
}

/// Session-local staging. JNI reads never write into live campaign arrays.
/// All lengths are checked against the session bounds before resizing.
#[derive(Default)]
struct CampaignSyncBuffers {
    next: CampaignSyncSnapshot,
    raw_flags: Vec<jboolean>,
    raw_records: Vec<jint>,
    ballistica_solid: Vec<bool>,
    ballistica_passable: Vec<bool>,
    ballistica_avoid: Vec<bool>,
    static_occupied_cells: Vec<usize>,
}

fn read_campaign_flags(
    env: &JNIEnv<'_>,
    array: &JBooleanArray<'_>,
    raw: &mut [jboolean],
    flags: &mut Vec<bool>,
) -> jni::errors::Result<()> {
    env.get_boolean_array_region(array, 0, raw)?;
    flags.clear();
    flags.extend(raw.iter().map(|&value| value != 0));
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FpsBackpackItemSnapshot {
    instance_id: u64,
    quantity: i32,
    bag_capacity: usize,
}

#[derive(Debug, Clone, Copy)]
struct ShellCasing {
    position: Vec3,
    velocity: Vec3,
    floor_height: f32,
    remaining: f32,
    /// 0 = 5.56 brass casing, 1 = larger Saiga hull.
    kind: f32,
    bounces: u8,
}

struct AndroidFpsSession {
    boss_intro: dungeon_fps::boss_intro::BossIntro,
    expedition: expedition::Expedition,
    darts: world_darts::Darts,
    live: bool,
    ride: Option<dungeon_core::lift_lab::RoofRide>,
    grocery: Option<Box<dungeon_core::grocery_lab::TouchShop>>,
    grocery_mask: u16,
    grocery_cleared: usize,
    grocery_pressed: bool,
    pending_shelf: Option<usize>,
    sync_buffers: CampaignSyncBuffers,
    width: usize,
    height: usize,
    world_seed: i64,
    depth: i32,
    branch: i32,
    solid: Vec<bool>,
    /// Exact legacy Level arrays used by Ballistica.MAGIC_BOLT.
    ballistica_solid: Vec<bool>,
    ballistica_passable: Vec<bool>,
    ballistica_avoid: Vec<bool>,
    /// Occupied cells for campaign actors that are not simulated by Rust.
    static_occupied_cells: Vec<usize>,
    /// Reused per-tick character occupancy buffer for legacy Ballistica traces.
    ballistica_characters: Vec<bool>,
    tile_types: Vec<i32>,
    enemy_visual_kinds: Vec<i32>,
    /// Rust-timed original mob-sprite animation state, aligned to the stable enemy list.
    enemy_animations: Vec<EnemyAnimation>,
    enemy_animation_elapsed: Vec<f32>,
    item_snapshots: Vec<FpsItemSnapshot>,
    /// The campaign supplies this part of the JNI snapshot only on session creation.
    backpack_data: [f32; ACTIVE_WEAPON_INDEX - BACKPACK_CAPACITY_INDEX],
    exit_cell: Option<usize>,
    exit_triggered: bool,
    runtime: FpsRuntime,
    /// Firearm IDs precede the melee slot. A sword has no magazine or reload timer.
    weapon_slots: [WeaponState; ViewmodelKind::Berserk as usize],
    jack_idle_seconds: f32,
    active_weapon: ViewmodelKind,
    clock: FixedStepClock,
    pending_look_x: f32,
    pending_look_y: f32,
    pending_reload: bool,
    pending_jump: bool,
    frame_landing: Option<Vec2>,
    step_buffers: FpsStepBuffers,
    last_frame: Option<dungeon_fps::FpsRuntimeFrame>,
    interpolation_alpha: f32,
    /// Previous fixed-tick camera pose used only by the render interpolation path.
    previous_render_camera: Option<RenderCameraState>,
    dropped_seconds: f32,
    last_step_count: f32,
    profile: Option<Box<crate::frame_profile::Profile>>,
    viewmodel_bob_phase: f32,
    camera_yaw_sway: f32,
    tavern_strength: u8,
    tavern_phase: f32,
    tavern_roll_scale: f32,
    /// Decaying body-worn camera impulse from the most recent shot.
    camera_impact: f32,
    /// Smoothed manual shoulder lean, negative left and positive right.
    manual_lean: f32,
    sight: f32,
    manual_lean_target: f32,
    /// Pending ejection/landing events retain their original weapon type.
    casing_events: Vec<(f32, u32)>,
    shell_casings: Vec<ShellCasing>,
    footstep_remaining: f32,
    frame_event_flags: u32,
    town_arcade: dungeon_core::town_arcade::Arcade,
    extra_audio_flags: u32,
    last_reload_progress: f32,
    bolt_cycle_remaining: f32,
    muzzle_flash_remaining: f32,
    /// Cosmetic player-shot tracer moving from muzzle to a fixed hitscan endpoint.
    tracer_remaining: f32,
    tracer_start: Vec3,
    tracer_head: Vec3,
    tracer_direction: Vec3,
    tracer_end: Vec3,
    tracer_speed: f32,
    /// Short visual-only spark burst at the authoritative hitscan impact/world surface.
    impact_position: Vec3,
    impact_remaining: f32,
    /// A whole volley shares one lifetime and outlives its firing tick.
    pellet_impacts: Vec<Vec3>,
    pellet_impact_remaining: f32,
    /// Per-cell opening animation; values are copied to reusable JNI frame data.
    door_progress: Vec<f32>,
    door_panel_data: Vec<f32>,
    /// Indices into the current mesh, rebuilt whenever the panel layout changes.
    opening_panels: Vec<usize>,
    door_panel_revision: u32,
    fractured_doors: HashMap<usize, FracturedPanel>,
    // Cleared terrain events awaiting acknowledgement from the Java campaign.
    cleared_wood: Vec<[i32; 3]>,
    fracture_enabled: bool,
    fracture_revision: u32,
    fracture_debris: FractureDebris,
    fracture_debris_vertices: Vec<f32>,
    base_height_field: HeightField,
    height_field: HeightField,
    moon_court: bool,
    judgment: dungeon_render::moon_slash::Judgment,
    yog_gate: Option<yog_gate::Gate>,
    hide_upper_inn: bool,
    world_mesh: WorldMesh,
    world_mesh_revision: u64,
    surface_vehicle: Option<surface_vehicle::SurfaceVehicle>,
    gpu_weapon_vertices: Vec<f32>,
    gpu_weapon_key: Option<(ViewmodelKind, ViewmodelAvatar, [u32; 2])>,
    gpu_rune_key: Option<RuneFx>,
    gpu_drink_key: Option<DrinkFx>,
    gpu_weapon_revision: u32,
    gpu_dart_ready: bool,
    viewmodel_lag: BodycamViewmodelLag,
    avatar: ViewmodelAvatar,
    operator: Option<field_unit::Operator>,
    dzek_inspector: Option<DzekInspector>,
    dzek_motion: DzekMotion,
    flashlight_enabled: bool,
}

#[derive(Clone, Copy)]
struct FrameControls {
    move_forward: f32,
    move_right: f32,
    look_x: f32,
    look_y: f32,
    sprint: bool,
    trigger_held: bool,
}

#[derive(Clone, Copy)]
struct FpsHitModifiers<'a> {
    player_defense_skill: i32,
    player_defense_roll_multiplier: f32,
    enemy_attack_roll_multipliers: &'a [f32],
}

/// Render-only camera pose interpolated between adjacent authoritative fixed ticks.
/// Gameplay, collision and aim rays continue to use the live controller without delay.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RenderCameraState {
    pose: CameraPose,
    roll_radians: f32,
    offset_x: f32,
    /// Viewmodel animation inputs sampled at the same fixed tick as the camera.
    bob_phase: f32,
    camera_yaw_sway: f32,
    /// Spring offsets for the weapon rig, interpolated with the world camera.
    viewmodel_lag: ViewmodelLagOffsets,
}

impl RenderCameraState {
    fn interpolate(self, target: Self, alpha: f32) -> Self {
        let t = alpha.clamp(0.0, 1.0);
        let dx = target.pose.position.x - self.pose.position.x;
        let dy = target.pose.position.y - self.pose.position.y;
        let dz = target.pose.position.z - self.pose.position.z;

        // Campaign transitions and scripted teleports must snap instead of
        // interpolating the camera through intervening walls or floor geometry.
        if dx * dx + dy * dy + dz * dz > 1.0 {
            return target;
        }
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return target;
        }

        let pi = core::f32::consts::PI;
        let tau = core::f32::consts::TAU;
        let yaw_delta = (target.pose.yaw_radians - self.pose.yaw_radians + pi).rem_euclid(tau) - pi;
        let yaw = (self.pose.yaw_radians + yaw_delta * t + pi).rem_euclid(tau) - pi;
        let bob_delta = (target.bob_phase - self.bob_phase + pi).rem_euclid(tau) - pi;
        let bob_phase = (self.bob_phase + bob_delta * t).rem_euclid(tau);
        let lerp = |from: f32, to: f32| from + (to - from) * t;
        let viewmodel_lag = ViewmodelLagOffsets {
            yaw: lerp(self.viewmodel_lag.yaw, target.viewmodel_lag.yaw),
            pitch: lerp(self.viewmodel_lag.pitch, target.viewmodel_lag.pitch),
            roll: lerp(self.viewmodel_lag.roll, target.viewmodel_lag.roll),
            lateral: lerp(self.viewmodel_lag.lateral, target.viewmodel_lag.lateral),
            vertical: lerp(self.viewmodel_lag.vertical, target.viewmodel_lag.vertical),
            rearward: lerp(self.viewmodel_lag.rearward, target.viewmodel_lag.rearward),
        };

        Self {
            pose: CameraPose {
                position: CameraVec3::new(
                    lerp(self.pose.position.x, target.pose.position.x),
                    lerp(self.pose.position.y, target.pose.position.y),
                    lerp(self.pose.position.z, target.pose.position.z),
                ),
                yaw_radians: yaw,
                pitch_radians: lerp(self.pose.pitch_radians, target.pose.pitch_radians),
            },
            roll_radians: lerp(self.roll_radians, target.roll_radians),
            offset_x: lerp(self.offset_x, target.offset_x),
            bob_phase,
            camera_yaw_sway: lerp(self.camera_yaw_sway, target.camera_yaw_sway),
            viewmodel_lag,
        }
    }
}

fn sessions() -> MutexGuard<'static, HashMap<jlong, AndroidFpsSession>> {
    SESSIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn throw_argument(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalArgumentException", message.as_ref());
}

fn throw_state(env: &mut JNIEnv<'_>, message: impl AsRef<str>) {
    let _ = env.throw_new("java/lang/IllegalStateException", message.as_ref());
}

/// Immutable campaign map/occupancy view consumed by the discrete MAGIC_BOLT trace.
#[derive(Clone, Copy)]
struct BallisticaSnapshot<'a> {
    width: usize,
    height: usize,
    passable: &'a [bool],
    avoid: &'a [bool],
    solid: &'a [bool],
    characters: &'a [bool],
}

/// Resolve the original discrete MAGIC_BOLT tile trace against the campaign snapshot.
fn magic_bolt_reaches_target(snapshot: BallisticaSnapshot<'_>, source: Vec2, target: Vec2) -> bool {
    let BallisticaSnapshot {
        width,
        height,
        passable,
        avoid,
        solid,
        characters,
    } = snapshot;
    if !source.x.is_finite()
        || !source.y.is_finite()
        || !target.x.is_finite()
        || !target.y.is_finite()
        || source.x < 0.0
        || source.y < 0.0
        || target.x < 0.0
        || target.y < 0.0
    {
        return false;
    }

    let Ok(grid) = GridSize::new(width, height) else {
        return false;
    };
    let source_point = PointI::new(source.x.floor() as i32, source.y.floor() as i32);
    let target_point = PointI::new(target.x.floor() as i32, target.y.floor() as i32);
    let Some(target_cell) = grid.index_of(target_point.x as usize, target_point.y as usize) else {
        return false;
    };

    if characters.len() != grid.area() || !characters[target_cell] {
        return false;
    }

    let map = ProjectileMap::new(passable, avoid, solid, characters);
    Ballistica::build(
        grid,
        source_point,
        target_point,
        map,
        BallisticaParams::MAGIC_BOLT,
    )
    .is_ok_and(|line| line.collision_pos == target_cell)
}

// Derive modest real stair profiles from legacy terrain, preserving explicit
// authored height profiles. Adjacent same-kind tiles form one coherent flight.
fn campaign_stair_field(
    width: usize,
    height: usize,
    solid: &[bool],
    tiles: &[i32],
    base: &HeightField,
    lift_depth: Option<i32>,
) -> Result<HeightField, String> {
    let mut floors = base.floor_heights().to_vec();
    let ceilings = base.ceiling_heights().to_vec();
    let mut profiles = base.stair_profiles().to_vec();
    let mut seen = vec![false; tiles.len()];
    let kind = |tile: i32| match tile {
        _ if lift_depth
            .and_then(|depth| dungeon_core::lift_lab::campaign_stop(depth, tile))
            .is_some() =>
        {
            0
        }
        7 | 37 => 1,
        8 | 22 => -1,
        _ => 0,
    };
    // Prefer approaching from the south when multiple sides are equally open.
    let dirs = [(0_i32, 1_i32), (0, -1), (1, 0), (-1, 0)];
    let neighbour = |cell: usize, dx: i32, dy: i32| {
        let x = (cell % width) as i32 + dx;
        let y = (cell / width) as i32 + dy;
        if x >= 0 && y >= 0 && x < width as i32 && y < height as i32 {
            Some(y as usize * width + x as usize)
        } else {
            None
        }
    };
    for start in 0..tiles.len() {
        let k = kind(tiles[start]);
        if seen[start] || solid[start] || k == 0 || profiles[start].is_some() {
            continue;
        }
        let mut group = vec![start];
        seen[start] = true;
        let mut edges = [0_usize; 4];
        let mut index = 0;
        while index < group.len() {
            let cell = group[index];
            index += 1;
            for (d, (dx, dy)) in dirs.iter().copied().enumerate() {
                if let Some(n) = neighbour(cell, dx, dy) {
                    if solid[n] {
                        continue;
                    }
                    if kind(tiles[n]) == k && profiles[n].is_none() {
                        if !seen[n] {
                            seen[n] = true;
                            group.push(n);
                        }
                    } else if kind(tiles[n]) == 0 {
                        edges[d] += 1;
                    }
                }
            }
        }
        let mut approach = 0;
        for d in 1..4 {
            if edges[d] > edges[approach] {
                approach = d;
            }
        }
        let (dx, dy) = dirs[approach];
        let (rx, ry) = if k > 0 { (-dx, -dy) } else { (dx, dy) };
        let direction = match (rx, ry) {
            (1, 0) => StairDirection::PositiveX,
            (-1, 0) => StairDirection::NegativeX,
            (0, 1) => StairDirection::PositiveY,
            _ => StairDirection::NegativeY,
        };
        let projection = |cell: usize| (cell % width) as i32 * rx + (cell / width) as i32 * ry;
        let low = group.iter().map(|c| projection(*c)).min().unwrap_or(0);
        let high = group.iter().map(|c| projection(*c)).max().unwrap_or(low);
        let rise = 0.4 / (high - low + 1) as f32;
        for cell in group {
            let offset = (projection(cell) - low) as f32 * rise;
            let floor = floors[cell] + offset - if k < 0 { 0.4 } else { 0.0 };
            if floor + rise < ceilings[cell] - 0.1 {
                floors[cell] = floor;
                profiles[cell] = Some(StairProfile {
                    direction,
                    step_count: 5,
                    rise_per_step: rise / 5.0,
                });
            }
        }
    }
    HeightField::new(width, height, floors, ceilings, profiles).map_err(|error| error.to_string())
}

impl AndroidFpsSession {
    #[cfg(test)]
    fn new(config: FpsSessionConfig) -> Result<Self, String> {
        Self::new_with_live(config, false)
    }

    fn new_with_live(config: FpsSessionConfig, live: bool) -> Result<Self, String> {
        let FpsSessionConfig {
            width,
            height,
            world_seed,
            depth,
            branch,
            entrance_cell,
            exit_cell,
            solid,
            tile_types,
            height_field,
            player_position,
            player_yaw,
            enemy_spawns,
            enemy_visual_kinds,
            item_snapshots,
            backpack_items,
            backpack_capacity,
            player_hp,
            player_max_hp,
        } = config;
        if player_hp <= 0 || player_max_hp < player_hp {
            return Err("FPS player health snapshot is invalid".to_owned());
        }
        let rendered_enemy_count = enemy_spawns.len();
        let area = width
            .checked_mul(height)
            .ok_or_else(|| "FPS level dimensions overflow".to_owned())?;
        if solid.len() != area
            || tile_types.len() != area
            || entrance_cell >= area
            || exit_cell.is_some_and(|cell| cell >= area)
            || depth < 0
            || branch < 0
        {
            return Err("FPS level terrain, entrance or exit data is invalid".to_owned());
        }
        let base_height_field = height_field;
        let height_field = campaign_stair_field(
            width,
            height,
            &solid,
            &tile_types,
            &base_height_field,
            (live && branch == 0).then_some(depth),
        )?;
        let spawn_cell =
            (player_position.y.floor() as usize) * width + player_position.x.floor() as usize;
        if spawn_cell != entrance_cell {
            return Err("FPS player must spawn at the supplied entrance cell".to_owned());
        }
        let collision = GridCollision::with_height_field(width, height, &solid, &height_field)
            .map_err(|error| error.to_string())?;
        if !collision.can_occupy(player_position, 0.22) {
            return Err("player spawn is inside a solid cell or outside the map".to_owned());
        }
        let raycaster =
            GridRaycaster::new(width, height, &solid).map_err(|error| error.to_string())?;
        let mut player =
            PlayerController::new(player_position, player_yaw, ControllerConfig::default())
                .map_err(|error| error.to_string())?;
        let spawn_floor = height_field
            .floor_at(player_position.x, player_position.y)
            .ok_or_else(|| "FPS player spawn has no valid floor elevation".to_owned())?;
        player
            .sync_floor_height(spawn_floor.height)
            .map_err(|error| error.to_string())?;
        let player_health = FpsTargetState::new(1, CharacterVitals::new(player_hp, player_max_hp));
        let weapon = WeaponState::new(AK102_GAMEPLAY_PROFILE, 30, u16::MAX)
            .map_err(|error| error.to_string())?;
        let weapon_slots = [
            weapon,
            WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 8, 40).map_err(|error| error.to_string())?,
            WeaponState::new(MAKAROV_GAMEPLAY_PROFILE, 8, 48).map_err(|error| error.to_string())?,
            WeaponState::new(DESERT_EAGLE_GAMEPLAY_PROFILE, 7, 28)
                .map_err(|error| error.to_string())?,
            WeaponState::new(MK14_GAMEPLAY_PROFILE, 20, 60).map_err(|error| error.to_string())?,
            WeaponState::new(JACK_THE_RIPPER_GAMEPLAY_PROFILE, 6, 36)
                .map_err(|error| error.to_string())?,
        ];
        if enemy_spawns.len() > MAX_RENDERED_ENEMIES {
            return Err(format!(
                "FPS arena supports at most {MAX_RENDERED_ENEMIES} enemies"
            ));
        }
        if enemy_visual_kinds.len() != enemy_spawns.len() {
            return Err("FPS enemy visual-archetype count does not match enemy spawns".to_owned());
        }
        if item_snapshots.len() > MAX_RENDERED_ITEMS
            || item_snapshots.iter().any(|item| {
                item.cell_x < 0
                    || item.cell_y < 0
                    || item.cell_x as usize >= width
                    || item.cell_y as usize >= height
                    || !(0..=7).contains(&item.kind)
                    || !(0..=13).contains(&item.visual)
                    || item.count <= 0
            })
        {
            return Err("FPS level contains an invalid item-heap snapshot".to_owned());
        }
        if backpack_items.len() > BACKPACK_MAX_SLOTS
            || backpack_items.iter().enumerate().any(|(index, item)| {
                item.instance_id == 0
                    || item.quantity <= 0
                    || (item.bag_capacity > 0 && item.quantity != 1)
                    || backpack_items[..index]
                        .iter()
                        .any(|earlier| earlier.instance_id == item.instance_id)
            })
        {
            return Err("FPS backpack snapshot is invalid".to_owned());
        }

        // A campaign pack is already collected, sorted and owned by Java.
        // This is a read-only projection, not another pass through collect():
        // capacity, nested bag policies and stack similarity belong to the save.
        let mut backpack_data = [0.0; ACTIVE_WEAPON_INDEX - BACKPACK_CAPACITY_INDEX];
        let capacity = backpack_capacity.unwrap_or_else(|| {
            // Older bridge callers omit the header; allow snapshots even when
            // their contents exceed the old nominal model (e.g. the radio).
            let bags = backpack_items
                .iter()
                .filter(|item| item.bag_capacity > 0)
                .count();
            (LEGACY_BACKPACK_BASE_CAPACITY + bags).max(backpack_items.len())
        });
        backpack_data[0] = capacity as f32;
        backpack_data[BACKPACK_ITEM_COUNT_INDEX - BACKPACK_CAPACITY_INDEX] =
            backpack_items.len() as f32;
        for (slot, item) in backpack_data[BACKPACK_ITEMS_START - BACKPACK_CAPACITY_INDEX..]
            .chunks_exact_mut(BACKPACK_ITEM_STRIDE)
            .zip(backpack_items)
        {
            slot.copy_from_slice(&[
                item.instance_id as f32,
                item.quantity as f32,
                (item.bag_capacity > 0) as u8 as f32,
            ]);
        }

        let mut enemies = Vec::with_capacity(enemy_spawns.len());
        for (enemy_id, enemy_position, enemy_hp, enemy_config) in enemy_spawns {
            if !collision.can_occupy(enemy_position, ENEMY_RADIUS) {
                return Err(format!(
                    "enemy {enemy_id} spawn is inside a solid cell or outside the map"
                ));
            }
            let brain = EnemyBrain::new(enemy_id, enemy_position, enemy_config)
                .map_err(|error| error.to_string())?;
            let enemy_health =
                FpsTargetState::new(enemy_id, CharacterVitals::new(enemy_hp, enemy_hp));
            let enemy = FpsEnemyUnit::new(brain, enemy_health, ENEMY_RADIUS, 0.68, 0.8)
                .map_err(|error| error.to_string())?;
            enemies.push(enemy);
        }
        let mut runtime = FpsRuntime::new(
            player,
            player_health,
            weapon,
            CombatProfile {
                // Match the world ray so clear corridors are not truncated at 12 tiles.
                max_range: MAX_RAY_DISTANCE,
                damage: 18,
            },
            enemies,
        )
        .map_err(|error| error.to_string())?;

        for (index, &kind) in enemy_visual_kinds.iter().enumerate() {
            runtime.set_enemy_terror_vulnerable(index, terror_vulnerable_kind(kind));
        }

        // The stored campaign layout contains both storeys, but the visible
        // slice is selected once by the real linked stair (new FPS session).
        let hide_upper_inn = depth == 0
            && width == dungeon_core::surface_town::WIDTH
            && height_field
                .floor_heights()
                .get(dungeon_core::surface_town::INN_UPPER_ARRIVAL)
                == Some(&dungeon_core::surface_town::INN_FLOOR)
            && !dungeon_core::surface_town::is_upper_inn_cell(spawn_cell);
        // Build immutable GPU-ready geometry from the exact same validated
        // height/stair profile consumed by movement collision.
        let world_mesh = build_campaign_grid_mesh_for_storey(
            width,
            height,
            &solid,
            &tile_types,
            height_field.floor_heights(),
            height_field.ceiling_heights(),
            height_field.stair_profiles(),
            depth,
            live && branch == 0,
            !hide_upper_inn,
        )
        .map_err(|error| error.to_string())?;
        let mut door_progress = vec![0.0_f32; area];
        for door in &world_mesh.door_panels {
            door_progress[door.cell] = door.initially_open as u8 as f32;
        }
        let door_panel_capacity = world_mesh.door_panels.len() * DOOR_PANEL_FLOAT_STRIDE;
        let gpu_weapon_floats = fps_viewmodel_triangle_count()
            .map_err(|error| error.to_string())?
            .checked_mul(3 * GPU_VIEWMODEL_VERTEX_STRIDE)
            .and_then(|count| count.checked_add(GPU_VIEWMODEL_METADATA_FLOATS))
            .ok_or_else(|| "FPS GPU viewmodel vertex buffer size overflow".to_owned())?;
        if gpu_weapon_floats == 0
            || gpu_weapon_floats
                > MAX_VIEWMODEL_TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
                    + GPU_VIEWMODEL_METADATA_FLOATS
        {
            return Err("FPS GPU viewmodel exceeds its vertex budget".to_owned());
        }

        // Validate that the map accepts rays from the initial camera location.
        raycaster
            .cast(
                [player_position.x, player_position.y],
                [0.0, 1.0],
                MAX_RAY_DISTANCE,
            )
            .map_err(|error| error.to_string())?;

        let ballistica_solid = solid.clone();
        let ballistica_passable = solid.iter().map(|is_solid| !*is_solid).collect();
        let ballistica_avoid = vec![false; area];

        let mut session = Self {
            live,
            expedition: expedition::Expedition::default(),
            darts: world_darts::Darts::default(),
            ride: None,
            grocery: None,
            grocery_mask: 0,
            grocery_cleared: 0,
            grocery_pressed: false,
            pending_shelf: None,
            width,
            height,
            world_seed,
            depth,
            branch,
            solid,
            ballistica_solid,
            ballistica_passable,
            ballistica_avoid,
            sync_buffers: CampaignSyncBuffers::default(),
            static_occupied_cells: Vec::new(),
            ballistica_characters: vec![false; area],
            tile_types,
            enemy_visual_kinds,
            enemy_animations: vec![EnemyAnimation::Idle; rendered_enemy_count],
            enemy_animation_elapsed: vec![0.0; rendered_enemy_count],
            item_snapshots,
            backpack_data,
            exit_cell,
            exit_triggered: false,
            runtime,
            boss_intro: Default::default(),
            weapon_slots,
            jack_idle_seconds: 0.0,
            active_weapon: ViewmodelKind::Ak102,
            clock: FixedStepClock::new(SIMULATION_HZ, MAX_FRAME_SECONDS, MAX_STEPS_PER_FRAME)
                .map_err(|error| error.to_string())?,
            pending_look_x: 0.0,
            pending_look_y: 0.0,
            pending_reload: false,
            pending_jump: false,
            frame_landing: None,
            step_buffers: FpsStepBuffers::default(),
            last_frame: None,
            interpolation_alpha: 0.0,
            previous_render_camera: None,
            dropped_seconds: 0.0,
            last_step_count: 0.0,
            profile: None,
            viewmodel_bob_phase: 0.0,
            camera_yaw_sway: 0.0,
            tavern_strength: 0,
            tavern_phase: 0.0,
            tavern_roll_scale: 1.0,
            camera_impact: 0.0,
            manual_lean: 0.0,
            sight: 0.,
            manual_lean_target: 0.0,
            casing_events: Vec::with_capacity(4),
            shell_casings: Vec::with_capacity(MAX_RENDERED_CASINGS),
            footstep_remaining: 0.08,
            frame_event_flags: 0,
            town_arcade: Default::default(),
            extra_audio_flags: 0,
            last_reload_progress: 0.0,
            bolt_cycle_remaining: 0.0,
            muzzle_flash_remaining: 0.0,
            tracer_remaining: 0.0,
            tracer_start: Vec3::default(),
            tracer_head: Vec3::default(),
            tracer_direction: Vec3::default(),
            tracer_end: Vec3::default(),
            tracer_speed: 0.0,
            impact_position: Vec3::default(),
            impact_remaining: 0.0,
            pellet_impacts: Vec::with_capacity(MAX_PELLET_IMPACTS),
            pellet_impact_remaining: 0.0,
            door_progress,
            door_panel_data: Vec::with_capacity(door_panel_capacity),
            opening_panels: Vec::new(),
            door_panel_revision: 0,
            fractured_doors: HashMap::new(),
            cleared_wood: Vec::new(),
            fracture_enabled: true,
            fracture_revision: 0,
            fracture_debris: FractureDebris::default(),
            fracture_debris_vertices: Vec::new(),
            base_height_field,
            height_field,
            world_mesh,
            moon_court: false,
            judgment: Default::default(),
            yog_gate: None,
            hide_upper_inn,
            world_mesh_revision: 1,
            surface_vehicle: None,
            gpu_weapon_vertices: vec![0.0; gpu_weapon_floats],
            gpu_weapon_key: None,
            gpu_rune_key: None,
            gpu_drink_key: None,
            gpu_weapon_revision: 0,
            gpu_dart_ready: false,
            viewmodel_lag: BodycamViewmodelLag::default(),
            avatar: ViewmodelAvatar::Standard,
            operator: None,
            dzek_inspector: None,
            dzek_motion: DzekMotion::default(),
            flashlight_enabled: false,
        };
        session.refresh_door_panel_data();
        Ok(session)
    }

    /// Rebuild model-space vertices only when the weapon or an articulated
    /// part changes. The render camera/model transform still updates each frame.
    fn update_gpu_weapon_mesh(
        &mut self,
        pose: ViewmodelPose,
    ) -> Result<bool, dungeon_render::viewmodel::ViewmodelError> {
        let pose = ViewmodelPose {
            avatar: self
                .operator
                .map_or(self.avatar, |op| ViewmodelAvatar::Field(op.species)),
            ..pose
        };
        if let Some(elapsed) = self.darts.pose() {
            if elapsed < 0.0 && self.gpu_dart_ready {
                return Ok(false);
            }
            use dungeon_render::viewmodel::dart::{render_dart_viewmodel_gpu, DartPose};
            render_dart_viewmodel_gpu(
                pose.avatar,
                DartPose { elapsed },
                &mut self.gpu_weapon_vertices,
            )?;
            self.gpu_dart_ready = elapsed < 0.0;
            self.gpu_weapon_key = None;
            self.gpu_weapon_revision = self.gpu_weapon_revision % MAX_WEAPON_GEOMETRY_REVISION + 1;
            return Ok(true);
        }
        self.gpu_dart_ready = false;
        let skinned = self.active_weapon.skinned();
        let key = (
            self.active_weapon,
            pose.avatar,
            if skinned {
                [0; 2]
            } else {
                pose.gpu_geometry_key()?
            },
        );
        let rune = if pose.reload_progress > 0.0 {
            None
        } else {
            self.runtime.rune_fx()
        };
        let drink = if pose.reload_progress > 0.0 {
            None
        } else {
            self.runtime.drink_fx()
        };
        if self.gpu_weapon_key == Some(key)
            && self.gpu_rune_key == rune
            && self.gpu_drink_key == drink
        {
            if rune.is_none() && drink.is_none() && self.active_weapon.blade() {
                self.update_blade_pose()?;
            } else if rune.is_none() && drink.is_none() && skinned {
                update_jack_palette(pose, &mut self.gpu_weapon_vertices)?;
            }
            return Ok(false);
        }
        if let Some(fx) = rune {
            let mut paper = [RuneCell::default(); dungeon_fps::rune_fx::PAPER_CELLS];
            let mut ash = [AshParticle::default(); dungeon_fps::rune_fx::MAX_ASH];
            fx.paper(&mut paper);
            fx.ash(&mut ash);
            let visual = ScrollVisual {
                reach: fx.hand_reach(),
                unfold: fx.unfold(),
                tint: fx.tint().rgb(),
                appearance: fx.appearance(),
                paper: paper.map(|cell| PaperCell {
                    alpha: cell.paper_alpha,
                    glow: cell.rune_glow,
                    heat: cell.edge_heat,
                }),
                ash: ash.map(|particle| Ash {
                    position: particle.position,
                    alpha: particle.alpha,
                    size: particle.size,
                }),
            };
            render_scroll_viewmodel_gpu(
                self.active_weapon,
                pose,
                &visual,
                &mut self.gpu_weapon_vertices,
            )?;
        } else if let Some(fx) = drink {
            let visual = DrinkVisual {
                reach: fx.reach(),
                tilt: fx.tilt(),
                appearance: fx.appearance(),
                shatter: fx.shatter_progress(),
            };
            render_drink_viewmodel_gpu(
                self.active_weapon,
                pose,
                &visual,
                &mut self.gpu_weapon_vertices,
            )?;
        } else if let Some(who) = self.field_blade() {
            dungeon_render::viewmodel::render_field_blade(who, &mut self.gpu_weapon_vertices)?;
        } else {
            render_selected_viewmodel_gpu(self.active_weapon, pose, &mut self.gpu_weapon_vertices)?;
        }
        if rune.is_none() && drink.is_none() && self.active_weapon.blade() {
            self.update_blade_pose()?;
        }
        self.gpu_weapon_key = Some(key);
        self.gpu_rune_key = rune;
        self.gpu_drink_key = drink;
        self.gpu_weapon_revision = self.gpu_weapon_revision % MAX_WEAPON_GEOMETRY_REVISION + 1;
        Ok(true)
    }

    // Version, selected slot, then magazine/reserve for six firearms. The
    // sword selection has no ammo slot; its previous firearm remains cached.
    fn campaign_loadout(&self) -> [jint; LOADOUT_WORDS] {
        let mut out = [0; LOADOUT_WORDS];
        out[0] = LOADOUT_VERSION;
        out[1] = self.active_weapon as jint;
        for (i, slot) in self.weapon_slots.iter().copied().enumerate() {
            let weapon = if i == self.active_weapon as usize {
                self.runtime.weapon()
            } else {
                slot
            };
            out[2 + 2 * i] = weapon.magazine().into();
            out[3 + 2 * i] = weapon.reserve().into();
        }
        out
    }

    fn restore_campaign_loadout(&mut self, words: [jint; LOADOUT_WORDS]) -> bool {
        if words[0] != LOADOUT_VERSION {
            return false;
        }
        let Some(kind) = usize::try_from(words[1])
            .ok()
            .and_then(|i| ViewmodelKind::ALL.get(i))
            .copied()
        else {
            return false;
        };
        // Validate all slots first. A malformed or newer save must not change
        // the defaults or partially apply a different weapon's ammunition.
        let mut slots = self.weapon_slots;
        for (i, slot) in slots.iter_mut().enumerate() {
            let (Ok(mag), Ok(reserve)) = (
                u16::try_from(words[2 + 2 * i]),
                u16::try_from(words[3 + 2 * i]),
            ) else {
                return false;
            };
            // u16::MAX is the existing AK infinite reserve sentinel.
            if reserve > 300 && !(i == 0 && reserve == u16::MAX) {
                return false;
            }
            let Ok(restored) = slot.with_saved_ammo(mag, reserve) else {
                return false;
            };
            *slot = restored;
        }
        let kind = self
            .operator
            .map_or(kind, |op| op.resolve(kind, self.runtime.red_moon_sealed()));
        self.weapon_slots = slots;
        if self.runtime.red_moon_sealed() {
            // A restore must not temporarily select a gun while the seal owns
            // the player's hands (including during a guard or healing clip).
            self.active_weapon = if kind.blade() {
                kind
            } else {
                ViewmodelKind::Berserk
            };
            self.runtime
                .equip_blade(true, self.active_weapon == ViewmodelKind::Katana);
            self.runtime.replace_weapon(slots[0]);
            self.runtime.set_weapon_damage(18);
            self.refresh_training();
            return true;
        }
        // select_weapon saves outgoing runtime ammo. Give it the restored
        // base slot first, otherwise it would overwrite that slot with defaults.
        self.active_weapon = ViewmodelKind::Ak102;
        self.runtime.equip_berserk(false);
        self.runtime.replace_weapon(slots[0]);
        self.runtime.set_weapon_damage(18);
        self.refresh_training();
        self.select_weapon(kind);
        self.frame_event_flags = 0;
        self.extra_audio_flags = 0;
        true
    }

    fn field_blade(&self) -> Option<dungeon_render::operator::Species> {
        use dungeon_render::operator::Species;
        match self.active_weapon {
            // The unbound LAB slot retains the selected avatar's own hands.
            ViewmodelKind::Katana => self.operator.map(|op| op.species),
            ViewmodelKind::Berserk => Species::from_id(self.runtime.personal_blade.into()),
            _ => None,
        }
    }

    fn update_blade_pose(&mut self) -> Result<(), dungeon_render::viewmodel::ViewmodelError> {
        let frame = self.runtime.blade_frame();
        if let Some(who) = self.field_blade() {
            dungeon_render::viewmodel::update_field_palette(
                who,
                frame,
                self.runtime.rising_cut(),
                &mut self.gpu_weapon_vertices,
            )
        } else if self.active_weapon == ViewmodelKind::Katana {
            dungeon_render::viewmodel::update_katana_palette(
                frame,
                self.runtime.rising_cut(),
                &mut self.gpu_weapon_vertices,
            )
        } else {
            update_berserk_palette(frame, &mut self.gpu_weapon_vertices)
        }
    }

    fn switch_weapon(&mut self) {
        if self.runtime.red_moon_cinematic()
            || self.runtime.hands_busy()
            || (self.runtime.red_moon_sealed() && self.runtime.blade_action_busy())
        {
            return;
        }
        let previous_events = self.frame_event_flags;
        let previous_audio = self.extra_audio_flags;
        let next = if let Some(op) = self.operator {
            if self.runtime.red_moon_sealed() || self.runtime.blade_action_busy() {
                return;
            }
            if self.active_weapon.blade() {
                op.gun()
            } else {
                op.blade()
            }
        } else {
            self.active_weapon.next()
        };
        self.select_weapon(next);
        self.frame_event_flags |= previous_events | EVENT_WEAPON_SWITCH;
        self.extra_audio_flags |= previous_audio;
    }

    fn select_weapon(&mut self, kind: ViewmodelKind) {
        let kind = if let Some(op) = self.operator {
            op.resolve(kind, self.runtime.red_moon_sealed())
        } else if self.runtime.red_moon_sealed() && !kind.blade() {
            ViewmodelKind::Berserk
        } else {
            kind
        };
        if kind == self.active_weapon || self.runtime.hands_busy() {
            return;
        }
        if let Some(slot) = self.weapon_slots.get_mut(self.active_weapon as usize) {
            *slot = self.runtime.weapon();
        }
        if let Some(&weapon) = self.weapon_slots.get(kind as usize) {
            self.runtime.replace_weapon(weapon);
            self.runtime.set_weapon_damage(match kind {
                ViewmodelKind::Makarov => 12,
                ViewmodelKind::DesertEagle => 32,
                ViewmodelKind::Mk14 => 26,
                _ => 18,
            });
        }
        let blade = kind.blade();
        self.runtime
            .equip_blade(blade, kind == ViewmodelKind::Katana);
        if blade {
            self.muzzle_flash_remaining = 0.;
            self.bolt_cycle_remaining = 0.;
        }
        self.sight = 0.;
        self.active_weapon = kind;
        self.refresh_training();
        self.dzek_motion.clear_kick();
        self.pending_reload = false;
        // A switch can be rendered before the next fixed step. Restore the
        // selected slot's pose, including the insert-event threshold.
        self.last_reload_progress = self.runtime.weapon().reload_progress();
        self.frame_event_flags = 0;
        self.extra_audio_flags = if blade { BladeSound::Draw as u32 } else { 0 };
    }

    /// Read the Rust controller's current forward tile without changing the
    /// simulation state. Java uses this only to look up the original transition.
    fn facing_cell(&self) -> i32 {
        let player = self.runtime.player_controller();
        dungeon_fps::controller::facing_cell(
            player.position(),
            player.yaw_radians(),
            self.width,
            self.height,
        )
        .unwrap_or(-1)
    }

    fn lift_action(&self) -> u8 {
        if !self.live {
            return 0;
        }
        if let Some(ride) = &self.ride {
            return ride.action();
        }
        let player = self.runtime.player_controller();
        let p = player.position();
        u8::from(
            self.depth == 0
                && self.branch == 0
                && self.width == surface_town::WIDTH
                && surface_town::modern_height(self.height)
                && player.grounded()
                && self.runtime.player_health().vitals().is_alive()
                && dungeon_core::lift_lab::RoofRide::can_board(p.x, p.y),
        )
    }

    fn grocery_target(&self) -> Option<usize> {
        if !self.live || self.depth != 0 {
            return None;
        }
        let cell = usize::try_from(self.facing_cell()).ok()?;
        self.is_breakable_shelf(cell).then_some(cell)
    }

    fn is_breakable_shelf(&self, cell: usize) -> bool {
        if !self.live
            || self.ride.is_some()
            || self.depth != 0
            || self.branch != 0
            || self.width != surface_town::WIDTH
            || !surface_town::modern_height(self.height)
            || !self.runtime.player_health().vitals().is_alive()
        {
            return false;
        }

        GROCERY_SHELVES.contains(&cell)
            && self.tile_types[cell] == 27
            && self.solid[cell]
            && !self.static_occupied_cells.contains(&cell)
    }

    fn step_grocery(&mut self) {
        if let Some(cell) = self
            .pending_shelf
            .take()
            .filter(|&c| self.grocery_target() == Some(c))
        {
            self.damage_shelf(cell);
        }
        if let Some(shop) = &mut self.grocery {
            shop.tick_world(&self.solid);
        }
    }

    fn clear_shelf(&mut self, cell: usize) {
        if let Some(i) = GROCERY_SHELVES.iter().position(|&c| c == cell) {
            self.expedition.baseline[i] = [
                self.ballistica_solid[cell],
                self.ballistica_passable[cell],
                self.ballistica_avoid[cell],
            ];
        }
        self.grocery_cleared = cell;
        self.solid[cell] = false;
        self.ballistica_solid[cell] = false;
        self.ballistica_passable[cell] = true;
        self.ballistica_avoid[cell] = false;
    }

    fn restore_shelves(&mut self, saved: i32) -> [i32; 8] {
        let mut cleared = [0; 8];
        if self.grocery.is_some() || !self.live || saved <= 0 || saved > u16::MAX as i32 {
            return cleared;
        }
        let shop = dungeon_core::grocery_lab::TouchShop::from_saved(saved as u16, |c| {
            self.is_breakable_shelf(c)
        });
        self.grocery_mask = shop.mask();
        if self.grocery_mask != 0 {
            self.grocery = Some(Box::new(shop));
            for (i, cell) in GROCERY_SHELVES.iter().copied().enumerate() {
                if self.grocery_gone(cell) {
                    self.clear_shelf(cell);
                    cleared[i] = cell as i32;
                }
            }
        }
        cleared
    }

    fn damage_shelf(&mut self, cell: usize) {
        let shop = self
            .grocery
            .get_or_insert_with(|| Box::new(dungeon_core::grocery_lab::TouchShop::reset()));
        if shop.hit_cell(cell) {
            self.grocery_mask = shop.mask();
            if let Some(index) = GROCERY_SHELVES.iter().position(|&c| c == cell) {
                self.frame_event_flags &= !(15 << SHELF_SOURCE_SHIFT);
                self.frame_event_flags |= ((index as u32) + 1) << SHELF_SOURCE_SHIFT;
            }
            if self.grocery_gone(cell) {
                self.frame_event_flags |= EVENT_SHELF_BREAK;
                self.clear_shelf(cell);
            } else {
                self.frame_event_flags |= EVENT_SHELF_HIT;
            }
        }
    }

    // The first world contact is authoritative. Resolve boundary rounding by
    // sampling just inside the contacted cell, including the negative axes.
    fn shelf_contact(&self, ray: AimRay, distance: f32) -> Option<usize> {
        let d = distance + 0.0001;
        let x = (ray.origin.x + d * ray.direction.x).floor();
        let y = (ray.origin.y + d * ray.direction.y).floor();
        if !(0.0..self.width as f32).contains(&x) || !(0.0..self.height as f32).contains(&y) {
            return None;
        }
        let cell = x as usize + y as usize * self.width;
        if !self.is_breakable_shelf(cell) {
            return None;
        }
        let relative_z =
            ray.origin.z + ray.direction.z * distance - self.height_field.floor_heights()[cell];
        (0.01..=1.86).contains(&relative_z).then_some(cell)
    }

    /// Positive campaign depths include side branches. Depth zero is the
    /// surface town (and non-campaign previews), not a fracturable dungeon floor.
    fn supports_door_fracture(&self) -> bool {
        self.live && self.depth > 0
    }

    fn wood_scope(&self) -> Option<(i32, i32)> {
        (self.live && self.depth > 0 && !self.moon_court).then_some((self.depth, self.branch))
    }

    fn wooden_contact(&self, ray: AimRay, distance: f32) -> Option<(usize, WoodenProp)> {
        let (depth, branch) = self.wood_scope()?;
        let d = distance + 0.0001;
        let x = (ray.origin.x + d * ray.direction.x).floor();
        let y = (ray.origin.y + d * ray.direction.y).floor();
        if !(0.0..self.width as f32).contains(&x) || !(0.0..self.height as f32).contains(&y) {
            return None;
        }
        let cell = x as usize + y as usize * self.width;
        if !self.solid[cell] || self.static_occupied_cells.contains(&cell) {
            return None;
        }
        let prop = WoodenProp::campaign(self.tile_types[cell], depth, branch)?;
        let contact = prop.distance(
            [x + 0.5, y + 0.5, self.height_field.floor_heights()[cell]],
            [ray.origin.x, ray.origin.y, ray.origin.z],
            [ray.direction.x, ray.direction.y, ray.direction.z],
            distance + 0.01,
        )?;
        ((contact - distance).abs() <= 0.01).then_some((cell, prop))
    }

    fn break_wood_at_contact(&mut self, ray: AimRay, distance: f32) -> Result<bool, String> {
        let Some((cell, prop)) = self.wooden_contact(ray, distance) else {
            return Ok(false);
        };
        let old = self.tile_types[cell];
        let replacement = prop.replacement(old);
        self.tile_types[cell] = replacement;
        self.solid[cell] = false;
        // The static model really disappears, including on scene reloads.
        // Build first; if mesh rebuilding fails retain the original terrain.
        if let Err(error) = self.rebuild_world_mesh() {
            self.tile_types[cell] = old;
            self.solid[cell] = true;
            return Err(error);
        }
        self.ballistica_solid[cell] = false;
        self.ballistica_passable[cell] = true;
        self.ballistica_avoid[cell] = false;
        self.cleared_wood.push([cell as i32, old, replacement]);
        self.fracture_debris.emit_wood_prop(
            cell,
            [
                (cell % self.width) as f32 + 0.5,
                (cell / self.width) as f32 + 0.5,
                self.height_field.floor_heights()[cell],
            ],
            prop,
            (self.world_seed as u64) ^ (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
            [ray.direction.x, ray.direction.y, ray.direction.z],
        );
        self.fracture_revision = self.fracture_revision.wrapping_add(1);
        // The bridge refreshes fracture snapshots when this revision changes,
        // even if the floor had no doors at all.
        self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
        Ok(true)
    }

    /// Only an unclaimed heavy impact can hit scenery. Use the existing
    /// campaign rules for eligible shelves, door panels and blocked rays.
    fn blade_surface_impact(&mut self, ray: AimRay) -> Result<(), String> {
        let can_hit_shelf = self.live && self.branch == 0 && self.depth == 0;
        let can_hit_door = self.supports_door_fracture() && self.fracture_enabled;
        if !(can_hit_shelf || can_hit_door || self.wood_scope().is_some()) {
            return Ok(());
        }
        let Some(distance) = world_surface_distance_with_fractures(
            &self.height_field,
            self.width,
            self.height,
            &self.solid,
            &self.tile_types,
            ray,
            BERSERK_HEAVY_REACH,
            Some(&FractureRayContext {
                panels: &self.world_mesh.door_panels,
                progress: &self.door_progress,
                damaged: &self.fractured_doors,
                wood_scope: self.wood_scope(),
            }),
        )?
        else {
            return Ok(());
        };
        if let Some(cell) = self.shelf_contact(ray, distance) {
            self.damage_shelf(cell);
        } else if !self.break_wood_at_contact(ray, distance)? {
            self.damage_door_in_range(ray, distance, BERSERK_HEAVY_REACH);
        }
        Ok(())
    }

    fn grocery_gone(&self, cell: usize) -> bool {
        self.grocery_mask != 0
            && GROCERY_SHELVES
                .iter()
                .position(|&c| c == cell)
                .is_some_and(|i| self.grocery_mask >> (2 * i) & 3 == 2)
    }

    // Walking stays conservative; damaged panel queries use local geometry.
    // Only a confirmed contact with an ordinary closed wooden panel may
    // modify its session-local visual geometry. Quest/locked doors are excluded.
    fn damage_door_at_contact(&mut self, ray: AimRay, distance: f32) {
        self.damage_door_in_range(ray, distance, distance + 1.5);
    }

    /// An intact door reports its tile boundary first. Limit the actual
    /// inset panel contact to the blade's reach as well as the grid query.
    fn damage_door_in_range(&mut self, ray: AimRay, distance: f32, limit: f32) {
        if !self.fracture_enabled || !self.supports_door_fracture() {
            return;
        }
        let d = distance + 0.0001;
        let x = (ray.origin.x + d * ray.direction.x).floor();
        let y = (ray.origin.y + d * ray.direction.y).floor();
        if !(0.0..self.width as f32).contains(&x) || !(0.0..self.height as f32).contains(&y) {
            return;
        }
        let cell = y as usize * self.width + x as usize;
        if self.tile_types[cell] != DOOR_TILE {
            return;
        }
        let Some(panel) = self.world_mesh.door_panels.iter().find(|p| p.cell == cell) else {
            return;
        };
        let Some(pose) = PanelPose::new(panel, self.door_progress[cell]) else {
            return;
        };
        // Bound the experimental session allocation. No state is allocated
        // for untouched doors or rays that miss the actual panel.
        if !self.fractured_doors.contains_key(&cell)
            && self.fractured_doors.len() >= MAX_FRACTURE_RECORDS
        {
            return;
        }
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z];
        let direction = [ray.direction.x, ray.direction.y, ray.direction.z];
        let frame_hit = frame_distance(panel, origin, direction, limit);
        let seed = (self.world_seed as u64) ^ (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        if let Some(existing) = self.fractured_doors.get_mut(&cell) {
            let Some(hit) = pose.first_hit(existing.fracture(), origin, direction, limit) else {
                return;
            };
            if frame_hit.is_some_and(|t| t <= hit.t + 0.0001) || (hit.t - distance).abs() > 0.01 {
                return;
            }
            let removed = existing.apply_contact(hit.piece);
            if removed.is_empty() {
                return;
            }
            self.fracture_debris
                .emit(cell, pose, existing.fracture(), &removed, direction);
        } else {
            let Some(bounds) = pose.bounds_distance(origin, direction, limit) else {
                return;
            };
            if frame_hit.is_some_and(|t| t <= bounds + 0.0001) {
                return;
            }
            let mut panel = FracturedPanel::new(seed);
            let Some(hit) = pose.first_hit(panel.fracture(), origin, direction, limit) else {
                return;
            };
            if frame_hit.is_some_and(|t| t <= hit.t + 0.0001) {
                return;
            }
            let removed = panel.apply_contact(hit.piece);
            if removed.is_empty() {
                return;
            }
            self.fracture_debris
                .emit(cell, pose, panel.fracture(), &removed, direction);
            self.fractured_doors.insert(cell, panel);
        }
        self.fracture_revision = self.fracture_revision.wrapping_add(1);
        self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
        self.normalize_cleared_doors();
    }

    // A completely missing leaf must be traversable immediately, even
    // before Java acknowledges the terrain update.
    fn normalize_cleared_doors(&mut self) {
        let mut changed = false;
        for (&cell, panel) in &self.fractured_doors {
            if !panel.fracture().cleared()
                || !matches!(self.tile_types[cell], DOOR_TILE | OPEN_DOOR_TILE)
            {
                continue;
            }
            changed |= self.tile_types[cell] != OPEN_DOOR_TILE
                || self.solid[cell]
                || self.door_progress[cell] != 1.0;
            self.tile_types[cell] = OPEN_DOOR_TILE;
            self.solid[cell] = false;
            self.door_progress[cell] = 1.0;
            self.ballistica_solid[cell] = false;
            self.ballistica_passable[cell] = true;
            self.ballistica_avoid[cell] = false;
        }
        if changed {
            self.refresh_door_panel_data();
        }
    }

    // Versioned by the campaign owner. One cell id and six little-endian
    // words per panel; geometry is regenerated from the same floor seed.
    fn fracture_save_data(&self) -> Vec<i32> {
        let mut cells: Vec<_> = self.fractured_doors.keys().copied().collect();
        cells.sort_unstable();
        let mut data = Vec::with_capacity(cells.len() * FRACTURE_RECORD_WORDS);
        for cell in cells {
            data.push(cell as i32);
            let bytes = self.fractured_doors[&cell].fracture().encode_stages();
            for chunk in bytes.chunks_exact(4) {
                data.push(i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
        }
        data
    }

    fn restore_fracture_data(&mut self, data: &[i32]) -> bool {
        if !self.supports_door_fracture() {
            return data.is_empty();
        }
        let Some(records) = decode_fracture_records(data) else {
            return false;
        };
        // Reject stale terrain records before constructing even one layout.
        if records.iter().any(|record| {
            !self
                .tile_types
                .get(record.cell)
                .is_some_and(|&tile| matches!(tile, DOOR_TILE | OPEN_DOOR_TILE))
                || !self
                    .world_mesh
                    .door_panels
                    .iter()
                    .any(|p| p.cell == record.cell)
        }) {
            return false;
        }
        let mut next = HashMap::with_capacity(records.len());
        for record in records {
            let cell = record.cell;
            let seed = (self.world_seed as u64) ^ (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut panel = FracturedPanel::new(seed);
            if !panel.restore_stages(&record.stages) {
                return false;
            }
            next.insert(cell, panel);
        }
        self.fractured_doors = next;
        self.fracture_debris.clear();
        self.fracture_debris_vertices.clear();
        self.normalize_cleared_doors();
        self.fracture_revision = self.fracture_revision.wrapping_add(1);
        self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
        true
    }

    fn sorted_fracture_cells(&self) -> Vec<usize> {
        let mut cells: Vec<_> = self.fractured_doors.keys().copied().collect();
        cells.sort_unstable();
        cells
    }

    // Each 12-float header preserves the existing vertex alignment.
    // Visit cached panel slices directly instead of building a second
    // full-sized native mesh before copying it across JNI.
    fn visit_fracture_mesh(
        &mut self,
        cells: &[usize],
        mut visit: impl FnMut(&[f32]) -> Option<()>,
    ) -> Option<()> {
        for &cell in cells {
            if self.hide_upper_inn && dungeon_core::surface_town::is_upper_inn_cell(cell) {
                continue;
            }
            let panel = self.fractured_doors.get_mut(&cell)?;
            let vertices = panel.vertices();
            let mut header = [0.0; 12];
            header[0] = (cell % self.width) as f32 + 0.5;
            header[1] = (cell / self.width) as f32 + 0.5;
            header[2] = vertices.len() as f32;
            visit(&header)?;
            if !vertices.is_empty() {
                visit(vertices)?;
            }
        }
        Some(())
    }

    #[cfg(test)]
    fn fracture_mesh_data(&mut self) -> Vec<f32> {
        let cells = self.sorted_fracture_cells();
        let mut data = Vec::new();
        self.visit_fracture_mesh(&cells, |chunk| {
            data.extend_from_slice(chunk);
            Some(())
        })
        .expect("test uses a stable cell list");
        data
    }

    fn open_nearby_doors(&mut self) -> Result<(), String> {
        let player = self.runtime.player_controller().position();
        let mut changed = false;
        let radius_squared = DOOR_OPEN_RADIUS * DOOR_OPEN_RADIUS;
        let min_x = (player.x.floor() as isize - 2).max(0) as usize;
        let min_y = (player.y.floor() as isize - 2).max(0) as usize;
        let max_x = (player.x.floor() as usize + 2).min(self.width - 1);
        let max_y = (player.y.floor() as usize + 2).min(self.height - 1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let index = y * self.width + x;
                if self.tile_types[index] != DOOR_TILE || !self.solid[index] {
                    continue;
                }
                let dx = player.x - (x as f32 + 0.5);
                let dy = player.y - (y as f32 + 0.5);
                if dx * dx + dy * dy <= radius_squared {
                    self.solid[index] = false;
                    self.tile_types[index] = OPEN_DOOR_TILE;
                    self.door_progress[index] = 0.0;
                    changed = true;
                }
            }
        }
        if changed {
            // The static mesh already contains the doorway frame and floor.
            // Only movement collision and this small panel-transform buffer change.
            self.refresh_door_panel_data();
        }
        Ok(())
    }

    fn rebuild_world_mesh(&mut self) -> Result<(), String> {
        // Campaign tile synchronization cannot replace the court with a tiled dungeon.
        if self.moon_court {
            return Ok(());
        }
        // Retain the original shelf triangles for the shader mask, even on an
        // unrelated terrain rebuild. Collision uses the open overlay instead.
        let mut authored;
        let mesh_solid = if self.grocery_cleared != 0 {
            authored = self.solid.clone();
            for cell in GROCERY_SHELVES {
                if self.tile_types[cell] == 27 && self.grocery_gone(cell) {
                    authored[cell] = true;
                }
            }
            &authored
        } else {
            &self.solid
        };
        self.world_mesh = build_campaign_grid_mesh_for_storey(
            self.width,
            self.height,
            mesh_solid,
            &self.tile_types,
            self.height_field.floor_heights(),
            self.height_field.ceiling_heights(),
            self.height_field.stair_profiles(),
            self.depth,
            self.live && self.branch == 0,
            !self.hide_upper_inn,
        )
        .map_err(|error| error.to_string())?;
        self.world_mesh_revision = self.world_mesh_revision.wrapping_add(1).max(1);
        self.refresh_door_panel_data();
        Ok(())
    }

    fn refresh_door_panel_data(&mut self) {
        let len = self.world_mesh.door_panels.len() * DOOR_PANEL_FLOAT_STRIDE;
        let mut changed = self.door_panel_data.len() != len;
        self.door_panel_data.resize(len, 0.0);
        self.opening_panels.clear();
        let panels = self.world_mesh.door_panels.iter();
        let records = self
            .door_panel_data
            .chunks_exact_mut(DOOR_PANEL_FLOAT_STRIDE);
        for (index, (door, packed)) in panels.zip(records).enumerate() {
            let progress = self.door_progress.get(door.cell).copied().unwrap_or(0.0);
            if self.tile_types[door.cell] == OPEN_DOOR_TILE && progress < 1.0 {
                self.opening_panels.push(index);
            }
            let next = [
                door.x + 0.5,
                door.y + 0.5,
                door.floor + 0.035,
                door.top,
                door.along_y as u8 as f32,
                progress.clamp(0.0, 1.0),
            ];
            if packed != next.as_slice() {
                packed.copy_from_slice(&next);
                changed = true;
            }
        }
        if changed {
            self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
        }
    }

    fn advance_opening_panels(&mut self, dt: f32) {
        if self.opening_panels.is_empty() {
            return;
        }
        // The first five fields are static until a geometry refresh. Leave
        // closed and fully open doors untouched, including their JNI records.
        self.opening_panels.retain(|&index| {
            let cell = self.world_mesh.door_panels[index].cell;
            let progress = (self.door_progress[cell] + dt / DOOR_OPEN_SECONDS).min(1.0);
            self.door_progress[cell] = progress;
            self.door_panel_data[index * DOOR_PANEL_FLOAT_STRIDE + 5] = progress;
            progress < 1.0
        });
        self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
    }

    // High 32 bits are the revision, low 32 bits the bounded array length.
    // Keep the sign bit clear so -1 remains an unambiguous JNI error.
    fn door_panel_version(&self) -> jlong {
        (jlong::from(self.door_panel_revision & 0x7fff_ffff) << 32)
            | self.door_panel_data.len() as jlong
    }

    fn campaign_geometry_changed(&self, tiles: &[i32], solid: &[bool]) -> bool {
        if self.solid != solid {
            return true;
        }
        // An ordinary cell entry needs only two contiguous comparisons.
        // Trampling grass changes campaign IDs and the Android tile atlas,
        // but all three walkable grass variants emit the same Rust geometry.
        self.tile_types != tiles
            && self
                .tile_types
                .iter()
                .zip(tiles)
                .enumerate()
                .any(|(cell, (&old, &new))| {
                    old != new && (solid[cell] || !matches!((old, new), (2 | 15 | 30, 2 | 15 | 30)))
                })
    }

    fn commit_campaign_sync(&mut self) -> Result<(), String> {
        let mut next = mem::take(&mut self.sync_buffers.next);
        // Reapply the session-only overlay to fresh legacy snapshots before
        // collision validation, so standing on a cleared shelf never teleports.
        if self.grocery_cleared != 0 {
            for cell in GROCERY_SHELVES {
                if self.grocery_gone(cell)
                    && next.tile_types.get(cell) == Some(&27)
                    && next.solid.len() > cell
                    && self.sync_buffers.ballistica_solid.len() > cell
                    && self.sync_buffers.ballistica_passable.len() > cell
                    && self.sync_buffers.ballistica_avoid.len() > cell
                {
                    next.solid[cell] = false;
                    self.sync_buffers.ballistica_solid[cell] = false;
                    self.sync_buffers.ballistica_passable[cell] = true;
                    self.sync_buffers.ballistica_avoid[cell] = false;
                }
            }
        }
        // A legacy snapshot may race the just-completed destruction. Replay
        // the known old→new terrain transform, never erase a different tile.
        let mut acknowledged = Vec::new();
        for &[cell, old, replacement] in &self.cleared_wood {
            let index = cell as usize;
            match next.tile_types.get(index) {
                Some(&tile) if tile == old => {
                    if let (Some(solid), Some(ballistic), Some(passable), Some(avoid)) = (
                        next.solid.get_mut(index),
                        self.sync_buffers.ballistica_solid.get_mut(index),
                        self.sync_buffers.ballistica_passable.get_mut(index),
                        self.sync_buffers.ballistica_avoid.get_mut(index),
                    ) {
                        next.tile_types[index] = replacement;
                        *solid = false;
                        *ballistic = false;
                        *passable = true;
                        *avoid = false;
                    }
                }
                Some(_) => acknowledged.push(cell),
                None => (),
            }
        }
        for (&cell, panel) in &self.fractured_doors {
            if panel.fracture().cleared()
                && next
                    .tile_types
                    .get(cell)
                    .is_some_and(|&tile| matches!(tile, DOOR_TILE | OPEN_DOOR_TILE))
                && self.sync_buffers.ballistica_solid.len() > cell
                && self.sync_buffers.ballistica_passable.len() > cell
                && self.sync_buffers.ballistica_avoid.len() > cell
            {
                self.sync_buffers.ballistica_solid[cell] = false;
                self.sync_buffers.ballistica_passable[cell] = true;
                self.sync_buffers.ballistica_avoid[cell] = false;
            }
        }
        let result = self.sync_campaign_snapshot(&mut next);
        self.sync_buffers.next = next;
        result?;
        self.cleared_wood
            .retain(|record| !acknowledged.contains(&record[0]));

        let buffers = &mut self.sync_buffers;
        mem::swap(&mut self.ballistica_solid, &mut buffers.ballistica_solid);
        mem::swap(
            &mut self.ballistica_passable,
            &mut buffers.ballistica_passable,
        );
        mem::swap(&mut self.ballistica_avoid, &mut buffers.ballistica_avoid);
        mem::swap(
            &mut self.static_occupied_cells,
            &mut buffers.static_occupied_cells,
        );
        Ok(())
    }

    fn sync_campaign_snapshot(
        &mut self,
        snapshot: &mut CampaignSyncSnapshot,
    ) -> Result<(), String> {
        let CampaignSyncSnapshot {
            player_position: requested_player_position,
            player_hp,
            player_alive,
            ref mut tile_types,
            ref mut solid,
            ref mut enemy_states,
            ref enemy_profiles,
            ref mut enemy_visual_kinds,
            ref mut item_snapshots,
        } = *snapshot;
        let area = self
            .width
            .checked_mul(self.height)
            .ok_or_else(|| "FPS campaign dimensions overflow".to_owned())?;
        if tile_types.len() != area || solid.len() != area {
            return Err("FPS campaign terrain snapshot has an invalid length".to_owned());
        }
        let enemy_count = self.runtime.enemies().len();
        if enemy_states.len() != enemy_count
            || enemy_visual_kinds.len() != enemy_count
            || (!enemy_profiles.is_empty() && enemy_profiles.len() != enemy_count)
        {
            return Err("FPS campaign enemy snapshot changed its stable actor count".to_owned());
        }
        if enemy_states.iter().any(|(position, hp, _)| {
            !position.x.is_finite()
                || !position.y.is_finite()
                || position.x < 0.0
                || position.y < 0.0
                || position.x >= self.width as f32
                || position.y >= self.height as f32
                || *hp < 0
        }) {
            return Err("FPS campaign enemy snapshot contains invalid actor state".to_owned());
        }
        if enemy_visual_kinds
            .iter()
            .any(|kind| !(0..=82).contains(kind))
        {
            return Err("FPS campaign snapshot contains an unknown visual archetype".to_owned());
        }
        if item_snapshots.len() > MAX_RENDERED_ITEMS
            || item_snapshots.iter().any(|item| {
                item.cell_x < 0
                    || item.cell_y < 0
                    || item.cell_x as usize >= self.width
                    || item.cell_y as usize >= self.height
                    || !(0..=7).contains(&item.kind)
                    || item.count <= 0
            })
        {
            return Err("FPS campaign item snapshot is invalid".to_owned());
        }

        if !requested_player_position.x.is_finite()
            || !requested_player_position.y.is_finite()
            || requested_player_position.x < 0.0
            || requested_player_position.y < 0.0
            || requested_player_position.x >= self.width as f32
            || requested_player_position.y >= self.height as f32
        {
            return Err("FPS campaign player position is outside the active map".to_owned());
        }

        // A stale closed-door echo must not recreate a fully removed leaf.
        for (&cell, panel) in &self.fractured_doors {
            if panel.fracture().cleared() && matches!(tile_types[cell], DOOR_TILE | OPEN_DOOR_TILE)
            {
                tile_types[cell] = OPEN_DOOR_TILE;
                solid[cell] = false;
            }
        }

        // Boss phase map replacements and unlocked exits can add/remove stairs
        // after JNI creation; rebuild from original authored elevations, never
        // from the previous derived field (which would accumulate offsets).
        let next_height_field = if self.campaign_geometry_changed(tile_types, solid) {
            Some(campaign_stair_field(
                self.width,
                self.height,
                solid,
                tile_types,
                &self.base_height_field,
                (self.live && self.branch == 0).then_some(self.depth),
            )?)
        } else {
            None
        };
        let collision = GridCollision::with_height_field(
            self.width,
            self.height,
            solid,
            next_height_field.as_ref().unwrap_or(&self.height_field),
        )
        .map_err(|e| e.to_string())?;
        let current = self.runtime.player_controller();
        let (cx, cy) = (
            requested_player_position.x as usize,
            requested_player_position.y as usize,
        );
        let air_echo = !current.grounded()
            && requested_player_position == current.position()
            && (!solid[cy * self.width + cx] || tile_types[cy * self.width + cx] == 0);
        let player_position = if player_alive
            && !air_echo
            && !collision.can_occupy(requested_player_position, 0.22)
        {
            nearest_occupiable_player_position(
                requested_player_position,
                self.width,
                self.height,
                &collision,
            )
            .ok_or_else(|| {
                "Campaign callbacks blocked the FPS player and no safe cell remains".to_owned()
            })?
        } else {
            requested_player_position
        };

        // The campaign stores integer Mob cells. A center returned for the
        // current cell is an echo of a continuous Rust position, unless the
        // callback just made that position unsafe (e.g. a closing door).
        for (enemy, (position, _, alive)) in
            self.runtime.enemies().iter().zip(enemy_states.iter_mut())
        {
            let brain = enemy.brain();
            let current = brain.position();
            if *alive
                && enemy.health().vitals().is_alive()
                && *position != current
                && *position == Vec2::new(current.x.floor() + 0.5, current.y.floor() + 0.5)
                && collision.can_occupy(current, brain.config().collision_radius)
            {
                *position = current;
            }
        }

        let relocated = player_position != self.runtime.player_controller().position();
        for (index, &profile) in enemy_profiles.iter().enumerate() {
            self.runtime.set_enemy_terror_vulnerable(
                index,
                terror_vulnerable_kind(enemy_visual_kinds[index]),
            );
            let (position, _, alive) = enemy_states[index];
            if alive {
                self.runtime
                    .reconfigure_campaign_enemy(
                        index,
                        position,
                        enemy_config_from_snapshot(profile, enemy_visual_kinds[index]),
                    )
                    .map_err(|error| error.to_string())?;
            }
        }
        self.runtime
            .sync_campaign_snapshot(player_position, player_hp, player_alive, enemy_states)
            .map_err(|error| error.to_string())?;
        for (index, &profile) in enemy_profiles.iter().enumerate() {
            self.runtime
                .set_campaign_enemy_ally(index, profile & CAMPAIGN_ALLY_PROFILE_FLAG != 0);
        }
        // Actual campaign corrections must not blend the pre-teleport camera
        // across geometry, even when the relocation is shorter than one tile.
        if relocated {
            let cell = player_position.y as usize * self.width + player_position.x as usize;
            self.runtime.reconcile_challenge_position(cell);
            if let Some(floor) = collision.floor_height_at(player_position) {
                self.runtime
                    .sync_player_floor_height(floor)
                    .map_err(|e| e.to_string())?;
            }
            self.previous_render_camera = None;
            self.frame_landing = None;
        }
        mem::swap(&mut self.enemy_visual_kinds, enemy_visual_kinds);
        mem::swap(&mut self.item_snapshots, item_snapshots);
        if let Some(field) = next_height_field {
            let mut rebuild = field != self.height_field;
            for (cell, (&old, &new)) in self.tile_types.iter().zip(tile_types.iter()).enumerate() {
                if old == new && self.solid[cell] == solid[cell] {
                    continue;
                }
                if old != new {
                    if !matches!(new, DOOR_TILE | OPEN_DOOR_TILE)
                        && self.fractured_doors.remove(&cell).is_some()
                    {
                        self.fracture_revision = self.fracture_revision.wrapping_add(1);
                        self.door_panel_revision = self.door_panel_revision.wrapping_add(1);
                    }
                    if new == OPEN_DOOR_TILE && old != DOOR_TILE {
                        self.door_progress[cell] = 1.0;
                    } else if new == DOOR_TILE {
                        self.door_progress[cell] = 0.0;
                    }
                }
                let door_state_only = matches!(old, DOOR_TILE | OPEN_DOOR_TILE)
                    && matches!(new, DOOR_TILE | OPEN_DOOR_TILE);
                rebuild |= !door_state_only;
            }
            self.height_field = field;
            mem::swap(&mut self.tile_types, tile_types);
            mem::swap(&mut self.solid, solid);
            if rebuild {
                self.rebuild_world_mesh()?;
            } else {
                self.refresh_door_panel_data();
            }
        } else {
            mem::swap(&mut self.tile_types, tile_types);
        }
        Ok(())
    }

    fn magic_bolt_reaches_player(&self, source: Vec2, target: Vec2) -> bool {
        magic_bolt_reaches_target(
            BallisticaSnapshot {
                width: self.width,
                height: self.height,
                passable: &self.ballistica_passable,
                avoid: &self.ballistica_avoid,
                solid: &self.ballistica_solid,
                characters: &self.ballistica_characters,
            },
            source,
            target,
        )
    }

    fn refresh_ballistica_characters(
        characters: &mut [bool],
        width: usize,
        height: usize,
        static_cells: &[usize],
        runtime: &FpsRuntime,
    ) {
        characters.fill(false);
        for &cell in static_cells {
            if let Some(occupied) = characters.get_mut(cell) {
                *occupied = true;
            }
        }
        let mut mark = |position: Vec2| {
            let x = position.x.floor() as usize;
            let y = position.y.floor() as usize;
            if x < width && y < height {
                characters[y * width + x] = true;
            }
        };
        for enemy in runtime.enemies() {
            if enemy.health().vitals().is_alive() {
                mark(enemy.brain().position());
            }
        }
        mark(runtime.player_controller().position());
    }

    fn enemy_senses<'a>(
        &mut self,
        scratch: &'a mut [FpsEnemySense; MAX_RENDERED_ENEMIES],
    ) -> Result<&'a [FpsEnemySense], String> {
        let player_position = self.runtime.player_controller().position();
        let raycaster = GridRaycaster::new(self.width, self.height, &self.solid)
            .map_err(|error| error.to_string())?;
        let enemies = self.runtime.enemies();
        let senses = scratch
            .get_mut(..enemies.len())
            .ok_or_else(|| "FPS enemy sense buffer exceeds the enemy limit".to_owned())?;

        // Only the first actual MAGIC_BOLT query needs to populate the map.
        // Never reuse occupancy from a previous tick, even after a gap in sight.
        let mut occupancy_ready = false;
        for (sense, enemy) in senses.iter_mut().zip(enemies) {
            let brain = enemy.brain();
            if brain.mode() == EnemyMode::Dead {
                *sense = FpsEnemySense {
                    enemy_id: enemy.id(),
                    ..FpsEnemySense::default()
                };
                continue;
            }
            let enemy_position = brain.position();
            let dx = enemy_position.x - player_position.x;
            let dy = enemy_position.y - player_position.y;
            let distance = dx.hypot(dy);
            let geometric_visibility = if distance <= f32::EPSILON || distance > ENEMY_SIGHT_RANGE {
                false
            } else {
                match raycaster.cast(
                    [player_position.x, player_position.y],
                    [dx, dy],
                    distance + ENEMY_RADIUS,
                ) {
                    Ok(wall) => wall.map_or(true, |hit| hit.distance + ENEMY_RADIUS >= distance),
                    // Airborne players can legitimately occupy a CHASM cell,
                    // which remains solid in the ground/AI collision mask.
                    // Treat a blocked ray origin as occluded for this tick,
                    // rather than aborting the entire JNI simulation step.
                    Err(RaycastError::OriginInsideSolid) => false,
                    Err(error) => return Err(error.to_string()),
                }
            };
            let config = brain.config();
            // MAGIC_BOLT is a discrete tile trace, not a continuous DDA ray.
            // Query it only for visible casters inside attack range; outside
            // that range they still see and pursue the player normally.
            let magic_bolt_path_clear = if geometric_visibility
                && config.attack_style == EnemyAttackStyle::MagicBolt
                && distance > config.melee_range
                && distance <= config.attack_range
            {
                if !occupancy_ready {
                    Self::refresh_ballistica_characters(
                        &mut self.ballistica_characters,
                        self.width,
                        self.height,
                        &self.static_occupied_cells,
                        &self.runtime,
                    );
                    occupancy_ready = true;
                }
                self.magic_bolt_reaches_player(enemy_position, player_position)
            } else {
                true
            };

            *sense = FpsEnemySense {
                enemy_id: enemy.id(),
                player_visible: geometric_visibility,
                magic_bolt_path_clear,
                noise: None,
            };
        }

        Ok(senses)
    }

    fn tavern_camera_roll(&self) -> f32 {
        f32::from(self.tavern_strength) * self.tavern_phase.sin() * 0.035 * self.tavern_roll_scale
    }

    fn bodycam_camera_pose(
        &self,
        ray: AimRay,
    ) -> Result<(CameraPose, f32, f32, CameraVec3), String> {
        let controller = self.runtime.player_controller();
        let velocity = controller.velocity();
        let yaw = controller.yaw_radians();
        let camera_right = Vec2::new(yaw.cos(), -yaw.sin());
        let lateral_speed = velocity.x * camera_right.x + velocity.y * camera_right.y;
        let movement_strength = (velocity.length() / 6.5).clamp(0.0, 1.0);
        let impact = self.camera_impact.clamp(0.0, 1.0);
        let camera_roll = (-lateral_speed * 0.010
            + self.camera_yaw_sway * 0.34
            + self.manual_lean * 0.13
            + impact * 0.034
            + self.tavern_camera_roll())
        .clamp(-0.17, 0.17);
        let camera_offset_x = self.viewmodel_bob_phase.sin() * movement_strength * 0.0032
            + self.camera_yaw_sway * 0.015
            + self.manual_lean * 0.026
            + impact * 0.0012;
        let camera_offset_y =
            (self.viewmodel_bob_phase * 2.0).sin().abs() * movement_strength * 0.0055
                - self.manual_lean.abs() * 0.0035
                + impact * 0.006;

        let camera_yaw = ray.direction.x.atan2(ray.direction.y);
        let camera_pitch = (ray.direction.z.clamp(-1.0, 1.0).asin()
            - 0.64 * controller.chasm_progress())
        .clamp(-1.48, 1.48);
        let camera = CameraPose::new(
            CameraVec3::new(ray.origin.x, ray.origin.y, ray.origin.z + camera_offset_y),
            camera_yaw,
            camera_pitch,
            1.52,
        )
        .map_err(|error| error.to_string())?;

        // Mirror FpsGpuRenderer.updateCamera(): its camera is rolled around
        // the current forward axis, then translated along the rolled right axis.
        let basis = camera.basis();
        let (sin_roll, cos_roll) = camera_roll.sin_cos();
        let forward = basis.forward;
        let cross_forward_up = CameraVec3::new(
            forward.y * basis.up.z - forward.z * basis.up.y,
            forward.z * basis.up.x - forward.x * basis.up.z,
            forward.x * basis.up.y - forward.y * basis.up.x,
        );
        let rolled_up = CameraVec3::new(
            basis.up.x * cos_roll + cross_forward_up.x * sin_roll,
            basis.up.y * cos_roll + cross_forward_up.y * sin_roll,
            basis.up.z * cos_roll + cross_forward_up.z * sin_roll,
        );
        let right = CameraVec3::new(
            forward.y * rolled_up.z - forward.z * rolled_up.y,
            forward.z * rolled_up.x - forward.x * rolled_up.z,
            forward.x * rolled_up.y - forward.y * rolled_up.x,
        );
        let right_length = (right.x * right.x + right.y * right.y + right.z * right.z).sqrt();
        if !right_length.is_finite() || right_length <= f32::EPSILON {
            return Err("bodycam camera right axis is invalid".to_owned());
        }
        let camera_origin = CameraVec3::new(
            camera.position.x + right.x / right_length * camera_offset_x,
            camera.position.y + right.y / right_length * camera_offset_x,
            camera.position.z + right.z / right_length * camera_offset_x,
        );
        Ok((camera, camera_roll, camera_offset_x, camera_origin))
    }

    // Both interpolated render pose and the foreground sockets share this
    // motion. The gameplay aim ray and player camera remain unchanged.
    fn presentation_lag(&self) -> ViewmodelLagOffsets {
        let mut lag = if self.avatar == ViewmodelAvatar::BlackWolfDzek {
            self.dzek_motion.offsets()
        } else {
            self.viewmodel_lag.offsets()
        };
        let [guard, response] = self.runtime.parry_motion();
        let strike = response.max(0.);
        let miss = (-response).max(0.);
        lag.roll += 0.61 * guard - 0.28 * strike - 0.15 * miss;
        lag.yaw += 0.26 * guard - 0.18 * strike;
        lag.pitch += 0.12 * guard + 0.07 * strike - 0.09 * miss;
        lag.lateral -= 0.22 * guard + 0.16 * strike;
        lag.vertical += 0.14 * guard + 0.075 * strike - 0.065 * miss;
        lag
    }

    fn muzzle_position_for_aim(&self, ray: AimRay) -> Result<Vec3, String> {
        let (camera, camera_roll, camera_offset_x, camera_origin) =
            self.bodycam_camera_pose(ray)?;
        let weapon = self.runtime.weapon();
        let camera_pitch = ray.direction.z.clamp(-1.0, 1.0).asin();
        let pose = ViewmodelPose {
            avatar: self.avatar,
            sight: self.sight,
            idle_seconds: self.jack_idle_seconds,
            shot_elapsed: weapon.cycle_elapsed(),
            recoil: weapon.viewmodel_kick(),
            bob_phase: self.viewmodel_bob_phase,
            camera_pitch,
            camera_yaw_sway: self.camera_yaw_sway,
            reload_progress: self.last_reload_progress,
            bolt_cycle: (self.bolt_cycle_remaining / BOLT_CYCLE_SECONDS).clamp(0.0, 1.0),
            muzzle_flash: (self.muzzle_flash_remaining / MUZZLE_FLASH_SECONDS).clamp(0.0, 1.0),
        };
        let transform = bodycam_viewmodel_transform_for(
            camera,
            camera_roll,
            camera_offset_x,
            self.active_weapon,
            pose,
            self.presentation_lag(),
        )
        .map_err(|error| error.to_string())?;

        // The first-person weapon mesh is a foreground viewmodel, not a
        // physical world-sized rifle. Its authored muzzle socket can sit several
        // world units in front of a nearby enemy. Reproject that visible muzzle
        // pixel onto a near camera plane while preserving its exact screen ray.
        project_muzzle_to_near_camera_plane(
            camera_origin,
            transform.muzzle_position,
            SHOT_TRACER_MUZZLE_VIEW_DEPTH,
        )
    }

    fn render_camera_state(&self) -> Result<RenderCameraState, String> {
        let ray = self
            .runtime
            .player_controller()
            .aim_ray()
            .map_err(|error| error.to_string())?;
        let (mut pose, mut roll_radians, mut offset_x, _) = self.bodycam_camera_pose(ray)?;
        if let Some((shot, weight)) = self.moon_camera(pose) {
            pose = shot;
            roll_radians *= 1. - weight;
            offset_x *= 1. - weight;
        }
        if let Some(ride) = &self.ride {
            let [dx, dy, dz] = ride.offset();
            pose.position.x += dx;
            pose.position.y += dy;
            pose.position.z += dz;
        }
        Ok(RenderCameraState {
            pose,
            roll_radians,
            offset_x,
            bob_phase: self.viewmodel_bob_phase,
            camera_yaw_sway: self.camera_yaw_sway,
            viewmodel_lag: self.presentation_lag(),
        })
    }

    #[cfg(test)]
    fn step(
        &mut self,
        frame_seconds: f64,
        controls: FrameControls,
        reload_pressed: bool,
        flashlight_toggle_pressed: bool,
    ) -> Result<(), String> {
        self.step_with_defense(
            frame_seconds,
            controls,
            reload_pressed,
            flashlight_toggle_pressed,
            0,
            FpsHitModifiers {
                player_defense_skill: 5,
                player_defense_roll_multiplier: 1.0,
                enemy_attack_roll_multipliers: &[],
            },
        )
    }

    fn step_with_defense(
        &mut self,
        frame_seconds: f64,
        controls: FrameControls,
        reload_pressed: bool,
        flashlight_toggle_pressed: bool,
        vertical_input: i32,
        hit_modifiers: FpsHitModifiers<'_>,
    ) -> Result<(), String> {
        if !frame_seconds.is_finite() || frame_seconds < 0.0 {
            return Err("frame delta must be finite and non-negative".to_owned());
        }
        if hit_modifiers.player_defense_skill < 0 {
            return Err("player defense skill must be non-negative".to_owned());
        }
        if !hit_modifiers.player_defense_roll_multiplier.is_finite()
            || hit_modifiers.player_defense_roll_multiplier <= 0.0
        {
            return Err("player defense roll multiplier must be finite and positive".to_owned());
        }

        // The controller already gates movement, combat and reload. Mask
        // host-side actions before they can bypass that fixed-step sleep gate.
        let asleep = self.runtime.incapacitated() || self.runtime.red_moon_cinematic();
        let vertical_input = if asleep {
            vertical_input & 2
        } else {
            vertical_input
        };
        let reload_pressed = reload_pressed && !asleep;
        let flashlight_toggle_pressed = flashlight_toggle_pressed && !asleep;
        let controls = if asleep {
            self.pending_jump = false;
            self.pending_reload = false;
            self.pending_shelf = None;
            self.pending_look_x = 0.0;
            self.pending_look_y = 0.0;
            self.manual_lean_target = 0.0;
            FrameControls {
                move_forward: 0.0,
                move_right: 0.0,
                look_x: 0.0,
                look_y: 0.0,
                sprint: false,
                trigger_held: false,
            }
        } else {
            controls
        };
        let fall_allowed =
            vertical_input & 2 != 0 && (1..26).contains(&self.depth) && self.branch == 0;
        if self.runtime.player_controller().completed_chasm().is_some() {
            self.last_step_count = 0.0;
            self.dropped_seconds = 0.0;
            self.frame_event_flags = 0;
            self.extra_audio_flags = 0;
            self.frame_landing = None;
            return Ok(());
        }
        if vertical_input & 8 != 0 && !self.throw_busy() {
            if let Some(ride) = &mut self.ride {
                ride.descend();
            } else if self.lift_action() == 1 {
                let p = self.runtime.player_controller().position();
                self.runtime
                    .hold_ground_anchor()
                    .map_err(|e| e.to_string())?;
                self.ride = dungeon_core::lift_lab::RoofRide::board(p.x, p.y);
            }
        }
        let blade = self.active_weapon.blade();
        if (self.live || blade) && vertical_input & 4 != 0 && self.ride.is_none() {
            self.runtime.press_parry();
        }
        self.pending_jump |= vertical_input & 1 != 0;
        self.pending_reload |= reload_pressed;
        if flashlight_toggle_pressed {
            self.flashlight_enabled = !self.flashlight_enabled;
        }
        let advance = self
            .clock
            .advance(frame_seconds)
            .map_err(|error| error.to_string())?;
        self.interpolation_alpha = advance.interpolation_alpha;
        self.dropped_seconds = advance.dropped_seconds as f32;
        self.last_step_count = advance.fixed_steps as f32;
        let hit = vertical_input & 16 != 0;
        if hit && !self.grocery_pressed {
            self.pending_shelf = self.grocery_target();
        }
        self.grocery_pressed = hit;
        let accumulated_look_x = self.pending_look_x + controls.look_x;
        let accumulated_look_y = self.pending_look_y + controls.look_y;

        // Flags represent events emitted by this render frame, not state that
        // can be replayed when the next frame performs no fixed tick.
        self.frame_event_flags = 0;
        self.extra_audio_flags = 0;
        self.frame_landing = None;
        if advance.fixed_steps == 0 {
            self.pending_look_x = accumulated_look_x;
            self.pending_look_y = accumulated_look_y;
            return Ok(());
        }

        let precision = 1. - 0.28 * self.sight;
        let look_x_per_step = precision * accumulated_look_x / advance.fixed_steps as f32;
        let look_y_per_step = precision * accumulated_look_y / advance.fixed_steps as f32;
        self.pending_look_x = 0.0;
        self.pending_look_y = 0.0;

        let jack = self.active_weapon == ViewmodelKind::JackTheRipper;
        if self.pending_reload {
            // Rust accepts or rejects reloads; these flags are presentation events only.
            if blade {
                if self.ride.is_none() {
                    self.runtime.press_heavy_strike();
                }
            } else if self.runtime.start_reload().is_ok() {
                // Jack's insert cue follows the actual transfer, including interrupted reloads.
                if !jack {
                    self.frame_event_flags |= EVENT_RELOAD_STARTED;
                    self.extra_audio_flags |= weapon_reload_flag(self.active_weapon);
                }
                self.last_reload_progress = 0.0;
            }
            self.pending_reload = false;
        }

        let fixed_delta = self.clock.step_seconds() as f32;
        // Bounded by the validated session enemy limit; no heap allocation
        // for perception results, even on frames with multiple fixed ticks.
        let mut sense_scratch = [FpsEnemySense::default(); MAX_RENDERED_ENEMIES];

        for tick in 0..advance.fixed_steps {
            if self.moon_court && self.judgment.advance(fixed_delta) {
                // Consume wall-clock ticks without accumulating simulation debt.
                self.last_step_count -= 1.;
                self.previous_render_camera = None;
                self.pending_look_x += look_x_per_step;
                self.pending_look_y += look_y_per_step;
                continue;
            }
            self.town_arcade.tick();
            self.advance_throw()?;
            let asleep = self.runtime.incapacitated();
            if asleep {
                self.pending_shelf = None;
            }
            if self.grocery.is_some() || self.pending_shelf.is_some() {
                self.step_grocery();
            }
            let controller = self.runtime.player_controller();
            let was_grounded = controller.grounded();
            let riding = self.ride.is_some();
            let trigger_held = !riding
                && !self.darts.equipped()
                && controls.trigger_held
                && !controller.falling_into_chasm()
                && !self.runtime.hands_busy();
            let jump_pressed = mem::take(&mut self.pending_jump)
                && self.runtime.player_health().vitals().is_alive()
                && !asleep;
            // Capture the pose before this tick; after catch-up, this is the
            // immediate previous fixed state for the presentation interpolation.
            self.previous_render_camera = Some(self.render_camera_state()?);
            if let Some(ride) = &mut self.ride {
                let (s, c) = controller.yaw_radians().sin_cos();
                let axis = if asleep {
                    [0.0; 2]
                } else {
                    [
                        s * controls.move_forward + c * controls.move_right,
                        c * controls.move_forward - s * controls.move_right,
                    ]
                };
                let in_transit = ride.action() == 2;
                let landed = ride.tick(axis, jump_pressed);
                if landed || (in_transit && ride.action() == 3) {
                    self.frame_event_flags |= EVENT_LIFT_ARRIVE;
                }
                if landed {
                    self.ride = None;
                }
            }
            if !asleep {
                self.open_nearby_doors()?;
            }
            // The camera impact follows simulation time, not render-frame time,
            // so high and low frame rates produce the same recovery curve.
            self.camera_impact *= (-14.0 * fixed_delta).exp();
            self.bolt_cycle_remaining = (self.bolt_cycle_remaining - fixed_delta).max(0.0);
            self.muzzle_flash_remaining = (self.muzzle_flash_remaining - fixed_delta).max(0.0);
            self.tracer_remaining = (self.tracer_remaining - fixed_delta).max(0.0);
            if self.tracer_remaining > 0.0 {
                let progress =
                    1.0 - (self.tracer_remaining / TRACER_LIFETIME_SECONDS).clamp(0.0, 1.0);
                self.tracer_head = Vec3::new(
                    self.tracer_start.x + (self.tracer_end.x - self.tracer_start.x) * progress,
                    self.tracer_start.y + (self.tracer_end.y - self.tracer_start.y) * progress,
                    self.tracer_start.z + (self.tracer_end.z - self.tracer_start.z) * progress,
                );
            }
            self.impact_remaining = (self.impact_remaining - fixed_delta).max(0.0);
            self.pellet_impact_remaining = (self.pellet_impact_remaining - fixed_delta).max(0.0);
            self.advance_opening_panels(fixed_delta);
            self.fracture_debris.tick(|x, y, source| {
                if !(0.0..self.width as f32).contains(&x) || !(0.0..self.height as f32).contains(&y)
                {
                    return None;
                }
                let cell = y.floor() as usize * self.width + x.floor() as usize;
                if self.solid[cell]
                    && !(cell == source
                        && matches!(self.tile_types[cell], DOOR_TILE | OPEN_DOOR_TILE))
                {
                    return None;
                }
                self.height_field.floor_at(x, y).map(|sample| sample.height)
            });

            let aiming = vertical_input & SIGHT_INPUT != 0
                && self.active_weapon == ViewmodelKind::Ak102
                && !controls.sprint
                && !self.runtime.weapon().is_reloading()
                && !self.runtime.hands_busy()
                && !self.throw_busy()
                && !self.darts.equipped()
                && self.ride.is_none()
                && self.runtime.player_health().vitals().is_alive();
            // One input bit in the existing V2 packet. Sight motion is a matrix
            // change only; it never forces a vertex upload on a look frame.
            self.sight = (self.sight + fixed_delta * if aiming { 5. } else { -7.5 }).clamp(0., 1.);
            let desired_camera_sway =
                (-look_x_per_step * LOOK_SENSITIVITY_RADIANS_PER_PIXEL * 0.36).clamp(-0.075, 0.075);
            let sway_response = 1.0 - (-18.0 * fixed_delta).exp();
            self.camera_yaw_sway += (desired_camera_sway - self.camera_yaw_sway) * sway_response;
            // Body lean is a camera-space spring. It never changes collision,
            // player position or the authoritative aim ray.
            let lean_response = 1.0 - (-13.5 * fixed_delta).exp();
            self.manual_lean += (self.manual_lean_target - self.manual_lean) * lean_response;

            let senses = self.enemy_senses(&mut sense_scratch)?;
            // Build collision after the mutable perception update so the same
            // post-door state drives both caster Ballistica and player movement.
            let collision = GridCollision::with_height_field(
                self.width,
                self.height,
                &self.solid,
                &self.height_field,
            )
            .map_err(|error| error.to_string())?;
            let collision = collision
                .with_teleport_policy(
                    &self.ballistica_passable,
                    &self.ballistica_avoid,
                    &self.tile_types,
                    &self.static_occupied_cells,
                )
                .map_err(|error| error.to_string())?;
            let collision = if fall_allowed || !was_grounded {
                collision.with_chasm_tiles(&self.tile_types)
            } else {
                collision
            };
            let old_phase = self.tavern_phase;
            let strength = f32::from(self.tavern_strength);
            self.tavern_phase = (old_phase + fixed_delta * 2.4) % std::f32::consts::TAU;
            let drift_x = strength * 8.0 * (self.tavern_phase.sin() - old_phase.sin());
            let drift_y =
                strength * 4.0 * ((self.tavern_phase * 2.0).sin() - (old_phase * 2.0).sin());
            let step_controls = ControlInput {
                move_forward: if riding { 0. } else { controls.move_forward },
                move_right: if riding { 0. } else { controls.move_right },
                sprint: controls.sprint,
                look_delta_x: look_x_per_step + drift_x,
                look_delta_y: look_y_per_step + drift_y,
                jump_pressed: jump_pressed && !riding,
            };
            // No shot can be emitted without held input. During ordinary
            // movement, skip the duplicate controller preview and world ray
            // queries; the runtime still updates movement and weapon timers.
            let (aim_ray_override, wall_distance, muzzle_position) = if trigger_held && !blade {
                // Preview the exact controller state that FpsRuntime will apply
                // inside step(), including this frame's look, movement and stair
                // elevation. Hitscan occlusion must use the same ray as damage.
                let mut shot_ray = self
                    .runtime
                    .preview_potion_aim_ray(fixed_delta, step_controls, collision)
                    .map_err(|error| error.to_string())?;
                let muzzle_position = self.muzzle_position_for_aim(shot_ray)?;
                // Aim and wall occlusion use the exact rendered bodycam camera
                // position, including lean/sway; muzzle projection is tracer-only.
                let (_, _, _, camera_origin) = self.bodycam_camera_pose(shot_ray)?;
                shot_ray.origin = Vec3::new(camera_origin.x, camera_origin.y, camera_origin.z);
                let wall_distance = world_surface_distance_with_fractures(
                    &self.height_field,
                    self.width,
                    self.height,
                    &self.solid,
                    &self.tile_types,
                    shot_ray,
                    MAX_RAY_DISTANCE,
                    Some(&FractureRayContext {
                        panels: &self.world_mesh.door_panels,
                        progress: &self.door_progress,
                        damaged: &self.fractured_doors,
                        wood_scope: self.wood_scope(),
                    }),
                )?;
                (Some(shot_ray), wall_distance, Some(muzzle_position))
            } else {
                (None, None, None)
            };
            let previous_cycle = if jack {
                self.runtime.weapon().cycle_elapsed()
            } else {
                None
            };
            let previous_moon_action = self
                .runtime
                .red_moon_boss()
                .map(|b| (b.action, b.progress(), b.weapon_stage_progress()));
            let wood_scope = self.wood_scope();
            let frame = self
                .runtime
                .step_with_pellet_query(
                    FpsStepInput {
                        delta_seconds: fixed_delta,
                        controls: step_controls,
                        weapon: WeaponInput { trigger_held },
                        aim_ray_override,
                        wall_distance,
                        muzzle_position,
                        enemy_senses: senses,
                        player_defense_skill: hit_modifiers.player_defense_skill,
                        player_defense_roll_multiplier: hit_modifiers
                            .player_defense_roll_multiplier,
                        enemy_attack_roll_multipliers: hit_modifiers.enemy_attack_roll_multipliers,
                    },
                    collision,
                    &mut self.step_buffers,
                    |ray| {
                        // This runs only on a firing tick. The centre ray cannot
                        // describe partial cover or a volley crossing a stair edge.
                        world_surface_distance_with_fractures(
                            &self.height_field,
                            self.width,
                            self.height,
                            &self.solid,
                            &self.tile_types,
                            ray,
                            MAX_RAY_DISTANCE,
                            Some(&FractureRayContext {
                                panels: &self.world_mesh.door_panels,
                                progress: &self.door_progress,
                                damaged: &self.fractured_doors,
                                wood_scope,
                            }),
                        )
                        .map_err(|_| HitscanError::InvalidOcclusionDistance)
                    },
                )
                .map_err(|error| error.to_string())?;
            self.advance_darts(fixed_delta);
            if self.live && self.depth == 0 && frame.weapon.shot.is_some() {
                // Keep the shop's one hit per shot rule. Only a real contact
                // can dent a shelf, including when a different pellet hit a mob.
                let shelf = if jack {
                    let origin = frame.aim_ray.origin;
                    frame
                        .pellet_traces
                        .iter()
                        .filter(|t| t.impact)
                        .find_map(|t| {
                            let delta = Vec3::new(
                                t.end.x - origin.x,
                                t.end.y - origin.y,
                                t.end.z - origin.z,
                            );
                            let ray = AimRay {
                                origin,
                                direction: delta.normalized().ok()?,
                            };
                            self.shelf_contact(ray, delta.length())
                        })
                } else if frame.shot.is_none() && frame.tracer.is_some_and(|t| t.impact) {
                    aim_ray_override
                        .zip(wall_distance)
                        .and_then(|(ray, distance)| self.shelf_contact(ray, distance))
                } else {
                    None
                };
                if let Some(cell) = shelf {
                    self.damage_shelf(cell);
                }
            }
            if ((self.fracture_enabled && self.supports_door_fracture())
                || self.wood_scope().is_some())
                && frame.weapon.shot.is_some()
            {
                // Use the actual world contact, not the muzzle tracer origin.
                // A volley uses one confirmed panel contact for this first slice.
                let contact = if jack {
                    let origin = frame.aim_ray.origin;
                    frame
                        .pellet_traces
                        .iter()
                        .filter(|t| t.impact)
                        .find_map(|t| {
                            let delta = Vec3::new(
                                t.end.x - origin.x,
                                t.end.y - origin.y,
                                t.end.z - origin.z,
                            );
                            let ray = AimRay {
                                origin,
                                direction: delta.normalized().ok()?,
                            };
                            let distance = world_surface_distance_with_fractures(
                                &self.height_field,
                                self.width,
                                self.height,
                                &self.solid,
                                &self.tile_types,
                                ray,
                                MAX_RAY_DISTANCE,
                                Some(&FractureRayContext {
                                    panels: &self.world_mesh.door_panels,
                                    progress: &self.door_progress,
                                    damaged: &self.fractured_doors,
                                    wood_scope: self.wood_scope(),
                                }),
                            )
                            .ok()??;
                            if (distance - delta.length()).abs() > 0.01 {
                                return None;
                            }
                            let p = distance + 0.0001;
                            let x = (origin.x + p * ray.direction.x).floor();
                            let y = (origin.y + p * ray.direction.y).floor();
                            if !(0.0..self.width as f32).contains(&x)
                                || !(0.0..self.height as f32).contains(&y)
                            {
                                return None;
                            }
                            let cell = y as usize * self.width + x as usize;
                            if self.tile_types[cell] != DOOR_TILE
                                && self.wooden_contact(ray, distance).is_none()
                            {
                                return None;
                            }
                            Some((ray, distance))
                        })
                } else if frame.shot.is_none() && frame.tracer.is_some_and(|t| t.impact) {
                    aim_ray_override.zip(wall_distance)
                } else {
                    None
                };
                if let Some((ray, distance)) = contact {
                    if !self.break_wood_at_contact(ray, distance)? {
                        self.damage_door_at_contact(ray, distance);
                    }
                }
            }
            if blade {
                if self.runtime.parry_event().is_some() {
                    self.extra_audio_flags |= BLADE_COUNTER;
                }
                if let Some(event) = self.runtime.blade_event() {
                    if event == BladeEvent::Slam {
                        self.blade_surface_impact(frame.aim_ray)?;
                    }
                    self.extra_audio_flags |= match event {
                        BladeEvent::Raise => BladeSound::Raise,
                        BladeEvent::Sweep => BladeSound::Sweep,
                        BladeEvent::Heavy => BladeSound::Heavy,
                        BladeEvent::Fast => BladeSound::Fast,
                        BladeEvent::Clang => BladeSound::Clang,
                        BladeEvent::Hit => BladeSound::Hit,
                        BladeEvent::Slam => BladeSound::Slam,
                    } as u32;
                    if matches!(event, BladeEvent::Hit | BladeEvent::Slam) {
                        self.camera_impact = self.camera_impact.max(0.28);
                    }
                }
            }
            self.frame_event_flags |= match self.runtime.parry_event() {
                Some(ParryEvent::Guard) => EVENT_PARRY,
                Some(ParryEvent::Counter { perfect: true }) => {
                    EVENT_COUNTER | EVENT_PERFECT_COUNTER
                }
                Some(ParryEvent::Counter { perfect: false }) => EVENT_COUNTER,
                None => 0,
            };
            if let Some(boss) = self.runtime.red_moon_boss() {
                if let Some((key, count)) = previous_moon_action
                    .and_then(|(action, progress, _)| boss.judgment((action, progress)))
                {
                    self.judgment.strike(
                        dungeon_render::moon_avatar::CombatPose {
                            position: [boss.pos.x, boss.pos.y, 0.],
                            yaw: boss.yaw,
                            action: boss.action,
                            time: boss.time(),
                            progress: key,
                            phase: boss.phase(),
                            stage_progress: key,
                        },
                        count,
                    );
                    self.previous_render_camera = None;
                }
                if let Some((action, prior, old)) = previous_moon_action {
                    if action == boss.action
                        && matches!(action, 2..=4 | 30 | 31 | 57)
                        && self.extra_audio_flags & dungeon_audio::live::BOSS_MASK == 0
                    {
                        let steps = if matches!(action, 31 | 57) { 6. } else { 2. };
                        let (a, b) = if matches!(action, 31 | 57) {
                            (old, boss.weapon_stage_progress())
                        } else {
                            (prior, boss.progress())
                        };
                        if (steps * a).floor() < (steps * b).floor() && (steps == 2. || b < 0.44) {
                            self.extra_audio_flags = dungeon_audio::live::court_event(
                                self.extra_audio_flags,
                                dungeon_audio::live::STONE_STEP,
                            );
                        }
                    }
                    if action == boss.action && matches!(action, 31 | 57 | 58) {
                        self.extra_audio_flags = moon::handoff_audio(
                            self.extra_audio_flags,
                            action,
                            old,
                            boss.weapon_stage_progress(),
                        );
                    }
                }
                if Some(boss.action) != previous_moon_action.map(|v| v.0) {
                    self.extra_audio_flags = if matches!(boss.action, 31 | 57) {
                        dungeon_audio::live::bell_event(self.extra_audio_flags, boss.action == 57)
                    } else {
                        moon::action_audio(self.extra_audio_flags, boss.phase(), boss.action)
                    };
                }
            }
            self.update_enemy_animations(&frame, fixed_delta);
            if frame.weapon.jammed {
                self.frame_event_flags |= EVENT_WEAPON_JAMMED;
            }
            if jack {
                // Cross the authored Fire -> Pump boundary once, including on
                // catch-up frames. An unequipped slot keeps its own cooldown.
                let cycle = self.runtime.weapon().cycle_elapsed();
                if cycle.is_some() {
                    self.jack_idle_seconds = 0.0;
                } else {
                    self.jack_idle_seconds = (self.jack_idle_seconds + fixed_delta) % 2.0;
                }
                if previous_cycle.is_some_and(|t| t < 0.4) && cycle.is_some_and(|t| t >= 0.4) {
                    self.frame_event_flags |= EVENT_BOLT_RELEASED;
                    self.extra_audio_flags |= JACK_AUDIO;
                }
            }
            if let Some(shot) = frame.weapon.shot {
                self.frame_event_flags |= match self.active_weapon {
                    ViewmodelKind::Saiga12 => EVENT_SAIGA_SHOT,
                    ViewmodelKind::Mk14 => EVENT_MK14_SHOT,
                    ViewmodelKind::Ak102 => EVENT_SHOT | EVENT_AK_GAME_REPORT,
                    _ => EVENT_SHOT,
                };
                self.extra_audio_flags |= match self.active_weapon {
                    ViewmodelKind::JackTheRipper => JACK_AUDIO,
                    ViewmodelKind::Makarov => PISTOL_PM_SHOT,
                    ViewmodelKind::DesertEagle if shot.magazine_after == 0 => PISTOL_DE_LAST,
                    ViewmodelKind::DesertEagle => PISTOL_DE_SHOT,
                    _ => 0,
                };
                if self.active_weapon == ViewmodelKind::DesertEagle
                    && frame.tracer.is_some_and(|trace| trace.impact)
                {
                    self.extra_audio_flags |= PISTOL_DE_IMPACT;
                }
                // Jack's shell is part of the GLB clip. Never spawn a second one.
                if !jack {
                    self.casing_events
                        .push(if self.active_weapon == ViewmodelKind::Saiga12 {
                            (0.205, EVENT_SHOTGUN_HULL)
                        } else {
                            (0.155, EVENT_RIFLE_CASING)
                        });
                }
                self.camera_impact = 1.0;
                if self.avatar == ViewmodelAvatar::BlackWolfDzek {
                    self.dzek_motion.shot(self.active_weapon);
                }
                let handling = self.runtime.field_tree.recoil()
                    * self.operator.map_or(1., |op| {
                        op.kick(
                            self.active_weapon,
                            self.runtime.player_controller().velocity().length(),
                        )
                    });
                self.camera_yaw_sway = (self.camera_yaw_sway
                    + shot.camera_yaw_kick * 1.8 * handling)
                    .clamp(-0.085, 0.085);
                let recoil_multiplier = handling * (1.0 + f32::from(self.tavern_strength) * 0.15);
                self.runtime
                    .apply_camera_recoil(
                        shot.camera_pitch_kick * recoil_multiplier,
                        shot.camera_yaw_kick * recoil_multiplier,
                    )
                    .map_err(|error| error.to_string())?;
                self.bolt_cycle_remaining = BOLT_CYCLE_SECONDS;
                self.muzzle_flash_remaining = MUZZLE_FLASH_SECONDS;
            }

            let controller = self.runtime.player_controller();
            if frame.player_teleported {
                self.previous_render_camera = None;
                self.dzek_motion = DzekMotion::default();
                self.frame_landing = Some(controller.position());
            } else if !was_grounded && controller.grounded() {
                self.frame_landing = Some(controller.position());
                self.camera_impact = self.camera_impact.max(0.35);
            }
            if controller.completed_chasm().is_some() {
                self.publish_frame(frame);
                self.last_step_count = (tick + 1) as f32;
                break;
            }
            if self.avatar == ViewmodelAvatar::BlackWolfDzek {
                let movement = if controller.grounded() {
                    (controller.velocity().length() / 6.5).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                self.dzek_motion
                    .advance(
                        controller.yaw_radians(),
                        controller.pitch_radians(),
                        fixed_delta,
                        movement,
                        controls.sprint,
                    )
                    .map_err(|error| error.to_string())?;
            } else {
                self.viewmodel_lag
                    .advance(
                        controller.yaw_radians(),
                        controller.pitch_radians(),
                        fixed_delta,
                    )
                    .map_err(|error| error.to_string())?;
            }

            // Hitscan and damage are complete on this fixed step. Only the
            // visual tracer head moves from the viewmodel muzzle socket to the
            // fixed hit/world endpoint; hostile projectile entities stay separate.
            if jack && frame.weapon.shot.is_some() {
                // A central tracer suggests a single projectile. Show the
                // resolved marks instead, excluding rays that reached max range.
                self.tracer_remaining = 0.0;
                self.tracer_speed = 0.0;
                self.pellet_impacts.clear();
                self.pellet_impacts.extend(
                    frame
                        .pellet_traces
                        .iter()
                        .filter(|t| t.impact)
                        .take(MAX_PELLET_IMPACTS)
                        .map(|t| t.end),
                );
                self.pellet_impact_remaining = PELLET_FX_LIFETIME_SECONDS;
            } else if let Some(trace) = frame.tracer {
                let dx = trace.end.x - trace.muzzle.x;
                let dy = trace.end.y - trace.muzzle.y;
                let dz = trace.end.z - trace.muzzle.z;
                let length_squared = dx * dx + dy * dy + dz * dz;
                if length_squared.is_finite() && length_squared > 0.000001 {
                    let length = length_squared.sqrt();
                    let inverse_length = length.recip();
                    self.tracer_start = trace.muzzle;
                    self.tracer_head = trace.muzzle;
                    self.tracer_end = trace.end;
                    self.tracer_direction = Vec3::new(
                        dx * inverse_length,
                        dy * inverse_length,
                        dz * inverse_length,
                    );
                    self.tracer_speed = length / TRACER_LIFETIME_SECONDS;
                    self.tracer_remaining = TRACER_LIFETIME_SECONDS;
                } else {
                    self.tracer_remaining = 0.0;
                    self.tracer_speed = 0.0;
                }
                if trace.impact {
                    self.impact_position = trace.end;
                    self.impact_remaining = IMPACT_FX_LIFETIME_SECONDS;
                }
            }

            // Preserve impact feedback from simulated hostile projectiles.
            if let Some(impact) = frame.projectile_impacts.first() {
                self.impact_position = impact.position;
                self.impact_remaining = IMPACT_FX_LIFETIME_SECONDS;
            }
            if jack && frame.weapon.reloaded_rounds > 0 {
                self.frame_event_flags |= EVENT_MAGAZINE_INSERTED;
                self.extra_audio_flags |= JACK_AUDIO;
            } else if !jack
                && self.last_reload_progress < MAGAZINE_INSERT_PROGRESS
                && frame.weapon.reload_progress >= MAGAZINE_INSERT_PROGRESS
            {
                self.frame_event_flags |= EVENT_MAGAZINE_INSERTED;
                self.extra_audio_flags |= weapon_reload_flag(self.active_weapon);
            }
            if !jack && frame.weapon.reload_finished {
                self.frame_event_flags |= EVENT_BOLT_RELEASED;
                self.extra_audio_flags |= weapon_reload_flag(self.active_weapon);
                if self.active_weapon == ViewmodelKind::Mk14 {
                    self.frame_event_flags |= EVENT_MK14_RELOAD_END;
                }
            }
            self.last_reload_progress = frame.weapon.reload_progress;
            if controller.grounded() && !self.exit_triggered {
                if let Some(exit_cell) = self.exit_cell {
                    let exit_x = (exit_cell % self.width) as f32 + 0.5;
                    let exit_y = (exit_cell / self.width) as f32 + 0.5;
                    let player = self.runtime.player_controller().position();
                    if (player.x - exit_x).hypot(player.y - exit_y) <= EXIT_EVENT_RADIUS {
                        self.frame_event_flags |= EVENT_EXIT_REACHED;
                        self.exit_triggered = true;
                    }
                }
            }
            self.publish_frame(frame);

            // Advance the weapon bob only from post-collision velocity. Pushing into
            // a wall must not animate footsteps when the player is not moving.
            let movement_intensity = if controller.grounded() {
                (controller.velocity().length() / 6.5).clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.viewmodel_bob_phase = (self.viewmodel_bob_phase
                + fixed_delta * movement_intensity * 8.2)
                .rem_euclid(core::f32::consts::TAU);

            // Delay shell/hull audio until the casing has left the receiver.
            let mut casing_index = 0;
            while casing_index < self.casing_events.len() {
                self.casing_events[casing_index].0 -= fixed_delta;
                if self.casing_events[casing_index].0 <= 0.0 {
                    let (_, event_flag) = self.casing_events.remove(casing_index);
                    self.frame_event_flags |= event_flag;
                    self.spawn_shell_casing(event_flag);
                } else {
                    casing_index += 1;
                }
            }

            self.advance_shell_casings(fixed_delta);

            // Cadence follows actual post-collision movement, so pushing into a
            // wall does not produce phantom footsteps. Sprinting shortens the gait.
            if movement_intensity > 0.10 {
                self.footstep_remaining -= fixed_delta;
                if self.footstep_remaining <= 0.0 {
                    self.frame_event_flags |= EVENT_FOOTSTEP;
                    let stride = self.operator.map_or(1., |op| {
                        use dungeon_render::operator::Species::*;
                        match op.species {
                            Bear => 1.12,
                            Fox => 0.91,
                            Lynx => 0.96,
                            Owl => 1.05,
                            Panther => 0.94,
                            Arctic => 1.03,
                            Wolf => 1.,
                        }
                    });
                    self.footstep_remaining = stride * if controls.sprint { 0.34 } else { 0.49 };
                }
            } else {
                self.footstep_remaining = self.footstep_remaining.clamp(0.08, 0.14);
            }
        }

        Ok(())
    }

    fn publish_frame(&mut self, frame: dungeon_fps::FpsRuntimeFrame) {
        if let Some(previous) = self.last_frame.replace(frame) {
            self.step_buffers.recycle(previous);
        }
    }

    fn update_enemy_animations(&mut self, frame: &dungeon_fps::FpsRuntimeFrame, dt: f32) {
        for (index, enemy) in frame.enemies.iter().enumerate() {
            if self.enemy_visual_kinds.get(index).copied().unwrap_or(0) == 0
                || index >= self.enemy_animations.len()
                || index >= self.enemy_animation_elapsed.len()
            {
                continue;
            }
            let current = self.enemy_animations[index];
            let animation = match enemy.brain.mode {
                EnemyMode::Dead => EnemyAnimation::Death,
                EnemyMode::WindingUp => EnemyAnimation::Attack,
                EnemyMode::Recovering
                    if current == EnemyAnimation::Attack
                        && self.enemy_animation_elapsed[index] < 5.0 / 15.0 =>
                {
                    EnemyAnimation::Attack
                }
                EnemyMode::Chasing | EnemyMode::Investigating
                    if enemy.brain.velocity.length() > 0.035 =>
                {
                    EnemyAnimation::Run
                }
                _ => EnemyAnimation::Idle,
            };
            if animation != current {
                self.enemy_animations[index] = animation;
                self.enemy_animation_elapsed[index] = 0.0;
            } else {
                self.enemy_animation_elapsed[index] += dt;
            }
        }
    }

    fn spawn_shell_casing(&mut self, event_flag: u32) {
        let controller = self.runtime.player_controller();
        let player = controller.position();
        let yaw = controller.yaw_radians();
        let floor_height = controller.floor_height();
        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        // The controller's yaw zero faces +Y; its right vector is (+cos, -sin).
        let right = Vec2::new(cos_yaw, -sin_yaw);
        let forward = Vec2::new(sin_yaw, cos_yaw);
        let hull = event_flag == EVENT_SHOTGUN_HULL;
        let side_speed = if hull { 1.45 } else { 2.05 };
        let forward_speed = if hull { -0.08 } else { 0.16 };
        let casing = ShellCasing {
            position: Vec3::new(
                player.x + right.x * 0.34 + forward.x * 0.10,
                player.y + right.y * 0.34 + forward.y * 0.10,
                floor_height + if hull { 0.70 } else { 0.76 },
            ),
            velocity: Vec3::new(
                right.x * side_speed + forward.x * forward_speed,
                right.y * side_speed + forward.y * forward_speed,
                if hull { 1.12 } else { 1.48 },
            ),
            floor_height,
            remaining: CASING_LIFETIME_SECONDS,
            kind: if hull { 1.0 } else { 0.0 },
            bounces: 0,
        };
        if self.shell_casings.len() == MAX_RENDERED_CASINGS {
            self.shell_casings.remove(0);
        }
        self.shell_casings.push(casing);
    }

    fn advance_shell_casings(&mut self, delta_seconds: f32) {
        for casing in &mut self.shell_casings {
            casing.remaining = (casing.remaining - delta_seconds).max(0.0);
            casing.velocity.z -= CASING_GRAVITY * delta_seconds;
            casing.position.x += casing.velocity.x * delta_seconds;
            casing.position.y += casing.velocity.y * delta_seconds;
            casing.position.z += casing.velocity.z * delta_seconds;

            let resting_height = casing.floor_height + 0.012;
            if casing.position.z <= resting_height {
                casing.position.z = resting_height;
                if casing.bounces < 2 && casing.velocity.z < -0.35 {
                    casing.velocity.z = -casing.velocity.z * 0.24;
                    casing.velocity.x *= 0.58;
                    casing.velocity.y *= 0.58;
                    casing.bounces += 1;
                } else {
                    casing.velocity.z = 0.0;
                    casing.velocity.x *= 0.82;
                    casing.velocity.y *= 0.82;
                }
            }
        }
        self.shell_casings.retain(|casing| casing.remaining > 0.0);
    }

    /// The foreground rig uses its own depth pass. Its unprojected light socket
    /// can sit behind a wall or below our feet when the camera points down.
    /// Keep the socket on the same screen ray but inside the player's clearance.
    fn flashlight_sample(
        &self,
        camera: RenderCameraState,
        lens: CameraVec3,
        direction: CameraVec3,
    ) -> Option<[f32; 4]> {
        let basis = camera.pose.basis();
        let (sin, cos) = camera.roll_radians.sin_cos();
        let offset = |right, up| (cos * right - sin * up) * camera.offset_x;
        let eye = CameraVec3::new(
            camera.pose.position.x + offset(basis.right.x, basis.up.x),
            camera.pose.position.y + offset(basis.right.y, basis.up.y),
            camera.pose.position.z + offset(basis.right.z, basis.up.z),
        );
        let origin = project_muzzle_to_near_camera_plane(eye, lens, 0.12).ok()?;
        let ray = AimRay {
            origin,
            direction: Vec3::new(direction.x, direction.y, direction.z),
        };
        let range = world_surface_distance(
            &self.height_field,
            self.width,
            self.height,
            &self.solid,
            &self.tile_types,
            ray,
            16.0,
        )
        .ok()?
        .unwrap_or(16.0);
        Some([origin.x, origin.y, origin.z, range])
    }

    fn occluded_inn_visual(&self, x: usize, y: usize) -> bool {
        self.hide_upper_inn && dungeon_core::surface_town::is_upper_inn_cell(x + y * self.width)
    }

    fn state_snapshot(&self) -> [jfloat; OUTPUT_FLOATS] {
        let _world_identity = (self.world_seed, self.depth, self.branch);
        let controller = self.runtime.player_controller();
        let player = controller.position();
        let weapon = self.runtime.weapon();
        let enemy = self.runtime.enemies().first();
        let enemy_position = enemy
            .map(|unit| unit.brain().position())
            .unwrap_or_default();
        let enemy_hp = enemy
            .map(|unit| unit.health().vitals().hp())
            .unwrap_or_default();
        let enemy_alive = enemy.is_some_and(|unit| unit.health().vitals().is_alive());
        let frame = self.last_frame.as_ref();
        let velocity = controller.velocity();
        let yaw = controller.yaw_radians();
        let right = Vec2::new(yaw.cos(), -yaw.sin());
        let lateral_speed = velocity.x * right.x + velocity.y * right.y;
        let movement_strength = (velocity.length() / 6.5).clamp(0.0, 1.0);
        let muzzle_flash = (self.muzzle_flash_remaining / MUZZLE_FLASH_SECONDS).clamp(0.0, 1.0);
        let bolt_cycle = (self.bolt_cycle_remaining / BOLT_CYCLE_SECONDS).clamp(0.0, 1.0);
        let impact = self.camera_impact.clamp(0.0, 1.0);
        let base_effects = CameraEffects::bodycam();
        let effects = CameraEffects {
            vignette: (base_effects.vignette + impact * 0.12).clamp(0.0, 1.0),
            sensor_grain: (base_effects.sensor_grain + movement_strength * 0.014 + impact * 0.065)
                .clamp(0.0, 1.0),
            lens_distortion: (base_effects.lens_distortion
                + movement_strength * 0.035
                + impact * 0.07)
                .clamp(-1.0, 1.0),
            exposure_response: base_effects.exposure_response,
            chromatic_aberration: (base_effects.chromatic_aberration + impact * 0.12)
                .clamp(0.0, 1.0),
            scanline_strength: (base_effects.scanline_strength + impact * 0.025).clamp(0.0, 1.0),
            enabled: base_effects.enabled,
        };
        let camera_roll = (-lateral_speed * 0.010
            + self.camera_yaw_sway * 0.34
            + self.manual_lean * 0.13
            + impact * 0.034
            + self.tavern_camera_roll())
        .clamp(-0.17, 0.17);
        let camera_offset_x = self.viewmodel_bob_phase.sin() * movement_strength * 0.0032
            + self.camera_yaw_sway * 0.015
            + self.manual_lean * 0.026
            + impact * 0.0012;
        let camera_offset_y =
            (self.viewmodel_bob_phase * 2.0).sin().abs() * movement_strength * 0.0055
                - self.manual_lean.abs() * 0.0035
                + impact * 0.006;

        let fallback_pose = CameraPose {
            position: CameraVec3::new(
                player.x,
                player.y,
                controller.floor_height() + 0.55 + camera_offset_y,
            ),
            yaw_radians: controller.yaw_radians(),
            pitch_radians: controller.pitch_radians(),
        };
        let current_render_camera = self.render_camera_state().unwrap_or(RenderCameraState {
            pose: fallback_pose,
            roll_radians: camera_roll,
            offset_x: camera_offset_x,
            bob_phase: self.viewmodel_bob_phase,
            camera_yaw_sway: self.camera_yaw_sway,
            viewmodel_lag: self.presentation_lag(),
        });
        let mut render_camera = self
            .previous_render_camera
            .map(|previous| previous.interpolate(current_render_camera, self.interpolation_alpha))
            .unwrap_or(current_render_camera);
        render_camera.roll_radians += self.judgment.recoil();

        let blade = self.active_weapon.blade();
        let mut event_flags = self.frame_event_flags;
        if !blade && weapon.is_jammed() {
            event_flags |= EVENT_WEAPON_JAMMED;
        }
        let mut snapshot = [0.0_f32; OUTPUT_FLOATS];
        snapshot[PARRY_STATUS_INDEX] = if self.live || blade {
            self.runtime.parry_status() as f32
        } else {
            0.
        };
        snapshot[COUNTER_STREAK] = self.runtime.counter_streak() as f32;
        let mut audio = self.extra_audio_flags;
        if audio & dungeon_audio::live::PLAYER_CUES != 0 {
            let profile = if self.active_weapon == ViewmodelKind::Katana {
                Some(dungeon_render::operator::Species::Panther)
            } else {
                self.field_blade()
            };
            if let Some(who) = profile {
                audio |= (who as u32) << dungeon_audio::live::BLADE_PROFILE_SHIFT;
            }
        }
        snapshot[EXTRA_AUDIO_FLAGS_INDEX] = audio as f32;
        snapshot[LIFT_ACTION_INDEX] = self.lift_action() as f32;
        if let Some(ride) = &self.ride {
            snapshot[LIFT_HEIGHT_INDEX] = ride.platform(self.interpolation_alpha);
            snapshot[LIFT_GATE] = ride.gate_closed(self.interpolation_alpha);
        }
        snapshot[GROCERY_ACTION_INDEX] = self.grocery_target().unwrap_or(0) as f32;
        snapshot[GROCERY_MASK_INDEX] = self.grocery_mask as f32;
        if let Some(shop) = &self.grocery {
            snapshot[DEBRIS_COUNT] =
                shop.write_debris(&mut snapshot[DEBRIS_START..], self.interpolation_alpha) as f32;
        }
        if self.pellet_impact_remaining > 0.0 && !self.pellet_impacts.is_empty() {
            let header = pellet_fx_header(&snapshot);
            snapshot[header] = self.pellet_impacts.len() as f32;
            snapshot[header + 1] = self.pellet_impact_remaining / PELLET_FX_LIFETIME_SECONDS;
            for (dst, point) in snapshot[header + PELLET_FX_HEADER..]
                .chunks_exact_mut(PELLET_FX_STRIDE)
                .zip(&self.pellet_impacts)
            {
                dst.copy_from_slice(&[point.x, point.y, point.z]);
            }
        }
        snapshot[GROCERY_CLEARED_INDEX] = self.grocery_cleared as f32;
        if self.grocery_cleared != 0 {
            let cell = player.x as usize + player.y as usize * self.width;
            if self.grocery_gone(cell) {
                snapshot[GROCERY_SAFE_CELL_INDEX] = (cell / self.width * self.width + 12) as f32;
            }
        }
        snapshot[..ENEMY_COUNT_INDEX].copy_from_slice(&[
            player.x,
            player.y,
            controller.yaw_radians(),
            controller.pitch_radians(),
            self.runtime.player_health().vitals().hp() as f32,
            if blade { 0. } else { weapon.magazine() as f32 },
            if blade { 0. } else { weapon.reserve() as f32 },
            if blade { 0. } else { weapon.recoil() },
            enemy_position.x,
            enemy_position.y,
            enemy_hp as f32,
            self.interpolation_alpha,
            self.dropped_seconds,
            self.last_step_count,
            muzzle_flash,
            self.runtime.player_health().vitals().is_alive() as u8 as f32,
            enemy_alive as u8 as f32,
            (!blade && weapon.is_reloading()) as u8 as f32,
            (!blade && weapon.magazine() == 0) as u8 as f32,
            render_camera.bob_phase,
            render_camera.roll_radians,
            render_camera.offset_x,
            camera_offset_y,
            render_camera.camera_yaw_sway,
            effects.lens_distortion,
            effects.vignette,
            effects.sensor_grain,
            effects.chromatic_aberration,
            effects.scanline_strength,
            // The active slot owns word 29. Berserk has no magazine.
            if blade {
                self.runtime.blade_action_progress()
            } else {
                self.last_reload_progress
            },
            event_flags as f32,
        ]);
        snapshot[BOLT_CYCLE_INDEX] = bolt_cycle;
        snapshot[MUZZLE_FLASH_INDEX] = muzzle_flash;
        snapshot[WEAPON_GEOMETRY_REVISION_INDEX] = self.gpu_weapon_revision as f32;
        snapshot[ACTIVE_WEAPON_INDEX] = self.active_weapon as u8 as f32;
        snapshot[PLAYER_FLOOR_HEIGHT_INDEX] = controller.floor_height();
        snapshot[PLAYER_GROUNDED_INDEX] = u8::from(controller.grounded()) as f32;
        let landing = self.frame_landing.unwrap_or(Vec2::new(-1.0, -1.0));
        snapshot[PLAYER_LANDING_X_INDEX] = landing.x;
        snapshot[PLAYER_LANDING_Y_INDEX] = landing.y;
        let player_alive = self.runtime.player_health().vitals().is_alive();
        snapshot[CHASM_DARKNESS_INDEX] = if player_alive && controller.falling_into_chasm() {
            let t = ((controller.chasm_progress() - 0.38) / 0.43).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        } else {
            -1.0
        };
        snapshot[CHASM_DESTINATION_INDEX] = if player_alive {
            controller.completed_chasm().map_or(-1.0, |c| c as f32)
        } else {
            -1.0
        };
        snapshot[TRACER_END_X_INDEX] = self.tracer_end.x;
        snapshot[TRACER_END_Y_INDEX] = self.tracer_end.y;
        snapshot[TRACER_END_Z_INDEX] = self.tracer_end.z;
        snapshot[TRACER_INTENSITY_INDEX] =
            (self.tracer_remaining / TRACER_LIFETIME_SECONDS).clamp(0.0, 1.0);
        snapshot[IMPACT_FX_DATA_START] = self.impact_position.x;
        snapshot[IMPACT_FX_DATA_START + 1] = self.impact_position.y;
        snapshot[IMPACT_FX_DATA_START + 2] = self.impact_position.z;
        snapshot[IMPACT_FX_DATA_START + 3] =
            (self.impact_remaining / IMPACT_FX_LIFETIME_SECONDS).clamp(0.0, 1.0);
        snapshot[WORLD_MESH_REVISION_INDEX] = self.world_mesh_revision as f32;
        snapshot[FLASHLIGHT_ENABLED_INDEX] = self.flashlight_enabled as u8 as f32;

        // Camera, viewmodel lag and the rifle/paw model transform all come from
        // this Rust snapshot. Java receives only the final OpenGL matrix.
        snapshot[VIEWMODEL_MATRIX_START] = 1.0;
        snapshot[VIEWMODEL_MATRIX_START + 5] = 1.0;
        snapshot[VIEWMODEL_MATRIX_START + 10] = 1.0;
        snapshot[VIEWMODEL_MATRIX_START + 15] = 1.0;
        let viewmodel_pose = ViewmodelPose {
            avatar: self.avatar,
            sight: self.sight,
            idle_seconds: self.jack_idle_seconds,
            shot_elapsed: weapon.cycle_elapsed(),
            recoil: weapon.viewmodel_kick(),
            bob_phase: render_camera.bob_phase,
            camera_pitch: render_camera.pose.pitch_radians,
            camera_yaw_sway: render_camera.camera_yaw_sway,
            reload_progress: self.last_reload_progress,
            bolt_cycle,
            muzzle_flash,
        };
        // Scrolls and drinks replace skinned weapons with the regular hand rig.
        // Use that rig's scale/offset as well; Jack's 1.84x scale would otherwise
        // push the operator's consumables and sleeve through the near plane.
        let visible_rig = if self.darts.equipped()
            || ((self.operator.is_some() || self.avatar == ViewmodelAvatar::BlackWolfDzek)
                && self.active_weapon.skinned()
                && viewmodel_pose.reload_progress <= 0.0
                && (self.runtime.rune_fx().is_some() || self.runtime.drink_fx().is_some()))
        {
            ViewmodelKind::Ak102
        } else {
            self.active_weapon
        };
        if let Ok(transform) = bodycam_viewmodel_transform_for(
            render_camera.pose,
            render_camera.roll_radians,
            render_camera.offset_x,
            visible_rig,
            viewmodel_pose,
            render_camera.viewmodel_lag,
        ) {
            snapshot[VIEWMODEL_MATRIX_START..VIEWMODEL_MATRIX_START + VIEWMODEL_MATRIX_FLOATS]
                .copy_from_slice(&transform.matrix);
            if self.flashlight_enabled {
                if let Some(sample) = self.flashlight_sample(
                    render_camera,
                    transform.flashlight_position,
                    transform.flashlight_direction,
                ) {
                    snapshot[FLASHLIGHT_ORIGIN..=FLASHLIGHT_RANGE].copy_from_slice(&sample);
                }
            }
        }

        if let Some(frame) = frame {
            for (index, projectile) in frame
                .projectiles
                .iter()
                .take(MAX_PROJECTILE_VISUALS)
                .enumerate()
            {
                let start = PROJECTILE_RENDER_DATA_START + index * PROJECTILE_RENDER_DATA_STRIDE;
                snapshot[start] = projectile.position.x;
                snapshot[start + 1] = projectile.position.y;
                snapshot[start + 2] = projectile.position.z;
                snapshot[start + 3] = projectile.direction.x;
                snapshot[start + 4] = projectile.direction.y;
                snapshot[start + 5] = projectile.direction.z;
                snapshot[start + 6] = 1.0;
                snapshot[start + 7] = projectile.speed;
            }
        }
        snapshot[RENDER_CAMERA_POSITION_X_INDEX] = render_camera.pose.position.x;
        snapshot[RENDER_CAMERA_POSITION_Y_INDEX] = render_camera.pose.position.y;
        snapshot[RENDER_CAMERA_POSITION_Z_INDEX] = render_camera.pose.position.z;
        snapshot[RENDER_CAMERA_YAW_INDEX] = render_camera.pose.yaw_radians;
        snapshot[RENDER_CAMERA_PITCH_INDEX] = render_camera.pose.pitch_radians;
        snapshot[RENDER_CAMERA_ROLL_INDEX] = render_camera.roll_radians;
        snapshot[RENDER_CAMERA_OFFSET_X_INDEX] = render_camera.offset_x;
        snapshot[STATUS_WEAKNESS_INDEX] = self
            .runtime
            .player_status_effect_remaining(EnemyStatusEffect::Weakness);
        snapshot[STATUS_VULNERABLE_INDEX] = self
            .runtime
            .player_status_effect_remaining(EnemyStatusEffect::Vulnerable);
        snapshot[STATUS_HEX_INDEX] = self
            .runtime
            .player_status_effect_remaining(EnemyStatusEffect::Hex);
        snapshot[STATUS_DEGRADE_INDEX] = self
            .runtime
            .player_status_effect_remaining(EnemyStatusEffect::Degrade);
        snapshot[STATUS_CRIPPLE_INDEX] = self
            .runtime
            .player_status_effect_remaining(EnemyStatusEffect::Cripple);
        snapshot[SHOT_TRACER_DATA_START] = self.tracer_head.x;
        snapshot[SHOT_TRACER_DATA_START + 1] = self.tracer_head.y;
        snapshot[SHOT_TRACER_DATA_START + 2] = self.tracer_head.z;
        snapshot[SHOT_TRACER_DATA_START + 3] = self.tracer_direction.x;
        snapshot[SHOT_TRACER_DATA_START + 4] = self.tracer_direction.y;
        snapshot[SHOT_TRACER_DATA_START + 5] = self.tracer_direction.z;
        snapshot[SHOT_TRACER_DATA_START + 6] =
            (self.tracer_remaining / TRACER_LIFETIME_SECONDS).clamp(0.0, 1.0);
        snapshot[SHOT_TRACER_DATA_START + 7] = self.tracer_speed;
        for (index, casing) in self
            .shell_casings
            .iter()
            .take(MAX_RENDERED_CASINGS)
            .enumerate()
        {
            let base = CASING_RENDER_DATA_START + index * CASING_RENDER_DATA_STRIDE;
            snapshot[base] = casing.position.x;
            snapshot[base + 1] = casing.position.y;
            snapshot[base + 2] = casing.position.z;
            snapshot[base + 3] = casing.velocity.x;
            snapshot[base + 4] = casing.velocity.y;
            snapshot[base + 5] = casing.velocity.z;
            snapshot[base + 6] = (casing.remaining / CASING_LIFETIME_SECONDS).clamp(0.0, 1.0);
            snapshot[base + 7] = casing.kind;
        }

        snapshot[BACKPACK_CAPACITY_INDEX..ACTIVE_WEAPON_INDEX].copy_from_slice(&self.backpack_data);
        let enemies = self.runtime.enemies();
        let rendered_count = enemies.len().min(MAX_RENDERED_ENEMIES);
        snapshot[ENEMY_COUNT_INDEX] = rendered_count as f32;
        for (index, unit) in enemies.iter().take(rendered_count).enumerate() {
            let base = ENEMY_DATA_START + index * ENEMY_DATA_STRIDE;
            let position = unit.brain().position();
            let visual_kind = self.enemy_visual_kinds.get(index).copied().unwrap_or(0);
            snapshot[base] = position.x;
            snapshot[base + 1] = position.y;
            snapshot[base + 2] = unit.health().vitals().hp() as f32;
            snapshot[base + 3] = unit.health().vitals().is_alive() as u8 as f32;
            snapshot[base + 4] = visual_kind as f32;

            let render_base = ENEMY_RENDER_DATA_START + index * ENEMY_RENDER_DATA_STRIDE;
            if self.occluded_inn_visual(position.x as usize, position.y as usize) {
                // Visual suppression only: keep HP, position, alive and the
                // stable actor slots used by campaign reconciliation.
                snapshot[render_base + 3] = -1.0;
                continue;
            }
            let enemy_frame = frame.and_then(|value| value.enemies.get(index));
            let facing = enemy_frame
                .map(|value| {
                    let velocity = value.brain.velocity;
                    if velocity.length() > 0.035 {
                        velocity
                    } else {
                        value.brain.facing
                    }
                })
                .unwrap_or_default();
            let facing_right = facing.x * right.x + facing.y * right.y >= 0.0;
            let floor_height = self
                .height_field
                .floor_at(position.x, position.y)
                .map(|sample| sample.height)
                .unwrap_or(0.0);
            let elapsed = self
                .enemy_animation_elapsed
                .get(index)
                .copied()
                .unwrap_or(0.0);
            let animation = self
                .enemy_animations
                .get(index)
                .copied()
                .unwrap_or(EnemyAnimation::Idle);
            let flip = !facing_right;
            snapshot[render_base + 1] = flip as u8 as f32;
            snapshot[render_base + 2] = floor_height;
            snapshot[render_base + 3] = 1.0;
            snapshot[render_base + 4] = animation.kind();

            if visual_kind == 1 {
                let frame_index = animation.frame(elapsed);
                let visible = animation != EnemyAnimation::Death || elapsed < 0.4;
                snapshot[render_base] = frame_index as f32;
                snapshot[render_base + 3] = visible as u8 as f32;
                // Preserve the existing correctly floor-anchored RatSprite billboard and shadow.
                if visible {
                    let camera_forward = Vec2::new(yaw.sin(), yaw.cos());
                    if let Some(vertices) = rat_billboard_vertices(
                        position.x,
                        position.y,
                        floor_height,
                        frame_index,
                        flip,
                        right.x,
                        right.y,
                    ) {
                        let base = RAT_BILLBOARD_DATA_START + index * BILLBOARD_VERTEX_FLOATS;
                        for (vertex_index, vertex) in vertices.iter().enumerate() {
                            let offset = base + vertex_index * 5;
                            snapshot[offset..offset + 5].copy_from_slice(vertex);
                        }
                    } else {
                        snapshot[render_base + 3] = 0.0;
                    }
                    if let Some(vertices) = rat_shadow_vertices(
                        position.x,
                        position.y,
                        floor_height,
                        right.x,
                        right.y,
                        camera_forward.x,
                        camera_forward.y,
                    ) {
                        let base = RAT_SHADOW_DATA_START + index * BILLBOARD_VERTEX_FLOATS;
                        for (vertex_index, vertex) in vertices.iter().enumerate() {
                            let offset = base + vertex_index * 5;
                            snapshot[offset..offset + 5].copy_from_slice(vertex);
                        }
                    } else {
                        snapshot[render_base + 3] = 0.0;
                    }
                }
            } else {
                // Other original sprite atlases animate from this Rust-owned clock.
                snapshot[render_base] = elapsed;
            }
        }
        let item_count = self.item_snapshots.len().min(MAX_RENDERED_ITEMS);
        snapshot[ITEM_COUNT_INDEX] = item_count as f32;
        for (index, item) in self.item_snapshots.iter().take(item_count).enumerate() {
            let base = ITEM_DATA_START + index * ITEM_DATA_STRIDE;
            snapshot[base] = item.cell_x as f32;
            snapshot[base + 1] = item.cell_y as f32;
            snapshot[base + 2] = item.kind as f32;
            snapshot[base + 3] = item.count as f32;
            let render_base = ITEM_RENDER_DATA_START + index * ITEM_RENDER_DATA_STRIDE;
            if self.occluded_inn_visual(item.cell_x as usize, item.cell_y as usize) {
                snapshot[render_base + 1] = -1.0;
                continue;
            }
            let floor_z = self
                .height_field
                .floor_at(item.cell_x as f32 + 0.5, item.cell_y as f32 + 0.5)
                .map(|sample| sample.height)
                .unwrap_or(0.0);
            snapshot[render_base] = floor_z;
            snapshot[render_base + 1] = item.visual as f32;
        }
        snapshot
    }
}

/// Reproject the viewmodel muzzle onto a short camera-relative world segment.
///
/// The foreground weapon is perspective-rendered as a viewmodel, so its model
/// socket is not a physical world-space muzzle distance. Keeping the aim ray
/// through that pixel preserves screen alignment; the projected point is only
/// the visible tracer origin and never affects hitscan selection or damage.
fn project_muzzle_to_near_camera_plane(
    camera_origin: CameraVec3,
    rendered_muzzle: CameraVec3,
    near_depth: f32,
) -> Result<Vec3, String> {
    if !near_depth.is_finite() || near_depth <= 0.05 {
        return Err("tracer muzzle depth must exceed the camera near clip".to_owned());
    }
    let dx = rendered_muzzle.x - camera_origin.x;
    let dy = rendered_muzzle.y - camera_origin.y;
    let dz = rendered_muzzle.z - camera_origin.z;
    let length = (dx * dx + dy * dy + dz * dz).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return Err("viewmodel muzzle is coincident with the camera".to_owned());
    }
    let scale = near_depth / length;
    let muzzle = Vec3::new(
        camera_origin.x + dx * scale,
        camera_origin.y + dy * scale,
        camera_origin.z + dz * scale,
    );
    if !muzzle.x.is_finite() || !muzzle.y.is_finite() || !muzzle.z.is_finite() {
        return Err("projected tracer muzzle is non-finite".to_owned());
    }
    Ok(muzzle)
}

/// Return the nearest opaque world surface along a normalized 3D aim ray.
/// Horizontal DDA handles wall cells; the same ray also tests the local floor
/// and ceiling profile so steep shots cannot pass through the floor or roof.
struct FractureRayContext<'a> {
    panels: &'a [DoorPanel],
    progress: &'a [f32],
    damaged: &'a HashMap<usize, FracturedPanel>,
    wood_scope: Option<(i32, i32)>,
}

impl FractureRayContext<'_> {
    fn wooden_distance(
        &self,
        tile: i32,
        center: [f32; 3],
        ray: AimRay,
        max_t: f32,
    ) -> Option<Option<f32>> {
        let (depth, branch) = self.wood_scope?;
        let prop = WoodenProp::campaign(tile, depth, branch)?;
        Some(prop.distance(
            center,
            [ray.origin.x, ray.origin.y, ray.origin.z],
            [ray.direction.x, ray.direction.y, ray.direction.z],
            max_t,
        ))
    }

    fn cleared_frame(&self, cell: usize, ray: AimRay, max_t: f32) -> Option<f32> {
        if !self.damaged.get(&cell)?.fracture().cleared() {
            return None;
        }
        let panel = self.panels.iter().find(|p| p.cell == cell)?;
        frame_distance(
            panel,
            [ray.origin.x, ray.origin.y, ray.origin.z],
            [ray.direction.x, ray.direction.y, ray.direction.z],
            max_t,
        )
    }

    // Outer None: use legacy cell collision. Inner None: a real opening.
    fn distance(&self, cell: usize, ray: AimRay, max_t: f32) -> Option<Option<f32>> {
        let fracture = self.damaged.get(&cell)?;
        let panel = self.panels.iter().find(|p| p.cell == cell)?;
        let pose = PanelPose::new(panel, *self.progress.get(cell)?)?;
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z];
        let direction = [ray.direction.x, ray.direction.y, ray.direction.z];
        let leaf = pose
            .first_hit(fracture.fracture(), origin, direction, max_t)
            .map(|hit| hit.t);
        let frame = frame_distance(panel, origin, direction, max_t);
        Some(match (leaf, frame) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        })
    }
}

fn world_surface_distance(
    height_field: &HeightField,
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    ray: AimRay,
    max_distance: f32,
) -> Result<Option<f32>, String> {
    world_surface_distance_with_fractures(
        height_field,
        width,
        height,
        solid,
        tile_types,
        ray,
        max_distance,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn world_surface_distance_with_fractures(
    height_field: &HeightField,
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    ray: AimRay,
    max_distance: f32,
    fractures: Option<&FractureRayContext<'_>>,
) -> Result<Option<f32>, String> {
    if !max_distance.is_finite() || max_distance <= 0.0 {
        return Err("world ray distance must be finite and positive".to_owned());
    }
    let area = width
        .checked_mul(height)
        .ok_or_else(|| "world ray dimensions overflow".to_owned())?;
    if solid.len() != area || tile_types.len() != area {
        return Err("world ray terrain arrays do not match map dimensions".to_owned());
    }
    let direction = ray
        .direction
        .normalized()
        .map_err(|error| error.to_string())?;
    let normalized_ray = AimRay {
        origin: ray.origin,
        direction,
    };
    let vertical_distance = vertical_surface_distance(
        height_field,
        width,
        tile_types,
        normalized_ray,
        max_distance,
    );
    let wall_distance = vertical_wall_distance(
        height_field,
        width,
        height,
        solid,
        tile_types,
        normalized_ray,
        max_distance,
        fractures,
    )?;
    Ok(match (vertical_distance, wall_distance) {
        (Some(vertical), Some(wall)) => Some(vertical.min(wall)),
        (Some(vertical), None) => Some(vertical),
        (None, Some(wall)) => Some(wall),
        (None, None) => None,
    })
}

/// Check the first floor/ceiling intersection. HeightField::floor_at also
/// handles each individual stair tread, so the ray meets the actual step top.
fn vertical_surface_distance(
    height_field: &HeightField,
    width: usize,
    tile_types: &[i32],
    ray: AimRay,
    max_distance: f32,
) -> Option<f32> {
    if ray.direction.z.abs() <= f32::EPSILON {
        return None;
    }

    let gap_at = |distance: f32| -> Option<f32> {
        let x = ray.origin.x + ray.direction.x * distance;
        let y = ray.origin.y + ray.direction.y * distance;
        let sample = height_field.floor_at(x, y)?;
        let cell = sample
            .cell_y
            .checked_mul(width)?
            .checked_add(sample.cell_x)?;
        let z = ray.origin.z + ray.direction.z * distance;
        let ceiling = *height_field.ceiling_heights().get(cell)?;
        // CHASM (Terrain.CHASM = 0) is movement-solid, not a ballistic wall.
        // There is no walkable floor at the rim, so a descending shot travels
        // across the opening and may hit a real floor on the far side.
        if tile_types.get(cell).copied() == Some(0) && ray.direction.z < 0.0 {
            return Some(f32::INFINITY);
        }
        Some(if ray.direction.z > 0.0 {
            ceiling - z
        } else {
            z - sample.height
        })
    };

    let mut previous = 0.0;
    let initial_gap = gap_at(previous)?;
    if initial_gap <= 0.0 {
        return Some(0.0);
    }

    let sample_count = (max_distance / VERTICAL_SURFACE_SAMPLE_STEP)
        .ceil()
        .max(1.0) as usize;
    for step in 1..=sample_count {
        let current = (step as f32 * VERTICAL_SURFACE_SAMPLE_STEP).min(max_distance);
        let Some(current_gap) = gap_at(current) else {
            break;
        };
        if current_gap <= 0.0 {
            // Refine the first crossing. This also converges to a stair edge
            // when floor height changes discontinuously between adjacent treads.
            let mut low = previous;
            let mut high = current;
            for _ in 0..10 {
                let middle = (low + high) * 0.5;
                if gap_at(middle).is_some_and(|gap| gap <= 0.0) {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            return Some(high);
        }
        previous = current;
        if current >= max_distance {
            break;
        }
    }
    None
}

/// DDA through every wall tile until the ray actually intersects the wall's
/// vertical span. A ray above a low wall may continue to the next wall.
#[allow(clippy::too_many_arguments)]
fn vertical_wall_distance(
    height_field: &HeightField,
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    ray: AimRay,
    max_distance: f32,
    fractures: Option<&FractureRayContext<'_>>,
) -> Result<Option<f32>, String> {
    let horizontal = ray.direction.x.hypot(ray.direction.y);
    if horizontal <= f32::EPSILON {
        let x = ray.origin.x.floor();
        let y = ray.origin.y.floor();
        if (0.0..width as f32).contains(&x) && (0.0..height as f32).contains(&y) {
            let cell = x as usize + y as usize * width;
            if solid[cell] {
                let center = [x + 0.5, y + 0.5, height_field.floor_heights()[cell]];
                if let Some(distance) = fractures
                    .and_then(|f| f.wooden_distance(tile_types[cell], center, ray, max_distance))
                {
                    return Ok(distance);
                }
            }
        }
        return Ok(None);
    }
    // Validate the supplied grid once, then traverse it directly so a ray
    // passing above one wall can continue through adjacent solid cells.
    GridRaycaster::new(width, height, solid).map_err(|error| error.to_string())?;
    let direction_x = ray.direction.x / horizontal;
    let direction_y = ray.direction.y / horizontal;
    let max_horizontal_distance = max_distance * horizontal;
    let mut cell_x = ray.origin.x.floor() as i32;
    let mut cell_y = ray.origin.y.floor() as i32;
    if cell_x < 0 || cell_y < 0 || cell_x >= width as i32 || cell_y >= height as i32 {
        return Ok(None);
    }
    let start_index = cell_y as usize * width + cell_x as usize;
    if tile_types[start_index] == OPEN_DOOR_TILE {
        if let Some(distance) =
            fractures.and_then(|f| f.cleared_frame(start_index, ray, max_distance))
        {
            return Ok(Some(distance));
        }
    }
    if solid[start_index] && tile_types[start_index] != 0 {
        let center = [
            cell_x as f32 + 0.5,
            cell_y as f32 + 0.5,
            height_field.floor_heights()[start_index],
        ];
        if let Some(distance) = fractures
            .and_then(|f| f.wooden_distance(tile_types[start_index], center, ray, max_distance))
        {
            if distance.is_some() {
                return Ok(distance);
            }
        } else if tile_types[start_index] == DOOR_TILE {
            if let Some(distance) =
                fractures.and_then(|f| f.distance(start_index, ray, max_distance))
            {
                if distance.is_some() {
                    return Ok(distance);
                }
            } else {
                return Ok(Some(0.0));
            }
        } else {
            return Ok(Some(0.0));
        }
    }

    let step_x = if direction_x < 0.0 { -1 } else { 1 };
    let step_y = if direction_y < 0.0 { -1 } else { 1 };
    let delta_x = if direction_x != 0.0 {
        1.0 / direction_x.abs()
    } else {
        f32::INFINITY
    };
    let delta_y = if direction_y != 0.0 {
        1.0 / direction_y.abs()
    } else {
        f32::INFINITY
    };
    let mut side_x = if direction_x < 0.0 {
        (ray.origin.x - cell_x as f32) * delta_x
    } else {
        (cell_x as f32 + 1.0 - ray.origin.x) * delta_x
    };
    let mut side_y = if direction_y < 0.0 {
        (ray.origin.y - cell_y as f32) * delta_y
    } else {
        (cell_y as f32 + 1.0 - ray.origin.y) * delta_y
    };

    for _ in 0..width.saturating_add(height).saturating_add(2) {
        let distance_horizontal = if side_x < side_y {
            let distance = side_x;
            cell_x += step_x;
            side_x += delta_x;
            distance
        } else {
            let distance = side_y;
            cell_y += step_y;
            side_y += delta_y;
            distance
        };
        if !distance_horizontal.is_finite()
            || distance_horizontal > max_horizontal_distance
            || cell_x < 0
            || cell_y < 0
            || cell_x >= width as i32
            || cell_y >= height as i32
        {
            return Ok(None);
        }

        let cell = cell_y as usize * width + cell_x as usize;
        // A cleared door retains its jambs and lintel, even though movement
        // and campaign ballistica use the ordinary open tile.
        if tile_types[cell] == OPEN_DOOR_TILE {
            if let Some(distance) = fractures.and_then(|f| f.cleared_frame(cell, ray, max_distance))
            {
                return Ok(Some(distance));
            }
        }
        // The collision mask also marks CHASM as solid to prevent falling.
        // Preserve original 2D Ballistica behavior: shots pass across pits.
        if !solid[cell] || tile_types[cell] == 0 {
            continue;
        }
        let center = [
            cell_x as f32 + 0.5,
            cell_y as f32 + 0.5,
            height_field.floor_heights()[cell],
        ];
        if let Some(distance) =
            fractures.and_then(|f| f.wooden_distance(tile_types[cell], center, ray, max_distance))
        {
            if distance.is_some() {
                return Ok(distance);
            }
            continue;
        }
        if tile_types[cell] == DOOR_TILE {
            if let Some(distance) = fractures.and_then(|f| f.distance(cell, ray, max_distance)) {
                if distance.is_some() {
                    return Ok(distance);
                }
                continue;
            }
        }
        let distance = distance_horizontal / horizontal;
        let z = ray.origin.z + ray.direction.z * distance;
        let floor = height_field.floor_heights()[cell];
        let ceiling = height_field.ceiling_heights()[cell];
        if z >= floor - 0.0001 && z <= ceiling + 0.0001 {
            return Ok(Some(distance));
        }
        // The ray passes above or below this wall tile; continue the same DDA
        // traversal rather than restarting inside the solid cell.
    }
    Ok(None)
}

/// Find the closest safe cell centre after a legacy campaign callback
/// changes terrain underneath the live FPS player. This is only used during
/// campaign reconciliation, never during ordinary movement.
fn nearest_occupiable_player_position(
    requested: Vec2,
    width: usize,
    height: usize,
    collision: &GridCollision<'_>,
) -> Option<Vec2> {
    let mut nearest: Option<(f32, usize, Vec2)> = None;
    for y in 0..height {
        for x in 0..width {
            let candidate = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            if !collision.can_occupy(candidate, 0.22) {
                continue;
            }
            let dx = candidate.x - requested.x;
            let dy = candidate.y - requested.y;
            let distance_squared = dx * dx + dy * dy;
            let cell = y * width + x;
            let replace = match nearest.as_ref() {
                None => true,
                Some((best, best_cell, _)) => {
                    distance_squared < *best || (distance_squared == *best && cell < *best_cell)
                }
            };
            if replace {
                nearest = Some((distance_squared, cell, candidate));
            }
        }
    }
    nearest.map(|(_, _, position)| position)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTownArcade(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    action: jint,
    cell: jint,
) -> jint {
    let mut sessions = sessions();
    let Ok(session) = get_session_mut(&mut sessions, handle) else {
        return 0;
    };
    if !session.live
        || session.depth != 0
        || session.branch != 0
        || !session.runtime.player_health().vitals().is_alive()
        || session.surface_vehicle.is_some()
    {
        return 0;
    }
    let player = session.runtime.player_controller();
    let pos = player.position();
    let target = dungeon_core::town_arcade::CELL;
    let near = player.grounded()
        && session.solid.get(target) == Some(&true)
        && dungeon_core::town_arcade::reachable(
            session.width,
            session.height,
            pos.x,
            pos.y,
            target,
        );
    match action {
        0 => session.town_arcade.poll(),
        3 if session.width == dungeon_core::surface_town::WIDTH
            && session.height == dungeon_core::surface_town::HEIGHT
            && session.solid.get(target) == Some(&true) =>
        {
            target as i32
        }
        1 if near && cell as usize == target => 1,
        2 if near && cell as usize == target => {
            i32::from(session.town_arcade.start(session.world_seed))
        }
        _ => 0,
    }
}

fn get_session_mut(
    guard: &mut HashMap<jlong, AndroidFpsSession>,
    handle: jlong,
) -> Result<&mut AndroidFpsSession, &'static str> {
    guard
        .get_mut(&handle)
        .ok_or("FPS session handle is invalid or closed")
}

fn checked_map_area(width: usize, height: usize) -> Result<usize, &'static str> {
    if width == 0 || height == 0 {
        return Err("FPS level dimensions must be positive");
    }
    let area = width
        .checked_mul(height)
        .ok_or("FPS level dimensions overflow")?;
    if area > MAX_MAP_CELLS {
        return Err("FPS level exceeds the supported map size");
    }
    Ok(area)
}

fn carve_room(solid: &mut [bool], width: usize, x0: usize, y0: usize, x1: usize, y1: usize) {
    for y in y0..y1 {
        for x in x0..x1 {
            solid[y * width + x] = false;
        }
    }
}

/// Build the first connected FPS floor from three rooms, two corridors and
/// small cover obstacles. The map remains owned by Rust and feeds DDA/AI LOS.
fn build_fps_floor(width: usize, height: usize) -> Result<Vec<bool>, &'static str> {
    let area = checked_map_area(width, height)?;
    if width < 20 || height < 18 {
        return Err("FPS floor must be at least 20 by 18 cells");
    }

    // Start with solid stone. Carved interior cells are walkable.
    let mut solid = vec![true; area];

    // Spawn chamber, central guard chamber and lower side chamber.
    carve_room(&mut solid, width, 2, 2, 9, 9);
    carve_room(&mut solid, width, 11, 2, 18, 9);
    carve_room(&mut solid, width, 11, 11, 18, 16);

    // Two-cell-wide passages keep movement fluid while preserving corners.
    carve_room(&mut solid, width, 9, 5, 11, 7);
    carve_room(&mut solid, width, 14, 9, 16, 11);

    // Broken pillars and stone cover create useful sight-line changes.
    solid[4 * width + 5] = true;
    solid[6 * width + 7] = true;
    solid[4 * width + 15] = true;
    solid[13 * width + 12] = true;

    Ok(solid)
}

/// Create a connected three-room FPS floor with one player and three Rust-controlled enemies.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCreateV2(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    live: jboolean,
) -> jlong {
    // The floor geometry, cover and three enemy spawns are authored in Rust.
    // Android submits only input snapshots; collision and AI remain native.
    const WIDTH: usize = 20;
    const HEIGHT: usize = 18;
    let solid = match build_fps_floor(WIDTH, HEIGHT) {
        Ok(map) => map,
        Err(error) => {
            throw_argument(&mut env, error);
            return 0;
        }
    };
    let tile_types = solid
        .iter()
        .map(|is_solid| if *is_solid { 4 } else { 1 })
        .collect();
    let session = match AndroidFpsSession::new_with_live(
        FpsSessionConfig {
            width: WIDTH,
            height: HEIGHT,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 4 * WIDTH + 4,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(WIDTH, HEIGHT, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(4.5, 4.5),
            player_yaw: 0.0,
            enemy_spawns: vec![
                // Fast skirmisher: low damage, quick approach and short recovery.
                (
                    7,
                    Vec2::new(7.5, 7.5),
                    46,
                    EnemyConfig {
                        move_speed: 2.8,
                        acceleration: 24.0,
                        attack_windup_seconds: 0.18,
                        attack_recovery_seconds: 0.36,
                        attack_damage: 8,
                        ..EnemyConfig::default()
                    },
                ),
                // Standard stalker: the balanced baseline profile.
                (8, Vec2::new(14.5, 5.5), 60, EnemyConfig::default()),
                // Heavy bruiser: slower movement, longer wind-up and higher damage.
                (
                    9,
                    Vec2::new(14.5, 13.5),
                    72,
                    EnemyConfig {
                        sight_range: 9.0,
                        attack_range: 1.2,
                        move_speed: 1.45,
                        acceleration: 14.0,
                        collision_radius: 0.25,
                        attack_windup_seconds: 0.42,
                        attack_recovery_seconds: 0.82,
                        memory_seconds: 2.2,
                        attack_damage: 17,
                        ..EnemyConfig::default()
                    },
                ),
            ],
            enemy_visual_kinds: vec![3, 0, 7],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        },
        live != 0,
    ) {
        Ok(session) => session,
        Err(error) => {
            throw_argument(&mut env, error);
            return 0;
        }
    };

    let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
    if handle <= 0 {
        throw_state(&mut env, "FPS session handle space is exhausted");
        return 0;
    }
    sessions().insert(handle, session);
    handle
}

fn red_moon_session() -> Result<AndroidFpsSession, String> {
    use dungeon_render::world_mesh::red_moon as court;
    let width = court::WIDTH;
    let height = court::HEIGHT;
    let (x, y) = court::SPAWN;
    let solid = court::collision_grid();
    let tile_types = solid.iter().map(|&wall| if wall { 4 } else { 1 }).collect();
    let mut session = AndroidFpsSession::new_with_live(
        FpsSessionConfig {
            width,
            height,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: y * width + x,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(width, height, 0., 6.)
                .map_err(|err| err.to_string())?,
            player_position: Vec2::new(x as f32 + 0.5, y as f32 + 0.5),
            player_yaw: 0.,
            enemy_spawns: Vec::new(),
            enemy_visual_kinds: Vec::new(),
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        },
        false,
    )?;
    session.world_mesh = court::build().map_err(|err| err.to_string())?;
    session.moon_court = true;
    session.runtime.start_red_moon_lab();
    session.select_weapon(ViewmodelKind::Berserk);
    Ok(session)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCreateRedMoon(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jlong {
    match red_moon_session() {
        Ok(session) => {
            let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
            if handle <= 0 {
                throw_state(&mut env, "FPS session handle space is exhausted");
                return 0;
            }
            sessions().insert(handle, session);
            handle
        }
        Err(error) => {
            throw_argument(&mut env, error);
            0
        }
    }
}

#[cfg(test)]
#[test]
fn red_moon_is_isolated_with_clear_spawn_and_colliding_perimeter() {
    let court = red_moon_session().unwrap();
    assert_eq!(court.active_weapon, ViewmodelKind::Berserk);
    assert!(court.runtime.enemies().is_empty());
    let collision = GridCollision::with_height_field(
        court.width,
        court.height,
        &court.solid,
        &court.height_field,
    )
    .unwrap();
    assert!(collision.can_occupy(Vec2::new(15.5, 10.5), 0.22));
    assert!(collision.can_occupy(Vec2::new(15.5, 28.5), 0.22));
    assert!(!collision.can_occupy(Vec2::new(15.5, 29.5), 0.22));
    assert!(court.world_mesh.vertex_count() < 6000);
}

/// Shared source timing and damage ranges for the Red/Blue/Purple Shaman variants.
fn shaman_magic_config(effect: EnemyStatusEffect) -> EnemyConfig {
    EnemyConfig {
        sight_range: 11.0,
        attack_range: 7.0,
        move_speed: 1.7,
        acceleration: 13.0,
        collision_radius: 0.32,
        attack_windup_seconds: 1.0,
        attack_recovery_seconds: 0.9,
        memory_seconds: 1.5,
        attack_damage: 10,
        attack_damage_range: Some((6, 15)),
        melee_damage_range: Some((5, 10)),
        attack_style: EnemyAttackStyle::MagicBolt,
        on_hit_status_effect: Some(effect),
        on_hit_status_chance_percent: 50,
        ..EnemyConfig::default()
    }
}

/// Reconstruct a lightweight real-time combat profile from the original
/// Shattered Pixel Dungeon mob family. The original class still owns campaign
/// loot, progression and turn-based behavior when the FPS scene is closed.
fn enemy_config_from_snapshot(profile: i32, visual_kind: i32) -> EnemyConfig {
    let profile = profile & !CAMPAIGN_ALLY_PROFILE_FLAG;
    let mut config = match profile {
        // Original DM100 uses attackSkill 11, melee damage 2..=8 and MAGIC_BOLT damage 3..=10.
        // The source hit roll and discrete Ballistica path are ported; campaign RNG parity remains.
        3 => EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            move_speed: 1.4,
            acceleration: 13.0,
            collision_radius: 0.34,
            attack_windup_seconds: 1.0,
            attack_recovery_seconds: 0.9,
            memory_seconds: 1.5,
            attack_damage: 7,
            attack_skill: 11,
            attack_damage_range: Some((3, 10)),
            melee_damage_range: Some((2, 8)),
            attack_style: EnemyAttackStyle::MagicBolt,
            ..EnemyConfig::default()
        },
        // Original Scorpio: ranged projectile, keep-away hunting and a 50% Cripple roll.
        // Damage and status are applied only after the Rust projectile collides with the player hitbox.
        8 => EnemyConfig {
            sight_range: 8.0,
            attack_range: 8.0,
            melee_range: 1.5,
            move_speed: 2.15,
            acceleration: 18.0,
            collision_radius: 0.30,
            attack_windup_seconds: 0.6,
            attack_recovery_seconds: 0.9,
            memory_seconds: 1.5,
            attack_damage: 35,
            attack_damage_range: Some((30, 40)),
            attack_style: EnemyAttackStyle::Projectile,
            projectile_speed: 18.0,
            retreat_when_hunting: true,
            on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
            on_hit_status_chance_percent: 50,
            ..EnemyConfig::default()
        },
        // Original Warlock: one-second MAGIC_BOLT, 12..=18 damage and a 50% Degrade roll.
        4 => EnemyConfig {
            sight_range: 11.0,
            attack_range: 7.0,
            move_speed: 1.7,
            acceleration: 13.0,
            collision_radius: 0.32,
            attack_windup_seconds: 1.0,
            attack_recovery_seconds: 0.9,
            memory_seconds: 1.5,
            attack_damage: 15,
            attack_damage_range: Some((12, 18)),
            melee_damage_range: Some((12, 18)),
            attack_style: EnemyAttackStyle::MagicBolt,
            on_hit_status_effect: Some(EnemyStatusEffect::Degrade),
            on_hit_status_chance_percent: 50,
            ..EnemyConfig::default()
        },
        // Shaman variants share a one-second MAGIC_BOLT but retain their source colour effect.
        5 => shaman_magic_config(EnemyStatusEffect::Weakness),
        6 => shaman_magic_config(EnemyStatusEffect::Vulnerable),
        7 => shaman_magic_config(EnemyStatusEffect::Hex),
        1 => EnemyConfig {
            move_speed: 2.8,
            acceleration: 24.0,
            attack_windup_seconds: 0.18,
            attack_recovery_seconds: 0.36,
            attack_damage: 8,
            ..EnemyConfig::default()
        },
        2 => EnemyConfig {
            sight_range: 9.0,
            attack_range: 1.2,
            move_speed: 1.45,
            acceleration: 14.0,
            collision_radius: 0.25,
            attack_windup_seconds: 0.42,
            attack_recovery_seconds: 0.82,
            memory_seconds: 2.2,
            attack_damage: 17,
            ..EnemyConfig::default()
        },
        _ => match visual_kind {
            // DM-300 pylons stay on their authored cell. The Java arena owns
            // activation and destruction; this is only the FPS combat proxy.
            42 => EnemyConfig {
                move_speed: 0.0001,
                acceleration: 0.0001,
                sight_range: 3.0,
                attack_range: 1.0,
                attack_damage: 10,
                ..EnemyConfig::default()
            },
            // Rats, bats and bees: quick, fragile creatures with short attacks.
            1 | 5 | 6 => EnemyConfig {
                move_speed: 2.95,
                acceleration: 23.0,
                collision_radius: 0.22,
                attack_range: 0.82,
                attack_windup_seconds: 0.16,
                attack_recovery_seconds: 0.40,
                attack_damage: 7,
                ..EnemyConfig::default()
            },
            // Snakes and scorpions: deliberate lunges with a little extra reach.
            2 | 13 => EnemyConfig {
                move_speed: 2.15,
                acceleration: 18.0,
                collision_radius: 0.30,
                attack_range: 1.25,
                attack_windup_seconds: 0.25,
                attack_recovery_seconds: 0.58,
                attack_damage: 11,
                ..EnemyConfig::default()
            },
            // Gnolls and thieves: mobile humanoids that keep pressure on the player.
            3 | 15 => EnemyConfig {
                move_speed: 2.35,
                acceleration: 19.0,
                collision_radius: 0.34,
                attack_range: 1.05,
                attack_windup_seconds: 0.30,
                attack_recovery_seconds: 0.60,
                attack_damage: 10,
                ..EnemyConfig::default()
            },
            // Crabs, brutes and golems: broad, slow and hard-hitting.
            4 | 7 => EnemyConfig {
                sight_range: 9.0,
                attack_range: 1.25,
                move_speed: 1.32,
                acceleration: 11.0,
                collision_radius: 0.44,
                attack_windup_seconds: 0.48,
                attack_recovery_seconds: 0.92,
                memory_seconds: 2.4,
                attack_damage: 18,
                ..EnemyConfig::default()
            },
            // DM machines: heavy chassis with a long, telegraphed strike.
            9 => EnemyConfig {
                sight_range: 10.0,
                attack_range: 1.4,
                move_speed: 1.12,
                acceleration: 9.0,
                collision_radius: 0.46,
                attack_windup_seconds: 0.62,
                attack_recovery_seconds: 1.05,
                memory_seconds: 2.8,
                attack_damage: 20,
                ..EnemyConfig::default()
            },
            // Slimes and mimics: short bursts and close-range ambushes.
            10 | 11 => EnemyConfig {
                move_speed: 1.8,
                acceleration: 16.0,
                collision_radius: 0.38,
                attack_range: 1.05,
                attack_windup_seconds: 0.36,
                attack_recovery_seconds: 0.72,
                attack_damage: 12,
                ..EnemyConfig::default()
            },
            // Piranhas and floating eyes keep a modest radius; true ranged
            // projectile behavior remains a separate combat milestone.
            12 | 14 => EnemyConfig {
                move_speed: 2.0,
                acceleration: 15.0,
                collision_radius: 0.28,
                attack_range: 1.10,
                attack_windup_seconds: 0.32,
                attack_recovery_seconds: 0.70,
                attack_damage: 10,
                ..EnemyConfig::default()
            },
            // Elementals: floating, steady movement with a short heavy strike.
            16 => EnemyConfig {
                move_speed: 1.85,
                acceleration: 14.0,
                collision_radius: 0.30,
                attack_range: 1.15,
                attack_windup_seconds: 0.38,
                attack_recovery_seconds: 0.78,
                attack_damage: 13,
                ..EnemyConfig::default()
            },
            // Necromancers retain the generic fallback; Shaman/Warlock abilities
            // use their dedicated profile IDs above.
            17 => EnemyConfig {
                sight_range: 11.0,
                move_speed: 1.7,
                acceleration: 13.0,
                collision_radius: 0.32,
                attack_range: 1.10,
                attack_windup_seconds: 0.44,
                attack_recovery_seconds: 0.82,
                attack_damage: 13,
                ..EnemyConfig::default()
            },
            // Guards, monks and succubi: elite humanoid reactions.
            18 => EnemyConfig {
                move_speed: 2.15,
                acceleration: 17.0,
                collision_radius: 0.35,
                attack_range: 1.08,
                attack_windup_seconds: 0.27,
                attack_recovery_seconds: 0.63,
                attack_damage: 12,
                ..EnemyConfig::default()
            },
            // Fungal and rot-family creatures: slow, wide area-control bodies.
            19 => EnemyConfig {
                move_speed: 1.42,
                acceleration: 11.0,
                collision_radius: 0.42,
                attack_range: 1.15,
                attack_windup_seconds: 0.48,
                attack_recovery_seconds: 0.88,
                attack_damage: 14,
                ..EnemyConfig::default()
            },
            // Crystal guardians, spires and statues: rigid heavy targets.
            20 => EnemyConfig {
                move_speed: 1.05,
                acceleration: 8.0,
                collision_radius: 0.46,
                attack_range: 1.25,
                attack_windup_seconds: 0.56,
                attack_recovery_seconds: 1.05,
                attack_damage: 19,
                ..EnemyConfig::default()
            },
            // Demons: fast pursuit and punishing close strikes.
            21 => EnemyConfig {
                move_speed: 2.45,
                acceleration: 20.0,
                collision_radius: 0.38,
                attack_range: 1.18,
                attack_windup_seconds: 0.31,
                attack_recovery_seconds: 0.72,
                attack_damage: 15,
                ..EnemyConfig::default()
            },
            // Named bosses use a slower, much heavier proxy until their
            // individual attacks and arena scripts are ported.
            22 => EnemyConfig {
                sight_range: 12.0,
                attack_range: 1.4,
                move_speed: 1.25,
                acceleration: 10.0,
                collision_radius: 0.48,
                attack_windup_seconds: 0.68,
                attack_recovery_seconds: 1.15,
                memory_seconds: 3.0,
                attack_damage: 22,
                ..EnemyConfig::default()
            },
            // Swarm and spinner bodies trade durability for high movement.
            23 => EnemyConfig {
                move_speed: 2.75,
                acceleration: 21.0,
                collision_radius: 0.24,
                attack_range: 0.85,
                attack_windup_seconds: 0.17,
                attack_recovery_seconds: 0.42,
                attack_damage: 8,
                ..EnemyConfig::default()
            },
            _ => EnemyConfig::default(),
        },
    };
    // Demon Spawner (visual 44) is IMMOVABLE in the campaign. Keep the
    // existing combat proxy, but never walk off its authored floor tile.
    if visual_kind == 44 {
        config.move_speed = 0.0;
    }
    // Yog uses the campaign beam script. A shielded King sits on his
    // throne instead of using the standard close-range FPS attack.
    if visual_kind == 23 {
        config.attack_range = 0.01;
        config.melee_range = 0.01;
    }
    if visual_kind == 47 || profile == 9 {
        config.move_speed = 0.0;
        config.attack_range = 0.01;
        config.melee_range = 0.01;
    }
    config
}

/// Convert a legacy campaign level's passability and selected living mobs into a
/// Rust-owned real-time FPS session. The Java caller supplies data snapshots only.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCreateFromLevelV2(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    entrance_cell: jint,
    exit_cell: jint,
    world_seed: jlong,
    depth: jint,
    branch: jint,
    player_x: jfloat,
    player_y: jfloat,
    player_yaw: jfloat,
    player_hp: jint,
    player_max_hp: jint,
    floor_heights: JFloatArray<'_>,
    ceiling_heights: JFloatArray<'_>,
    stair_directions: JIntArray<'_>,
    stair_step_counts: JIntArray<'_>,
    stair_rise_per_steps: JFloatArray<'_>,
    solid: JBooleanArray<'_>,
    ballistica_solid: JBooleanArray<'_>,
    ballistica_passable: JBooleanArray<'_>,
    ballistica_avoid: JBooleanArray<'_>,
    static_occupied_cells: JIntArray<'_>,
    tile_types: JIntArray<'_>,
    enemy_data: JIntArray<'_>,
    item_data: JIntArray<'_>,
    backpack_data: JIntArray<'_>,
    backpack_names: JString<'_>,
    player_status_effects: JFloatArray<'_>,
    live: jboolean,
) -> jlong {
    if width <= 0 || height <= 0 {
        throw_argument(&mut env, "FPS level dimensions must be positive");
        return 0;
    }
    let width = width as usize;
    let height = height as usize;
    let area = match checked_map_area(width, height) {
        Ok(area) => area,
        Err(error) => {
            throw_argument(&mut env, error);
            return 0;
        }
    };

    if !player_x.is_finite()
        || !player_y.is_finite()
        || !player_yaw.is_finite()
        || player_hp <= 0
        || player_max_hp < player_hp
        || depth < 0
        || branch < 0
    {
        throw_argument(&mut env, "FPS level player snapshot is invalid");
        return 0;
    }
    if entrance_cell < 0
        || entrance_cell as usize >= area
        || (exit_cell >= 0 && exit_cell as usize >= area)
        || player_x.floor() as usize + (player_y.floor() as usize) * width != entrance_cell as usize
    {
        throw_argument(
            &mut env,
            "FPS level entrance or exit coordinates are invalid",
        );
        return 0;
    }

    let floor_len = match env.get_array_length(&floor_heights) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let ceiling_len = match env.get_array_length(&ceiling_heights) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let stair_direction_len = match env.get_array_length(&stair_directions) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let stair_count_len = match env.get_array_length(&stair_step_counts) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let stair_rise_len = match env.get_array_length(&stair_rise_per_steps) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let solid_len = match env.get_array_length(&solid) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let ballistica_solid_len = match env.get_array_length(&ballistica_solid) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let ballistica_passable_len = match env.get_array_length(&ballistica_passable) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let ballistica_avoid_len = match env.get_array_length(&ballistica_avoid) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let static_occupied_len = match env.get_array_length(&static_occupied_cells) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let tile_len = match env.get_array_length(&tile_types) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let enemy_len = match env.get_array_length(&enemy_data) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let item_len = match env.get_array_length(&item_data) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    let backpack_len = match env.get_array_length(&backpack_data) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    if floor_len != area as jint
        || ceiling_len != area as jint
        || stair_direction_len != area as jint
        || stair_count_len != area as jint
        || stair_rise_len != area as jint
        || solid_len != area as jint
        || ballistica_solid_len != area as jint
        || ballistica_passable_len != area as jint
        || ballistica_avoid_len != area as jint
        || static_occupied_len < 0
        || static_occupied_len as usize > area
        || tile_len != area as jint
        || enemy_len < 0
        || !enemy_packet_lengths(enemy_len as usize, None)
        || item_len < 0
        || item_len as usize > MAX_RENDERED_ITEMS * ITEM_SNAPSHOT_STRIDE
        || item_len as usize % ITEM_SNAPSHOT_STRIDE != 0
        || backpack_len < 0
        || backpack_len as usize > BACKPACK_MAX_SLOTS * BACKPACK_INPUT_STRIDE + 1
        || backpack_len as usize % BACKPACK_INPUT_STRIDE > 1
    {
        throw_argument(
            &mut env,
            "FPS level map, tile or enemy snapshot has an invalid length",
        );
        return 0;
    }

    let mut raw_floor_heights = vec![0.0_f32; area];
    if env
        .get_float_array_region(&floor_heights, 0, &mut raw_floor_heights)
        .is_err()
    {
        return 0;
    }
    let mut raw_ceiling_heights = vec![0.0_f32; area];
    if env
        .get_float_array_region(&ceiling_heights, 0, &mut raw_ceiling_heights)
        .is_err()
    {
        return 0;
    }
    let mut raw_stair_directions = vec![0_i32; area];
    if env
        .get_int_array_region(&stair_directions, 0, &mut raw_stair_directions)
        .is_err()
    {
        return 0;
    }
    let mut raw_stair_counts = vec![0_i32; area];
    if env
        .get_int_array_region(&stair_step_counts, 0, &mut raw_stair_counts)
        .is_err()
    {
        return 0;
    }
    let mut raw_stair_rises = vec![0.0_f32; area];
    if env
        .get_float_array_region(&stair_rise_per_steps, 0, &mut raw_stair_rises)
        .is_err()
    {
        return 0;
    }
    let mut stair_profiles = Vec::with_capacity(area);
    for cell in 0..area {
        let direction = match raw_stair_directions[cell] {
            -1 if raw_stair_counts[cell] == 0 && raw_stair_rises[cell] == 0.0 => None,
            0 => Some(StairDirection::PositiveX),
            1 => Some(StairDirection::NegativeX),
            2 => Some(StairDirection::PositiveY),
            3 => Some(StairDirection::NegativeY),
            _ => {
                throw_argument(&mut env, "FPS stair direction metadata is invalid");
                return 0;
            }
        };
        let profile = match direction {
            None => None,
            Some(direction) => {
                if raw_stair_counts[cell] < 1 || raw_stair_counts[cell] > 16 {
                    throw_argument(&mut env, "FPS stair step count is invalid");
                    return 0;
                }
                Some(StairProfile {
                    direction,
                    step_count: raw_stair_counts[cell] as u8,
                    rise_per_step: raw_stair_rises[cell],
                })
            }
        };
        stair_profiles.push(profile);
    }
    let height_field = match HeightField::new(
        width,
        height,
        raw_floor_heights,
        raw_ceiling_heights,
        stair_profiles,
    ) {
        Ok(field) => field,
        Err(error) => {
            throw_argument(&mut env, error.to_string());
            return 0;
        }
    };

    let mut raw_solid = vec![0_u8; area];
    if env
        .get_boolean_array_region(&solid, 0, &mut raw_solid)
        .is_err()
    {
        return 0;
    }
    let solid = raw_solid
        .into_iter()
        .map(|value| value != 0)
        .collect::<Vec<_>>();

    let mut raw_ballistica_solid = vec![0_u8; area];
    if env
        .get_boolean_array_region(&ballistica_solid, 0, &mut raw_ballistica_solid)
        .is_err()
    {
        return 0;
    }
    let mut raw_ballistica_passable = vec![0_u8; area];
    if env
        .get_boolean_array_region(&ballistica_passable, 0, &mut raw_ballistica_passable)
        .is_err()
    {
        return 0;
    }
    let mut raw_ballistica_avoid = vec![0_u8; area];
    if env
        .get_boolean_array_region(&ballistica_avoid, 0, &mut raw_ballistica_avoid)
        .is_err()
    {
        return 0;
    }
    let mut raw_static_occupied_cells = vec![0_i32; static_occupied_len as usize];
    if env
        .get_int_array_region(&static_occupied_cells, 0, &mut raw_static_occupied_cells)
        .is_err()
    {
        return 0;
    }
    if raw_static_occupied_cells
        .iter()
        .any(|cell| *cell < 0 || *cell as usize >= area)
    {
        throw_argument(
            &mut env,
            "FPS static actor occupancy contains an invalid cell",
        );
        return 0;
    }
    let mut static_occupied_cells = raw_static_occupied_cells
        .into_iter()
        .map(|cell| cell as usize)
        .collect::<Vec<_>>();
    static_occupied_cells.sort_unstable();
    static_occupied_cells.dedup();

    let mut raw_tile_types = vec![0_i32; area];
    if env
        .get_int_array_region(&tile_types, 0, &mut raw_tile_types)
        .is_err()
    {
        return 0;
    }
    let mut raw_enemies = vec![0_i32; enemy_len as usize];
    if env
        .get_int_array_region(&enemy_data, 0, &mut raw_enemies)
        .is_err()
    {
        return 0;
    }
    let mut raw_items = vec![0_i32; item_len as usize];
    if env
        .get_int_array_region(&item_data, 0, &mut raw_items)
        .is_err()
    {
        return 0;
    }
    let mut raw_backpack = vec![0_i32; backpack_len as usize];
    if env
        .get_int_array_region(&backpack_data, 0, &mut raw_backpack)
        .is_err()
    {
        return 0;
    }
    let status_effect_len = match env.get_array_length(&player_status_effects) {
        Ok(length) => length,
        Err(_) => return 0,
    };
    if status_effect_len != 5 {
        throw_argument(
            &mut env,
            "FPS campaign status-effect snapshot must contain five timers",
        );
        return 0;
    }
    let mut raw_player_status_effects = [0.0_f32; 5];
    if env
        .get_float_array_region(&player_status_effects, 0, &mut raw_player_status_effects)
        .is_err()
    {
        return 0;
    }
    if raw_player_status_effects
        .iter()
        .any(|remaining| !remaining.is_finite() || *remaining < 0.0)
    {
        throw_argument(&mut env, "FPS campaign status-effect durations are invalid");
        return 0;
    }

    let backpack_names_text = match env.get_string(&backpack_names) {
        Ok(value) => value.to_string_lossy().into_owned(),
        Err(_) => return 0,
    };
    // New Java snapshots carry the authoritative capacity before the item
    // records. Accept unprefixed records to keep the existing JNI ABI usable.
    let (backpack_capacity, raw_backpack) = if raw_backpack.len() % BACKPACK_INPUT_STRIDE == 1 {
        let (capacity, entries) = raw_backpack
            .split_first()
            .expect("backpack header is present");
        if *capacity < 0 {
            throw_argument(&mut env, "FPS backpack capacity is invalid");
            return 0;
        }
        (Some(*capacity as usize), entries)
    } else {
        (None, raw_backpack.as_slice())
    };
    let label_count = if backpack_names_text.is_empty() {
        0
    } else {
        backpack_names_text.split('\n').count()
    };
    if label_count != raw_backpack.len() / BACKPACK_INPUT_STRIDE {
        throw_argument(
            &mut env,
            "FPS backpack labels do not match its item records",
        );
        return 0;
    }
    let mut backpack_items = Vec::with_capacity(raw_backpack.len() / BACKPACK_INPUT_STRIDE);
    for values in raw_backpack.chunks_exact(BACKPACK_INPUT_STRIDE) {
        if values[0] <= 0 || values[1] <= 0 || values[2] <= 0 || values[3] <= 0 || values[7] < 0 {
            throw_argument(&mut env, "FPS backpack contains an invalid item record");
            return 0;
        }
        backpack_items.push(FpsBackpackItemSnapshot {
            instance_id: values[0] as u64,
            quantity: values[3],
            bag_capacity: values[7] as usize,
        });
    }

    let mut item_snapshots = Vec::with_capacity(raw_items.len() / ITEM_SNAPSHOT_STRIDE);
    for values in raw_items.chunks_exact(ITEM_SNAPSHOT_STRIDE) {
        let item = FpsItemSnapshot {
            cell_x: values[0],
            cell_y: values[1],
            kind: values[2],
            count: values[3],
            visual: values[4],
        };
        if item.cell_x < 0
            || item.cell_y < 0
            || item.cell_x as usize >= width
            || item.cell_y as usize >= height
            || !(0..=7).contains(&item.kind)
            || !(0..=13).contains(&item.visual)
            || item.count <= 0
        {
            throw_argument(&mut env, "FPS level contains an invalid item heap");
            return 0;
        }
        item_snapshots.push(item);
    }

    let Some((enemy_records, enemy_stride)) = enemy_packet(&raw_enemies, None) else {
        throw_argument(&mut env, "FPS level has a malformed enemy packet");
        return 0;
    };
    let enemy_count = enemy_records.len() / enemy_stride;
    let mut enemy_spawns = Vec::with_capacity(enemy_count);
    let mut enemy_visual_kinds = Vec::with_capacity(enemy_count);
    let mut enemy_max_hp = [0; MAX_RENDERED_ENEMIES];
    let mut campaign_allies = [false; MAX_RENDERED_ENEMIES];
    for (index, values) in enemy_records.chunks_exact(enemy_stride).enumerate() {
        let Some(max) = enemy_record_max_hp(values) else {
            throw_argument(&mut env, "FPS level contains invalid enemy max health");
            return 0;
        };
        enemy_max_hp[index] = max;
        let enemy_x = values[0];
        let enemy_y = values[1];
        let enemy_hp = values[2];
        let profile = values[3];
        campaign_allies[index] = profile & CAMPAIGN_ALLY_PROFILE_FLAG != 0;
        let visual_kind = values[4];
        if enemy_x < 0
            || enemy_y < 0
            || enemy_x as usize >= width
            || enemy_y as usize >= height
            || enemy_hp <= 0
            || !is_supported_enemy_profile(profile)
            || !is_supported_enemy_visual_kind(visual_kind)
        {
            throw_argument(&mut env, "FPS level contains an invalid enemy spawn");
            return 0;
        }

        let position = Vec2::new(enemy_x as f32 + 0.5, enemy_y as f32 + 0.5);
        let config = enemy_config_from_snapshot(profile, visual_kind);
        enemy_spawns.push((7 + index as u64, position, enemy_hp, config));
        enemy_visual_kinds.push(visual_kind);
    }

    let mut session = match AndroidFpsSession::new_with_live(
        FpsSessionConfig {
            width,
            height,
            world_seed,
            depth,
            branch,
            entrance_cell: entrance_cell as usize,
            exit_cell: (exit_cell >= 0).then_some(exit_cell as usize),
            solid,
            tile_types: raw_tile_types,
            height_field,
            player_position: Vec2::new(player_x, player_y),
            player_yaw,
            enemy_spawns,
            enemy_visual_kinds,
            item_snapshots,
            backpack_items,
            backpack_capacity,
            player_hp,
            player_max_hp,
        },
        live != 0,
    ) {
        Ok(session) => session,
        Err(error) => {
            throw_argument(&mut env, error);
            return 0;
        }
    };
    session
        .runtime
        .sync_campaign_enemy_max_hp(&enemy_max_hp[..enemy_count]);
    for (index, &allied) in campaign_allies[..enemy_count].iter().enumerate() {
        session.runtime.set_campaign_enemy_ally(index, allied);
    }
    if let Err(error) = session
        .runtime
        .restore_player_status_effects(raw_player_status_effects)
    {
        throw_argument(&mut env, error.to_string());
        return 0;
    }
    session.ballistica_solid = raw_ballistica_solid
        .into_iter()
        .map(|value| value != 0)
        .collect();
    session.ballistica_passable = raw_ballistica_passable
        .into_iter()
        .map(|value| value != 0)
        .collect();
    session.ballistica_avoid = raw_ballistica_avoid
        .into_iter()
        .map(|value| value != 0)
        .collect();
    session.static_occupied_cells = static_occupied_cells;

    let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
    if handle <= 0 {
        throw_state(&mut env, "FPS session handle space is exhausted");
        return 0;
    }
    sessions().insert(handle, session);
    handle
}

/// The GPU weapon buffer contains three vertices per triangle, twelve floats
/// per vertex, then three muzzle-socket coordinates. Its length is therefore
/// (triangle_count * 3 * vertex_stride) + metadata, not a multiple of 12.
fn is_valid_gpu_weapon_output_len(output_len: usize) -> bool {
    let triangle_stride = 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
    output_len > GPU_VIEWMODEL_METADATA_FLOATS
        && output_len <= MAX_VIEWMODEL_TRIANGLES * triangle_stride + GPU_VIEWMODEL_METADATA_FLOATS
        && (output_len - GPU_VIEWMODEL_METADATA_FLOATS) % triangle_stride == 0
}

/// Advance Rust gameplay and publish a fixed-size snapshot with up to three enemy billboards.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeStepV2(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    frame_seconds: jfloat,
    move_forward: jfloat,
    move_right: jfloat,
    look_x: jfloat,
    look_y: jfloat,
    lean_axis: jfloat,
    sprint: jboolean,
    trigger_held: jboolean,
    reload_pressed: jboolean,
    flashlight_toggle_pressed: jboolean,
    weapon_switch_pressed: jboolean,
    vertical_input: jint,
    player_defense_skill: jint,
    player_defense_roll_multiplier: jfloat,
    enemy_attack_roll_multipliers: JFloatArray<'_>,
    output: JFloatArray<'_>,
    weapon_output: JFloatArray<'_>,
    profile_output: JFloatArray<'_>,
) -> jlong {
    // A valid packed door version is nonnegative, including zero.
    let started = (!profile_output.is_null()).then(std::time::Instant::now);
    let output_len = match env.get_array_length(&output) {
        Ok(value) => value as usize,
        Err(_) => return -1,
    };
    if !valid_output_len(output_len) {
        throw_argument(&mut env, "FPS state output array has an invalid length");
        return -1;
    }
    let enemy_multiplier_len = match env.get_array_length(&enemy_attack_roll_multipliers) {
        Ok(value) => value as usize,
        Err(_) => return -1,
    };
    if enemy_multiplier_len > MAX_RENDERED_ENEMIES {
        throw_argument(
            &mut env,
            "FPS enemy accuracy modifier snapshot exceeds the enemy limit",
        );
        return -1;
    }
    // The JNI length was validated above; only copy the live prefix.
    let mut enemy_multiplier_scratch = [0.0_f32; MAX_RENDERED_ENEMIES];
    let raw_enemy_attack_roll_multipliers = &mut enemy_multiplier_scratch[..enemy_multiplier_len];
    if env
        .get_float_array_region(
            &enemy_attack_roll_multipliers,
            0,
            raw_enemy_attack_roll_multipliers,
        )
        .is_err()
    {
        return -1;
    }
    let weapon_output_len = match env.get_array_length(&weapon_output) {
        Ok(value) => value as usize,
        Err(_) => return -1,
    };
    if !is_valid_gpu_weapon_output_len(weapon_output_len) {
        throw_argument(
            &mut env,
            "FPS GPU weapon output array has an invalid length",
        );
        return -1;
    }

    let controls = FrameControls {
        move_forward,
        move_right,
        look_x,
        look_y,
        sprint: sprint != 0,
        trigger_held: trigger_held != 0,
    };
    if [
        frame_seconds,
        move_forward,
        move_right,
        look_x,
        look_y,
        lean_axis,
        player_defense_roll_multiplier,
    ]
    .iter()
    .any(|value| !value.is_finite())
    {
        throw_argument(&mut env, "FPS input contains a non-finite value");
        return -1;
    }

    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(&mut env, error);
            return -1;
        }
    };
    // The detached developer camera never drives a combat/physics tick,
    // even if the caller accidentally sends a normal input packet.
    if session.dzek_inspector.is_none() {
        let asleep = session.runtime.incapacitated() || session.runtime.red_moon_cinematic();
        session.manual_lean_target = if asleep {
            0.0
        } else {
            lean_axis.clamp(-1.0, 1.0)
        };
        if let Err(error) = session.step_with_defense(
            f64::from(frame_seconds),
            controls,
            reload_pressed != 0,
            flashlight_toggle_pressed != 0,
            vertical_input,
            FpsHitModifiers {
                player_defense_skill,
                player_defense_roll_multiplier,
                enemy_attack_roll_multipliers: raw_enemy_attack_roll_multipliers,
            },
        ) {
            throw_argument(&mut env, error);
            return -1;
        }
        if weapon_switch_pressed != 0 && !asleep {
            session.switch_weapon();
        }
    }

    if weapon_output_len != session.gpu_weapon_vertices.len() {
        throw_argument(
            &mut env,
            "FPS GPU weapon output array does not match the viewmodel buffer",
        );
        return -1;
    }
    let mut snapshot = session.state_snapshot();
    let pose = ViewmodelPose {
        avatar: session.avatar,
        sight: session.sight,
        idle_seconds: session.jack_idle_seconds,
        shot_elapsed: session.runtime.weapon().cycle_elapsed(),
        recoil: session.runtime.weapon().viewmodel_kick(),
        bob_phase: snapshot[19],
        camera_pitch: snapshot[RENDER_CAMERA_PITCH_INDEX],
        camera_yaw_sway: snapshot[23],
        reload_progress: if session.active_weapon.blade() {
            0.
        } else {
            snapshot[29]
        },
        bolt_cycle: snapshot[BOLT_CYCLE_INDEX],
        muzzle_flash: snapshot[MUZZLE_FLASH_INDEX],
    };
    let mut copied_floats = enemy_multiplier_len;
    match session.update_gpu_weapon_mesh(pose) {
        Ok(true) => {
            // Java owns a persistent vertex array for this session. Only copy
            // when its contents changed, then advertise the new revision.
            if env
                .set_float_array_region(&weapon_output, 0, &session.gpu_weapon_vertices)
                .is_err()
            {
                session.gpu_weapon_key = None;
                return -1;
            }
            copied_floats += weapon_output_len;
            snapshot[WEAPON_GEOMETRY_REVISION_INDEX] = session.gpu_weapon_revision as f32;
        }
        Ok(false) if session.active_weapon.skinned() => {
            // Keep the static VBO resident on Android. Transfer only socket + palette.
            let start = weapon_output_len - GPU_VIEWMODEL_METADATA_FLOATS;
            if env
                .set_float_array_region(
                    &weapon_output,
                    start as i32,
                    &session.gpu_weapon_vertices[start..],
                )
                .is_err()
            {
                return -1;
            }
            copied_floats += GPU_VIEWMODEL_METADATA_FLOATS;
        }
        Ok(false) => {}
        Err(error) => {
            throw_state(&mut env, error.to_string());
            return -1;
        }
    }
    let copied = write_snapshot(&snapshot, &session.enemy_visual_kinds, |offset, data| {
        env.set_float_array_region(&output, offset, data)
    });
    let Ok(count) = copied else {
        return -1;
    };
    copied_floats += count;
    if output_len > OUTPUT_FLOATS {
        let tail_len = output_len - OUTPUT_FLOATS;
        if env
            .set_float_array_region(
                &output,
                OUTPUT_FLOATS as jint,
                &effect_hud_tail(session)[..tail_len],
            )
            .is_err()
        {
            return -1;
        }
        copied_floats += tail_len;
    }
    let version = session.door_panel_version();
    if let Some(start) = started {
        let profile = session
            .profile
            .get_or_insert_with(|| Box::new(crate::frame_profile::Profile::new(start)));
        if let Some(report) = profile.sample(
            start,
            session.last_step_count,
            session.dropped_seconds,
            frame_seconds,
            copied_floats * std::mem::size_of::<jfloat>(),
        ) {
            drop(guard);
            if crate::frame_profile::publish(&env, &profile_output, &report).is_err() {
                return -1;
            }
        }
    }
    version
}

/// Reconcile original campaign cell effects back into the active FPS session.
///
/// Called only when the player enters one or more new legacy cells. The Java
/// adapter owns trap/plant/door callbacks; Rust receives the resulting map,
/// player, selected Mob and Heap state as one validated snapshot.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSyncCampaignSnapshot(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    player_x: jfloat,
    player_y: jfloat,
    player_hp: jint,
    player_alive: jboolean,
    tile_types: JIntArray<'_>,
    solid: JBooleanArray<'_>,
    ballistica_solid: JBooleanArray<'_>,
    ballistica_passable: JBooleanArray<'_>,
    ballistica_avoid: JBooleanArray<'_>,
    static_occupied_cells: JIntArray<'_>,
    enemy_data: JIntArray<'_>,
    item_data: JIntArray<'_>,
    output: JFloatArray<'_>,
) -> jboolean {
    if !player_x.is_finite() || !player_y.is_finite() || player_hp < 0 {
        throw_argument(&mut env, "Campaign player snapshot contains invalid values");
        return 0;
    }

    let output_len = match env.get_array_length(&output) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    if !valid_output_len(output_len) {
        throw_argument(&mut env, "Campaign sync output array has an invalid length");
        return 0;
    }

    let tile_len = match env.get_array_length(&tile_types) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let solid_len = match env.get_array_length(&solid) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let ballistica_solid_len = match env.get_array_length(&ballistica_solid) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let ballistica_passable_len = match env.get_array_length(&ballistica_passable) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let ballistica_avoid_len = match env.get_array_length(&ballistica_avoid) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let static_occupied_len = match env.get_array_length(&static_occupied_cells) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let enemy_len = match env.get_array_length(&enemy_data) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    let item_len = match env.get_array_length(&item_data) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };

    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(&mut env, error);
            return 0;
        }
    };
    let area = session.width * session.height;
    if tile_len != area
        || solid_len != area
        || ballistica_solid_len != area
        || ballistica_passable_len != area
        || ballistica_avoid_len != area
        || static_occupied_len > area
        || !enemy_packet_lengths(enemy_len, Some(session.runtime.enemies().len()))
        || item_len > MAX_RENDERED_ITEMS * ITEM_SNAPSHOT_STRIDE
        || item_len % ITEM_SNAPSHOT_STRIDE != 0
    {
        throw_argument(
            &mut env,
            "Campaign sync snapshot dimensions do not match the active FPS session",
        );
        return 0;
    }

    let buffers = &mut session.sync_buffers;
    let next = &mut buffers.next;
    next.player_position = Vec2::new(player_x, player_y);
    next.player_hp = player_hp;
    next.player_alive = player_alive != 0;
    next.tile_types.resize(area, 0);
    if env
        .get_int_array_region(&tile_types, 0, &mut next.tile_types)
        .is_err()
    {
        return 0;
    }

    // One JNI byte buffer serves all four maps. Their independent decoded
    // values stay staged until every record and the player position validate.
    buffers.raw_flags.resize(area, 0);
    for (array, flags) in [
        (&solid, &mut next.solid),
        (&ballistica_solid, &mut buffers.ballistica_solid),
        (&ballistica_passable, &mut buffers.ballistica_passable),
        (&ballistica_avoid, &mut buffers.ballistica_avoid),
    ] {
        if read_campaign_flags(&env, array, &mut buffers.raw_flags, flags).is_err() {
            return 0;
        }
    }

    let raw = &mut buffers.raw_records;
    raw.resize(static_occupied_len, 0);
    if env
        .get_int_array_region(&static_occupied_cells, 0, raw)
        .is_err()
    {
        return 0;
    }
    if raw.iter().any(|&cell| cell < 0 || cell as usize >= area) {
        throw_argument(
            &mut env,
            "Campaign static actor occupancy contains an invalid cell",
        );
        return 0;
    }
    let occupied = &mut buffers.static_occupied_cells;
    occupied.clear();
    occupied.extend(raw.iter().map(|&cell| cell as usize));
    occupied.sort_unstable();
    occupied.dedup();

    raw.resize(enemy_len, 0);
    if env.get_int_array_region(&enemy_data, 0, raw).is_err() {
        return 0;
    }
    next.enemy_states.clear();
    next.enemy_profiles.clear();
    next.enemy_visual_kinds.clear();
    let Some((enemy_records, enemy_stride)) =
        enemy_packet(raw, Some(session.runtime.enemies().len()))
    else {
        throw_argument(&mut env, "Campaign sync has a malformed enemy packet");
        return 0;
    };
    let enemy_count = enemy_records.len() / enemy_stride;
    let mut enemy_max_hp = [0; MAX_RENDERED_ENEMIES];
    for (index, record) in enemy_records.chunks_exact(enemy_stride).enumerate() {
        let Some(max) = enemy_record_max_hp(record) else {
            throw_argument(&mut env, "Campaign enemy record has invalid max health");
            return 0;
        };
        enemy_max_hp[index] = max;
        let cell_x = record[0];
        let cell_y = record[1];
        let hp = record[2];
        let profile = record[3];
        let visual_kind = record[4];
        if cell_x < 0
            || cell_y < 0
            || cell_x as usize >= session.width
            || cell_y as usize >= session.height
            || hp < 0
            || !is_supported_enemy_profile(profile)
            || !is_supported_enemy_visual_kind(visual_kind)
        {
            throw_argument(&mut env, "Campaign enemy record contains invalid data");
            return 0;
        }
        next.enemy_states.push((
            Vec2::new(cell_x as f32 + 0.5, cell_y as f32 + 0.5),
            hp,
            hp > 0,
        ));
        next.enemy_profiles.push(profile);
        next.enemy_visual_kinds.push(visual_kind);
    }

    raw.resize(item_len, 0);
    if env.get_int_array_region(&item_data, 0, raw).is_err() {
        return 0;
    }
    next.item_snapshots.clear();
    for record in raw.chunks_exact(ITEM_SNAPSHOT_STRIDE) {
        let item = FpsItemSnapshot {
            cell_x: record[0],
            cell_y: record[1],
            kind: record[2],
            count: record[3],
            visual: record[4],
        };
        if item.cell_x < 0
            || item.cell_y < 0
            || item.cell_x as usize >= session.width
            || item.cell_y as usize >= session.height
            || !(0..=7).contains(&item.kind)
            || !(0..=13).contains(&item.visual)
            || item.count <= 0
        {
            throw_argument(&mut env, "Campaign item record contains invalid data");
            return 0;
        }
        next.item_snapshots.push(item);
    }

    if let Err(error) = session.commit_campaign_sync() {
        throw_argument(&mut env, error);
        return 0;
    }
    if enemy_stride == VERSIONED_ENEMY_STRIDE {
        session
            .runtime
            .sync_campaign_enemy_max_hp(&enemy_max_hp[..enemy_count]);
    }

    let snapshot = session.state_snapshot();
    let copied = write_snapshot(&snapshot, &session.enemy_visual_kinds, |offset, data| {
        env.set_float_array_region(&output, offset, data)
    });
    if copied.is_err() {
        return 0;
    }
    if output_len > OUTPUT_FLOATS {
        return env
            .set_float_array_region(
                &output,
                OUTPUT_FLOATS as jint,
                &effect_hud_tail(session)[..output_len - OUTPUT_FLOATS],
            )
            .is_ok() as jboolean;
    }
    1
}

/// Return the cached static world-mesh vertex count for a live FPS session.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWorldMeshVertexCount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jint {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => match jint::try_from(session.world_mesh.vertex_count()) {
            Ok(count) => count,
            Err(_) => {
                throw_state(&mut env, "FPS world mesh exceeds JNI vertex limits");
                -1
            }
        },
        Err(error) => {
            throw_state(&mut env, error);
            -1
        }
    }
}

/// Packed vertex counts and conservative draw bounds, no geometry transfer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWorldUploadLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    bounds: JFloatArray<'_>,
) -> jlong {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    let mesh = &session.world_mesh;
    let Some(car) = mesh.upload_car_vertices() else {
        return -1;
    };
    if env.get_array_length(&bounds).ok()
        != Some(dungeon_render::world_mesh::DRAW_BOUNDS_FLOATS as i32)
        || env
            .set_float_array_region(&bounds, 0, &mesh.draw_bounds())
            .is_err()
    {
        return -1;
    }
    ((mesh.vertex_count() as jlong) << 32) | car as jlong
}

// JNI GetDirectBufferCapacity counts elements of the declared FloatBuffer.
// Refuse unsupported (including heap), read-only and unaligned views.
fn direct_float_address(
    env: &mut JNIEnv<'_>,
    buffer: &JByteBuffer<'_>,
    floats: usize,
) -> Option<*mut f32> {
    if env.get_direct_buffer_capacity(buffer).ok()? < floats
        || env
            .call_method(buffer, "isReadOnly", "()Z", &[])
            .ok()?
            .z()
            .ok()?
    {
        return None;
    }
    let address = env.get_direct_buffer_address(buffer).ok()?.cast::<f32>();
    (address as usize % mem::align_of::<f32>() == 0).then_some(address)
}

/// Render-thread-only borrowed FloatBuffers, in native byte order. Rust writes
/// straight to LibGDX's existing VBO staging allocations and retains no pointers.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCopyWorldUploadDirect(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    terrain: JByteBuffer<'_>,
    car: JByteBuffer<'_>,
    floors: JIntArray<'_>,
    walls: JIntArray<'_>,
) -> jint {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    let mesh = &session.world_mesh;
    let Some(car_vertices) = mesh.upload_car_vertices() else {
        return -1;
    };
    let car_len = car_vertices * dungeon_render::world_mesh::WORLD_VERTEX_STRIDE;
    let terrain_len = mesh.vertices.len() - car_len;
    let Some(terrain_ptr) = direct_float_address(&mut env, &terrain, terrain_len) else {
        return -1;
    };
    let car_ptr = if car_len == 0 {
        if !car.is_null() {
            return -1;
        }
        std::ptr::NonNull::<f32>::dangling().as_ptr()
    } else {
        let Some(ptr) = direct_float_address(&mut env, &car, car_len) else {
            return -1;
        };
        // Distinct slices may be rival views of one Java buffer. Reject overlap.
        let t = terrain_ptr as usize;
        let c = ptr as usize;
        let (Some(t_end), Some(c_end)) = (
            t.checked_add(terrain_len * mem::size_of::<f32>()),
            c.checked_add(car_len * mem::size_of::<f32>()),
        ) else {
            return -1;
        };
        if t < c_end && c < t_end {
            return -1;
        }
        ptr
    };
    let Ok(cells) = env.get_array_length(&floors) else {
        return -1;
    };
    if env.get_array_length(&walls).ok() != Some(cells)
        || (cells != 0 && cells as usize != session.width * session.height)
    {
        return -1;
    }
    let mut tiles = vec![0; cells as usize * 2];
    let (floor, wall) = tiles.split_at_mut(cells as usize);
    if cells > 0
        && (env.get_int_array_region(&floors, 0, floor).is_err()
            || env.get_int_array_region(&walls, 0, wall).is_err())
    {
        return -1;
    }
    // SAFETY: the Java bridge passes native-order, writable direct views owned
    // exclusively by the GL thread for this synchronous call. JNI verified
    // capacities, alignment, non-overlap and live object references above.
    // The zero-length car uses an aligned dangling pointer, never dereferenced.
    let (terrain_out, car_out) = unsafe {
        (
            std::slice::from_raw_parts_mut(terrain_ptr, terrain_len),
            std::slice::from_raw_parts_mut(car_ptr, car_len),
        )
    };
    if mesh
        .write_upload_into(session.width, floor, wall, terrain_out, car_out)
        .is_none()
    {
        return -1;
    }
    car_vertices as jint
}

/// Return the number of trailing car vertices, or -1 on a rejected transfer.
/// Page offsets and JNI lengths count floats. The session mesh stays immutable.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCopyWorldUpload(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    output: JFloatArray<'_>,
    bounds: JFloatArray<'_>,
    floors: JIntArray<'_>,
    walls: JIntArray<'_>,
) -> jint {
    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(&mut env, error);
            return -1;
        }
    };
    let mesh = &session.world_mesh;
    let Ok(cells) = env.get_array_length(&floors) else {
        return -1;
    };
    let expected = dungeon_render::world_mesh::DRAW_BOUNDS_FLOATS as i32;
    if env.get_array_length(&output).ok() != Some(mesh.vertices.len() as i32)
        || env.get_array_length(&bounds).ok() != Some(expected)
        || env.get_array_length(&walls).ok() != Some(cells)
        || (cells != 0 && cells as usize != session.width * session.height)
    {
        throw_argument(&mut env, "FPS upload buffer dimensions do not match");
        return -1;
    }
    // Empty visual tables are used by the training arena.
    let mut tiles = vec![0; cells as usize * 2];
    let (floor, wall) = tiles.split_at_mut(cells as usize);
    if cells > 0
        && (env.get_int_array_region(&floors, 0, floor).is_err()
            || env.get_int_array_region(&walls, 0, wall).is_err())
    {
        return -1;
    }
    let car = mesh.write_upload(session.width, floor, wall, |offset, page| {
        env.set_float_array_region(&output, offset as i32, page)
            .is_ok()
    });
    let Some(count) = car else {
        return -1;
    };
    if env
        .set_float_array_region(&bounds, 0, &mesh.draw_bounds())
        .is_err()
    {
        return -1;
    }
    count as jint
}

/// Reusable per-frame world-space debris buffer; returns the live prefix.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCopyFractureDebris(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    output: JFloatArray<'_>,
) -> jint {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    let Ok(capacity) = env.get_array_length(&output) else {
        return -1;
    };
    let required = session.fracture_debris.float_count() as jint;
    if capacity < required {
        // Report capacity without transforming a single vertex. Java can
        // grow its array and retry; no partial JNI write or wasted geometry.
        return required;
    }
    session.fracture_debris.write_vertices(
        &mut session.fracture_debris_vertices,
        session.interpolation_alpha,
    );
    let data = &session.fracture_debris_vertices;
    if !data.is_empty() && env.set_float_array_region(&output, 0, data).is_err() {
        return -1;
    }
    data.len() as jint
}

struct FractureRecord {
    cell: usize,
    stages: [u8; dungeon_core::door_fracture::STATE_BYTES],
}

// Validate the entire payload before allocating any seeded polygons.
// Shared by session restore and independent 2D projection.
fn decode_fracture_records(data: &[i32]) -> Option<Vec<FractureRecord>> {
    if data.len() > MAX_FRACTURE_WORDS || data.len() % FRACTURE_RECORD_WORDS != 0 {
        return None;
    }
    let mut records = Vec::<FractureRecord>::with_capacity(data.len() / FRACTURE_RECORD_WORDS);
    for words in data.chunks_exact(FRACTURE_RECORD_WORDS) {
        let cell = usize::try_from(words[0]).ok()?;
        if cell >= MAX_MAP_CELLS || records.iter().any(|record| record.cell == cell) {
            return None;
        }
        let mut stages = [0; dungeon_core::door_fracture::STATE_BYTES];
        for (&word, chunk) in words[1..].iter().zip(stages.chunks_exact_mut(4)) {
            let bits = word as u32;
            if bits & (bits >> 1) & 0x5555_5555 != 0 {
                return None;
            }
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        records.push(FractureRecord { cell, stages });
    }
    Some(records)
}

fn read_fracture_words(
    env: &JNIEnv<'_>,
    input: &JIntArray<'_>,
    scratch: &mut [i32; MAX_FRACTURE_WORDS],
) -> Option<usize> {
    let len = usize::try_from(env.get_array_length(input).ok()?).ok()?;
    if len > MAX_FRACTURE_WORDS || len % FRACTURE_RECORD_WORDS != 0 {
        return None;
    }
    env.get_int_array_region(input, 0, &mut scratch[..len])
        .ok()?;
    Some(len)
}

/// Project saved polygons for 2D without creating an FPS session.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFractureProjection(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    world_seed: jlong,
    input: JIntArray<'_>,
) -> jintArray {
    use dungeon_core::door_fracture::{project_saved_stages, PROJECTION_HEIGHT, PROJECTION_WIDTH};
    let mut words = [0; MAX_FRACTURE_WORDS];
    let Some(len) = read_fracture_words(&env, &input, &mut words) else {
        return std::ptr::null_mut();
    };
    let Some(records) = decode_fracture_records(&words[..len]) else {
        return std::ptr::null_mut();
    };
    let mut pixels = Vec::with_capacity(records.len() * PROJECTION_WIDTH * PROJECTION_HEIGHT);
    for record in records {
        let seed = (world_seed as u64) ^ (record.cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let Some(projection) = project_saved_stages(seed, &record.stages) else {
            return std::ptr::null_mut();
        };
        pixels.extend(projection.into_iter().map(i32::from));
    }
    let Ok(output) = env.new_int_array(pixels.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&output, 0, &pixels).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

/// The campaign persists destroyed wood via its existing terrain map.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeClearedWood(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jintArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    let data: Vec<_> = session.cleared_wood.iter().flatten().copied().collect();
    let Ok(output) = env.new_int_array(data.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&output, 0, &data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

/// Compact session state for the original campaign floor's optional save key.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFractureSaveData(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jintArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    let data = session.fracture_save_data();
    let Ok(output) = env.new_int_array(data.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&output, 0, &data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRestoreFractureData(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    input: JIntArray<'_>,
) -> jboolean {
    let mut words = [0; MAX_FRACTURE_WORDS];
    let len = read_fracture_words(&env, &input, &mut words);
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let restored = len.is_some_and(|len| session.restore_fracture_data(&words[..len]));
    session.fracture_enabled = restored;
    restored as jboolean
}

/// Separate experimental fracture revision, independent of slide animation.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFractureRevision(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jlong {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(-1, |session| jlong::from(session.fracture_revision))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFractureMeshData(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jfloatArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    let cells = session.sorted_fracture_cells();
    let mut count = 0usize;
    if session
        .visit_fracture_mesh(&cells, |chunk| {
            count = count.checked_add(chunk.len())?;
            Some(())
        })
        .is_none()
    {
        return std::ptr::null_mut();
    }
    let Ok(count) = jint::try_from(count) else {
        return std::ptr::null_mut();
    };
    let Ok(output) = env.new_float_array(count) else {
        return std::ptr::null_mut();
    };
    let mut offset = 0;
    if session
        .visit_fracture_mesh(&cells, |chunk| {
            env.set_float_array_region(&output, offset, chunk).ok()?;
            offset += jint::try_from(chunk.len()).ok()?;
            Some(())
        })
        .is_none()
        || offset != count
    {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

/// Read door revision and length in one JNI call; unchanged panels need no copy.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDoorPanelVersion(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jlong {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => session.door_panel_version(),
        Err(error) => {
            throw_state(&mut env, error);
            -1
        }
    }
}

/// Copy per-door world transforms and fixed-step open progress into a reusable Java array.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCopyDoorPanelData(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    output: JFloatArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(&mut env, error);
            return 0;
        }
    };
    let output_len = match env.get_array_length(&output) {
        Ok(length) => length as usize,
        Err(_) => return 0,
    };
    if output_len != session.door_panel_data.len() {
        throw_argument(
            &mut env,
            "FPS door panel output array has an invalid length",
        );
        return 0;
    }
    if env
        .set_float_array_region(&output, 0, &session.door_panel_data)
        .is_err()
    {
        return 0;
    }
    1
}

/// Return the Rust controller's forward campaign cell, or -1 when it is outside the map.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFacingCell(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jint {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => session.facing_cell(),
        Err(error) => {
            throw_state(&mut env, error);
            -1
        }
    }
}

/// One optional restore call at Surface entry. The Java adapter only mirrors
/// validated cell IDs for its navigation and acoustic snapshots.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRestoreShelves(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    saved: jint,
    output: JIntArray<'_>,
) -> jint {
    if env.get_array_length(&output).ok() != Some(8) {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let cleared = session.restore_shelves(saved);
    if env.set_int_array_region(&output, 0, &cleared).is_err() {
        return 0;
    }
    i32::from(session.grocery_mask)
}

/// Reset the catch-up accumulator after an Activity pause/resume boundary.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeResetClock(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jboolean {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => {
            session.clock.reset();
            session.profile = None;
            session.previous_render_camera = None;
            session.pending_look_x = 0.0;
            session.pending_look_y = 0.0;
            session.pending_jump = false;
            session.pending_shelf = None;
            session.grocery_pressed = false;
            session.frame_landing = None;
            session.last_step_count = 0.0;
            1
        }
        Err(error) => {
            throw_state(&mut env, error);
            0
        }
    }
}

const LOADOUT_VERSION: jint = 1;
const LOADOUT_WORDS: usize = 2 + 6 * 2;

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCampaignLoadout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jintArray {
    let Some(words) = sessions()
        .get(&handle)
        .map(AndroidFpsSession::campaign_loadout)
    else {
        return std::ptr::null_mut();
    };
    let Ok(array) = env.new_int_array(LOADOUT_WORDS as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&array, 0, &words).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRestoreCampaignLoadout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    array: JIntArray<'_>,
) -> jboolean {
    let mut words = [0; LOADOUT_WORDS];
    if env.get_array_length(&array).ok() != Some(LOADOUT_WORDS as jint)
        || env.get_int_array_region(&array, 0, &mut words).is_err()
    {
        return 0;
    }
    sessions()
        .get_mut(&handle)
        .is_some_and(|session| session.restore_campaign_loadout(words)) as jboolean
}

fn tactical_mapping(
    env: &mut JNIEnv<'_>,
    potions: &JIntArray<'_>,
    scrolls: &JIntArray<'_>,
) -> Option<dungeon_fps::identification::IdentificationBook> {
    use dungeon_fps::identification::{IdentificationBook, IdentificationSnapshot};
    let read = |env: &mut JNIEnv<'_>, array: &JIntArray<'_>| {
        if env.get_array_length(array).ok()? != 13 {
            return None;
        }
        let mut raw = [0; 13];
        env.get_int_array_region(array, 0, &mut raw).ok()?;
        let mut labels = [0; 12];
        for (label, value) in labels.iter_mut().zip(raw) {
            *label = u8::try_from(value).ok()?;
        }
        Some((labels, u16::try_from(raw[12]).ok()?))
    };
    let (potion_labels, known_potions) = read(env, potions)?;
    let (scroll_labels, known_scrolls) = read(env, scrolls)?;
    IdentificationBook::restore(IdentificationSnapshot {
        version: dungeon_fps::identification::SNAPSHOT_VERSION,
        potion_labels,
        scroll_labels,
        known_potions,
        known_scrolls,
    })
    .ok()
}

fn tactical_entry(
    id: u64,
    family: jint,
    appearance: jint,
    quantity: jint,
) -> Option<dungeon_fps::consumable::Entry> {
    use dungeon_fps::consumable::Entry;
    use dungeon_fps::identification::{Appearance, Family};
    use dungeon_fps::tactical_slot::{Item, ItemKind};
    let (family, kind) = match family {
        0 => (Family::Potion, ItemKind::Potion),
        1 => (Family::Scroll, ItemKind::Scroll),
        _ => return None,
    };
    let label = u8::try_from(appearance).ok()?;
    let count = u16::try_from(quantity).ok()?;
    if label >= 12 || count == 0 {
        return None;
    }
    Some(Entry {
        item: Item { id, kind, count },
        appearance: Appearance { family, label },
    })
}

/// Cold-path drink receipt: low byte is revealed identity + 1; upper bits
/// carry authoritative HP after the transaction. A rejected action returns zero.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTacticalDrink(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    potions: JIntArray<'_>,
    scrolls: JIntArray<'_>,
    appearance: jint,
    quantity: jint,
    no_healing: jboolean,
    hero_level: jint,
) -> jlong {
    let Some(book) = tactical_mapping(&mut env, &potions, &scrolls) else {
        return 0;
    };
    let Some(source) = tactical_entry(1, 0, appearance, quantity) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live
        || session.throw_busy()
        || session.runtime.hands_busy()
        || session.runtime.bind_consumables(book, &[source]).is_err()
    {
        return 0;
    }
    let Ok(receipt) = session
        .runtime
        .drink_selected_consumable_with_rules(no_healing != 0, hero_level.clamp(1, 30) as u16)
    else {
        return 0;
    };
    (jlong::from(session.runtime.player_health().vitals().hp().max(0)) << 8)
        | jlong::from(if receipt.stolen {
            127
        } else {
            receipt.identity.code + 1
        })
}

/// One command at start, then poll only while a campaign waterskin is reserved.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWaterskin(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    command: jint,
) -> jint {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    match command {
        0 => session.runtime.waterskin_status(),
        1 if session.live
            && !session.throw_busy()
            && session.ride.is_none()
            && session.surface_vehicle.is_none()
            && !session.runtime.player_controller().falling_into_chasm() =>
        {
            if session.runtime.start_waterskin() {
                1
            } else {
                -1
            }
        }
        2 => {
            session.runtime.finish_waterskin();
            0
        }
        _ => -1,
    }
}

/// Cold-path bridge: import exact saved appearance data and reserve/use in Rust.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTacticalUse(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    potions: JIntArray<'_>,
    scrolls: JIntArray<'_>,
    family: jint,
    appearance: jint,
    quantity: jint,
    target_family: jint,
    target_appearance: jint,
    target_quantity: jint,
) -> jlong {
    let Some(book) = tactical_mapping(&mut env, &potions, &scrolls) else {
        return 0;
    };
    // Family 2 opts into the delayed drink protocol. Older libraries reject
    // it instead of synchronously consuming an incompatible receipt.
    let source_family = if family == 2 { 0 } else { family };
    let Some(source) = tactical_entry(1, source_family, appearance, quantity) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live
        || session.throw_busy()
        || session.runtime.hands_busy()
        || session.ride.is_some()
        || session.surface_vehicle.is_some()
        || session.runtime.player_controller().falling_into_chasm()
    {
        return 0;
    }
    if family == 2 {
        if target_family != -1
            || !(0..=1).contains(&target_appearance)
            || !(1..=30).contains(&target_quantity)
            || session.runtime.weapon().is_reloading()
            || session.runtime.bind_consumables(book, &[source]).is_err()
        {
            return 0;
        }
        return session
            .runtime
            .start_drink(target_appearance != 0, target_quantity as u16)
            .ok()
            .and_then(|token| jlong::try_from(token).ok())
            .unwrap_or(0);
    }
    if family == 0 {
        if session.runtime.bind_consumables(book, &[source]).is_err() {
            return 0;
        }
        return if session.runtime.drink_selected_consumable().is_ok() {
            1
        } else {
            0
        };
    }
    if session.runtime.weapon().is_reloading() {
        return 0;
    }
    // A non-consumable campaign target is validated by its owning inventory.
    // No Java object, pointer, or identity is persisted in the Rust session.
    if target_family == -2 {
        if target_appearance != -1
            || target_quantity != 0
            || session.runtime.bind_consumables(book, &[source]).is_err()
            || session.runtime.tactical_slot_mut().select(0).is_err()
        {
            return 0;
        }
        let seed = (session.world_seed as u64) ^ u64::from(source.appearance.label);
        return session
            .runtime
            .start_campaign_target_scroll(seed)
            .ok()
            .and_then(|token| jlong::try_from(token).ok())
            .unwrap_or(0);
    }
    let target = if target_family == -1 {
        if target_appearance != -1 || target_quantity != 0 {
            return 0;
        }
        if session.runtime.bind_consumables(book, &[source]).is_err() {
            return 0;
        }
        None
    } else {
        let Some(target) = tactical_entry(2, target_family, target_appearance, target_quantity)
        else {
            return 0;
        };
        if session
            .runtime
            .bind_consumables(book, &[source, target])
            .is_err()
        {
            return 0;
        }
        Some(target.appearance)
    };
    // Selection follows an opaque ID on resync; this import explicitly uses source slot 0.
    if session.runtime.tactical_slot_mut().select(0).is_err() {
        return 0;
    }
    let seed = (session.world_seed as u64) ^ u64::from(source.appearance.label);
    match session.runtime.start_scroll(target, seed) {
        Ok(token) => jlong::try_from(token).unwrap_or(0),
        Err(dungeon_fps::consumable::UseError::TargetRequired) => -1,
        Err(_) => 0,
    }
}

/// Activate a prismatic reserve only after Java checks the committed item stack.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRenewPrism(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    level: jint,
) -> jboolean {
    let (Ok(token), Ok(level)) = (u64::try_from(token), u8::try_from(level)) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(session.live && session.runtime.renew_prism(token, level))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmArcaneArmor(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    level: jint,
) -> jboolean {
    let (Ok(token), Ok(level)) = (u64::try_from(token), u8::try_from(level)) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(session.live && session.runtime.confirm_arcane_armor(token, level))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmShielding(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    no_healing: jboolean,
    level: jint,
) -> jboolean {
    let (Ok(token), Ok(level)) = (u64::try_from(token), u16::try_from(level)) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(
        session.live
            && session
                .runtime
                .confirm_shielding(token, no_healing != 0, level),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReconcileBarrier(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    points: jint,
    partial_loss: jfloat,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(session.live && session.runtime.reconcile_barrier(points, partial_loss))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeClaimDivineInspiration(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    tier: jint,
    boosted: jint,
) -> jboolean {
    let (Ok(token), Ok(tier), Ok(boosted)) = (
        u64::try_from(token),
        u8::try_from(tier),
        u8::try_from(boosted),
    ) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(
        session.live
            && session
                .runtime
                .claim_divine_inspiration(token, tier, boosted),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmDread(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    sight: jfloat,
    policies: JFloatArray<'_>,
    output: JFloatArray<'_>,
) -> jboolean {
    let Ok(token) = u64::try_from(token) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let len = session.runtime.enemies().len();
    if !session.live
        || env.get_array_length(&policies).ok() != Some(len as jint)
        || !env.get_array_length(&output).ok().is_some_and(|len| {
            len == DREAD_OUTPUT_FLOATS as jint
                || len == ICY_TOUCH_OUTPUT_FLOATS as jint
                || len == SIGHT_OUTPUT_FLOATS as jint
                || len == SCORE_OUTPUT_FLOATS as jint
        })
    {
        return 0;
    }
    let mut rules = [0.; MAX_RENDERED_ENEMIES];
    if env
        .get_float_array_region(&policies, 0, &mut rules[..len])
        .is_err()
    {
        return 0;
    }
    let mut scratch = std::array::from_fn(|_| FpsEnemySense::default());
    let Ok(senses) = session.enemy_senses(&mut scratch) else {
        return 0;
    };
    if !session
        .runtime
        .confirm_dread(token, sight, &rules[..len], senses)
    {
        return 0;
    }
    let mut words = [0.; MAX_RENDERED_ENEMIES];
    write_dread_readout(session, &mut words);
    u8::from(
        env.set_float_array_region(&output, ANTI_MAGIC_OUTPUT_FLOATS as jint, &words)
            .is_ok(),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRestoreDread(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    sight: jfloat,
    remaining: JFloatArray<'_>,
    output: JFloatArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let len = session.runtime.enemies().len();
    if !session.live
        || env.get_array_length(&remaining).ok() != Some(len as jint)
        || !env.get_array_length(&output).ok().is_some_and(|len| {
            len == DREAD_OUTPUT_FLOATS as jint
                || len == ICY_TOUCH_OUTPUT_FLOATS as jint
                || len == SIGHT_OUTPUT_FLOATS as jint
                || len == SCORE_OUTPUT_FLOATS as jint
        })
    {
        return 0;
    }
    let mut words = [0.; MAX_RENDERED_ENEMIES];
    if env
        .get_float_array_region(&remaining, 0, &mut words[..len])
        .is_err()
        || !session.runtime.restore_dread(sight, &words[..len])
    {
        return 0;
    }
    words.fill(0.);
    write_dread_readout(session, &mut words);
    u8::from(
        env.set_float_array_region(&output, ANTI_MAGIC_OUTPUT_FLOATS as jint, &words)
            .is_ok(),
    )
}

/// Cold, render-aligned aim query for the distinct Siren selection UI.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSirenTarget(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jint {
    let mut guard = sessions();
    let Ok(s) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    let Ok(collision) =
        GridCollision::with_height_field(s.width, s.height, &s.solid, &s.height_field)
    else {
        return -1;
    };
    let Ok(mut ray) = s.runtime.player_controller().aim_ray() else {
        return -1;
    };
    let Ok((_, _, _, origin)) = s.bodycam_camera_pose(ray) else {
        return -1;
    };
    ray.origin = Vec3::new(origin.x, origin.y, origin.z);
    let Ok(wall_distance) = world_surface_distance_with_fractures(
        &s.height_field,
        s.width,
        s.height,
        &s.solid,
        &s.tile_types,
        ray,
        12.0,
        Some(&FractureRayContext {
            panels: &s.world_mesh.door_panels,
            progress: &s.door_progress,
            damaged: &s.fractured_doors,
            wood_scope: s.wood_scope(),
        }),
    ) else {
        return -1;
    };
    s.runtime
        .siren_aim_target(ray, wall_distance, collision)
        .map_or(-1, |slot| slot as jint)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCommitSiren(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    index: jint,
    flags: JIntArray<'_>,
) -> jboolean {
    let (Ok(token), Ok(index)) = (u64::try_from(token), usize::try_from(index)) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(s) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let count = s.runtime.enemies().len();
    if count > MAX_RENDERED_ENEMIES
        || !env
            .get_array_length(&flags)
            .is_ok_and(|len| len as usize == count)
    {
        return 0;
    }
    let mut profiles = [0; MAX_RENDERED_ENEMIES];
    if env
        .get_int_array_region(&flags, 0, &mut profiles[..count])
        .is_err()
    {
        return 0;
    }
    let mut visible = [false; MAX_RENDERED_ENEMIES];
    if let Some(frame) = &s.last_frame {
        for (slot, pose) in visible.iter_mut().zip(&frame.enemies) {
            *slot = pose.alive && pose.visible;
        }
    }
    u8::from(
        s.runtime
            .commit_sirens_song(token, index, &profiles[..count], &visible[..count]),
    )
}

/// Direct exotic codes are deliberately not looked up in the standard map.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveExoticDrink(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    direct_code: jint,
    visual_label: jint,
    quantity: jint,
) -> jlong {
    reserve_exotic_drink(handle, direct_code, visual_label, quantity, false, None)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveTargetedExoticDrink(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    direct_code: jint,
    visual_label: jint,
    quantity: jint,
) -> jlong {
    reserve_exotic_drink(handle, direct_code, visual_label, quantity, true, None)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveAquaticElixir(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    quantity: jint,
    no_healing: jboolean,
    hero_level: jint,
) -> jlong {
    let Ok(level) = u16::try_from(hero_level) else {
        return 0;
    };
    if !(1..=30).contains(&level) {
        return 0;
    }
    reserve_exotic_drink(
        handle,
        dungeon_fps::consumable::ExoticDrinkKind::AquaticRejuvenation as jint,
        4,
        quantity,
        false,
        Some((no_healing != 0, level)),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveHoneyedElixir(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    quantity: jint,
    no_healing: jboolean,
    hero_level: jint,
) -> jlong {
    let Ok(level) = u16::try_from(hero_level) else {
        return 0;
    };
    if !(1..=30).contains(&level) {
        return 0;
    }
    reserve_exotic_drink(
        handle,
        dungeon_fps::consumable::ExoticDrinkKind::HoneyedHealing as jint,
        1,
        quantity,
        false,
        Some((no_healing != 0, level)),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveEarthenArmor(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    quantity: jint,
    label: jint,
    hero_level: jint,
) -> jlong {
    let Ok(level) = u16::try_from(hero_level) else {
        return 0;
    };
    reserve_exotic_drink(
        handle,
        dungeon_fps::consumable::ExoticDrinkKind::EarthenArmor as jint,
        label,
        quantity,
        false,
        Some((false, level)),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeIcyTouchPolicy(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    multipliers: JFloatArray<'_>,
) -> jboolean {
    let Ok(len) = env.get_array_length(&multipliers) else {
        return 0;
    };
    if len < 0 || len as usize > MAX_RENDERED_ENEMIES || token < 0 {
        return 0;
    }
    let mut values = [0f32; MAX_RENDERED_ENEMIES];
    let values = &mut values[..len as usize];
    if env.get_float_array_region(&multipliers, 0, values).is_err() {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live {
        return 0;
    }
    u8::from(if token == 0 {
        session.runtime.set_chill_resistances(values)
    } else {
        session.runtime.confirm_icy_touch(token as u64, values)
    })
}

fn reserve_exotic_drink(
    handle: jlong,
    direct_code: jint,
    visual_label: jint,
    quantity: jint,
    has_target: bool,
    healing_policy: Option<(bool, u16)>,
) -> jlong {
    use dungeon_fps::consumable::ExoticDrinkKind;
    let Ok(code) = u8::try_from(direct_code) else {
        return 0;
    };
    let Ok(kind) = ExoticDrinkKind::try_from(code) else {
        return 0;
    };
    let Ok(label) = u8::try_from(visual_label) else {
        return 0;
    };
    let Ok(count) = u16::try_from(quantity) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live
        || session.throw_busy()
        || session.ride.is_some()
        || session.surface_vehicle.is_some()
        || session.runtime.player_controller().falling_into_chasm()
    {
        return 0;
    }
    let reserved = if let Some((no_healing, level)) = healing_policy {
        match kind {
            ExoticDrinkKind::AquaticRejuvenation => session
                .runtime
                .start_aquatic_elixir(count, no_healing, level),
            ExoticDrinkKind::HoneyedHealing => session
                .runtime
                .start_honeyed_elixir(count, no_healing, level),
            ExoticDrinkKind::EarthenArmor => {
                session.runtime.start_earthen_armor(label, count, level)
            }
            _ => return 0,
        }
    } else if has_target {
        session
            .runtime
            .start_targeted_exotic_drink(kind, label, count)
    } else {
        session.runtime.start_exotic_drink(kind, label, count)
    };
    reserved
        .ok()
        .and_then(|token| jlong::try_from(token).ok())
        .unwrap_or(0)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeBossIntro(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    boss: jint,
    engaged: jboolean,
    now_ns: jlong,
    dismiss: jboolean,
    packet: JFloatArray<'_>,
) -> jint {
    use dungeon_fps::boss_intro::{BossIntro, FLOATS, LAYOUT};
    if env.get_array_length(&packet).ok() != Some(FLOATS as jint) {
        return -1;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    if !BossIntro::supported(session.depth, session.branch, boss) {
        return -1;
    }
    if dismiss != 0 {
        session.boss_intro.dismiss();
        return -1;
    }
    let state = session.boss_intro.sample(engaged != 0, now_ns);
    if state == 1 && env.set_float_array_region(&packet, 0, &LAYOUT).is_err() {
        return -1;
    }
    state
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTacticalScroll(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    action: jint,
) -> jint {
    let Ok(token) = u64::try_from(token) else {
        return -1;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return -1;
    };
    let depth = session.depth;
    let runtime = &mut session.runtime;
    match action {
        0 => {
            if runtime.has_committed_consumable(token) {
                1
            } else if runtime
                .tactical_slot()
                .pending()
                .map(|pending| pending.token)
                == Some(token)
            {
                0
            } else {
                -1
            }
        }
        1 if runtime.acknowledge_scroll_receipt(token) => 1,
        2 if runtime.cancel_identify_scroll(token) => 1,
        5 if token == 0 => runtime.poll_wand_recharge(),
        9 if token == 0 => runtime.poll_artifact_recharge(),
        10 if runtime.confirm_campaign_cleanse(token) => 1,
        6 => runtime
            .exotic_drink_receipt()
            .filter(|receipt| receipt.token == token)
            .map_or(-1, |receipt| jint::from(receipt.kind as u8)),
        7 => runtime
            .exotic_scroll_receipt()
            .filter(|receipt| receipt.token == token)
            .map_or(-1, |receipt| jint::from(receipt.kind as u8)),
        8 => runtime
            .exotic_scroll_receipt()
            .filter(|receipt| receipt.token == token)
            .and_then(|receipt| receipt.kind.passage_destination(depth))
            .unwrap_or(-1),
        // Read the drink identity only from a committed receipt.
        3 | 4 => runtime
            .scroll_receipt()
            .filter(|receipt| {
                receipt.token == token
                    && receipt.consumed.identity.family
                        == if action == 3 {
                            dungeon_fps::identification::Family::Potion
                        } else {
                            dungeon_fps::identification::Family::Scroll
                        }
            })
            .map_or(-1, |receipt| {
                if receipt.consumed.stolen {
                    127
                } else {
                    jint::from(receipt.consumed.identity.code) + 1
                }
            }),
        _ => -1,
    }
}

/// Direct exotic codes are deliberately not looked up in the standard map.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveExoticScroll(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    direct_code: jint,
    visual_label: jint,
    quantity: jint,
    psionic_resistance: JFloatArray,
) -> jlong {
    use dungeon_fps::runtime::ExoticScrollKind;
    let Ok(code) = u8::try_from(direct_code) else {
        return 0;
    };
    let Ok(kind) = ExoticScrollKind::try_from(code) else {
        return 0;
    };
    let Ok(label) = u8::try_from(visual_label) else {
        return 0;
    };
    let Ok(count) = u16::try_from(quantity) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live
        || session.throw_busy()
        || session.ride.is_some()
        || session.surface_vehicle.is_some()
        || session.runtime.player_controller().falling_into_chasm()
    {
        return 0;
    }
    let seed = (session.world_seed as u64) ^ u64::from(label);
    let result = if kind == ExoticScrollKind::PsionicBlast {
        if psionic_resistance.is_null() {
            return 0;
        }
        let Ok(len) = env.get_array_length(&psionic_resistance) else {
            return 0;
        };
        let mut values = [0.0; 1 + 2 * MAX_RENDERED_ENEMIES];
        let Ok(len) = usize::try_from(len) else {
            return 0;
        };
        if len > values.len()
            || env
                .get_float_array_region(&psionic_resistance, 0, &mut values[..len])
                .is_err()
        {
            return 0;
        }
        session
            .runtime
            .start_psionic_scroll(label, count, seed, &values[..len])
    } else {
        session
            .runtime
            .start_exotic_scroll(kind, label, count, seed)
    };
    result
        .ok()
        .and_then(|token| jlong::try_from(token).ok())
        .unwrap_or(0)
}

/// Quick-slot texture groups are recomputed only when the presentation key changes.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeHotbarPlan(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    visible: jint,
    sources: jint,
) -> jint {
    dungeon_fps::hotbar::draw_plan(visible as u32, sources as u32) as jint
}

/// One immutable field HUD packet per mode. No session lock or frame JNI.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFieldHudLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    blade: jboolean,
    output: JFloatArray<'_>,
) -> jboolean {
    use dungeon_fps::hud_layout::{
        extended_hud_layout, styled_blade_hud, BLADE_STYLE_HUD_FLOATS, EXTENDED_HUD_FLOATS,
        FIELD_HUD_FLOATS,
    };
    let Ok(len) = env.get_array_length(&output) else {
        return 0;
    };
    if blade != 0 && len as usize == BLADE_STYLE_HUD_FLOATS {
        return env
            .set_float_array_region(&output, 0, &styled_blade_hud())
            .is_ok() as jboolean;
    }
    if len as usize != FIELD_HUD_FLOATS && len as usize != EXTENDED_HUD_FLOATS {
        return 0;
    }
    let packet = extended_hud_layout(blade != 0);
    env.set_float_array_region(&output, 0, &packet[..len as usize])
        .is_ok() as jboolean
}

/// Adaptive firearm HUD, cached by the platform adapter.
#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeClawLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    scale: jfloat,
    alpha: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    use dungeon_fps::hud_layout::{claw_layout, valid_claw_length};
    let Ok(len) = env.get_array_length(&output) else {
        return 0;
    };
    if !valid_claw_length(len as usize) {
        return 0;
    }
    let Some(packet) = claw_layout(
        [width as f32, height as f32],
        [left as f32, top as f32, right as f32, bottom as f32],
        scale,
        alpha,
    ) else {
        return 0;
    };
    env.set_float_array_region(&output, 0, &packet[..len as usize])
        .is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeClawTouch(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    layout: JFloatArray<'_>,
    x: jfloat,
    y: jfloat,
    enabled: jint,
    occupied: jint,
) -> jint {
    use dungeon_fps::hud_layout::{claw_touch, valid_claw_length, CLAW_FLOATS, CLAW_INPUT_FLOATS};
    let mut packet = [0.0; CLAW_FLOATS];
    let Ok(len) = env.get_array_length(&layout) else {
        return -1;
    };
    if !valid_claw_length(len as usize)
        || env
            .get_float_array_region(&layout, 0, &mut packet[..CLAW_INPUT_FLOATS])
            .is_err()
    {
        return -1;
    }
    claw_touch(&packet, x, y, enabled as u32, occupied as u32)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeClawStick(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    right: jfloat,
    forward: jfloat,
    sprint: jboolean,
) -> jlong {
    let (axis, sprint) = dungeon_fps::hud_layout::claw_stick(right, forward, sprint != 0);
    let r = (axis[0] * 32767.0).round() as i16 as u16;
    let f = (axis[1] * 32767.0).round() as i16 as u16;
    i64::from(r) | (i64::from(f) << 16) | (i64::from(sprint) << 32)
}

/// One static health silhouette per scene. ID is the campaign HeroClass operatorId.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeOperatorHealthMesh(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jint,
    output: JFloatArray<'_>,
) -> jint {
    upload_health_mesh(env, id, output)
}

/// Cold-path immutable paper-doll triangle stream.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWolfHealthMesh(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    output: JFloatArray<'_>,
) -> jint {
    upload_health_mesh(env, 7, output)
}

fn upload_health_mesh(env: JNIEnv<'_>, id: i32, output: JFloatArray<'_>) -> jint {
    use dungeon_fps::wolf_health::{operator_mesh, MESH_CAPACITY};
    if env.get_array_length(&output).ok() != Some(MESH_CAPACITY as i32) {
        return 0;
    }
    let mesh = operator_mesh(id);
    if mesh.len() > MESH_CAPACITY || env.set_float_array_region(&output, 0, &mesh).is_err() {
        return 0;
    }
    mesh.len() as jint
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWolfHealthStyle(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    hp_ratio: jfloat,
    flash_seconds: jfloat,
) -> jlong {
    dungeon_fps::wolf_health::style(hp_ratio, flash_seconds) as jlong
}

/// Resolve a wheel choice on pointer release.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTacticalWheelChoice(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    mask: jint,
    x: jfloat,
    y: jfloat,
) -> jint {
    let Ok(mask) = u8::try_from(mask) else {
        return -1;
    };
    dungeon_fps::tactical_slot::wheel_choice(mask, x, y).map_or(-1, jint::from)
}

/// Stateless input classifier; called at hold threshold and on release.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeTacticalGesture(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    seconds: jfloat,
    dx: jfloat,
    dy: jfloat,
    mask: jint,
    selected: jint,
) -> jint {
    use dungeon_fps::tactical_slot::{quick_decision, QuickDecision};
    let Ok(mask) = u8::try_from(mask) else {
        return -1;
    };
    let selected = u8::try_from(selected).unwrap_or(u8::MAX);
    match quick_decision(seconds, dx, dy, mask, selected) {
        QuickDecision::Cancel => -1,
        QuickDecision::Wheel => -2,
        QuickDecision::ThrowUnavailable => -3,
        QuickDecision::Select(index) => jint::from(index),
        QuickDecision::Use(index) => 8 + jint::from(index),
    }
}

/// Developer-only item grant validation; no frame ABI or RNG changes.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDevGrant(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    enabled: jboolean,
    alive: jboolean,
    family: jint,
    code: jint,
    count: jint,
) -> jint {
    let Some(grant) =
        dungeon_fps::dev_console::grant(enabled != 0, alive != 0, family, code, count)
    else {
        return 0;
    };
    // The legacy grant API is process-wide. Deny issuance during a live duel.
    if sessions()
        .values_mut()
        .any(|s| s.runtime.reject_duel_grant())
    {
        return 0;
    }
    jint::from(grant.count)
}

/// Preview an atlas sprite without spending an inventory item or casting magic.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDevPreview(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    enabled: jboolean,
    label: jint,
    tint: jint,
) -> jboolean {
    use dungeon_fps::rune_fx::RuneTint;
    let Ok(label) = u8::try_from(label) else {
        return 0;
    };
    if enabled == 0 || label >= 24 {
        return 0;
    }
    let tint = match tint {
        0 => RuneTint::Ember,
        1 => RuneTint::Violet,
        2 => RuneTint::Azure,
        3 => RuneTint::Gold,
        4 => RuneTint::Emerald,
        _ => return 0,
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live || session.active_weapon.skinned() || session.runtime.weapon().is_reloading() {
        return 0;
    }
    let seed = (session.world_seed as u64) ^ u64::from(label);
    u8::from(session.runtime.preview_rune_fx(seed, label, tint))
}

/// Cold-path DEV orbit command. The player controller and gameplay snapshot
/// are deliberately untouched; Java pauses the same way as the DEV console.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDzekInspect(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    action: jint,
    dx: jfloat,
    dy: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if action == -1 {
        session.dzek_inspector = None;
        return 1;
    }
    let Some((origin, yaw)) = dzek_inspection_origin(session) else {
        return 0;
    };
    let mut inspector = match action {
        0 => DzekInspector::new(yaw),
        _ => match session.dzek_inspector {
            Some(value) => value,
            None => return 0,
        },
    };
    match action {
        0 => {}
        4 | 5 => inspector.switch_view(
            action == 5,
            origin,
            yaw,
            &session.height_field,
            &session.solid,
        ),
        _ if inspector.command(action, dx, dy) => {}
        _ => return 0,
    }
    write_dzek_inspection(&env, &output, session, inspector, origin, yaw)
}

fn dzek_inspection_origin(session: &AndroidFpsSession) -> Option<([f32; 3], f32)> {
    let controller = session.runtime.player_controller();
    if !session.live
        || (session.operator.is_none() && session.avatar != ViewmodelAvatar::BlackWolfDzek)
        || !controller.grounded()
        || !session.runtime.player_health().vitals().is_alive()
    {
        return None;
    }
    let p = controller.position();
    Some((
        [p.x, p.y, controller.floor_height()],
        controller.yaw_radians(),
    ))
}

fn write_dzek_inspection(
    env: &JNIEnv<'_>,
    output: &JFloatArray<'_>,
    session: &mut AndroidFpsSession,
    inspector: DzekInspector,
    origin: [f32; 3],
    yaw: f32,
) -> jboolean {
    let Ok(length) = env.get_array_length(output) else {
        return 0;
    };
    let length = length as usize;
    if !matches!(
        length,
        dzek_inspector::FRAME_FLOATS | dzek_inspector::LEGACY_FRAME_FLOATS
    ) {
        return 0;
    }
    let mut frame = inspector.frame(origin, yaw, &session.height_field, &session.solid);
    if session.operator.is_some() {
        let Ok(ray) = session.runtime.player_controller().aim_ray() else {
            return 0;
        };
        dzek_inspector::fit_field_body(&mut frame, ray.origin.z - origin[2]);
    }
    if env
        .set_float_array_region(output, 0, &frame[..length])
        .is_err()
    {
        return 0;
    }
    session.dzek_inspector = Some(inspector);
    1
}

/// Update all free-flight axes in a single call; never step the paused game.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDzekFly(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    seconds: jfloat,
    forward: jfloat,
    right: jfloat,
    up: jfloat,
    look_x: jfloat,
    look_y: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let Some((origin, yaw)) = dzek_inspection_origin(session) else {
        return 0;
    };
    let Some(mut inspector) = session.dzek_inspector else {
        return 0;
    };
    if !inspector.fly(
        seconds,
        [forward, right, up],
        [look_x, look_y],
        origin[2],
        &session.height_field,
    ) {
        return 0;
    }
    write_dzek_inspection(&env, &output, session, inspector, origin, yaw)
}

/// Copy the full owner-authored body once on demand, never per frame.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDzekBody(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jfloatArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    if (session.operator.is_none() && session.avatar != ViewmodelAvatar::BlackWolfDzek)
        || session.dzek_inspector.is_none()
    {
        return std::ptr::null_mut();
    }
    let field_body = session
        .operator
        .map(|op| dungeon_render::operator::body(op.species));
    let data = match field_body.as_deref() {
        Some(vertices) => vertices,
        None => dzek_inspector::body_vertices(),
    };
    let Ok(output) = env.new_float_array(data.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

/// Add ammunition to the currently active Rust weapon.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeAddReserveAmmo(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    amount: jint,
) -> jint {
    if amount <= 0 {
        return 0;
    }
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => session
            .runtime
            .add_reserve_ammo(amount.min(i32::from(u16::MAX)) as u16)
            as jint,
        Err(error) => {
            throw_state(&mut env, error);
            -1
        }
    }
}

/// Cold save/restore path; no change to the per-frame ABI.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRealtimeStatus(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    words: JLongArray<'_>,
    restore: jboolean,
) -> jboolean {
    let Ok(len) = env.get_array_length(&words) else {
        return 0;
    };
    let len = len as usize;
    if !FpsRuntime::accepts_player_effect_snapshot_words(len) {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if restore != 0 {
        let mut raw = [0; FpsRuntime::PLAYER_EFFECT_SNAPSHOT_WORDS];
        if env
            .get_long_array_region(&words, 0, &mut raw[..len])
            .is_err()
        {
            return 0;
        }
        u8::from(
            session
                .runtime
                .restore_player_effect_snapshot(&raw.map(|word| word as u64)[..len])
                .is_ok(),
        )
    } else {
        let raw = session
            .runtime
            .player_effect_snapshot()
            .map(|word| word as jlong);
        u8::from(env.set_long_array_region(&words, 0, &raw[..len]).is_ok())
    }
}

/// Query clipped contiguous map spans only upon entering a different cell.
/// The campaign retains ownership of the fog/discoverable arrays.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMagicalSightSpans(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    player_cell: jint,
    output: JIntArray<'_>,
) -> jint {
    const RADIUS: usize = FpsRuntime::MAGICAL_SIGHT_RADIUS;
    const WORDS: usize = (RADIUS * 2 + 1) * 2;
    if env.get_array_length(&output).ok() != Some(WORDS as jint) {
        return 0;
    }
    let mut spans = [0; WORDS];
    let mut used = 0;
    {
        let mut guard = sessions();
        let Ok(session) = get_session_mut(&mut guard, handle) else {
            return 0;
        };
        let Ok(cell) = usize::try_from(player_cell) else {
            return 0;
        };
        if !session.live
            || session.runtime.magical_sight_remaining() <= 0.0
            || cell >= session.width * session.height
        {
            return 0;
        }
        let x = cell % session.width;
        let y = cell / session.width;
        for row in y.saturating_sub(RADIUS)..=(y + RADIUS).min(session.height - 1) {
            let extent =
                dungeon_core::visibility::discoverable_horizontal_radius(RADIUS, y.abs_diff(row));
            let left = x.saturating_sub(extent);
            let right = (x + extent).min(session.width - 1);
            spans[used] = (row * session.width + left) as jint;
            spans[used + 1] = (right - left + 1) as jint;
            used += 2;
        }
    }
    if env.set_int_array_region(&output, 0, &spans[..used]).is_ok() {
        (used / 2) as jint
    } else {
        0
    }
}

/// Only a legacy campaign mutation can interrupt the Rust-owned countdown.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReconcileCampaignCripple(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    remaining: jfloat,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(
        session
            .runtime
            .reconcile_campaign_cripple(remaining)
            .is_ok(),
    )
}

fn challenge_mesh(session: &AndroidFpsSession) -> Vec<f32> {
    let cells = session.runtime.challenge_cells();
    let mut vertices = Vec::with_capacity(cells.len().saturating_mul(42));
    for &cell in cells {
        if session.tile_types[cell] == 0 || session.solid[cell] {
            continue;
        }
        let (x, y) = (cell % session.width, cell / session.width);
        let x1 = x as f32 + 0.025;
        let y1 = y as f32 + 0.025;
        let x2 = x as f32 + 0.975;
        let y2 = y as f32 + 0.975;
        for (neighbor, ax, ay, bx, by) in [
            ((x > 0).then(|| cell - 1), x1, y1, x1, y2),
            ((x + 1 < session.width).then_some(cell + 1), x2, y1, x2, y2),
            ((y > 0).then(|| cell - session.width), x1, y1, x2, y1),
            (
                (y + 1 < session.height).then_some(cell + session.width),
                x1,
                y2,
                x2,
                y2,
            ),
        ] {
            if neighbor.is_some_and(|n| {
                cells.binary_search(&n).is_ok() && !session.solid[n] && session.tile_types[n] != 0
            }) {
                continue;
            }
            let (Some(a), Some(b)) = (
                session.height_field.floor_at(ax, ay),
                session.height_field.floor_at(bx, by),
            ) else {
                continue;
            };
            let mut point =
                |x, y, z, alpha| vertices.extend_from_slice(&[x, y, z, 1.0, 0.10, 0.035, alpha]);
            let az = a.height + 0.035;
            let bz = b.height + 0.035;
            point(ax, ay, az, 0.74);
            point(bx, by, bz, 0.74);
            point(bx, by, bz + 0.37, 0.03);
            point(ax, ay, az, 0.74);
            point(bx, by, bz + 0.37, 0.03);
            point(ax, ay, az + 0.37, 0.03);
        }
    }
    vertices
}

/// Cold Rust-produced boundary; reuse the same GL mesh until the next cast.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeChallengeMesh(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jfloatArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    let vertices = challenge_mesh(session);
    let Ok(out) = env.new_float_array(vertices.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&out, 0, &vertices).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

/// Commit only after the legacy backpack still owns the exact scroll.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmChallenge(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    blocking: JBooleanArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let Ok(grid) = dungeon_core::grid::Grid::new(session.width, session.height) else {
        return 0;
    };
    if token <= 0 || env.get_array_length(&blocking).ok() != Some(grid.area() as i32) {
        return 0;
    }
    let mut raw = vec![0; grid.area()];
    if env
        .get_boolean_array_region(&blocking, 0, &mut raw)
        .is_err()
    {
        return 0;
    }
    let los: Vec<bool> = raw.into_iter().map(|cell| cell != 0).collect();
    u8::from(session.runtime.confirm_challenge(
        token as u64,
        dungeon_fps::runtime::ChallengeTerrain {
            grid,
            depth: session.depth,
            blocking: &los,
            passable: &session.ballistica_passable,
            avoid: &session.ballistica_avoid,
        },
    ))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeChallengeStatus(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    cell: jint,
) -> jfloat {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0.0;
    };
    if cell >= 0 && !session.runtime.challenge_protects(cell as usize) {
        return 0.0;
    }
    session.runtime.challenge_remaining()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeChallengeSnapshot(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jintArray {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return std::ptr::null_mut();
    };
    if session.runtime.challenge_remaining() <= 0.0 {
        return std::ptr::null_mut();
    }
    let cells = session.runtime.challenge_cells();
    let mut packet = Vec::with_capacity(cells.len() + 1);
    packet.push(session.runtime.challenge_remaining().to_bits() as i32);
    packet.extend(cells.iter().map(|&cell| cell as i32));
    let Ok(out) = env.new_int_array(packet.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&out, 0, &packet).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeRestoreChallenge(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    packet: JIntArray<'_>,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let Ok(grid) = dungeon_core::grid::Grid::new(session.width, session.height) else {
        return 0;
    };
    let Ok(len) = env.get_array_length(&packet) else {
        return 0;
    };
    if len < 2 || len as usize > grid.area() + 1 {
        return 0;
    }
    let mut data = vec![0; len as usize];
    if env.get_int_array_region(&packet, 0, &mut data).is_err() {
        return 0;
    }
    let cells = data[1..].iter().map(|&cell| cell as usize).collect();
    u8::from(
        session
            .runtime
            .restore_challenge(grid, f32::from_bits(data[0] as u32), cells),
    )
}

/// Cold receipt callback for campaign-owned level-up progression.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSyncPotionVitals(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    hp: jint,
    max_hp: jint,
) -> jboolean {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    u8::from(session.runtime.sync_campaign_player_vitals(hp, max_hp))
}

/// Restore Rust-owned player HP without reviving an already-dead operator.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeHealPlayer(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    amount: jint,
) -> jint {
    if amount <= 0 {
        return 0;
    }
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => session.runtime.heal_player(amount),
        Err(error) => {
            throw_state(&mut env, error);
            -1
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeUseMedkit(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    amount: jint,
) -> jint {
    get_session_mut(&mut sessions(), handle).map_or(0, |s| s.runtime.use_medkit(amount))
}

/// Bind the actual campaign class once at session creation. No per-frame JNI call.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSetBlackWolfDzek(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    enabled: jboolean,
) -> jboolean {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => {
            let avatar = if enabled != 0 {
                ViewmodelAvatar::BlackWolfDzek
            } else {
                ViewmodelAvatar::Standard
            };
            if session.avatar != avatar {
                session.avatar = avatar;
                session.dzek_inspector = None;
                session.dzek_motion = DzekMotion::default();
                session.viewmodel_lag = BodycamViewmodelLag::default();
                session.previous_render_camera = None;
                session.gpu_weapon_key = None;
            }
            1
        }
        Err(error) => {
            throw_state(&mut env, error);
            0
        }
    }
}

/// Set the cosmetic tavern roll scale independently of gameplay status.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSetTavernRollScale(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    scale: jfloat,
) -> jboolean {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => {
            session.tavern_roll_scale = if scale.is_finite() {
                scale.clamp(0.0, 1.0)
            } else {
                0.0
            };
            1
        }
        Err(error) => {
            throw_state(&mut env, error);
            0
        }
    }
}

/// Set the bounded experimental tavern effect without changing the nativeStep ABI.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeSetTavernImpairment(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    strength: jint,
) -> jboolean {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => {
            session.tavern_strength =
                strength.clamp(0, i32::from(FpsRuntime::MAX_TAVERN_IMPAIRMENT)) as u8;
            session
                .runtime
                .set_tavern_impairment(session.tavern_strength);
            1
        }
        Err(error) => {
            throw_state(&mut env, error);
            0
        }
    }
}

/// Release a session handle. Repeated closes are safe.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDestroy(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    sessions().remove(&handle);
}

#[cfg(test)]
mod world_surface_ray_tests {
    use super::*;

    #[test]
    fn legacy_transitions_get_stairs_and_removed_exit_returns_to_flat() {
        let width = 5;
        let height = 5;
        let area = width * height;
        let solid = vec![false; area];
        let mut tiles = vec![1; area];
        tiles[6] = 7;
        tiles[18] = 8;
        let base = HeightField::flat(width, height, 0.0, 2.8).unwrap();
        let field = campaign_stair_field(width, height, &solid, &tiles, &base, None).unwrap();
        assert!(field.stair_profiles()[6].is_some());
        assert!(field.floor_heights()[18] < 0.0);
        assert!(field.stair_profiles()[18].is_some());
        for depth in [1, 2] {
            let live =
                campaign_stair_field(width, height, &solid, &tiles, &base, Some(depth)).unwrap();
            for cell in [6, 18] {
                let lift = dungeon_core::lift_lab::campaign_stop(depth, tiles[cell]).is_some();
                assert_eq!(live.stair_profiles()[cell].is_none(), lift);
            }
        }
        tiles[18] = 1;
        let changed = campaign_stair_field(width, height, &solid, &tiles, &base, None).unwrap();
        assert!(changed.stair_profiles()[18].is_none());
        assert_eq!(changed.floor_heights()[18], 0.0);
    }

    fn flat_height_field(width: usize, height: usize) -> HeightField {
        HeightField::flat(width, height, 0.0, 2.8).unwrap()
    }

    #[test]
    fn viewmodel_muzzle_is_reprojected_without_changing_its_screen_ray() {
        let camera = CameraVec3::new(4.5, 5.5, 0.55);
        let rendered_muzzle = CameraVec3::new(6.7, 5.95, 0.18);
        let projected = project_muzzle_to_near_camera_plane(camera, rendered_muzzle, 0.14).unwrap();

        let original = [
            rendered_muzzle.x - camera.x,
            rendered_muzzle.y - camera.y,
            rendered_muzzle.z - camera.z,
        ];
        let actual = [
            projected.x - camera.x,
            projected.y - camera.y,
            projected.z - camera.z,
        ];
        let original_length =
            (original[0] * original[0] + original[1] * original[1] + original[2] * original[2])
                .sqrt();
        let actual_length =
            (actual[0] * actual[0] + actual[1] * actual[1] + actual[2] * actual[2]).sqrt();
        let cross = [
            original[1] * actual[2] - original[2] * actual[1],
            original[2] * actual[0] - original[0] * actual[2],
            original[0] * actual[1] - original[1] * actual[0],
        ];
        let angular_error = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2])
            .sqrt()
            / (original_length * actual_length);

        assert!((actual_length - 0.14).abs() < 0.0001);
        assert!(
            angular_error < 0.0001,
            "muzzle screen ray changed: {angular_error}"
        );
        assert!(actual_length < original_length * 0.1);
    }

    #[test]
    fn steep_rays_stop_at_the_floor_and_ceiling_planes() {
        let width = 7;
        let height = 7;
        let solid = vec![false; width * height];
        let field = flat_height_field(width, height);
        let origin = Vec3::new(3.5, 3.5, 1.36);
        let downward = AimRay::from_angles(origin, 0.0, -1.0).unwrap();
        let upward = AimRay::from_angles(origin, 0.0, 1.0).unwrap();

        let tiles = vec![1; width * height];
        let floor = world_surface_distance(&field, width, height, &solid, &tiles, downward, 4.0)
            .unwrap()
            .unwrap();
        let ceiling = world_surface_distance(&field, width, height, &solid, &tiles, upward, 4.0)
            .unwrap()
            .unwrap();

        assert!((floor - 1.36 / 1.0f32.sin()).abs() < 0.002);
        assert!((ceiling - (2.8 - 1.36) / 1.0f32.sin()).abs() < 0.002);
    }

    #[test]
    fn wall_only_occludes_a_ray_inside_its_vertical_extent() {
        let width = 7;
        let height = 7;
        let mut solid = vec![false; width * height];
        solid[3 * width + 3] = true;
        let field = flat_height_field(width, height);
        let inside = AimRay::from_angles(Vec3::new(3.5, 2.5, 1.36), 0.0, 0.0).unwrap();
        let above = AimRay::from_angles(Vec3::new(3.5, 2.5, 3.0), 0.0, -0.05).unwrap();
        let mut tiles = vec![1; width * height];
        tiles[3 * width + 3] = 4;

        let wall =
            world_surface_distance(&field, width, height, &solid, &tiles, inside, 5.0).unwrap();
        assert!((wall.unwrap() - 0.5).abs() < 0.001);

        let above_wall =
            world_surface_distance(&field, width, height, &solid, &tiles, above, 5.0).unwrap();
        assert!(above_wall.is_none());
    }

    #[test]
    fn horizontal_shots_pass_over_chasms_but_still_stop_at_real_walls() {
        let width = 5;
        let height = 7;
        let mut solid = vec![false; width * height];
        let mut tiles = vec![1; width * height];
        let chasm = 3 * width + 2;
        solid[chasm] = true; // movement collision intentionally blocks pits
        tiles[chasm] = 0; // Terrain.CHASM
        let field = flat_height_field(width, height);
        let ray = AimRay::from_angles(Vec3::new(2.5, 1.5, 1.36), 0.0, 0.0).unwrap();

        let clear =
            world_surface_distance(&field, width, height, &solid, &tiles, ray, 5.0).unwrap();
        assert!(
            clear.is_none(),
            "a chasm must not become an invisible bullet wall"
        );

        let wall = 5 * width + 2;
        solid[wall] = true;
        tiles[wall] = 4; // Terrain.WALL
        let blocked =
            world_surface_distance(&field, width, height, &solid, &tiles, ray, 5.0).unwrap();
        assert!((blocked.unwrap() - 3.5).abs() < 0.001);
    }

    #[test]
    fn descending_shot_ignores_the_chasm_rim_and_hits_floor_beyond_it() {
        let width = 9;
        let height = 6;
        let mut solid = vec![false; width * height];
        let mut tiles = vec![1; width * height];
        let chasm = 3 * width + 2;
        solid[chasm] = true;
        tiles[chasm] = 0;
        let field = flat_height_field(width, height);
        let ray = AimRay::from_angles(Vec3::new(2.5, 1.5, 1.36), 0.0, -0.4).unwrap();

        let hit = world_surface_distance(&field, width, height, &solid, &tiles, ray, 5.0)
            .unwrap()
            .unwrap();
        let expected_floor_distance = 1.36 / 0.4_f32.sin();
        assert!((hit - expected_floor_distance).abs() < 0.002);
        assert!(
            hit > 2.7,
            "the shot must travel beyond the chasm before hitting floor"
        );
    }

    #[test]
    fn ray_passes_over_a_low_wall_and_stops_at_a_later_full_height_wall() {
        let width = 8;
        let height = 8;
        let mut solid = vec![false; width * height];
        solid[3 * width + 3] = true;
        solid[5 * width + 3] = true;
        let mut floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        // The first wall is deliberately short; the second remains full height.
        floors[3 * width + 3] = 2.0;
        let field =
            HeightField::new(width, height, floors, ceilings, vec![None; width * height]).unwrap();
        let ray = AimRay::from_angles(Vec3::new(3.5, 2.5, 1.36), 0.0, 0.0).unwrap();

        let mut tiles = vec![1; width * height];
        tiles[3 * width + 3] = 4;
        tiles[5 * width + 3] = 4;
        let hit = world_surface_distance(&field, width, height, &solid, &tiles, ray, 5.0)
            .unwrap()
            .unwrap();
        assert!((hit - 2.5).abs() < 0.001);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dm100_campaign_profile_uses_original_magic_bolt_damage_range() {
        let config = enemy_config_from_snapshot(3, 9);

        assert_eq!(config.attack_style, EnemyAttackStyle::MagicBolt);
        assert_eq!(config.attack_windup_seconds, 1.0);
        assert_eq!(config.attack_skill, 11);
        assert_eq!(config.attack_damage_range, Some((3, 10)));
        assert_eq!(config.melee_damage_range, Some((2, 8)));
    }

    #[test]
    fn realtime_hud_extension_preserves_historical_frame_size() {
        assert!(valid_output_len(OUTPUT_FLOATS));
        assert!(valid_output_len(EXTENDED_OUTPUT_FLOATS));
        assert!(valid_output_len(SIGHT_OUTPUT_FLOATS));
        assert!(!valid_output_len(SIGHT_OUTPUT_FLOATS + 1));
        assert!(valid_output_len(SCORE_OUTPUT_FLOATS));
        assert!(!valid_output_len(OUTPUT_FLOATS + 1));
        assert!(!valid_output_len(OUTPUT_FLOATS - 1));
        assert_eq!(EXTENDED_OUTPUT_FLOATS - OUTPUT_FLOATS, 5);
        assert!(valid_output_len(LULLABY_OUTPUT_FLOATS));
        assert!(!valid_output_len(EXTENDED_OUTPUT_FLOATS + 1));
        assert!(valid_output_len(SCANNER_OUTPUT_FLOATS));
        assert!(!valid_output_len(SCANNER_OUTPUT_FLOATS - 1));
    }

    #[test]
    fn sparse_frame_keeps_offsets_and_restores_both_sprite_banks() {
        let mut source = [2.; OUTPUT_FLOATS];
        let mut target = [-1.; OUTPUT_FLOATS];
        source[DEBRIS_COUNT] = 3.;
        let pellet_header = DEBRIS_START + 3 * DEBRIS_STRIDE;
        source[pellet_header] = 2.;
        let end = pellet_header + PELLET_FX_HEADER + 2 * PELLET_FX_STRIDE;
        for kinds in [&[3, 7], &[1, 7], &[3, 7], &[7, 1]] {
            source[0] += 1.;
            source[VIEWMODEL_MATRIX_START] = source[0];
            target.fill(-1.);
            let result = write_snapshot(&source, kinds, |offset, data| {
                let i = offset as usize;
                target[i..i + data.len()].copy_from_slice(data);
                Ok::<_, ()>(())
            });
            if kinds.contains(&1) {
                assert_eq!(result, Ok(end));
                assert_eq!(&target[..end], &source[..end]);
            } else {
                let a = RAT_BILLBOARD_DATA_START;
                let b = VIEWMODEL_MATRIX_START;
                assert_eq!(result, Ok(a + end - b));
                assert_eq!(&target[..a], &source[..a]);
                assert!(target[a..b].iter().all(|&x| x == -1.));
                assert_eq!(&target[b..end], &source[b..end]);
            }
            assert_eq!(target[end], -1.);
        }
        let error = write_snapshot(&source, &[], |i, _| if i == 0 { Ok(()) } else { Err(i) });
        assert_eq!(error, Err(VIEWMODEL_MATRIX_START as jint));
    }

    #[test]
    fn render_camera_interpolation_blends_world_and_viewmodel_on_one_render_tick() {
        let start = RenderCameraState {
            pose: CameraPose::new(
                CameraVec3::new(1.0, 2.0, 0.5),
                359.0_f32.to_radians(),
                -0.2,
                1.52,
            )
            .unwrap(),
            roll_radians: -0.1,
            offset_x: -0.02,
            bob_phase: 6.2,
            camera_yaw_sway: -0.02,
            viewmodel_lag: ViewmodelLagOffsets {
                yaw: -0.04,
                pitch: 0.03,
                roll: -0.02,
                lateral: -0.01,
                vertical: 0.02,
                rearward: 0.0,
            },
        };
        let end = RenderCameraState {
            pose: CameraPose::new(
                CameraVec3::new(1.2, 2.2, 0.6),
                1.0_f32.to_radians(),
                0.2,
                1.52,
            )
            .unwrap(),
            roll_radians: 0.1,
            offset_x: 0.02,
            bob_phase: core::f32::consts::TAU - 6.2,
            camera_yaw_sway: 0.02,
            viewmodel_lag: ViewmodelLagOffsets {
                yaw: 0.02,
                pitch: -0.01,
                roll: 0.02,
                lateral: 0.03,
                vertical: -0.02,
                rearward: 0.0,
            },
        };

        let middle = start.interpolate(end, 0.5);
        assert!((middle.pose.position.x - 1.1).abs() < 0.0001);
        assert!((middle.pose.position.y - 2.1).abs() < 0.0001);
        assert!((middle.pose.position.z - 0.55).abs() < 0.0001);
        assert!(middle.pose.yaw_radians.abs() < 0.0001);
        assert!(middle.pose.pitch_radians.abs() < 0.0001);
        assert!(middle.roll_radians.abs() < 0.0001);
        assert!(middle.offset_x.abs() < 0.0001);
        assert!(
            middle
                .bob_phase
                .min(core::f32::consts::TAU - middle.bob_phase)
                < 0.0001
        );
        assert!(middle.camera_yaw_sway.abs() < 0.0001);
        assert!((middle.viewmodel_lag.yaw + 0.01).abs() < 0.0001);
        assert!((middle.viewmodel_lag.pitch - 0.01).abs() < 0.0001);
        assert!(middle.viewmodel_lag.roll.abs() < 0.0001);
        assert!((middle.viewmodel_lag.lateral - 0.01).abs() < 0.0001);
        assert!(middle.viewmodel_lag.vertical.abs() < 0.0001);
    }

    #[test]
    fn tavern_cosmetic_roll_respects_motion_preference() {
        let mut session = test_session();
        session.tavern_strength = 2;
        session.tavern_phase = std::f32::consts::FRAC_PI_2;
        let full = session.tavern_camera_roll();
        assert!(full > 0.0);
        session.tavern_roll_scale = 0.5;
        assert!((session.tavern_camera_roll() - full * 0.5).abs() < 0.0001);
        session.tavern_roll_scale = 0.0;
        assert_eq!(session.tavern_camera_roll(), 0.0);
        assert_eq!(session.tavern_strength, 2);
    }

    #[test]
    fn camera_roll_and_lateral_offset_use_the_same_interpolated_render_sample() {
        let mut session = test_session();
        session.manual_lean_target = 0.6;
        session
            .step(
                1.5 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();

        let snapshot = session.state_snapshot();
        assert!((snapshot[11] - 0.5).abs() < 0.001);
        assert_eq!(snapshot[20], snapshot[RENDER_CAMERA_ROLL_INDEX]);
        assert_eq!(snapshot[21], snapshot[RENDER_CAMERA_OFFSET_X_INDEX]);
    }

    #[test]
    fn render_camera_interpolation_clamps_alpha_and_snaps_long_teleports() {
        let start = RenderCameraState {
            pose: CameraPose::new(CameraVec3::new(0.0, 0.0, 0.55), 0.0, 0.0, 1.52).unwrap(),
            roll_radians: 0.0,
            offset_x: 0.0,
            bob_phase: 0.0,
            camera_yaw_sway: 0.0,
            viewmodel_lag: ViewmodelLagOffsets::default(),
        };
        let nearby = RenderCameraState {
            pose: CameraPose::new(CameraVec3::new(0.0, 0.2, 0.55), 0.2, 0.1, 1.52).unwrap(),
            roll_radians: 0.05,
            offset_x: 0.01,
            bob_phase: 0.4,
            camera_yaw_sway: 0.03,
            viewmodel_lag: ViewmodelLagOffsets {
                yaw: 0.02,
                ..ViewmodelLagOffsets::default()
            },
        };
        assert_eq!(start.interpolate(nearby, -1.0), start);
        assert_eq!(start.interpolate(nearby, 1.0), nearby);

        let teleported = RenderCameraState {
            pose: CameraPose::new(CameraVec3::new(5.0, 5.0, 0.55), 1.0, 0.0, 1.52).unwrap(),
            roll_radians: 0.0,
            offset_x: 0.0,
            bob_phase: 0.0,
            camera_yaw_sway: 0.0,
            viewmodel_lag: ViewmodelLagOffsets::default(),
        };
        assert_eq!(start.interpolate(teleported, 0.25), teleported);
    }

    #[test]
    fn gpu_weapon_output_length_matches_triangle_stream_plus_muzzle_metadata() {
        let triangles = 1_024_usize;
        let expected = triangles * 3 * GPU_VIEWMODEL_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS;
        assert_eq!(
            expected % GPU_VIEWMODEL_VERTEX_STRIDE,
            GPU_VIEWMODEL_METADATA_FLOATS % GPU_VIEWMODEL_VERTEX_STRIDE
        );
        assert!(is_valid_gpu_weapon_output_len(expected));
        assert!(is_valid_gpu_weapon_output_len(
            3 * GPU_VIEWMODEL_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS
        ));
        assert!(!is_valid_gpu_weapon_output_len(0));
        assert!(!is_valid_gpu_weapon_output_len(
            GPU_VIEWMODEL_METADATA_FLOATS
        ));
        assert!(!is_valid_gpu_weapon_output_len(expected - 1));
        assert!(!is_valid_gpu_weapon_output_len(expected + 1));
        assert!(!is_valid_gpu_weapon_output_len(
            (MAX_VIEWMODEL_TRIANGLES + 1) * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
                + GPU_VIEWMODEL_METADATA_FLOATS
        ));
        assert!(!is_valid_gpu_weapon_output_len(
            1_024 * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
        ));
    }

    #[test]
    fn automatic_pickup_requires_the_current_passable_tile() {
        let mut solid = [false; 9];
        solid[5] = true;
        assert_eq!(
            underfoot_pickup_cell(&solid, 3, 3, Vec2::new(1.99, 1.1)),
            Some(4)
        );
        assert_eq!(
            underfoot_pickup_cell(&solid, 3, 3, Vec2::new(2.01, 1.1)),
            None
        );
        assert_eq!(
            underfoot_pickup_cell(&solid, 3, 3, Vec2::new(3.0, 1.1)),
            None
        );
    }

    #[test]
    fn secret_door_proximity_requires_a_close_shared_edge() {
        let mut tiles = [0; 25];
        tiles[8] = 16;
        tiles[18] = 16;
        assert_eq!(
            nearby_secret_door(&tiles, 5, 5, Vec2::new(2.7, 1.5)),
            Some(8)
        );
        assert_eq!(nearby_secret_door(&tiles, 5, 5, Vec2::new(2.5, 1.5)), None);
        assert_eq!(nearby_secret_door(&tiles, 5, 5, Vec2::new(2.9, 2.9)), None);
        assert_eq!(nearby_secret_door(&tiles, 5, 5, Vec2::new(-0.1, 1.5)), None);
        tiles[8] = DOOR_TILE;
        assert_eq!(nearby_secret_door(&tiles, 5, 5, Vec2::new(2.7, 1.5)), None);
    }

    #[test]
    fn android_frame_cap_explains_one_hundred_thirty_three_ms_drop() {
        let mut clock =
            FixedStepClock::new(SIMULATION_HZ, MAX_FRAME_SECONDS, MAX_STEPS_PER_FRAME).unwrap();
        // Noosa caps the elapsed input at 200 ms. Rust can run at most 8 ticks.
        let frame = clock.advance(f64::from(0.2_f32)).unwrap();
        assert_eq!(frame.fixed_steps, 8);
        assert!((frame.dropped_seconds * 1000.0 - 133.3333).abs() < 0.001);
    }

    #[test]
    fn fixed_step_session_clock_catches_up_without_turns_or_unbounded_work() {
        let mut clock =
            FixedStepClock::new(SIMULATION_HZ, MAX_FRAME_SECONDS, MAX_STEPS_PER_FRAME).unwrap();
        let result = clock.advance(1.0 / 30.0).unwrap();
        assert_eq!(result.fixed_steps, 4);
        assert_eq!(result.dropped_seconds, 0.0);
    }

    fn open_test_map() -> Vec<bool> {
        let width = 12_usize;
        let height = 12_usize;
        let mut solid = vec![false; width * height];
        for y in 0..height {
            for x in 0..width {
                solid[y * width + x] = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            }
        }
        solid
    }

    fn neutral_tile_types(solid: &[bool]) -> Vec<i32> {
        solid
            .iter()
            .map(|is_solid| if *is_solid { 4 } else { 1 })
            .collect()
    }

    fn test_ballistica_snapshot<'a>(
        width: usize,
        height: usize,
        passable: &'a [bool],
        avoid: &'a [bool],
        solid: &'a [bool],
        characters: &'a [bool],
    ) -> BallisticaSnapshot<'a> {
        BallisticaSnapshot {
            width,
            height,
            passable,
            avoid,
            solid,
            characters,
        }
    }

    pub(super) fn test_session() -> AndroidFpsSession {
        session_with_backpack(Vec::new())
    }

    fn session_with_backpack(backpack_items: Vec<FpsBackpackItemSnapshot>) -> AndroidFpsSession {
        let solid = open_test_map();
        let tile_types = neutral_tile_types(&solid);
        AndroidFpsSession::new(FpsSessionConfig {
            width: 12,
            height: 12,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 2 * 12 + 2,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(12, 12, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(2.5, 2.5),
            player_yaw: 0.0,
            enemy_spawns: vec![(7, Vec2::new(2.5, 7.5), 60, EnemyConfig::default())],
            enemy_visual_kinds: vec![0],
            item_snapshots: Vec::new(),
            backpack_items,
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap()
    }

    #[test]
    fn magic_bolt_uses_legacy_tile_flags_and_character_collision_order() {
        let width = 12;
        let height = 12;
        let solid = open_test_map();
        let passable = solid.iter().map(|cell| !*cell).collect::<Vec<_>>();
        let avoid = vec![false; width * height];
        let source = Vec2::new(2.5, 8.5);
        let target = Vec2::new(8.5, 8.5);
        let target_cell = 8 * width + 8;
        let mut characters = vec![false; width * height];
        characters[target_cell] = true;
        assert!(magic_bolt_reaches_target(
            test_ballistica_snapshot(width, height, &passable, &avoid, &solid, &characters),
            source,
            target,
        ));

        let blocker = 8 * width + 5;
        let mut wall_solid = solid.clone();
        let mut wall_passable = passable.clone();
        wall_solid[blocker] = true;
        wall_passable[blocker] = false;
        assert!(!magic_bolt_reaches_target(
            test_ballistica_snapshot(
                width,
                height,
                &wall_passable,
                &avoid,
                &wall_solid,
                &characters
            ),
            source,
            target,
        ));

        // MAGIC_BOLT does not set IGNORE_SOFT_SOLID: a solid door/web cell
        // still blocks even when Level.passable or Level.avoid marks it soft.
        let mut soft_solid = solid.clone();
        soft_solid[blocker] = true;
        assert!(!magic_bolt_reaches_target(
            test_ballistica_snapshot(width, height, &passable, &avoid, &soft_solid, &characters),
            source,
            target,
        ));

        // STOP_CHARS must stop on the first non-target actor in the path.
        let mut blocked_characters = characters.clone();
        blocked_characters[blocker] = true;
        assert!(!magic_bolt_reaches_target(
            test_ballistica_snapshot(
                width,
                height,
                &passable,
                &avoid,
                &solid,
                &blocked_characters
            ),
            source,
            target,
        ));
    }

    fn dm100_test_session() -> AndroidFpsSession {
        let solid = open_test_map();
        let tile_types = neutral_tile_types(&solid);
        AndroidFpsSession::new(FpsSessionConfig {
            width: 12,
            height: 12,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 2 * 12 + 2,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(12, 12, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(2.5, 2.5),
            player_yaw: 0.0,
            enemy_spawns: vec![(7, Vec2::new(2.5, 7.5), 20, enemy_config_from_snapshot(3, 9))],
            enemy_visual_kinds: vec![9],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap()
    }

    #[test]
    fn melee_and_dead_enemies_skip_occupancy_and_overwrite_reused_senses() {
        let mut session = test_session();
        let mut scratch = [FpsEnemySense::default(); MAX_RENDERED_ENEMIES];
        let melee = session.enemy_senses(&mut scratch).unwrap();
        assert!(melee[0].player_visible);
        assert!(melee[0].magic_bolt_path_clear);
        assert!(!session.ballistica_characters.iter().any(|&cell| cell));

        session
            .runtime
            .sync_campaign_snapshot(
                Vec2::new(2.5, 2.5),
                100,
                true,
                &[(Vec2::new(2.5, 7.5), 0, false)],
            )
            .unwrap();
        let dead = session.enemy_senses(&mut scratch).unwrap();
        assert_eq!(dead.len(), 1);
        assert_eq!(dead[0].enemy_id, 7);
        assert!(!dead[0].player_visible);
        assert!(!dead[0].magic_bolt_path_clear);
        assert!(!session.ballistica_characters.iter().any(|&cell| cell));
    }

    #[test]
    fn reserved_actor_uses_full_campaign_hp_and_new_boss_profile() {
        let mut session = test_session();
        let position = Vec2::new(2.5, 7.5);
        for (hp, profile, visual) in [
            (0, 0, 0),
            (300, 0, 45),
            (50, 9, 45),
            (0, 0, 0),
            (1000, 0, 47),
        ] {
            session
                .sync_campaign_snapshot(&mut CampaignSyncSnapshot {
                    player_position: session.runtime.player_controller().position(),
                    player_hp: 100,
                    player_alive: true,
                    tile_types: session.tile_types.clone(),
                    solid: session.solid.clone(),
                    enemy_states: vec![(position, hp, hp > 0)],
                    enemy_profiles: vec![profile],
                    enemy_visual_kinds: vec![visual],
                    item_snapshots: vec![],
                })
                .unwrap();
            let enemy = &session.runtime.enemies()[0];
            assert_eq!(enemy.health().vitals().hp(), hp);
            assert_eq!(enemy.health().vitals().is_alive(), hp > 0);
            if hp > 0 {
                assert_eq!(
                    enemy.brain().config(),
                    enemy_config_from_snapshot(profile, visual)
                );
            }
        }
    }

    #[test]
    fn enemy_senses_survive_a_player_in_a_solid_chasm_cell() {
        let mut session = dm100_test_session();
        let mut scratch = [FpsEnemySense::default(); MAX_RENDERED_ENEMIES];
        assert!(session.enemy_senses(&mut scratch).unwrap()[0].player_visible);

        // Reproduce the airborne player's XY position over a pit: the
        // movement mask is solid, even though the controller can cross it.
        let cell = 2 * session.width + 2;
        session.solid[cell] = true;
        session.tile_types[cell] = 0;
        let senses = session.enemy_senses(&mut scratch).unwrap();
        assert_eq!(senses[0].enemy_id, 7);
        assert!(!senses[0].player_visible);

        // Visibility must recover as soon as the origin is walkable again.
        session.solid[cell] = false;
        session.tile_types[cell] = 1;
        assert!(session.enemy_senses(&mut scratch).unwrap()[0].player_visible);
    }

    #[test]
    fn dm100_keeps_sight_but_cannot_wind_up_through_an_intervening_actor() {
        let mut session = dm100_test_session();
        let mut scratch = [FpsEnemySense::default(); MAX_RENDERED_ENEMIES];
        let clear = session.enemy_senses(&mut scratch).unwrap();
        assert_eq!(clear.len(), 1);
        assert_eq!(clear[0].enemy_id, 7);
        assert!(clear[0].player_visible);
        assert!(clear[0].magic_bolt_path_clear);

        session.static_occupied_cells.push(5 * session.width + 2);
        let blocked = session.enemy_senses(&mut scratch).unwrap();
        assert_eq!(blocked.len(), 1);
        assert_eq!(blocked[0].enemy_id, 7);
        assert!(blocked[0].player_visible);
        assert!(!blocked[0].magic_bolt_path_clear);

        let blocker = 5 * session.width + 2;
        session.solid[blocker] = true;
        session.static_occupied_cells.clear();
        let hidden = session.enemy_senses(&mut scratch).unwrap();
        assert!(!hidden[0].player_visible);
        assert!(session.ballistica_characters[blocker]);

        session.solid[blocker] = false;
        let visible = session.enemy_senses(&mut scratch).unwrap();
        assert!(visible[0].player_visible);
        assert!(visible[0].magic_bolt_path_clear);
        assert!(!session.ballistica_characters[blocker]);
    }

    #[test]
    fn magic_bolt_uses_live_campaign_occupancy_snapshot() {
        let mut session = dm100_test_session();
        let source = session.runtime.enemies()[0].brain().position();
        let target = session.runtime.player_controller().position();
        let mut scratch = [FpsEnemySense::default(); MAX_RENDERED_ENEMIES];

        session.enemy_senses(&mut scratch).unwrap();
        assert!(session.magic_bolt_reaches_player(source, target));

        session.static_occupied_cells.push(5 * session.width + 2);
        session.enemy_senses(&mut scratch).unwrap();
        assert!(!session.magic_bolt_reaches_player(source, target));

        session.static_occupied_cells.clear();
        let blocker = 5 * session.width + 2;
        session.ballistica_solid[blocker] = true;
        session.ballistica_passable[blocker] = false;
        session.enemy_senses(&mut scratch).unwrap();
        assert!(!session.magic_bolt_reaches_player(source, target));
    }

    #[test]
    fn campaign_medkit_heals_toward_original_max_hp_not_entry_hp() {
        let solid = open_test_map();
        let tile_types = neutral_tile_types(&solid);
        let mut session = AndroidFpsSession::new(FpsSessionConfig {
            width: 12,
            height: 12,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 2 * 12 + 2,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(12, 12, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(2.5, 2.5),
            player_yaw: 0.0,
            enemy_spawns: vec![(7, Vec2::new(2.5, 7.5), 60, EnemyConfig::default())],
            enemy_visual_kinds: vec![0],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 55,
            player_max_hp: 100,
        })
        .unwrap();

        assert_eq!(session.runtime.heal_player(40), 40);
        assert_eq!(session.runtime.player_health().vitals().hp(), 95);
        assert_eq!(session.runtime.heal_player(40), 5);
        assert_eq!(session.runtime.player_health().vitals().hp(), 100);
    }

    #[test]
    fn campaign_facing_cell_is_resolved_from_the_rust_controller() {
        let session = test_session();
        assert_eq!(session.facing_cell(), 3 * 12 + 2);
    }

    #[test]
    fn campaign_cell_echo_preserves_sprint_and_camera_history() {
        let mut session = test_session();
        for _ in 0..16 {
            session
                .step(
                    1.0 / SIMULATION_HZ as f64,
                    FrameControls {
                        move_forward: 1.0,
                        move_right: 0.0,
                        look_x: 0.0,
                        look_y: 0.0,
                        sprint: true,
                        trigger_held: false,
                    },
                    false,
                    false,
                )
                .unwrap();
            let controller = session.runtime.player_controller();
            let position = controller.position();
            let velocity = controller.velocity();
            let previous_camera = session.previous_render_camera;
            assert!(velocity.length() > 0.0);
            let chasing = session.runtime.enemies()[0].brain();
            assert!(chasing.velocity().length() > 0.0);
            let enemy_states = session
                .runtime
                .enemies()
                .iter()
                .map(|enemy| {
                    let point = enemy.brain().position();
                    (
                        Vec2::new(point.x.floor() + 0.5, point.y.floor() + 0.5),
                        enemy.health().vitals().hp(),
                        enemy.health().vitals().is_alive(),
                    )
                })
                .collect();
            session
                .sync_campaign_snapshot(&mut CampaignSyncSnapshot {
                    player_position: position,
                    player_hp: session.runtime.player_health().vitals().hp(),
                    player_alive: true,
                    tile_types: session.tile_types.clone(),
                    solid: session.solid.clone(),
                    enemy_states,
                    enemy_profiles: vec![],
                    enemy_visual_kinds: session.enemy_visual_kinds.clone(),
                    item_snapshots: session.item_snapshots.clone(),
                })
                .unwrap();
            assert_eq!(session.runtime.player_controller().velocity(), velocity);
            assert_eq!(session.runtime.player_controller().position(), position);
            assert_eq!(session.previous_render_camera, previous_camera);
            assert_eq!(session.runtime.enemies()[0].brain(), chasing);
        }
    }

    #[test]
    fn campaign_enemy_cell_echo_respects_new_obstacles_and_actual_relocations() {
        let mut session = test_session();
        let player_position = session.runtime.player_controller().position();
        let near_edge = Vec2::new(2.95, 7.5);
        session
            .runtime
            .sync_campaign_snapshot(player_position, 100, true, &[(near_edge, 60, true)])
            .unwrap();
        let mut solid = session.solid.clone();
        solid[7 * session.width + 3] = true;
        for destination in [Vec2::new(2.5, 7.5), Vec2::new(5.5, 8.5)] {
            session
                .sync_campaign_snapshot(&mut CampaignSyncSnapshot {
                    player_position,
                    player_hp: 100,
                    player_alive: true,
                    tile_types: session.tile_types.clone(),
                    solid: solid.clone(),
                    enemy_states: vec![(destination, 49, true)],
                    enemy_profiles: vec![],
                    enemy_visual_kinds: vec![0],
                    item_snapshots: vec![],
                })
                .unwrap();
            let enemy = &session.runtime.enemies()[0];
            assert_eq!(enemy.brain().position(), destination);
            assert_eq!(enemy.health().vitals().hp(), 49);
        }
    }

    #[test]
    fn staged_campaign_buffers_survive_rejection_and_reuse_previous_storage() {
        let mut session = test_session();
        let area = session.width * session.height;
        let old_tiles = session.tile_types.as_ptr();
        let old_flags = session.ballistica_avoid.as_ptr();
        let buffers = &mut session.sync_buffers;
        buffers.next = CampaignSyncSnapshot {
            player_position: Vec2::new(-1.0, 2.5),
            player_hp: 71,
            player_alive: true,
            tile_types: session.tile_types.clone(),
            solid: session.solid.clone(),
            enemy_states: vec![(Vec2::new(2.5, 7.5), 43, true)],
            enemy_profiles: vec![],
            enemy_visual_kinds: vec![0],
            item_snapshots: vec![],
        };
        buffers.ballistica_solid = session.ballistica_solid.clone();
        buffers.ballistica_passable = session.ballistica_passable.clone();
        buffers.ballistica_avoid = vec![false; area];
        buffers.ballistica_avoid[78] = true;
        buffers.static_occupied_cells.push(78);

        assert!(session.commit_campaign_sync().is_err());
        assert_eq!(session.runtime.player_health().vitals().hp(), 100);
        assert!(!session.ballistica_avoid[78]);
        assert!(session.static_occupied_cells.is_empty());

        session.sync_buffers.next.player_position = Vec2::new(2.5, 2.5);
        session.commit_campaign_sync().unwrap();
        assert_eq!(session.runtime.player_health().vitals().hp(), 71);
        assert!(session.ballistica_avoid[78]);
        assert_eq!(session.static_occupied_cells, [78]);
        assert_eq!(session.sync_buffers.next.tile_types.as_ptr(), old_tiles);
        assert_eq!(session.sync_buffers.ballistica_avoid.as_ptr(), old_flags);

        // The following callback has no static actors or avoid flags.
        session.commit_campaign_sync().unwrap();
        assert!(!session.ballistica_avoid[78]);
        assert!(session.static_occupied_cells.is_empty());
        assert_eq!(session.tile_types.as_ptr(), old_tiles);
        assert_eq!(session.ballistica_avoid.as_ptr(), old_flags);
    }

    #[test]
    fn trampled_grass_keeps_geometry_but_applies_campaign_changes() {
        let mut session = test_session();
        let grass = session.width * 3 + 2;
        let exit = grass + 4;
        session.tile_types[grass] = 15;
        session.rebuild_world_mesh().unwrap();
        let revision = session.world_mesh_revision;
        let item = FpsItemSnapshot {
            cell_x: 3,
            cell_y: 4,
            kind: 0,
            count: 2,
            visual: 0,
        };
        for (tile, exit_tile) in [(30, 1), (2, 1), (15, 1), (2, 8)] {
            let mut tiles = session.tile_types.clone();
            tiles[grass] = tile;
            tiles[exit] = exit_tile;
            session
                .sync_campaign_snapshot(&mut CampaignSyncSnapshot {
                    player_position: session.runtime.player_controller().position(),
                    player_hp: 83,
                    player_alive: true,
                    tile_types: tiles,
                    solid: session.solid.clone(),
                    enemy_states: vec![(Vec2::new(2.5, 7.5), 60, true)],
                    enemy_profiles: vec![],
                    enemy_visual_kinds: vec![0],
                    item_snapshots: vec![item],
                })
                .unwrap();
            assert_eq!(session.tile_types[grass], tile);
            assert_eq!(session.runtime.player_health().vitals().hp(), 83);
            assert_eq!(session.item_snapshots, [item]);
            assert_eq!(
                session.height_field.stair_profiles()[exit].is_some(),
                exit_tile == 8
            );
            assert_eq!(
                session.world_mesh_revision,
                revision + u64::from(exit_tile == 8)
            );
            let fresh = dungeon_render::world_mesh::build_campaign_grid_mesh(
                session.width,
                session.height,
                &session.solid,
                &session.tile_types,
                session.height_field.floor_heights(),
                session.height_field.ceiling_heights(),
                session.height_field.stair_profiles(),
                session.depth,
            )
            .unwrap();
            assert_eq!(session.world_mesh, fresh);
        }
    }

    #[test]
    fn campaign_sync_recovers_when_callback_blocks_the_current_player_cell() {
        let mut session = test_session();
        let original = session.runtime.player_controller().position();
        let blocked_cell =
            original.y.floor() as usize * session.width + original.x.floor() as usize;
        let mut solid = session.solid.clone();
        solid[blocked_cell] = true;

        let enemy_states = session
            .runtime
            .enemies()
            .iter()
            .map(|enemy| {
                (
                    enemy.brain().position(),
                    enemy.health().vitals().hp(),
                    enemy.health().vitals().is_alive(),
                )
            })
            .collect();
        let result = session.sync_campaign_snapshot(&mut CampaignSyncSnapshot {
            player_position: original,
            player_hp: session.runtime.player_health().vitals().hp(),
            player_alive: true,
            tile_types: session.tile_types.clone(),
            solid,
            enemy_states,
            enemy_profiles: vec![],
            enemy_visual_kinds: session.enemy_visual_kinds.clone(),
            item_snapshots: session.item_snapshots.clone(),
        });

        assert!(
            result.is_ok(),
            "campaign sync should recover instead of crashing: {result:?}"
        );
        let corrected = session.runtime.player_controller().position();
        assert!(
            (corrected.x - original.x).abs() > f32::EPSILON
                || (corrected.y - original.y).abs() > f32::EPSILON,
            "player must leave the newly blocked cell"
        );
        let corrected_cell =
            corrected.y.floor() as usize * session.width + corrected.x.floor() as usize;
        assert!(!session.solid[corrected_cell]);
        assert_eq!(
            session.runtime.player_controller().velocity(),
            Vec2::default()
        );
        assert!(session.previous_render_camera.is_none());
        let collision = GridCollision::with_height_field(
            session.width,
            session.height,
            &session.solid,
            &session.height_field,
        )
        .unwrap();
        assert!(collision.can_occupy(corrected, 0.22));
    }

    #[test]
    fn nearby_door_opens_before_diagonal_collision_without_rebuilding_world_mesh() {
        let mut session = test_session();
        let diagonal_door = 3 * session.width + 3;
        let outside_door = 2 * session.width + 4;
        session.solid[diagonal_door] = true;
        session.tile_types[diagonal_door] = DOOR_TILE;
        session.solid[outside_door] = true;
        session.tile_types[outside_door] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();

        let revision_before = session.world_mesh_revision;
        session.open_nearby_doors().unwrap();

        assert_eq!(session.tile_types[diagonal_door], OPEN_DOOR_TILE);
        assert!(!session.solid[diagonal_door]);
        assert_eq!(session.tile_types[outside_door], DOOR_TILE);
        assert!(session.solid[outside_door]);
        assert_eq!(session.world_mesh_revision, revision_before);
        assert!(session
            .world_mesh
            .door_panels
            .iter()
            .any(|door| door.cell == diagonal_door));
        let panel_index = session
            .world_mesh
            .door_panels
            .iter()
            .position(|door| door.cell == diagonal_door)
            .unwrap();
        assert_eq!(
            session.door_panel_data[panel_index * DOOR_PANEL_FLOAT_STRIDE + 5],
            0.0
        );
    }

    #[test]
    fn berserk_heavy_contact_respects_inset_panel_reach_and_protected_doors() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let panel = session
            .world_mesh
            .door_panels
            .iter()
            .find(|p| p.cell == cell)
            .unwrap();
        let dir = if panel.along_y {
            Vec3::new(1., 0., 0.)
        } else {
            Vec3::new(0., 1., 0.)
        };
        let ray = |d: f32| AimRay {
            origin: Vec3::new(6.5 - d * dir.x, 6.5 - d * dir.y, 0.8),
            direction: dir,
        };
        session.blade_surface_impact(ray(2.7)).unwrap();
        assert_eq!(session.fracture_revision, 0);
        session.tile_types[cell] = 10;
        session.blade_surface_impact(ray(2.)).unwrap();
        assert_eq!(session.fracture_revision, 0);
        session.tile_types[cell] = DOOR_TILE;
        session.blade_surface_impact(ray(2.)).unwrap();
        assert_eq!(session.fracture_revision, 1);
    }

    #[test]
    fn heavy_door_fracture_uses_the_same_scope_as_restore() {
        for (depth, branch, live, expected) in [
            (1, 0, true, true),
            (6, 0, true, true),
            (11, 1, true, true),
            (18, 1, true, true),
            (24, 0, true, true),
            (26, 0, true, true),
            (0, 0, true, false),
            (11, 0, false, false),
        ] {
            let mut session = test_session();
            (session.depth, session.branch, session.live) = (depth, branch, live);
            let cell = 6 * session.width + 6;
            session.solid[cell] = true;
            session.tile_types[cell] = DOOR_TILE;
            session.rebuild_world_mesh().unwrap();
            let panel = session.world_mesh.door_panels[0];
            let (dx, dy) = if panel.along_y {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
            let ray = AimRay {
                origin: Vec3::new(6.5 - 1.4 * dx, 6.5 - 1.4 * dy, panel.floor + 0.9),
                direction: Vec3::new(dx, dy, 0.0),
            };
            session.blade_surface_impact(ray).unwrap();
            assert_eq!(
                session.fractured_doors.contains_key(&cell),
                expected,
                "heavy contact at depth {depth}, branch {branch}, live {live}"
            );
            let mut clearance = [0xaaaaaaaa_u32 as i32; FRACTURE_RECORD_WORDS];
            clearance[0] = cell as i32;
            assert_eq!(session.restore_fracture_data(&clearance), expected);
            assert_eq!(session.solid[cell], !expected);
            assert_eq!(
                session.tile_types[cell],
                if expected { OPEN_DOOR_TILE } else { DOOR_TILE }
            );
        }
    }

    #[test]
    fn experimental_door_impact_updates_only_the_separate_panel_stream() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        session.branch = 0;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let panel = session
            .world_mesh
            .door_panels
            .iter()
            .find(|p| p.cell == cell)
            .copied()
            .unwrap();
        let z = panel.floor + 0.9;
        let ray = if panel.along_y {
            AimRay {
                origin: Vec3::new(5.5, 6.5, z),
                direction: Vec3::new(1.0, 0.0, 0.0),
            }
        } else {
            AimRay {
                origin: Vec3::new(6.5, 5.5, z),
                direction: Vec3::new(0.0, 1.0, 0.0),
            }
        };
        let world_version = session.world_mesh_revision;
        let door_version = session.door_panel_version();
        session.damage_door_at_contact(ray, 0.5);
        assert_eq!(session.fracture_revision, 1);
        assert_ne!(session.door_panel_version(), door_version);
        assert_eq!(session.world_mesh_revision, world_version);
        assert_eq!(session.tile_types[cell], DOOR_TILE);
        assert!(session.solid[cell]);
        let data = session.fracture_mesh_data();
        assert_eq!(&data[..2], &[6.5, 6.5]);
        assert_eq!(data[2] as usize, data.len() - 12);
        assert_eq!(session.fracture_mesh_data(), data);
        session.damage_door_at_contact(ray, 0.5);
        assert_eq!(session.fracture_revision, 1);
        session.tile_types[cell] = 10; // locked door
        session.damage_door_at_contact(ray, 0.5);
        assert_eq!(session.fracture_revision, 1);
    }

    #[test]
    fn fractured_door_hole_preserves_frame_and_next_wall() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        session.branch = 0;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let panel = session.world_mesh.door_panels[0];
        assert_eq!(panel.cell, cell);
        let next = if panel.along_y {
            cell + 2
        } else {
            cell + 2 * session.width
        };
        session.solid[next] = true;
        session.tile_types[next] = 4;
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let mut fracture = FracturedPanel::new(42);
        let piece = dungeon_core::door_fracture::Piece { col: 3, row: 5 };
        let [x, z] = fracture.fracture().cell(piece).unwrap().site;
        let make_ray = |local_x: f32, local_z: f32| {
            let p = pose.point_to_world([local_x, 0.0, local_z]);
            let (origin, direction) = if panel.along_y {
                (Vec3::new(p[0] - 1.0, p[1], p[2]), Vec3::new(1.0, 0.0, 0.0))
            } else {
                (Vec3::new(p[0], p[1] - 1.0, p[2]), Vec3::new(0.0, 1.0, 0.0))
            };
            AimRay { origin, direction }
        };
        let ray = make_ray(x as f32, z as f32);
        let near = dungeon_core::door_fracture::Piece { col: 6, row: 7 };
        let [nx, nz] = fracture.fracture().cell(near).unwrap().site;
        fracture.apply_contact(piece);
        session.fractured_doors.insert(cell, fracture);
        let context = FractureRayContext {
            panels: &session.world_mesh.door_panels,
            progress: &session.door_progress,
            damaged: &session.fractured_doors,
            wood_scope: None,
        };
        let query = |ray| {
            world_surface_distance_with_fractures(
                &session.height_field,
                session.width,
                session.height,
                &session.solid,
                &session.tile_types,
                ray,
                5.0,
                Some(&context),
            )
            .unwrap()
            .unwrap()
        };
        assert!((query(ray) - 2.5).abs() < 0.001);
        assert!(query(make_ray(nx as f32, nz as f32)) < 1.1);
        assert!(query(make_ray(0.48, 0.5)) < 1.0);
        assert!(session.solid[cell]);
    }

    #[test]
    fn campaign_wood_breaks_on_real_shot_and_preserves_passability_until_java_ack() {
        for (tile, replacement) in [(33, 29), (34, 14), (13, 1)] {
            let mut session = test_session();
            session.live = true;
            session.depth = 1;
            let cell = 4 * session.width + 2;
            session.solid[cell] = true;
            session.tile_types[cell] = tile;
            session.ballistica_solid[cell] = true;
            session.ballistica_passable[cell] = false;
            session.rebuild_world_mesh().unwrap();
            let before = session.world_mesh_revision;
            let ray = AimRay {
                origin: Vec3::new(2.5, 2.5, 0.55),
                direction: Vec3::new(0., 1., 0.),
            };
            let distance = world_surface_distance_with_fractures(
                &session.height_field,
                session.width,
                session.height,
                &session.solid,
                &session.tile_types,
                ray,
                8.,
                Some(&FractureRayContext {
                    panels: &session.world_mesh.door_panels,
                    progress: &session.door_progress,
                    damaged: &session.fractured_doors,
                    wood_scope: session.wood_scope(),
                }),
            )
            .unwrap()
            .unwrap();
            assert!(distance > 1.5 && distance < 2.0);
            session
                .step(
                    1. / 60.,
                    FrameControls {
                        move_forward: 0.,
                        move_right: 0.,
                        look_x: 0.,
                        look_y: 0.,
                        sprint: false,
                        trigger_held: true,
                    },
                    false,
                    false,
                )
                .unwrap();
            assert_eq!(session.tile_types[cell], replacement);
            assert!(!session.solid[cell] && !session.ballistica_solid[cell]);
            assert!(session.ballistica_passable[cell]);
            assert!(session.world_mesh_revision > before);
            assert_eq!(session.cleared_wood, vec![[cell as i32, tile, replacement]]);
            assert!(session.fracture_debris.float_count() > 0);
            assert!(session.fracture_save_data().is_empty()); // wood is not a door record
            assert!(!session.break_wood_at_contact(ray, distance).unwrap());

            // Simulate a stale campaign echo followed by authoritative Java
            // terrain acknowledgement, with the player in the new opening.
            for echoed in [tile, replacement] {
                let mut tiles = session.tile_types.clone();
                let mut solid = session.solid.clone();
                tiles[cell] = echoed;
                solid[cell] = echoed == tile;
                let pos = Vec2::new(2.5, 4.5);
                session.sync_buffers.next = CampaignSyncSnapshot {
                    player_position: pos,
                    player_hp: 100,
                    player_alive: true,
                    tile_types: tiles,
                    solid,
                    enemy_states: vec![(Vec2::new(2.5, 7.5), 60, true)],
                    enemy_profiles: vec![],
                    enemy_visual_kinds: vec![0],
                    item_snapshots: vec![],
                };
                session.sync_buffers.ballistica_solid = session.ballistica_solid.clone();
                session.sync_buffers.ballistica_passable = session.ballistica_passable.clone();
                session.sync_buffers.ballistica_avoid = session.ballistica_avoid.clone();
                session.sync_buffers.ballistica_solid[cell] = echoed == tile;
                session.sync_buffers.ballistica_passable[cell] = echoed != tile;
                session.commit_campaign_sync().unwrap();
                assert_eq!(session.tile_types[cell], replacement);
                assert!(session.ballistica_passable[cell] && !session.solid[cell]);
                assert_eq!(session.runtime.player_controller().position(), pos);
            }
            assert!(session.cleared_wood.is_empty());
        }
    }

    #[test]
    fn wood_contact_never_breaks_town_furniture_or_protected_stone() {
        for (tile, depth, branch, live) in [
            (13, 0, 0, true),
            (33, 6, 0, true),
            (34, 3, 1, true),
            (13, 2, 0, false),
            (10, 2, 0, true),
        ] {
            let mut session = test_session();
            session.live = live;
            session.depth = depth;
            session.branch = branch;
            let cell = 4 * session.width + 2;
            session.solid[cell] = true;
            session.tile_types[cell] = tile;
            let ray = AimRay {
                origin: Vec3::new(2.5, 2.5, 0.55),
                direction: Vec3::new(0., 1., 0.),
            };
            assert!(!session.break_wood_at_contact(ray, 1.6).unwrap());
            assert_eq!(session.tile_types[cell], tile);
        }
    }

    #[test]
    fn fracture_record_decoder_rejects_duplicate_reserved_and_out_of_range_words() {
        let valid = [42, 1, 0, 0, 0, 0, 0];
        assert_eq!(decode_fracture_records(&valid).unwrap()[0].stages[0], 1);
        let mut bad = valid;
        bad[0] = MAX_MAP_CELLS as i32;
        assert!(decode_fracture_records(&bad).is_none());
        bad[0] = -1;
        assert!(decode_fracture_records(&bad).is_none());
        bad[0] = 42;
        bad[6] = 3;
        assert!(decode_fracture_records(&bad).is_none());
        assert!(decode_fracture_records(&valid.repeat(2)).is_none());
        assert!(decode_fracture_records(&valid[..6]).is_none());
        assert!(decode_fracture_records(&[0; MAX_FRACTURE_WORDS + 7]).is_none());
    }

    #[test]
    fn fracture_save_round_trip_restores_hole_and_rejects_invalid_records() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        session.branch = 0;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let seed = (session.world_seed as u64) ^ (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut panel = FracturedPanel::new(seed);
        let piece = dungeon_core::door_fracture::Piece { col: 3, row: 5 };
        panel.apply_contact(piece);
        session.fractured_doors.insert(cell, panel);
        let expected_mesh = session.fracture_mesh_data();
        let saved = session.fracture_save_data();
        assert_eq!(saved.len(), 7);
        session.fractured_doors.clear();
        assert!(session.restore_fracture_data(&saved));
        assert_eq!(session.fracture_mesh_data(), expected_mesh);
        assert_eq!(session.fracture_save_data(), saved);
        let revision = session.fracture_revision;
        let mut corrupt = saved.clone();
        corrupt[1] = -1;
        assert!(!session.restore_fracture_data(&corrupt));
        let mut duplicate = saved.clone();
        duplicate.extend_from_slice(&saved);
        assert!(!session.restore_fracture_data(&duplicate));
        assert!(!session.restore_fracture_data(&saved[..6]));
        let mut stale = saved.clone();
        stale.extend_from_slice(&saved);
        stale[7] = (cell + 1) as i32;
        assert!(!session.restore_fracture_data(&stale));
        session.tile_types[cell] = 10; // locked door
        assert!(!session.restore_fracture_data(&saved));
        assert_eq!(session.fracture_revision, revision);
        assert_eq!(session.fracture_save_data(), saved);
    }

    #[test]
    fn cleared_door_restore_and_stale_snapshot_keep_native_collision_open() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        session.branch = 0;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let mut record = vec![0xaaaa_aaaau32 as i32; 7];
        record[0] = cell as i32;
        assert!(session.restore_fracture_data(&record));
        assert_eq!(session.tile_types[cell], OPEN_DOOR_TILE);
        assert!(!session.solid[cell] && !session.ballistica_solid[cell]);
        assert_eq!(session.door_progress[cell], 1.0);
        let x = (cell % session.width) as f32 + 0.5;
        let y = (cell / session.width) as f32 + 0.5;
        for tile in [DOOR_TILE, DOOR_TILE, 10] {
            let mut tiles = session.tile_types.clone();
            let mut solid = session.solid.clone();
            tiles[cell] = tile;
            solid[cell] = true;
            session.sync_buffers.next = CampaignSyncSnapshot {
                player_position: Vec2::new(x, y),
                player_hp: 100,
                player_alive: true,
                tile_types: tiles,
                solid,
                enemy_states: vec![(Vec2::new(2.5, 7.5), 60, true)],
                enemy_profiles: vec![],
                enemy_visual_kinds: vec![0],
                item_snapshots: vec![],
            };
            session.sync_buffers.ballistica_solid = session.ballistica_solid.clone();
            session.sync_buffers.ballistica_passable = session.ballistica_passable.clone();
            session.sync_buffers.ballistica_avoid = session.ballistica_avoid.clone();
            session.sync_buffers.ballistica_solid[cell] = true;
            session.sync_buffers.ballistica_passable[cell] = false;
            session.sync_buffers.ballistica_avoid[cell] = true;
            session.commit_campaign_sync().unwrap();
            if tile == DOOR_TILE {
                assert_eq!(session.tile_types[cell], OPEN_DOOR_TILE);
                assert!(!session.solid[cell] && !session.ballistica_solid[cell]);
                assert!(session.ballistica_passable[cell] && !session.ballistica_avoid[cell]);
                assert_eq!(session.fracture_save_data(), record);
                assert_eq!(
                    session.runtime.player_controller().position(),
                    Vec2::new(x, y)
                );
            } else {
                // A genuine replacement with a protected door wins and purges
                // damage; the stale closed-wood exception cannot unlock it.
                assert_eq!(session.tile_types[cell], tile);
                assert!(session.solid[cell] && session.ballistica_solid[cell]);
                assert!(!session.ballistica_passable[cell]);
                assert!(session.fracture_save_data().is_empty());
                assert_ne!(
                    session.runtime.player_controller().position(),
                    Vec2::new(x, y)
                );
            }
        }
    }

    #[test]
    fn fracture_cleared_door_keeps_jamb_contact_from_outside_and_inside_its_tile() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        let cell = 6 * session.width + 6;
        session.solid[cell] = true;
        session.tile_types[cell] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let panel = session.world_mesh.door_panels[0];
        assert_eq!(panel.cell, cell);
        let next = if panel.along_y {
            cell + 2
        } else {
            cell + 2 * session.width
        };
        session.solid[next] = true;
        session.tile_types[next] = 4;
        let pose = PanelPose::new(&panel, 0.0).unwrap();
        let mut saved = [0xaaaa_aaaau32 as i32; 7];
        saved[0] = cell as i32;
        assert!(session.restore_fracture_data(&saved));
        let context = FractureRayContext {
            panels: &session.world_mesh.door_panels,
            progress: &session.door_progress,
            damaged: &session.fractured_doors,
            wood_scope: None,
        };
        let direction = if panel.along_y {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        let query = |local_x, setback, context: Option<&FractureRayContext<'_>>| {
            let p = pose.point_to_world([local_x, 0.0, 0.5]);
            world_surface_distance_with_fractures(
                &session.height_field,
                session.width,
                session.height,
                &session.solid,
                &session.tile_types,
                AimRay {
                    origin: Vec3::new(
                        p[0] - direction.x * setback,
                        p[1] - direction.y * setback,
                        p[2],
                    ),
                    direction,
                },
                5.0,
                context,
            )
            .unwrap()
            .unwrap()
        };
        for setback in [1.0, 0.3] {
            assert!(query(0.48, setback, Some(&context)) < setback);
            assert!((query(0.0, setback, Some(&context)) - (1.5 + setback)).abs() < 0.001);
            assert!((query(0.48, setback, None) - (1.5 + setback)).abs() < 0.001);
        }
    }

    #[test]
    fn full_fracture_save_capacity_round_trips_destroyed_and_partial_doors() {
        let mut session = test_session();
        session.live = true;
        session.depth = 1;
        session.branch = 0;
        let cells: Vec<_> = (4..8)
            .flat_map(|y| (4..8).map(move |x| y * 12 + x))
            .collect();
        for &cell in &cells {
            session.solid[cell] = true;
            session.tile_types[cell] = DOOR_TILE;
        }
        session.rebuild_world_mesh().unwrap();
        for (i, &cell) in cells.iter().enumerate() {
            let seed =
                (session.world_seed as u64) ^ (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut panel = FracturedPanel::new(seed);
            if i % 2 == 0 {
                for row in 0..12 {
                    for col in 0..8 {
                        panel.apply_contact(dungeon_core::door_fracture::Piece { col, row });
                    }
                }
                session.tile_types[cell] = OPEN_DOOR_TILE;
                session.solid[cell] = false;
            } else {
                panel.apply_contact(dungeon_core::door_fracture::Piece { col: 3, row: 5 });
            }
            session.fractured_doors.insert(cell, panel);
        }
        session.rebuild_world_mesh().unwrap();
        let saved = session.fracture_save_data();
        let mesh = session.fracture_mesh_data();
        assert_eq!(saved.len(), 112);
        let cells = session.sorted_fracture_cells();
        let mut count = 0;
        assert!(session
            .visit_fracture_mesh(&cells, |chunk| {
                count += chunk.len();
                Some(())
            })
            .is_some());
        assert_eq!(count, mesh.len());
        session.fractured_doors.clear();
        assert!(session.restore_fracture_data(&saved));
        assert_eq!(session.fracture_save_data(), saved);
        assert_eq!(session.fracture_mesh_data(), mesh);
        for (i, cell) in cells.into_iter().enumerate() {
            assert_eq!(
                session.fractured_doors[&cell].fracture().cleared(),
                i % 2 == 0
            );
        }
    }

    #[test]
    fn door_snapshot_version_changes_only_when_packed_data_changes() {
        let mut session = test_session();
        let door = 3 * session.width + 3;
        session.solid[door] = true;
        session.tile_types[door] = DOOR_TILE;
        session.rebuild_world_mesh().unwrap();
        let closed = session.door_panel_version();
        assert_eq!(closed as u32 as usize, session.door_panel_data.len());
        session.refresh_door_panel_data();
        assert_eq!(session.door_panel_version(), closed);

        session.open_nearby_doors().unwrap();
        session.door_progress[door] = 0.5;
        session.refresh_door_panel_data();
        let moving = session.door_panel_version();
        assert_ne!(moving, closed);
        assert_eq!(moving as u32, closed as u32);
        session.refresh_door_panel_data();
        assert_eq!(session.door_panel_version(), moving);

        session.tile_types[door] = 1;
        session.solid[door] = false;
        session.rebuild_world_mesh().unwrap();
        assert_ne!(session.door_panel_version(), moving);
        assert_ne!(session.door_panel_version() as u32, moving as u32);
    }

    #[test]
    fn only_moving_doors_advance_and_mesh_rebuild_reindexes_them() {
        let mut session = test_session();
        let first = session.width + 8;
        let nearby = 3 * session.width + 3;
        let distant = 8 * session.width + 8;
        for cell in [first, nearby, distant] {
            session.solid[cell] = true;
            session.tile_types[cell] = DOOR_TILE;
        }
        session.rebuild_world_mesh().unwrap();
        let closed_version = session.door_panel_version();
        let controls = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: false,
        };
        session.step(1.0 / 30.0, controls, false, false).unwrap();
        assert_eq!(session.opening_panels, [1]);
        assert_ne!(session.door_panel_version(), closed_version);
        let progress = session.door_progress[nearby];
        assert!((progress - 4.0 / (SIMULATION_HZ as f32 * DOOR_OPEN_SECONDS)).abs() < 1e-5);
        assert_eq!(
            session.door_panel_data[DOOR_PANEL_FLOAT_STRIDE + 5],
            progress
        );

        // A map edit removes a preceding panel while the next one opens.
        session.tile_types[first] = 1;
        session.solid[first] = false;
        session.rebuild_world_mesh().unwrap();
        assert_eq!(session.opening_panels, [0]);
        assert_eq!(session.door_panel_data[5], progress);
        for _ in 0..10 {
            session.step(1.0 / 30.0, controls, false, false).unwrap();
        }
        assert!(session.opening_panels.is_empty());
        assert_eq!(session.door_panel_data[5], 1.0);
        assert_eq!(session.door_panel_data[DOOR_PANEL_FLOAT_STRIDE + 5], 0.0);
        let settled = session.door_panel_version();
        session.step(1.0 / 30.0, controls, false, false).unwrap();
        assert_eq!(session.door_panel_version(), settled);
        session.refresh_door_panel_data();
        assert_eq!(session.door_panel_version(), settled);
    }

    #[test]
    fn nearby_door_opening_keeps_distant_doors_closed() {
        let mut session = test_session();
        let distant_door = 2 * session.width + 4;
        session.solid[distant_door] = true;
        session.tile_types[distant_door] = DOOR_TILE;
        session.open_nearby_doors().unwrap();

        assert_eq!(session.tile_types[distant_door], DOOR_TILE);
        assert!(session.solid[distant_door]);
    }

    #[test]
    fn enemy_profile_validation_includes_scorpio_for_spawn_and_sync() {
        assert!((0..=MAX_ENEMY_PROFILE).all(is_supported_enemy_profile));
        assert!(!is_supported_enemy_profile(-1));
        assert!(!is_supported_enemy_profile(MAX_ENEMY_PROFILE + 1));

        let scorpio = enemy_config_from_snapshot(8, 13);
        assert_eq!(scorpio.attack_style, EnemyAttackStyle::Projectile);
        assert_eq!(scorpio.attack_damage_range, Some((30, 40)));
        assert_eq!(
            scorpio.on_hit_status_effect,
            Some(EnemyStatusEffect::Cripple)
        );
        assert_eq!(scorpio.on_hit_status_chance_percent, 50);
        assert!(scorpio.retreat_when_hunting);
    }

    #[test]
    fn legacy_mob_families_receive_distinct_rust_combat_profiles() {
        let rat = enemy_config_from_snapshot(0, 1);
        let snake = enemy_config_from_snapshot(0, 2);
        let gnoll = enemy_config_from_snapshot(0, 3);
        let brute = enemy_config_from_snapshot(0, 7);
        let machine = enemy_config_from_snapshot(0, 9);
        let dm100 = enemy_config_from_snapshot(3, 9);
        let warlock = enemy_config_from_snapshot(4, 17);
        let red_shaman = enemy_config_from_snapshot(5, 17);
        let blue_shaman = enemy_config_from_snapshot(6, 17);
        let purple_shaman = enemy_config_from_snapshot(7, 17);
        let generic_caster = enemy_config_from_snapshot(0, 17);
        let boss = enemy_config_from_snapshot(0, 22);
        let fungal = enemy_config_from_snapshot(0, 19);
        let swarm = enemy_config_from_snapshot(0, 23);

        assert!(rat.move_speed > brute.move_speed);
        assert!(rat.collision_radius < brute.collision_radius);
        assert!(snake.attack_range > gnoll.attack_range);
        assert!(machine.attack_damage > gnoll.attack_damage);
        assert_eq!(dm100.attack_style, EnemyAttackStyle::MagicBolt);
        assert_eq!(dm100.attack_range, 7.0);
        assert_eq!(dm100.attack_windup_seconds, 1.0);
        assert_eq!(dm100.attack_damage, 7);
        assert_eq!(dm100.attack_skill, 11);
        assert_eq!(dm100.melee_damage_range, Some((2, 8)));
        assert_eq!(warlock.attack_style, EnemyAttackStyle::MagicBolt);
        assert_eq!(warlock.attack_damage_range, Some((12, 18)));
        assert_eq!(
            warlock.on_hit_status_effect,
            Some(EnemyStatusEffect::Degrade)
        );
        assert_eq!(warlock.on_hit_status_chance_percent, 50);
        for (shaman, effect) in [
            (red_shaman, EnemyStatusEffect::Weakness),
            (blue_shaman, EnemyStatusEffect::Vulnerable),
            (purple_shaman, EnemyStatusEffect::Hex),
        ] {
            assert_eq!(shaman.attack_style, EnemyAttackStyle::MagicBolt);
            assert_eq!(shaman.attack_range, 7.0);
            assert_eq!(shaman.attack_windup_seconds, 1.0);
            assert_eq!(shaman.attack_damage_range, Some((6, 15)));
            assert_eq!(shaman.melee_damage_range, Some((5, 10)));
            assert_eq!(shaman.on_hit_status_effect, Some(effect));
            assert_eq!(shaman.on_hit_status_chance_percent, 50);
        }
        assert_eq!(generic_caster.attack_style, EnemyAttackStyle::Melee);
        assert!(brute.attack_recovery_seconds > rat.attack_recovery_seconds);
        assert!(boss.attack_damage > fungal.attack_damage);
        assert!(swarm.move_speed > fungal.move_speed);
    }

    #[test]
    fn demon_spawner_does_not_inherit_heavy_enemy_movement() {
        let heavy = enemy_config_from_snapshot(2, 7);
        let spawner = enemy_config_from_snapshot(2, 44);
        assert!(heavy.move_speed > 0.0);
        assert_eq!(spawner.move_speed, 0.0);
        assert_eq!(spawner.attack_damage, heavy.attack_damage);
    }

    #[test]
    fn campaign_floor_can_spawn_eight_rust_enemy_actors_across_connected_rooms() {
        let solid = build_fps_floor(20, 18).unwrap();
        let tile_types = neutral_tile_types(&solid);
        let session = AndroidFpsSession::new(FpsSessionConfig {
            width: 20,
            height: 18,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 4 * 20 + 4,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(20, 18, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(4.5, 4.5),
            player_yaw: 0.0,
            enemy_spawns: vec![
                (7, Vec2::new(7.5, 7.5), 46, EnemyConfig::default()),
                (8, Vec2::new(14.5, 5.5), 60, EnemyConfig::default()),
                (9, Vec2::new(14.5, 13.5), 72, EnemyConfig::default()),
                (10, Vec2::new(3.5, 6.5), 42, EnemyConfig::default()),
                (11, Vec2::new(5.5, 3.5), 44, EnemyConfig::default()),
                (12, Vec2::new(12.5, 3.5), 48, EnemyConfig::default()),
                (13, Vec2::new(16.5, 7.5), 52, EnemyConfig::default()),
                (14, Vec2::new(12.5, 14.5), 58, EnemyConfig::default()),
            ],
            enemy_visual_kinds: vec![1, 2, 3, 4, 5, 6, 7, 8],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap();

        assert_eq!(session.runtime.enemies().len(), 8);
        let snapshot = session.state_snapshot();
        assert_eq!(snapshot[ENEMY_COUNT_INDEX], 8.0);
        assert_eq!(snapshot[ENEMY_DATA_START], 7.5);
        assert_eq!(snapshot[ENEMY_DATA_START + ENEMY_DATA_STRIDE], 14.5);
        assert_eq!(snapshot[ENEMY_DATA_START + ENEMY_DATA_STRIDE * 7], 12.5);
        assert_eq!(snapshot[ENEMY_DATA_START + 4], 1.0);
        assert_eq!(snapshot[ENEMY_DATA_START + ENEMY_DATA_STRIDE * 7 + 4], 8.0);
        assert_eq!(snapshot[BOLT_CYCLE_INDEX], 0.0);
        assert_eq!(snapshot[MUZZLE_FLASH_INDEX], 0.0);
    }

    #[test]
    fn compact_campaign_floor_can_create_a_valid_fps_session() {
        let width = 7;
        let height = 7;
        let mut solid = vec![true; width * height];
        carve_room(&mut solid, width, 1, 1, 6, 6);
        let tile_types = neutral_tile_types(&solid);
        let session = AndroidFpsSession::new(FpsSessionConfig {
            width,
            height,
            world_seed: 42,
            depth: 1,
            branch: 0,
            entrance_cell: 3 * width + 3,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(width, height, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(3.5, 3.5),
            player_yaw: 0.0,
            enemy_spawns: Vec::new(),
            enemy_visual_kinds: Vec::new(),
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 20,
            player_max_hp: 20,
        })
        .unwrap();
        assert_eq!(session.state_snapshot()[0], 3.5);
        assert_eq!(session.state_snapshot()[1], 3.5);
    }

    pub(super) fn town_config(position: Vec2) -> FpsSessionConfig {
        use surface_town::{new_town, TownTiles, HEIGHT, WIDTH};
        let tiles = new_town(TownTiles {
            wall: 4,
            ground: 1,
            grass: 2,
            paving: 9,
            indoors: 1,
            door: 5,
            statue: 23,
            shelf: 27,
            barricade: 3,
            water: 29,
            exit: 8,
        });
        let solid: Vec<_> = tiles
            .iter()
            .map(|&id| matches!(id, 4 | 5 | 23 | 27 | 3))
            .collect();
        FpsSessionConfig {
            width: WIDTH,
            height: HEIGHT,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: position.x as usize + position.y as usize * WIDTH,
            exit_cell: None,
            solid,
            tile_types: tiles,
            height_field: HeightField::flat(WIDTH, HEIGHT, 0.0, 2.8).unwrap(),
            player_position: position,
            player_yaw: std::f32::consts::FRAC_PI_2,
            enemy_spawns: Vec::new(),
            enemy_visual_kinds: Vec::new(),
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        }
    }

    #[test]
    fn inn_storey_scopes_rendering_without_changing_actor_or_heap_slots() {
        use surface_town::{
            is_upper_inn_cell, upper_inn_cells, HEIGHT, INN_CEILING, INN_FLOOR, INN_GUEST_DOOR,
            INN_UPPER_ARRIVAL, WIDTH,
        };
        let position = |cell| Vec2::new((cell % WIDTH) as f32 + 0.5, (cell / WIDTH) as f32 + 0.5);
        let config = |cell| {
            let mut cfg = town_config(position(cell));
            let mut floor = vec![0.; WIDTH * HEIGHT];
            let mut ceiling = vec![2.8; WIDTH * HEIGHT];
            for index in upper_inn_cells() {
                floor[index] = INN_FLOOR;
                ceiling[index] = INN_CEILING;
            }
            cfg.height_field =
                HeightField::new(WIDTH, HEIGHT, floor, ceiling, vec![None; WIDTH * HEIGHT])
                    .unwrap();
            cfg.enemy_spawns
                .push((42, position(15 + 54 * WIDTH), 20, EnemyConfig::default()));
            cfg.enemy_visual_kinds.push(1);
            cfg.item_snapshots.push(FpsItemSnapshot {
                cell_x: 16,
                cell_y: 55,
                kind: 0,
                count: 1,
                visual: 2,
            });
            cfg
        };
        let mut ground = AndroidFpsSession::new_with_live(config(12 + 15 * WIDTH), true).unwrap();
        let upper = AndroidFpsSession::new_with_live(config(INN_UPPER_ARRIVAL), true).unwrap();
        assert!(ground.hide_upper_inn && !upper.hide_upper_inn);
        assert_eq!(ground.solid, upper.solid);
        assert_eq!(ground.tile_types, upper.tile_types);
        assert_eq!(
            ground.height_field.floor_heights(),
            upper.height_field.floor_heights()
        );
        let has_room_door = |world: &WorldMesh| {
            world
                .door_panels
                .iter()
                .any(|door| door.cell == INN_GUEST_DOOR)
        };
        assert!(!has_room_door(&ground.world_mesh));
        assert!(has_room_door(&upper.world_mesh));
        let a = ground.state_snapshot();
        let b = upper.state_snapshot();
        assert_eq!(
            a[ENEMY_DATA_START..ENEMY_DATA_START + ENEMY_DATA_STRIDE],
            b[ENEMY_DATA_START..ENEMY_DATA_START + ENEMY_DATA_STRIDE]
        );
        assert_eq!(
            a[ITEM_DATA_START..ITEM_DATA_START + ITEM_DATA_STRIDE],
            b[ITEM_DATA_START..ITEM_DATA_START + ITEM_DATA_STRIDE]
        );
        assert_eq!(a[ENEMY_RENDER_DATA_START + 3], -1.);
        assert!(b[ENEMY_RENDER_DATA_START + 3] >= 0.);
        assert_eq!(a[ITEM_RENDER_DATA_START + 1], -1.);
        assert_eq!(b[ITEM_RENDER_DATA_START + 1], 2.);
        ground.rebuild_world_mesh().unwrap();
        assert!(ground
            .world_mesh
            .door_panels
            .iter()
            .all(|door| !is_upper_inn_cell(door.cell)));
    }

    pub(super) fn input(s: &mut AndroidFpsSession, bits: i32, dt: f64) {
        s.step_with_defense(
            dt,
            FrameControls {
                move_forward: 0.,
                move_right: 0.,
                look_x: 0.,
                look_y: 0.,
                sprint: false,
                trigger_held: false,
            },
            false,
            false,
            bits,
            FpsHitModifiers {
                player_defense_skill: 5,
                player_defense_roll_multiplier: 1.,
                enemy_attack_roll_multipliers: &[],
            },
        )
        .unwrap()
    }

    #[test]
    fn parry_events_survive_catch_up_without_replaying_or_changing_aim() {
        for status in [1, 2] {
            let mut session = test_session();
            session.live = true;
            for _ in 0..600 {
                input(&mut session, 0, 1. / 120.);
                if session.runtime.parry_status() == status {
                    break;
                }
            }
            assert_eq!(session.runtime.parry_status(), status);
            let aim = session.runtime.player_controller().aim_ray().unwrap();
            let initial = session.state_snapshot();
            let mesh_revision = session.gpu_weapon_revision;
            input(&mut session, 4, 0.);
            assert_eq!(session.frame_event_flags & EVENT_PARRY, 0);
            input(&mut session, 0, 1. / 20.);
            assert_ne!(session.frame_event_flags & EVENT_PARRY, 0);
            let guard = session.state_snapshot();
            assert_eq!(guard[PARRY_STATUS_INDEX], (status + 2) as f32);
            assert_ne!(
                guard[VIEWMODEL_MATRIX_START],
                initial[VIEWMODEL_MATRIX_START]
            );
            input(&mut session, 4, 1. / 20.);
            let counter = session.state_snapshot();
            let flags = counter[30] as u32;
            assert_ne!(flags & EVENT_COUNTER, 0);
            assert_eq!(flags & EVENT_PARRY, 0);
            assert_eq!(flags & EVENT_PERFECT_COUNTER != 0, status == 2);
            assert_eq!(
                initial[10] - counter[10],
                if status == 2 { 16. } else { 12. }
            );
            assert_eq!(session.runtime.player_controller().aim_ray().unwrap(), aim);
            assert_eq!(session.gpu_weapon_revision, mesh_revision);
            input(&mut session, 0, 0.);
            assert_eq!(session.frame_event_flags, 0);
        }
    }

    #[test]
    fn saved_shelves_restore_collision_without_replaying_events() {
        let config = || town_config(Vec2::new(12.5, 71.5));
        let mut session = AndroidFpsSession::new_with_live(config(), true).unwrap();
        let saved = 2 | (1 << 2) | (2 << 14);
        let cleared = session.restore_shelves(saved);
        assert_eq!(cleared[0], GROCERY_SHELVES[0] as i32);
        assert_eq!(cleared[7], GROCERY_SHELVES[7] as i32);
        assert_eq!(cleared[1], 0);
        assert_eq!(session.grocery_mask as i32, saved);
        assert_eq!(session.state_snapshot()[DEBRIS_COUNT], 0.);
        assert_eq!(session.frame_event_flags, 0);
        assert!(!session.solid[GROCERY_SHELVES[7]]);
        assert!(session.ballistica_passable[GROCERY_SHELVES[0]]);
        input(&mut session, 16, 1. / 60.);
        assert!(!session.solid[GROCERY_SHELVES[1]]);
        let mut off = AndroidFpsSession::new(config()).unwrap();
        assert_eq!(off.restore_shelves(saved), [0; 8]);
        assert_eq!(off.grocery_mask, 0);
        let mut other = AndroidFpsSession::new_with_live(config(), true).unwrap();
        other.static_occupied_cells.push(GROCERY_SHELVES[0]);
        other.tile_types[GROCERY_SHELVES[7]] = 4;
        for invalid in [0, -1, 65536, 65535] {
            assert_eq!(other.restore_shelves(invalid), [0; 8]);
            assert_eq!(other.grocery_mask, 0);
        }
        assert_eq!(other.restore_shelves(saved), [0; 8]);
        assert_eq!(other.grocery_mask, 4);
    }

    #[test]
    fn sleeping_player_cannot_board_lift_or_jump_with_host_side_actions() {
        let ground = Vec2::new(16., 74.);
        let mut session = AndroidFpsSession::new_with_live(town_config(ground), true).unwrap();
        let mut saved = session.runtime.player_effect_snapshot();
        let lullaby_word = dungeon_fps::status_effects::STATUS_SNAPSHOT_WORDS;
        saved[lullaby_word] = 8.0_f64.to_bits();
        session
            .runtime
            .restore_player_effect_snapshot(&saved)
            .unwrap();

        input(&mut session, 8 | 1, 1. / 60.);
        assert!(session.ride.is_none());
        assert!(session.runtime.player_controller().grounded());
        assert_eq!(session.runtime.player_controller().position(), ground);
        assert!(session.runtime.lullaby_timers()[1] < 8.0);

        saved[lullaby_word] = 0;
        session
            .runtime
            .restore_player_effect_snapshot(&saved)
            .unwrap();
        input(&mut session, 8, 1. / 60.);
        assert!(session.ride.is_some());
    }

    #[test]
    fn live_lift_round_trip_moves_camera_without_mutating_ground_or_mesh() {
        let ground = Vec2::new(16., 74.);
        let mut disabled = AndroidFpsSession::new(town_config(ground)).unwrap();
        input(&mut disabled, 8, 1. / 60.);
        assert_eq!(disabled.state_snapshot()[LIFT_ACTION_INDEX], 0.);
        assert!(disabled.ride.is_none());
        let mut session = AndroidFpsSession::new_with_live(town_config(ground), true).unwrap();
        let rev = session.world_mesh_revision;
        let before = session.state_snapshot()[RENDER_CAMERA_POSITION_Z_INDEX];
        assert_eq!(session.state_snapshot()[LIFT_ACTION_INDEX], 1.);
        for (height, action) in [(3.6, 3.), (0., 1.)] {
            input(&mut session, 8, 1. / 60.);
            let mut chimes = 0;
            for _ in 0..240 {
                input(&mut session, 0, 1. / 60.);
                chimes += u32::from(session.frame_event_flags & EVENT_LIFT_ARRIVE != 0);
            }
            assert_eq!(chimes, 1);
            let state = session.state_snapshot();
            assert_eq!(state[LIFT_ACTION_INDEX], action);
            assert!((state[LIFT_HEIGHT_INDEX] - height).abs() < 0.01);
            assert!((state[RENDER_CAMERA_POSITION_Z_INDEX] - before - height).abs() < 0.02);
            assert_eq!(session.runtime.player_controller().position(), ground);
            assert_eq!(session.world_mesh_revision, rev);
        }
    }

    #[test]
    fn berserk_heavy_dents_one_shelf_at_the_authored_frame() {
        let mut session =
            AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), true).unwrap();
        session.select_weapon(ViewmodelKind::Berserk);
        let controls = FrameControls {
            move_forward: 0.,
            move_right: 0.,
            look_x: 0.,
            look_y: 0.,
            sprint: false,
            trigger_held: false,
        };
        session.step(0., controls, true, false).unwrap();
        for _ in 0..131 {
            session.step(1. / 120., controls, false, false).unwrap();
            assert_eq!(session.grocery_mask, 0);
        }
        session.step(1. / 120., controls, false, false).unwrap();
        assert_eq!(session.grocery_mask, 4);
        assert_ne!(session.frame_event_flags & EVENT_SHELF_HIT, 0);
        assert_eq!(session.extra_audio_flags, BladeSound::Slam as u32);
        session.step(0., controls, false, false).unwrap();
        assert_eq!(session.extra_audio_flags, 0);
        assert_eq!(session.grocery_mask, 4);
    }

    #[test]
    fn grocery_impacts_respect_first_surface_and_share_the_touch_overlay() {
        for (live, expected) in [(false, 0.), (true, 4.)] {
            let mut session =
                AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), live).unwrap();
            let rev = session.world_mesh_revision;
            assert_eq!(
                snapshot_prefix(&session.state_snapshot()).len(),
                DEBRIS_START + PELLET_FX_HEADER
            );
            let ray = AimRay {
                origin: Vec3::new(12.5, 71.5, 2.2),
                direction: Vec3::new(-1., 0., 0.),
            };
            assert_eq!(session.shelf_contact(ray, 0.5), None);
            assert_eq!(
                session.shelf_contact(
                    AimRay {
                        origin: Vec3::new(12.5, 71.5, 1.4),
                        ..ray
                    },
                    0.5
                ),
                live.then_some(GROCERY_SHELVES[0])
            );
            let controls = FrameControls {
                move_forward: 0.,
                move_right: 0.,
                look_x: 0.,
                look_y: 0.,
                sprint: false,
                trigger_held: true,
            };
            session.step(1. / 60., controls, false, false).unwrap();
            let state = session.state_snapshot();
            assert_eq!(state[GROCERY_MASK_INDEX], expected);
            if live {
                assert_eq!(state[DEBRIS_COUNT], 3.);
                let flags = state[30] as u32;
                assert_ne!(flags & EVENT_SHELF_HIT, 0);
                assert_eq!((flags >> SHELF_SOURCE_SHIFT) & 15, 2);
                input(&mut session, 0, 0.);
                assert_eq!(session.frame_event_flags, 0);
                assert_eq!(
                    snapshot_prefix(&state).len(),
                    DEBRIS_START + 3 * DEBRIS_STRIDE + PELLET_FX_HEADER
                );
                input(&mut session, 16, 1. / 60.);
                assert_eq!(session.grocery_mask, 8);
                assert_eq!(session.state_snapshot()[DEBRIS_COUNT], 12.);
                assert_ne!(session.frame_event_flags & EVENT_SHELF_BREAK, 0);
                assert!(!session.solid[GROCERY_SHELVES[1]]);
                for _ in 0..130 {
                    input(&mut session, 0, 1. / 60.);
                }
                assert_eq!(
                    snapshot_prefix(&session.state_snapshot()).len(),
                    DEBRIS_START + PELLET_FX_HEADER
                );
            }
            assert_eq!(session.world_mesh_revision, rev);
        }
    }

    #[test]
    fn live_grocery_is_edge_triggered_and_survives_legacy_sync_without_rebuild() {
        let cell = GROCERY_SHELVES[1];
        let aisle = cell - 1;
        let config = town_config(Vec2::new(12.5, 71.5));
        let tiles = config.tile_types.clone();
        let solid = config.solid.clone();
        let mut session = AndroidFpsSession::new_with_live(config, true).unwrap();
        let rev = session.world_mesh_revision;
        assert_eq!(session.state_snapshot()[GROCERY_ACTION_INDEX], cell as f32);
        input(&mut session, 16, 0.);
        assert_eq!(session.grocery_mask, 0);
        input(&mut session, 16, 1. / 30.);
        input(&mut session, 16, 1. / 60.);
        assert_eq!(session.grocery_mask, 4);
        assert!(session.solid[cell]);
        input(&mut session, 0, 1. / 120.);
        input(&mut session, 16, 1. / 120.);
        assert_eq!(session.grocery_mask, 8);
        assert!(!session.solid[cell]);
        assert!(session.solid[cell - 2]);
        let inside = Vec2::new(13.5, 71.5);
        session.sync_buffers.next = CampaignSyncSnapshot {
            player_position: inside,
            player_hp: 100,
            player_alive: true,
            tile_types: tiles,
            solid: solid.clone(),
            ..Default::default()
        };
        session.sync_buffers.ballistica_passable = solid.iter().map(|v| !*v).collect();
        session.sync_buffers.ballistica_avoid = vec![false; solid.len()];
        session.sync_buffers.ballistica_solid = solid;
        session.commit_campaign_sync().unwrap();
        assert_eq!(session.runtime.player_controller().position(), inside);
        assert_eq!(session.world_mesh_revision, rev);
        assert!(!session.ballistica_solid[cell] && session.ballistica_passable[cell]);
        let state = session.state_snapshot();
        assert_eq!(state[GROCERY_MASK_INDEX], 8.);
        assert_eq!(state[GROCERY_SAFE_CELL_INDEX], aisle as f32);
        assert_eq!(state[GROCERY_CLEARED_INDEX], cell as f32);
        assert_eq!(state[GROCERY_ACTION_INDEX], 0.);
        let vertices = session.world_mesh.vertices.clone();
        session.rebuild_world_mesh().unwrap();
        assert!(session.world_mesh.vertices == vertices);
        assert!(!session.solid[cell]);
    }

    #[test]
    fn campaign_floor_snapshot_can_create_a_valid_session_without_live_mobs() {
        let solid = build_fps_floor(20, 18).unwrap();
        let tile_types = neutral_tile_types(&solid);
        let session = AndroidFpsSession::new(FpsSessionConfig {
            width: 20,
            height: 18,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 4 * 20 + 4,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(20, 18, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(4.5, 4.5),
            player_yaw: 0.0,
            enemy_spawns: Vec::new(),
            enemy_visual_kinds: Vec::new(),
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap();

        assert!(session.runtime.enemies().is_empty());
        assert_eq!(session.state_snapshot()[ENEMY_COUNT_INDEX], 0.0);
    }

    #[test]
    fn packed_backpack_preserves_bags_and_distinct_stacks_across_frames() {
        let item = FpsBackpackItemSnapshot {
            instance_id: 12,
            quantity: 3,
            bag_capacity: 0,
        };
        let mut session = session_with_backpack(vec![
            FpsBackpackItemSnapshot {
                instance_id: 11,
                quantity: 1,
                bag_capacity: 4,
            },
            item,
            FpsBackpackItemSnapshot {
                instance_id: 13,
                ..item
            },
        ]);
        let before = session.state_snapshot();
        assert_eq!(before[BACKPACK_ITEM_COUNT_INDEX], 3.0);
        assert_eq!(
            before[BACKPACK_ITEMS_START..BACKPACK_ITEMS_START + 9],
            [11., 1., 1., 12., 3., 0., 13., 3., 0.]
        );
        session
            .step(
                1.0 / 60.0,
                FrameControls {
                    move_forward: 1.,
                    move_right: 0.,
                    look_x: 0.,
                    look_y: 0.,
                    sprint: true,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();
        let after = session.state_snapshot();
        assert_eq!(
            before[BACKPACK_CAPACITY_INDEX..ACTIVE_WEAPON_INDEX],
            after[BACKPACK_CAPACITY_INDEX..ACTIVE_WEAPON_INDEX]
        );
    }

    #[test]
    fn original_item_heap_snapshot_survives_the_frame_state_contract() {
        let mut session = test_session();
        session.item_snapshots = vec![FpsItemSnapshot {
            cell_x: 4,
            cell_y: 5,
            kind: 3,
            count: 2,
            visual: 13,
        }];

        let snapshot = session.state_snapshot();
        assert_eq!(snapshot[ITEM_COUNT_INDEX], 1.0);
        assert_eq!(snapshot[ITEM_DATA_START], 4.0);
        assert_eq!(snapshot[ITEM_DATA_START + 1], 5.0);
        assert_eq!(snapshot[ITEM_DATA_START + 2], 3.0);
        assert_eq!(snapshot[ITEM_DATA_START + 3], 2.0);
        let render_base = ITEM_RENDER_DATA_START;
        assert_eq!(snapshot[render_base], 0.0);
        assert_eq!(snapshot[render_base + 1], 13.0);
    }

    #[test]
    fn fps_floor_has_boundary_walls_connected_rooms_passages_and_cover() {
        let width = 20;
        let height = 18;
        let map = build_fps_floor(width, height).unwrap();
        assert_eq!(map.len(), width * height);
        assert!(map[0]);
        assert!(map[width - 1]);
        assert!(map[(height - 1) * width]);
        assert!(!map[4 * width + 4]); // Spawn chamber.
        assert!(!map[5 * width + 9]); // Passage between the first two rooms.
        assert!(!map[10 * width + 14]); // Passage into the lower chamber.
        assert!(!map[5 * width + 14]); // Central chamber.
        assert!(!map[13 * width + 14]); // Lower chamber.
        assert!(map[4 * width + 5]); // Stone cover in the spawn chamber.
    }

    #[test]
    fn runtime_session_advances_continuous_movement_on_fixed_steps() {
        let mut session = test_session();
        let mut expected_bob = 0.0_f32;
        for _ in 0..2 {
            session
                .step(
                    1.0 / SIMULATION_HZ as f64,
                    FrameControls {
                        move_forward: 1.0,
                        move_right: 0.0,
                        look_x: 0.0,
                        look_y: 0.0,
                        sprint: false,
                        trigger_held: false,
                    },
                    false,
                    false,
                )
                .unwrap();
            let speed_fraction =
                (session.runtime.player_controller().velocity().length() / 6.5).clamp(0.0, 1.0);
            expected_bob += (1.0 / SIMULATION_HZ as f32) * speed_fraction * 8.2;
        }

        assert!(session.runtime.player_controller().position().y > 2.5);
        assert!(session.last_step_count >= 1.0);
        assert!(session.viewmodel_bob_phase > 0.0);
        assert!((session.viewmodel_bob_phase - expected_bob).abs() < 0.0001);
    }

    #[test]
    fn campaign_jni_frame_data_distinguishes_sprint_landing_and_four_cell_fall() {
        for (pit_depth, can_fall, expect_landing) in
            [(3, true, true), (4, true, false), (3, false, true)]
        {
            let size = 12;
            let mut solid = open_test_map();
            let mut tiles = neutral_tile_types(&solid);
            for y in 5..5 + pit_depth {
                for x in 1..size - 1 {
                    let cell = y * size + x;
                    solid[cell] = true;
                    tiles[cell] = 0;
                }
            }
            let mut session = AndroidFpsSession::new(FpsSessionConfig {
                width: size,
                height: size,
                world_seed: 42,
                depth: 4,
                branch: 0,
                entrance_cell: 2 * size + 5,
                exit_cell: None,
                solid,
                tile_types: tiles.clone(),
                height_field: HeightField::flat(size, size, 0.0, 2.8).unwrap(),
                player_position: Vec2::new(5.5, 2.5),
                player_yaw: 0.0,
                enemy_spawns: Vec::new(),
                enemy_visual_kinds: Vec::new(),
                item_snapshots: Vec::new(),
                backpack_items: Vec::new(),
                backpack_capacity: None,
                player_hp: 100,
                player_max_hp: 100,
            })
            .unwrap();
            let controls = FrameControls {
                move_forward: 0.98,
                move_right: 0.0,
                look_x: 0.0,
                look_y: 0.0,
                sprint: true,
                trigger_held: false,
            };
            let defense = FpsHitModifiers {
                player_defense_skill: 5,
                player_defense_roll_multiplier: 1.0,
                enemy_attack_roll_multipliers: &[],
            };
            let dt = 1.0 / SIMULATION_HZ as f64;
            let fall_bit = if can_fall { 2 } else { 0 };
            for _ in 0..150 {
                if session.runtime.player_controller().position().y >= 4.48 {
                    break;
                }
                session
                    .step_with_defense(dt, controls, false, false, fall_bit, defense)
                    .unwrap();
            }
            assert!(session.runtime.player_controller().position().y >= 4.48);
            let released_stick = FrameControls {
                move_forward: 0.0,
                sprint: false,
                ..controls
            };
            // The player can let go of the movement stick on the jump frame.
            // Android queues the jump even on a render frame with no fixed step.
            session
                .step_with_defense(0.0, released_stick, false, false, fall_bit | 1, defense)
                .unwrap();
            session
                .step_with_defense(dt, released_stick, false, false, fall_bit, defense)
                .unwrap();
            assert_eq!(session.state_snapshot()[PLAYER_GROUNDED_INDEX], 0.0);
            let mut darkened = false;
            for _ in 0..180 {
                session
                    .step_with_defense(dt, released_stick, false, false, fall_bit, defense)
                    .unwrap();
                let snapshot = session.state_snapshot();
                darkened |= snapshot[CHASM_DARKNESS_INDEX] > 0.01;
                if snapshot[PLAYER_GROUNDED_INDEX] > 0.0 || snapshot[CHASM_DESTINATION_INDEX] >= 0.0
                {
                    break;
                }
            }
            let snapshot = session.state_snapshot();
            if expect_landing {
                assert_eq!(snapshot[PLAYER_GROUNDED_INDEX], 1.0);
                assert!(snapshot[PLAYER_LANDING_X_INDEX] >= 0.0);
                let landing_y = snapshot[PLAYER_LANDING_Y_INDEX];
                if can_fall {
                    assert!(landing_y >= (5 + pit_depth) as f32);
                } else {
                    assert!((0.0..5.0).contains(&landing_y));
                }
                assert_eq!(snapshot[CHASM_DESTINATION_INDEX], -1.0);
                assert!(!darkened);
            } else {
                assert_eq!(snapshot[PLAYER_GROUNDED_INDEX], 0.0);
                assert_eq!(snapshot[PLAYER_LANDING_Y_INDEX], -1.0);
                assert!(darkened);
                let cell = snapshot[CHASM_DESTINATION_INDEX];
                assert!(cell >= 0.0 && tiles[cell as usize] == 0);
                session
                    .step_with_defense(dt, released_stick, false, false, fall_bit | 1, defense)
                    .unwrap();
                assert_eq!(session.state_snapshot()[CHASM_DESTINATION_INDEX], cell);
            }
        }
    }

    #[test]
    fn viewmodel_bob_stays_still_when_player_is_blocked_by_wall() {
        let mut solid = open_test_map();
        // Player faces +Y. Put a wall just ahead of the spawn while leaving
        // the initial collision radius valid.
        solid[3 * 12 + 2] = true;
        let tile_types = neutral_tile_types(&solid);
        let mut session = AndroidFpsSession::new(FpsSessionConfig {
            width: 12,
            height: 12,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 2 * 12 + 2,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(12, 12, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(2.5, 2.779),
            player_yaw: 0.0,
            enemy_spawns: vec![(7, Vec2::new(2.5, 7.5), 60, EnemyConfig::default())],
            enemy_visual_kinds: vec![0],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap();

        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 1.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();

        assert_eq!(session.runtime.player_controller().velocity().length(), 0.0);
        assert_eq!(session.viewmodel_bob_phase, 0.0);
    }

    #[test]
    fn non_firing_movement_preserves_first_shot_after_idle_ticks() {
        let mut session = test_session();
        let idle = FrameControls {
            move_forward: 1.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: true,
            trigger_held: false,
        };
        let dt = 1.0 / f64::from(SIMULATION_HZ);
        let initial = session.runtime.player_controller().position();
        let magazine = session.runtime.weapon().magazine();
        for _ in 0..8 {
            session.step(dt, idle, false, false).unwrap();
            let frame = session.last_frame.as_ref().unwrap();
            assert!(frame.weapon.shot.is_none());
            assert!(frame.tracer.is_none());
            assert_eq!(session.runtime.weapon().magazine(), magazine);
        }
        assert!(session.runtime.player_controller().position().y > initial.y);
        session
            .step(
                dt,
                FrameControls {
                    trigger_held: true,
                    ..idle
                },
                false,
                false,
            )
            .unwrap();
        assert_eq!(session.runtime.weapon().magazine(), magazine - 1);
        assert_ne!(session.frame_event_flags & EVENT_SHOT, 0);
        assert!(session.last_frame.as_ref().unwrap().tracer.is_some());
    }

    #[test]
    fn wolf_sight_is_fixed_step_and_clears_on_reload_and_swap() {
        let mut session = test_session();
        let look = FrameControls {
            move_forward: 0.,
            move_right: 0.,
            look_x: 0.,
            look_y: 0.,
            sprint: false,
            trigger_held: false,
        };
        let hold = |session: &mut AndroidFpsSession, reload: bool| {
            session
                .step_with_defense(
                    0.05,
                    look,
                    reload,
                    false,
                    SIGHT_INPUT,
                    FpsHitModifiers {
                        player_defense_skill: 5,
                        player_defense_roll_multiplier: 1.,
                        enemy_attack_roll_multipliers: &[],
                    },
                )
                .unwrap()
        };
        for _ in 0..5 {
            hold(&mut session, false);
        }
        assert_eq!(session.sight, 1.);
        assert_eq!(
            effect_hud_tail(&session)[ICY_TOUCH_OUTPUT_FLOATS - OUTPUT_FLOATS],
            1.
        );
        session
            .step(
                0.05,
                FrameControls {
                    trigger_held: true,
                    ..look
                },
                false,
                false,
            )
            .unwrap();
        for i in 0..4 {
            hold(&mut session, i == 0);
        }
        assert!(session.runtime.weapon().is_reloading());
        assert_eq!(session.sight, 0.);
        session.select_weapon(ViewmodelKind::Saiga12);
        hold(&mut session, false);
        assert_eq!(session.sight, 0.);
    }

    #[test]
    fn ak_game_report_event_is_exclusive_and_survives_float_snapshot() {
        for kind in ViewmodelKind::ALL {
            let mut session = test_session();
            session.select_weapon(kind);
            let controls = FrameControls {
                move_forward: 0.0,
                move_right: 0.0,
                look_x: 0.0,
                look_y: 0.0,
                sprint: false,
                trigger_held: true,
            };
            session
                .step(1.0 / f64::from(SIMULATION_HZ), controls, false, false)
                .unwrap();
            let flags = session.state_snapshot()[30] as u32;
            assert_eq!(
                flags & EVENT_AK_GAME_REPORT != 0,
                kind == ViewmodelKind::Ak102
            );
            assert_eq!(flags, session.frame_event_flags);
        }
        assert_eq!(0x00ff_ffff_u32 as f32 as u32, 0x00ff_ffff);
    }

    #[test]
    fn audio_events_are_fresh_on_consecutive_catch_up_frames_and_clear_on_zero_ticks() {
        let mut session = test_session();
        let firing = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: true,
        };
        let catch_up = f64::from(MAX_STEPS_PER_FRAME) / f64::from(SIMULATION_HZ);
        for _ in 0..2 {
            session.step(catch_up, firing, false, false).unwrap();
            assert_ne!(
                session.state_snapshot()[30] as u32 & EVENT_SHOT,
                0,
                "a new rifle report can occur on two consecutive render frames"
            );
        }
        assert_eq!(session.runtime.weapon().magazine(), 28);

        session.step(0.0, firing, false, false).unwrap();
        assert_eq!(session.state_snapshot()[30] as u32 & EVENT_SHOT, 0);
        assert_eq!(session.runtime.weapon().magazine(), 28);
    }

    #[test]
    fn switching_slots_without_a_tick_preserves_each_reload_pose() {
        let mut session = test_session();
        let idle = FrameControls {
            move_forward: 0.,
            move_right: 0.,
            look_x: 0.,
            look_y: 0.,
            sprint: false,
            trigger_held: false,
        };
        let empty = session.runtime.weapon().with_saved_ammo(0, 30).unwrap();
        session.runtime.replace_weapon(empty);
        session
            .step(1. / f64::from(SIMULATION_HZ), idle, true, false)
            .unwrap();
        let before = session.state_snapshot();
        assert_eq!(&before[17..19], &[1., 1.]);
        assert!(before[29] > 0.);
        session.select_weapon(ViewmodelKind::Saiga12);
        let other = session.state_snapshot();
        assert_eq!(&other[17..19], &[0., 0.]);
        assert_eq!(other[29], 0.);
        session.select_weapon(ViewmodelKind::Ak102);
        let resumed = session.state_snapshot();
        assert_eq!(&resumed[17..19], &before[17..19]);
        assert_eq!(resumed[29], before[29]);
    }

    #[test]
    fn reload_timeline_emits_start_insert_and_bolt_events_from_rust() {
        let mut session = test_session();
        let idle = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: false,
        };

        // The test arena starts with a full magazine; fire once so the
        // authoritative Rust weapon state allows a reload to begin.
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    trigger_held: true,
                    ..idle
                },
                false,
                false,
            )
            .unwrap();
        assert_eq!(session.runtime.weapon().magazine(), 29);

        session
            .step(1.0 / SIMULATION_HZ as f64, idle, true, false)
            .unwrap();
        assert_ne!(session.frame_event_flags & EVENT_RELOAD_STARTED, 0);
        assert!(session.last_reload_progress > 0.0);

        let mut insert_seen = false;
        for _ in 0..150 {
            session
                .step(1.0 / SIMULATION_HZ as f64, idle, false, false)
                .unwrap();
            if session.frame_event_flags & EVENT_MAGAZINE_INSERTED != 0 {
                insert_seen = true;
                break;
            }
        }
        assert!(
            insert_seen,
            "magazine insert event must occur at its reload keyframe"
        );

        let mut bolt_seen = false;
        for _ in 0..160 {
            session
                .step(1.0 / SIMULATION_HZ as f64, idle, false, false)
                .unwrap();
            if session.frame_event_flags & EVENT_BOLT_RELEASED != 0 {
                bolt_seen = true;
                break;
            }
        }
        assert!(
            bolt_seen,
            "bolt release event must occur when reload completes"
        );
        assert_eq!(
            session.last_frame.as_ref().unwrap().weapon.reload_progress,
            1.0
        );

        let snapshot = session.state_snapshot();
        assert_eq!(snapshot[29], 1.0);
        assert_eq!(snapshot[30], session.frame_event_flags as f32);
    }

    #[test]
    fn saiga12_weapon_swap_preserves_both_magazines_and_changes_snapshot_id() {
        let mut session = test_session();
        let ak_before = session.runtime.weapon();
        assert_eq!(ak_before.magazine(), 30);
        assert_eq!(ak_before.reserve(), u16::MAX);
        assert_eq!(session.state_snapshot()[ACTIVE_WEAPON_INDEX], 0.0);

        session.switch_weapon();
        let saiga = session.runtime.weapon();
        assert_eq!(saiga.magazine(), 8);
        assert_eq!(saiga.reserve(), 40);
        assert_eq!(session.state_snapshot()[ACTIVE_WEAPON_INDEX], 1.0);

        session.select_weapon(ViewmodelKind::Ak102);
        let ak_after = session.runtime.weapon();
        assert_eq!(ak_after.magazine(), 30);
        assert_eq!(ak_after.reserve(), u16::MAX);
        assert_eq!(session.state_snapshot()[ACTIVE_WEAPON_INDEX], 0.0);
    }

    #[test]
    fn campaign_loadout_round_trips_all_slots_and_active_runtime_ammo() {
        let defaults = test_session().campaign_loadout();
        let mut previous = test_session();
        let saved = [1, 4, 11, 65535, 3, 21, 2, 13, 1, 8, 8, 17, 4, 9];
        assert!(previous.restore_campaign_loadout(saved));
        assert_eq!(previous.active_weapon, ViewmodelKind::Mk14);
        assert_eq!(previous.runtime.add_reserve_ammo(6), 6);
        let mut expected = saved;
        expected[11] += 6;
        assert_eq!(previous.campaign_loadout(), expected);
        previous.select_weapon(ViewmodelKind::Berserk);
        expected[1] = 6;
        assert_eq!(previous.campaign_loadout(), expected);

        let mut next_floor = test_session();
        assert_eq!(next_floor.campaign_loadout(), defaults);
        assert!(next_floor.restore_campaign_loadout(previous.campaign_loadout()));
        assert_eq!(next_floor.active_weapon, ViewmodelKind::Berserk);
        for kind in ViewmodelKind::ALL.into_iter().take(6) {
            let index = kind as usize;
            next_floor.select_weapon(kind);
            assert_eq!(
                i32::from(next_floor.runtime.weapon().magazine()),
                expected[2 + 2 * index]
            );
            assert_eq!(
                i32::from(next_floor.runtime.weapon().reserve()),
                expected[3 + 2 * index]
            );
        }
        let before = next_floor.campaign_loadout();
        for (index, value) in [(0, 2), (1, -1), (1, 8), (4, 999), (7, -1), (13, 65535)] {
            let mut invalid = saved;
            invalid[index] = value;
            assert!(!next_floor.restore_campaign_loadout(invalid));
            assert_eq!(next_floor.campaign_loadout(), before);
        }
    }

    #[test]
    fn six_firearms_and_berserk_cycle_with_independent_ammo_and_meshes() {
        let mut session = test_session();
        for (kind, magazine) in [
            (ViewmodelKind::Saiga12, 8),
            (ViewmodelKind::Makarov, 8),
            (ViewmodelKind::DesertEagle, 7),
            (ViewmodelKind::Mk14, 20),
            (ViewmodelKind::JackTheRipper, 6),
            (ViewmodelKind::Berserk, 0),
            (ViewmodelKind::Katana, 0),
            (ViewmodelKind::Ak102, 30),
        ] {
            session.switch_weapon();
            assert_ne!(session.frame_event_flags & EVENT_WEAPON_SWITCH, 0);
            assert_eq!(session.active_weapon, kind);
            assert_eq!(session.state_snapshot()[5], magazine as f32);
            assert_eq!(
                session.state_snapshot()[ACTIVE_WEAPON_INDEX],
                kind as u8 as f32
            );
            assert!(session
                .update_gpu_weapon_mesh(ViewmodelPose::default())
                .unwrap());
            assert!(!session
                .update_gpu_weapon_mesh(ViewmodelPose::default())
                .unwrap());
        }
        session.select_weapon(ViewmodelKind::Makarov);
        let before = session.runtime.weapon().reserve();
        assert_eq!(session.runtime.add_reserve_ammo(3), 3);
        session.select_weapon(ViewmodelKind::DesertEagle);
        assert_eq!(session.runtime.weapon().reserve(), 28);
        session.select_weapon(ViewmodelKind::Makarov);
        assert_eq!(session.runtime.weapon().reserve(), before + 3);
    }

    #[test]
    fn jack_tracks_partial_cover_and_keeps_contacts_across_render_frames() {
        let mut session = test_session();
        session.select_weapon(ViewmodelKind::JackTheRipper);
        // The reticle straddles the left edge of a pillar. Rays to the left
        // can travel on to the room behind it, even when the centre is blocked.
        let pillar = 6 * session.width + 3;
        session.solid[pillar] = true;
        session.tile_types[pillar] = 4;
        let controls = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: (0.5f32 / 3.5).atan() / LOOK_SENSITIVITY_RADIANS_PER_PIXEL,
            look_y: 0.0,
            sprint: false,
            trigger_held: true,
        };
        let step = 1.0 / f64::from(SIMULATION_HZ);
        session.step(step, controls, false, false).unwrap();
        let frame = session.last_frame.as_ref().unwrap();
        assert_eq!(frame.pellet_traces.len(), MAX_PELLET_IMPACTS);
        let state = session.state_snapshot();
        let header = pellet_fx_header(&state);
        assert_eq!(&state[header..header + 2], &[10.0, 1.0]);
        assert_eq!(state[TRACER_INTENSITY_INDEX], 0.0);
        assert_eq!(state[SHOT_TRACER_DATA_START + 6], 0.0);
        assert_eq!(state[IMPACT_FX_DATA_START + 3], 0.0);
        let points = &snapshot_prefix(&state)[header + PELLET_FX_HEADER..];
        assert_eq!(points.len(), MAX_PELLET_IMPACTS * PELLET_FX_STRIDE);
        for (point, trace) in points
            .chunks_exact(PELLET_FX_STRIDE)
            .zip(&frame.pellet_traces)
        {
            assert!(trace.impact);
            assert_eq!(point, [trace.end.x, trace.end.y, trace.end.z]);
        }
        assert!(frame
            .pellet_traces
            .iter()
            .any(|t| (t.end.y - 6.0).abs() < 0.001));
        assert!(frame.pellet_traces.iter().any(|t| t.end.y > 7.0));
        input(&mut session, 0, 0.0);
        assert_eq!(session.state_snapshot()[header + 1], 1.0);
        for _ in 0..15 {
            input(&mut session, 0, 1.0 / 60.0);
        }
        let half = session.state_snapshot();
        assert!((half[header + 1] - 0.5).abs() < 0.001);
        assert_eq!(&snapshot_prefix(&half)[header + PELLET_FX_HEADER..], points);
        for _ in 0..16 {
            input(&mut session, 0, 1.0 / 60.0);
        }
        let expired = session.state_snapshot();
        assert_eq!(expired[header], 0.0);
        assert_eq!(snapshot_prefix(&expired).len(), header + PELLET_FX_HEADER);
    }

    #[test]
    fn jack_marks_follow_live_debris_without_multiplying_shelf_hits() {
        let mut session =
            AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), true).unwrap();
        session.select_weapon(ViewmodelKind::JackTheRipper);
        let fire = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: true,
        };
        session.step(1.0 / 60.0, fire, false, false).unwrap();
        let state = session.state_snapshot();
        assert_eq!(state[GROCERY_MASK_INDEX], 4.0);
        assert_eq!(state[DEBRIS_COUNT], 3.0);
        let header = pellet_fx_header(&state);
        assert_eq!(header, DEBRIS_START + 3 * DEBRIS_STRIDE);
        assert_eq!(state[header], MAX_PELLET_IMPACTS as f32);
        assert_eq!(
            snapshot_prefix(&state).len(),
            header + PELLET_FX_HEADER + MAX_PELLET_IMPACTS * PELLET_FX_STRIDE
        );
    }

    #[test]
    fn jack_shot_pump_and_insert_are_single_edges_and_skin_updates_do_not_reupload() {
        let mut session = test_session();
        session.select_weapon(ViewmodelKind::JackTheRipper);
        let idle = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: false,
        };
        assert!(session
            .update_gpu_weapon_mesh(ViewmodelPose::default())
            .unwrap());
        let original = session.gpu_weapon_vertices.clone();
        let start = original.len() - GPU_VIEWMODEL_METADATA_FLOATS;
        let step = 1.0 / f64::from(SIMULATION_HZ);
        session
            .step(
                step,
                FrameControls {
                    trigger_held: true,
                    ..idle
                },
                false,
                false,
            )
            .unwrap();
        assert_eq!(session.state_snapshot()[30] as u32, EVENT_SHOT);
        assert_eq!(
            session.state_snapshot()[EXTRA_AUDIO_FLAGS_INDEX] as u32,
            JACK_AUDIO
        );
        assert_eq!(session.runtime.weapon().magazine(), 5);
        assert!(session.casing_events.is_empty());
        assert!(session.last_frame.as_ref().unwrap().tracer.is_some());
        session.step(0.0, idle, false, false).unwrap();
        assert_eq!(session.frame_event_flags, 0);
        session.switch_weapon();
        assert_eq!(session.active_weapon, ViewmodelKind::Berserk);
        assert_eq!(session.extra_audio_flags, BladeSound::Draw as u32);
        assert_eq!(session.runtime.add_reserve_ammo(8), 0);
        session.switch_weapon();
        assert_eq!(session.active_weapon, ViewmodelKind::Katana);
        session.switch_weapon();
        assert_eq!(session.active_weapon, ViewmodelKind::Ak102);
        session.select_weapon(ViewmodelKind::JackTheRipper);
        assert_eq!(session.runtime.weapon().magazine(), 5);
        let mut edges = Vec::new();
        for i in 0..32 {
            session.step(7.0 * step, idle, i == 0, false).unwrap();
            let snapshot = session.state_snapshot();
            let flags = snapshot[30] as u32;
            if snapshot[EXTRA_AUDIO_FLAGS_INDEX] as u32 == JACK_AUDIO {
                edges.push((i, flags));
            }
            assert_eq!(
                flags & (EVENT_SHOT | EVENT_SAIGA_SHOT | EVENT_RELOAD_STARTED),
                0
            );
            let pose = ViewmodelPose {
                shot_elapsed: session.runtime.weapon().cycle_elapsed(),
                reload_progress: session.last_reload_progress,
                ..Default::default()
            };
            assert!(!session.update_gpu_weapon_mesh(pose).unwrap());
            if i == 0 {
                assert_ne!(original[start..], session.gpu_weapon_vertices[start..]);
            }
        }
        assert_eq!(original[..start], session.gpu_weapon_vertices[..start]);
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0], (6, EVENT_BOLT_RELEASED));
        assert_eq!(edges[1].1, EVENT_MAGAZINE_INSERTED);
        assert_eq!(session.runtime.weapon().magazine(), 6);
        assert_eq!(session.runtime.weapon().reserve(), 35);
    }

    #[test]
    fn touch_look_pixels_apply_rust_sensitivity_once() {
        let mut session = test_session();
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 100.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();

        let yaw = session.runtime.player_controller().yaw_radians();
        assert!((yaw - 0.40).abs() < 0.001);
    }

    #[test]
    fn upward_touch_drag_raises_aim_pitch_with_rust_sensitivity_once() {
        let mut session = test_session();
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    // Android screen Y grows downward, so an upward drag is negative.
                    look_y: -100.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();

        let controller = session.runtime.player_controller();
        assert!((controller.pitch_radians() - 0.40).abs() < 0.001);
        let aim = controller.aim_ray().unwrap();
        assert!(
            aim.direction.z > 0.0,
            "upward finger motion must aim above the horizon"
        );
    }

    #[test]
    fn held_trigger_applies_hitscan_damage_immediately_and_animates_only_a_tracer() {
        let mut session = test_session();
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: true,
                },
                false,
                false,
            )
            .unwrap();

        let fired = session.last_frame.as_ref().unwrap();
        let hit = fired.shot.expect("hitscan resolves on the firing step");
        assert_eq!(hit.hit.target_id, 7);
        assert_eq!(fired.damage.len(), 1);
        assert_eq!(fired.damage[0].hp_before, 60);
        assert_eq!(fired.damage[0].hp_after, 42);
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);
        assert_eq!(session.runtime.weapon().magazine(), 29);
        assert!(fired.projectiles.is_empty());
        assert!(fired.projectile_impacts.is_empty());

        let trace = fired.tracer.expect("shot creates a visual-only tracer");
        assert!(trace.impact);
        assert_eq!(trace.end, hit.hit.point);
        let snapshot = session.state_snapshot();
        assert_eq!(snapshot[TRACER_INTENSITY_INDEX], 1.0);
        let base = SHOT_TRACER_DATA_START;
        assert!((snapshot[base] - trace.muzzle.x).abs() < 0.0001);
        assert!((snapshot[base + 1] - trace.muzzle.y).abs() < 0.0001);
        assert!((snapshot[base + 2] - trace.muzzle.z).abs() < 0.0001);
        assert_eq!(snapshot[base + 6], 1.0);
        let dx = trace.end.x - trace.muzzle.x;
        let dy = trace.end.y - trace.muzzle.y;
        let dz = trace.end.z - trace.muzzle.z;
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        assert!(distance > 0.0);
        assert!((snapshot[base + 3] - dx / distance).abs() < 0.0001);
        assert!((snapshot[base + 4] - dy / distance).abs() < 0.0001);
        assert!((snapshot[base + 5] - dz / distance).abs() < 0.0001);
        assert!(snapshot[base + 7].is_finite() && snapshot[base + 7] > 0.0);
        assert!((snapshot[TRACER_END_X_INDEX] - hit.hit.point.x).abs() < 0.0001);
        assert!((snapshot[TRACER_END_Y_INDEX] - hit.hit.point.y).abs() < 0.0001);
        assert!((snapshot[TRACER_END_Z_INDEX] - hit.hit.point.z).abs() < 0.0001);
        assert!((snapshot[IMPACT_FX_DATA_START] - hit.hit.point.x).abs() < 0.0001);
        assert!((snapshot[IMPACT_FX_DATA_START + 1] - hit.hit.point.y).abs() < 0.0001);
        assert!((snapshot[IMPACT_FX_DATA_START + 2] - hit.hit.point.z).abs() < 0.0001);
        assert_eq!(snapshot[IMPACT_FX_DATA_START + 3], 1.0);

        let first_head_y = snapshot[base + 1];
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();
        let moving = session.state_snapshot();
        assert!(moving[base + 1] > first_head_y);
        assert!(session.last_frame.as_ref().unwrap().shot.is_none());
        assert!(session.last_frame.as_ref().unwrap().damage.is_empty());
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);

        for _ in 0..20 {
            session
                .step(
                    1.0 / SIMULATION_HZ as f64,
                    FrameControls {
                        move_forward: 0.0,
                        move_right: 0.0,
                        look_x: 0.0,
                        look_y: 0.0,
                        sprint: false,
                        trigger_held: false,
                    },
                    false,
                    false,
                )
                .unwrap();
        }
        let expired = session.state_snapshot();
        assert_eq!(expired[base + 6], 0.0);
        assert_eq!(expired[IMPACT_FX_DATA_START + 3], 0.0);
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);
        assert_eq!(session.runtime.weapon().magazine(), 29);
    }

    #[test]
    fn rifle_hitscan_reaches_a_target_across_a_long_open_corridor_on_the_firing_step() {
        let width = 32;
        let height = 32;
        let mut solid = vec![false; width * height];
        for y in 0..height {
            for x in 0..width {
                solid[y * width + x] = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            }
        }
        let tile_types = neutral_tile_types(&solid);
        let mut session = AndroidFpsSession::new(FpsSessionConfig {
            width,
            height,
            world_seed: 0,
            depth: 0,
            branch: 0,
            entrance_cell: 5 * width + 5,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(width, height, 0.0, 2.8).unwrap(),
            player_position: Vec2::new(5.5, 5.5),
            player_yaw: 0.0,
            enemy_spawns: vec![(7, Vec2::new(5.5, 22.5), 60, EnemyConfig::default())],
            enemy_visual_kinds: vec![0],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        })
        .unwrap();
        let neutral = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: false,
        };
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    trigger_held: true,
                    ..neutral
                },
                false,
                false,
            )
            .unwrap();

        let fired = session.last_frame.as_ref().unwrap();
        let hit = fired
            .shot
            .expect("long-range hitscan resolves on the firing step");
        assert_eq!(hit.hit.target_id, 7);
        assert_eq!(fired.damage.len(), 1);
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);
        assert_eq!(fired.tracer.unwrap().end, hit.hit.point);
        assert!(fired.projectiles.is_empty());

        session
            .step(1.0 / SIMULATION_HZ as f64, neutral, false, false)
            .unwrap();
        assert!(session.last_frame.as_ref().unwrap().shot.is_none());
        assert!(session.last_frame.as_ref().unwrap().damage.is_empty());
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);
    }

    #[test]
    fn gpu_frame_snapshot_includes_heap_data_between_enemies_and_weapon_events() {
        // DDA is now restricted to gameplay LOS/hitscan; no screen columns
        // are carried through the JNI render snapshot.
        assert_eq!(ENEMY_DATA_STRIDE, 5);
        assert_eq!(ITEM_COUNT_INDEX, 192);
        assert_eq!(ITEM_DATA_START, 193);
        assert_eq!(BOLT_CYCLE_INDEX, 449);
        assert_eq!(MUZZLE_FLASH_INDEX, 450);
        assert_eq!(WORLD_MESH_REVISION_INDEX, 451);
        assert_eq!(FLASHLIGHT_ENABLED_INDEX, 452);
        assert_eq!(BACKPACK_CAPACITY_INDEX, 453);
        assert_eq!(BACKPACK_ITEM_COUNT_INDEX, 454);
        assert_eq!(BACKPACK_ITEMS_START, 455);
        assert_eq!(BACKPACK_ITEM_STRIDE, 3);
        assert_eq!(BACKPACK_MAX_SLOTS, 32);
        assert_eq!(PLAYER_FLOOR_HEIGHT_INDEX, 552);
        assert_eq!(TRACER_END_X_INDEX, 553);
        assert_eq!(TRACER_END_Y_INDEX, 554);
        assert_eq!(TRACER_END_Z_INDEX, 555);
        assert_eq!(TRACER_INTENSITY_INDEX, 556);
        assert_eq!(ENEMY_RENDER_DATA_START, 557);
        assert_eq!(ENEMY_RENDER_DATA_STRIDE, 5);
        assert_eq!(IMPACT_FX_DATA_START, 717);
        assert_eq!(IMPACT_FX_DATA_STRIDE, 4);
        assert_eq!(ITEM_RENDER_DATA_START, 721);
        assert_eq!(ITEM_RENDER_DATA_STRIDE, 2);
        assert_eq!(
            RAT_BILLBOARD_DATA_START,
            ITEM_RENDER_DATA_START + MAX_RENDERED_ITEMS * ITEM_RENDER_DATA_STRIDE
        );
        assert_eq!(
            RAT_SHADOW_DATA_START,
            RAT_BILLBOARD_DATA_START + MAX_RENDERED_ENEMIES * BILLBOARD_VERTEX_FLOATS
        );
        assert_eq!(
            WEAPON_GEOMETRY_REVISION_INDEX,
            CASING_RENDER_DATA_START + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE
        );
        assert_eq!(RAT_BILLBOARD_DATA_START, 849);
        assert_eq!(RAT_SHADOW_DATA_START, 1_809);
        assert_eq!(VIEWMODEL_MATRIX_START, 2_769);
        assert_eq!(VIEWMODEL_MATRIX_FLOATS, 16);
        assert_eq!(PROJECTILE_RENDER_DATA_START, 2_785);
        assert_eq!(PROJECTILE_RENDER_DATA_STRIDE, 8);
        assert_eq!(MAX_PROJECTILE_VISUALS, 16);
        assert_eq!(RENDER_CAMERA_POSITION_X_INDEX, 2_913);
        assert_eq!(SHOT_TRACER_DATA_START, STATUS_CRIPPLE_INDEX + 1);
        assert_eq!(SHOT_TRACER_DATA_STRIDE, 8);
        assert_eq!(
            WEAPON_GEOMETRY_REVISION_INDEX,
            CASING_RENDER_DATA_START + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE
        );
        assert_eq!(RENDER_CAMERA_POSITION_Y_INDEX, 2_914);
        assert_eq!(RENDER_CAMERA_POSITION_Z_INDEX, 2_915);
        assert_eq!(RENDER_CAMERA_YAW_INDEX, 2_916);
        assert_eq!(RENDER_CAMERA_PITCH_INDEX, 2_917);
        assert_eq!(RENDER_CAMERA_ROLL_INDEX, 2_918);
        assert_eq!(RENDER_CAMERA_OFFSET_X_INDEX, 2_919);
        assert_eq!(STATUS_WEAKNESS_INDEX, 2_920);
        assert_eq!(STATUS_VULNERABLE_INDEX, 2_921);
        assert_eq!(STATUS_HEX_INDEX, 2_922);
        assert_eq!(STATUS_DEGRADE_INDEX, 2_923);
        assert_eq!(STATUS_CRIPPLE_INDEX, 2_924);
        assert_eq!(CASING_RENDER_DATA_START, 2_933);
        assert_eq!(MAX_RENDERED_CASINGS, 12);
        assert_eq!(CASING_RENDER_DATA_STRIDE, 8);
        assert_eq!(WEAPON_GEOMETRY_REVISION_INDEX, 3_029);
        assert_eq!(FLASHLIGHT_ORIGIN, 3_035);
        assert_eq!(FLASHLIGHT_RANGE, 3_038);
        assert_eq!(EXTRA_AUDIO_FLAGS_INDEX, 3_048);
        assert_eq!(DEBRIS_COUNT, 3_049);
        assert_eq!(OUTPUT_FLOATS, 3_226);
    }

    #[test]
    fn flashlight_keeps_a_downward_lens_above_ground_and_stops_at_surfaces() {
        let session = test_session();
        let mut camera = session.render_camera_state().unwrap();
        camera.pose.position = CameraVec3::new(2.5, 2.5, 0.55);
        let beam = session
            .flashlight_sample(
                camera,
                CameraVec3::new(2.5, 2.5, -1.45),
                CameraVec3::new(0.0, 0.0, -1.0),
            )
            .unwrap();
        assert!((beam[2] - 0.43).abs() < 0.001);
        assert!((beam[2] - beam[3]).abs() < 0.001);
        let wall = session
            .flashlight_sample(
                camera,
                CameraVec3::new(0.5, 2.5, 0.55),
                CameraVec3::new(-1.0, 0.0, 0.0),
            )
            .unwrap();
        assert!((wall[0] - wall[3] - 1.0).abs() < 0.001);
    }

    #[test]
    fn flashlight_toggle_and_field_pack_are_owned_by_the_rust_frame_snapshot() {
        let mut session = test_session();
        let before = session.state_snapshot();

        assert_eq!(before[FLASHLIGHT_ENABLED_INDEX], 0.0);
        assert_eq!(before[FLASHLIGHT_RANGE], 0.0);
        assert!(before[BACKPACK_CAPACITY_INDEX].is_finite());
        assert_eq!(before[BACKPACK_ITEM_COUNT_INDEX], 0.0);

        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                true,
            )
            .unwrap();

        let lit = session.state_snapshot();
        assert_eq!(lit[FLASHLIGHT_ENABLED_INDEX], 1.0);
        assert!(lit[FLASHLIGHT_ORIGIN + 2] > 0.0);
        assert!(lit[FLASHLIGHT_RANGE] > 0.0 && lit[FLASHLIGHT_RANGE] < 16.0);
        assert_eq!(FLASHLIGHT_ENABLED_INDEX, 452);
        assert_eq!(BACKPACK_CAPACITY_INDEX, 453);
        assert_eq!(BACKPACK_ITEM_COUNT_INDEX, 454);
        assert_eq!(BACKPACK_ITEMS_START, 455);
        assert_eq!(BACKPACK_ITEM_STRIDE, 3);
        assert_eq!(ACTIVE_WEAPON_INDEX, 551);
        assert_eq!(before[ACTIVE_WEAPON_INDEX], 0.0);
        assert_eq!(PLAYER_FLOOR_HEIGHT_INDEX, 552);
        assert_eq!(TRACER_END_X_INDEX, 553);
        assert_eq!(TRACER_END_Y_INDEX, 554);
        assert_eq!(TRACER_END_Z_INDEX, 555);
        assert_eq!(TRACER_INTENSITY_INDEX, 556);
        assert_eq!(ENEMY_RENDER_DATA_START, 557);
        assert_eq!(ENEMY_RENDER_DATA_STRIDE, 5);
        assert_eq!(IMPACT_FX_DATA_START, 717);
        assert_eq!(IMPACT_FX_DATA_STRIDE, 4);
        assert_eq!(ITEM_RENDER_DATA_START, 721);
        assert_eq!(ITEM_RENDER_DATA_STRIDE, 2);
        assert_eq!(
            RAT_BILLBOARD_DATA_START,
            ITEM_RENDER_DATA_START + MAX_RENDERED_ITEMS * ITEM_RENDER_DATA_STRIDE
        );
        assert_eq!(
            RAT_SHADOW_DATA_START,
            RAT_BILLBOARD_DATA_START + MAX_RENDERED_ENEMIES * BILLBOARD_VERTEX_FLOATS
        );
        assert_eq!(
            WEAPON_GEOMETRY_REVISION_INDEX,
            CASING_RENDER_DATA_START + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE
        );
        assert_eq!(RAT_BILLBOARD_DATA_START, 849);
        assert_eq!(RAT_SHADOW_DATA_START, 1_809);
        assert_eq!(VIEWMODEL_MATRIX_START, 2_769);
        assert_eq!(VIEWMODEL_MATRIX_FLOATS, 16);
        assert_eq!(PROJECTILE_RENDER_DATA_START, 2_785);
        assert_eq!(PROJECTILE_RENDER_DATA_STRIDE, 8);
        assert_eq!(MAX_PROJECTILE_VISUALS, 16);
        assert_eq!(RENDER_CAMERA_POSITION_X_INDEX, 2_913);
        assert_eq!(SHOT_TRACER_DATA_START, STATUS_CRIPPLE_INDEX + 1);
        assert_eq!(SHOT_TRACER_DATA_STRIDE, 8);
        assert_eq!(
            WEAPON_GEOMETRY_REVISION_INDEX,
            CASING_RENDER_DATA_START + MAX_RENDERED_CASINGS * CASING_RENDER_DATA_STRIDE
        );
        assert_eq!(RENDER_CAMERA_POSITION_Y_INDEX, 2_914);
        assert_eq!(RENDER_CAMERA_POSITION_Z_INDEX, 2_915);
        assert_eq!(RENDER_CAMERA_YAW_INDEX, 2_916);
        assert_eq!(RENDER_CAMERA_PITCH_INDEX, 2_917);
        assert_eq!(RENDER_CAMERA_ROLL_INDEX, 2_918);
        assert_eq!(RENDER_CAMERA_OFFSET_X_INDEX, 2_919);
        assert_eq!(STATUS_WEAKNESS_INDEX, 2_920);
        assert_eq!(STATUS_VULNERABLE_INDEX, 2_921);
        assert_eq!(STATUS_HEX_INDEX, 2_922);
        assert_eq!(STATUS_DEGRADE_INDEX, 2_923);
        assert_eq!(WEAPON_GEOMETRY_REVISION_INDEX, 3_029);
        assert_eq!(FLASHLIGHT_ORIGIN, 3_035);
        assert_eq!(FLASHLIGHT_RANGE, 3_038);
        assert_eq!(EXTRA_AUDIO_FLAGS_INDEX, 3_048);
        assert_eq!(DEBRIS_COUNT, 3_049);
        assert_eq!(OUTPUT_FLOATS, 3_226);
    }

    #[test]
    fn dzek_consumables_use_the_hand_rig_scale_instead_of_the_skinned_weapon() {
        let scale = |session: &AndroidFpsSession| {
            let state = session.state_snapshot();
            state[VIEWMODEL_MATRIX_START..VIEWMODEL_MATRIX_START + 3]
                .iter()
                .map(|v| v * v)
                .sum::<f32>()
                .sqrt()
        };
        for (kind, expected) in [
            (ViewmodelKind::JackTheRipper, 1.84),
            (ViewmodelKind::Berserk, 1.35),
        ] {
            for avatar in [ViewmodelAvatar::Standard, ViewmodelAvatar::BlackWolfDzek] {
                let mut session = test_session();
                session.avatar = avatar;
                session.dzek_inspector = None;
                session.select_weapon(kind);
                assert!((scale(&session) - expected).abs() < 0.0001);
                assert!(session
                    .runtime
                    .start_rune_fx(5, dungeon_fps::rune_fx::RuneTint::Gold));
                let casting = if avatar == ViewmodelAvatar::BlackWolfDzek {
                    0.78
                } else {
                    expected
                };
                assert!((scale(&session) - casting).abs() < 0.0001);
                for _ in 0..180 {
                    input(&mut session, 0, 1.0 / 120.0);
                }
                assert!(session.runtime.rune_fx().is_none());
                assert!((scale(&session) - expected).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn rune_viewmodel_reuses_unchanged_frames_and_returns_to_normal_mesh() {
        let mut session = test_session();
        let idle = ViewmodelPose::default();
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        let original = session.gpu_weapon_vertices.clone();
        assert!(session
            .runtime
            .start_rune_fx(5, dungeon_fps::rune_fx::RuneTint::Gold));
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert!(!session.update_gpu_weapon_mesh(idle).unwrap());
        for _ in 0..18 {
            input(&mut session, 0, 1.0 / 120.0);
        }
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert_ne!(session.gpu_weapon_vertices, original);
        assert!(!session.update_gpu_weapon_mesh(idle).unwrap());
        for _ in 0..150 {
            input(&mut session, 0, 1.0 / 120.0);
        }
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert_eq!(session.gpu_weapon_vertices, original);
        assert!(!session.update_gpu_weapon_mesh(idle).unwrap());
    }

    #[test]
    fn weapon_gpu_mesh_revision_changes_on_articulation_or_switch_not_camera_motion() {
        let mut session = test_session();
        let idle = ViewmodelPose::default();
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            0.0
        );
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        let ak_vertices = session.gpu_weapon_vertices.clone();

        // Camera, flash and viewmodel matrix may update at display rate.
        // No other model-space builds or JNI/GPU copies are needed for them.
        for frame in 0..240 {
            let pose = ViewmodelPose {
                recoil: 0.3,
                camera_pitch: 0.1,
                camera_yaw_sway: 0.02,
                bob_phase: frame as f32 * 0.01,
                muzzle_flash: 0.2,
                ..idle
            };
            assert!(!session.update_gpu_weapon_mesh(pose).unwrap());
        }
        assert_eq!(session.gpu_weapon_vertices, ak_vertices);
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            1.0
        );
        assert!(session
            .update_gpu_weapon_mesh(ViewmodelPose {
                bolt_cycle: 0.6,
                ..idle
            })
            .unwrap());
        assert_ne!(session.gpu_weapon_vertices, ak_vertices);
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            2.0
        );
        assert!(session
            .update_gpu_weapon_mesh(ViewmodelPose {
                reload_progress: 0.35,
                ..idle
            })
            .unwrap());
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            3.0
        );
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert_eq!(session.gpu_weapon_vertices, ak_vertices);

        session.switch_weapon();
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert_ne!(session.gpu_weapon_vertices, ak_vertices);
        assert!(!session.update_gpu_weapon_mesh(idle).unwrap());
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            5.0
        );

        // Revisions travel in an f32 and never round into one another.
        session.gpu_weapon_revision = MAX_WEAPON_GEOMETRY_REVISION;
        session.select_weapon(ViewmodelKind::Ak102);
        assert!(session.update_gpu_weapon_mesh(idle).unwrap());
        assert_eq!(
            session.state_snapshot()[WEAPON_GEOMETRY_REVISION_INDEX],
            1.0
        );
        assert_eq!(session.gpu_weapon_vertices, ak_vertices);
    }

    #[test]
    fn firing_starts_bolt_cycle_and_muzzle_flash_windows() {
        let mut session = test_session();
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 0.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: true,
                },
                false,
                false,
            )
            .unwrap();

        let state = session.state_snapshot();
        assert_eq!(state[BOLT_CYCLE_INDEX], 1.0);
        assert_eq!(state[MUZZLE_FLASH_INDEX], 1.0);
        assert_eq!(state[14], 1.0);
    }

    #[test]
    fn bodycam_motion_state_is_bounded_and_uses_the_rust_camera_profile() {
        let mut session = test_session();
        session
            .step(
                1.0 / SIMULATION_HZ as f64,
                FrameControls {
                    move_forward: 1.0,
                    move_right: 0.0,
                    look_x: 80.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
                false,
            )
            .unwrap();
        let state = session.state_snapshot();
        assert!(state[20].abs() <= 0.075);
        assert!(state[21].abs() <= 0.0032);
        assert!(state[22].is_finite());
        assert!(state[23].abs() <= 0.075);
        let effects = CameraEffects::bodycam();
        assert!(state[24] >= effects.lens_distortion);
        assert_eq!(state[25], effects.vignette);
        assert!(state[26] > effects.sensor_grain);
        assert_eq!(state[27], effects.chromatic_aberration);
        assert_eq!(state[28], effects.scanline_strength);
    }

    #[test]
    fn bodycam_shot_impact_decays_with_fixed_simulation_time() {
        let mut session = test_session();
        let controls = FrameControls {
            move_forward: 0.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: true,
        };

        // Render halfway between the pre-shot and post-shot fixed poses.
        session
            .step(1.5 / SIMULATION_HZ as f64, controls, false, false)
            .unwrap();
        let impact_state = session.state_snapshot();
        assert!(session.camera_impact > 0.99);
        assert!(impact_state[20].abs() > 0.015);
        assert!(impact_state[22] > 0.005);
        assert!(impact_state[26] > CameraEffects::bodycam().sensor_grain + 0.05);
        assert!(impact_state[27] > CameraEffects::bodycam().chromatic_aberration + 0.10);

        let idle = FrameControls {
            trigger_held: false,
            ..controls
        };
        for _ in 0..SIMULATION_HZ {
            session
                .step(1.0 / SIMULATION_HZ as f64, idle, false, false)
                .unwrap();
        }

        let settled = session.state_snapshot();
        assert!(session.camera_impact < 0.001);
        assert!((settled[26] - CameraEffects::bodycam().sensor_grain).abs() < 0.001);
        assert!((settled[27] - CameraEffects::bodycam().chromatic_aberration).abs() < 0.001);
    }

    #[test]
    fn map_size_validation_accepts_test_arena_and_rejects_invalid_dimensions() {
        assert_eq!(checked_map_area(12, 12), Ok(144));
        assert_eq!(checked_map_area(7, 7), Ok(49));
        assert_eq!(checked_map_area(5, 12), Ok(60));
        assert!(build_fps_floor(7, 7).is_err());
        assert_eq!(
            checked_map_area(0, 12),
            Err("FPS level dimensions must be positive")
        );
        assert_eq!(
            checked_map_area(12, usize::MAX),
            Err("FPS level dimensions overflow")
        );
        assert_eq!(
            checked_map_area(257, 256),
            Err("FPS level exceeds the supported map size")
        );
    }

    #[test]
    fn shell_casings_follow_a_bounded_ballistic_arc_and_damped_floor_bounce() {
        let mut session = test_session();
        session.spawn_shell_casing(EVENT_RIFLE_CASING);
        assert_eq!(session.shell_casings.len(), 1);
        let initial_height = session.shell_casings[0].position.z;

        for _ in 0..SIMULATION_HZ {
            session.advance_shell_casings(1.0 / SIMULATION_HZ as f32);
        }

        let casing = session
            .shell_casings
            .first()
            .expect("casing remains during lifetime");
        assert!(casing.position.z < initial_height);
        assert!(casing.position.z >= casing.floor_height + 0.011);
        assert!(casing.bounces > 0, "the casing must bounce from the floor");
        assert!(casing.remaining < CASING_LIFETIME_SECONDS);
        assert_eq!(casing.kind, 0.0);
    }

    #[test]
    fn pistol_report_identity_survives_weapon_switch_and_clears_next_frame() {
        for (weapon, expected) in [
            (ViewmodelKind::Makarov, PISTOL_PM_SHOT),
            (ViewmodelKind::DesertEagle, PISTOL_DE_SHOT),
        ] {
            let mut session = test_session();
            session.select_weapon(weapon);
            let controls = FrameControls {
                move_forward: 0.0,
                move_right: 0.0,
                look_x: 0.0,
                look_y: 0.0,
                sprint: false,
                trigger_held: true,
            };
            session
                .step(1.0 / SIMULATION_HZ as f64, controls, false, false)
                .unwrap();
            assert_eq!(
                session.state_snapshot()[EXTRA_AUDIO_FLAGS_INDEX] as u32 & !PISTOL_DE_IMPACT,
                expected
            );
            session.switch_weapon();
            assert_eq!(
                session.state_snapshot()[EXTRA_AUDIO_FLAGS_INDEX] as u32 & !PISTOL_DE_IMPACT,
                expected
            );
            session.step(0.0, controls, false, false).unwrap();
            assert_eq!(session.state_snapshot()[EXTRA_AUDIO_FLAGS_INDEX], 0.0);
        }
    }

    #[test]
    fn shot_events_keep_weapon_identity_and_schedule_separate_casing_drops() {
        for (weapon, shot_flag, casing_flag) in [
            (ViewmodelKind::Ak102, EVENT_SHOT, EVENT_RIFLE_CASING),
            (ViewmodelKind::Saiga12, EVENT_SAIGA_SHOT, EVENT_SHOTGUN_HULL),
            (ViewmodelKind::Mk14, EVENT_MK14_SHOT, EVENT_RIFLE_CASING),
        ] {
            let mut session = test_session();
            session.select_weapon(weapon);
            let controls = FrameControls {
                move_forward: 0.0,
                move_right: 0.0,
                look_x: 0.0,
                look_y: 0.0,
                sprint: false,
                trigger_held: true,
            };
            session
                .step(1.0 / SIMULATION_HZ as f64, controls, false, false)
                .unwrap();
            assert_eq!(
                session.frame_event_flags & (EVENT_SHOT | EVENT_SAIGA_SHOT | EVENT_MK14_SHOT),
                shot_flag,
            );
            assert_eq!(session.frame_event_flags & casing_flag, 0);
            assert_eq!(session.casing_events.len(), 1);

            let neutral = FrameControls {
                trigger_held: false,
                ..controls
            };
            let mut casing_seen = false;
            for _ in 0..(SIMULATION_HZ / 2) {
                session
                    .step(1.0 / SIMULATION_HZ as f64, neutral, false, false)
                    .unwrap();
                casing_seen |= session.frame_event_flags & casing_flag != 0;
                if casing_seen {
                    break;
                }
            }
            assert!(
                casing_seen,
                "the matching casing event must follow its shot"
            );
            assert!(session.casing_events.is_empty());
            assert_eq!(session.shell_casings.len(), 1);
            let casing = session.shell_casings[0];
            assert_eq!(
                casing.kind,
                if weapon == ViewmodelKind::Saiga12 {
                    1.0
                } else {
                    0.0
                }
            );
            assert!(casing.position.z > casing.floor_height);
            let snapshot = session.state_snapshot();
            assert!(snapshot[CASING_RENDER_DATA_START + 6] > 0.0);
        }
    }

    #[test]
    fn footsteps_follow_actual_velocity_and_manual_lean_returns_to_center() {
        let mut session = test_session();
        let moving = FrameControls {
            move_forward: 1.0,
            move_right: 0.0,
            look_x: 0.0,
            look_y: 0.0,
            sprint: false,
            trigger_held: false,
        };
        let mut footstep_seen = false;
        for _ in 0..(SIMULATION_HZ / 2) {
            session
                .step(1.0 / SIMULATION_HZ as f64, moving, false, false)
                .unwrap();
            footstep_seen |= session.frame_event_flags & EVENT_FOOTSTEP != 0;
            if footstep_seen {
                break;
            }
        }
        assert!(
            footstep_seen,
            "walking should emit a cadence-based footstep"
        );

        let neutral = FrameControls {
            move_forward: 0.0,
            ..moving
        };
        let centered_roll = session.state_snapshot()[20];
        session.manual_lean_target = 1.0;
        for _ in 0..(SIMULATION_HZ / 3) {
            session
                .step(1.0 / SIMULATION_HZ as f64, neutral, false, false)
                .unwrap();
        }
        let leaned_roll = session.state_snapshot()[20];
        assert!(leaned_roll > centered_roll + 0.02);
        assert!(session.state_snapshot()[21] > 0.0);

        session.manual_lean_target = 0.0;
        for _ in 0..SIMULATION_HZ {
            session
                .step(1.0 / SIMULATION_HZ as f64, neutral, false, false)
                .unwrap();
        }
        assert!(session.state_snapshot()[20].abs() < leaned_roll.abs());
    }
}

#[cfg(test)]
mod rat_billboard_animation_tests {
    use super::is_supported_enemy_visual_kind;

    #[test]
    fn enemy_visual_validation_accepts_the_full_campaign_sprite_catalog() {
        assert!(is_supported_enemy_visual_kind(0));
        assert!(is_supported_enemy_visual_kind(23));
        assert!(is_supported_enemy_visual_kind(24));
        assert!(is_supported_enemy_visual_kind(82));
        assert!(!is_supported_enemy_visual_kind(-1));
        assert!(!is_supported_enemy_visual_kind(83));
    }

    use super::EnemyAnimation;

    #[test]
    fn rat_idle_and_run_match_original_texture_film_frame_order() {
        assert_eq!(EnemyAnimation::Idle.frame(0.0), 0);
        assert_eq!(EnemyAnimation::Idle.frame(0.5), 0);
        assert_eq!(EnemyAnimation::Idle.frame(1.0), 0);
        assert_eq!(EnemyAnimation::Idle.frame(1.5), 1);
        assert_eq!(EnemyAnimation::Idle.frame(2.0), 0);

        assert_eq!(EnemyAnimation::Run.frame(0.0), 6);
        assert_eq!(EnemyAnimation::Run.frame(0.1), 7);
        assert_eq!(EnemyAnimation::Run.frame(0.2), 8);
        assert_eq!(EnemyAnimation::Run.frame(0.3), 9);
        assert_eq!(EnemyAnimation::Run.frame(0.4), 10);
        assert_eq!(EnemyAnimation::Run.frame(0.5), 6);
    }

    #[test]
    fn rat_attack_and_death_are_non_looping_and_hold_the_last_frame() {
        assert_eq!(EnemyAnimation::Attack.frame(0.0), 2);
        assert_eq!(EnemyAnimation::Attack.frame(1.0 / 15.0), 3);
        assert_eq!(EnemyAnimation::Attack.frame(2.0 / 15.0), 4);
        assert_eq!(EnemyAnimation::Attack.frame(3.0 / 15.0), 5);
        assert_eq!(EnemyAnimation::Attack.frame(4.0 / 15.0), 0);
        assert_eq!(EnemyAnimation::Attack.frame(1.0), 0);

        assert_eq!(EnemyAnimation::Death.frame(0.0), 11);
        assert_eq!(EnemyAnimation::Death.frame(0.1), 12);
        assert_eq!(EnemyAnimation::Death.frame(0.2), 13);
        assert_eq!(EnemyAnimation::Death.frame(0.3), 14);
        assert_eq!(EnemyAnimation::Death.frame(1.0), 14);
    }
}

#[cfg(test)]
mod versioned_enemy_packet_tests {
    use super::*;

    #[test]
    fn legacy_and_versioned_enemy_health_packets_are_unambiguous() {
        let old = [1, 2, 7, 0, 0];
        let new = [ENEMY_MAX_HP_MARKER, 1, 2, 7, 0, 0, 25];
        assert_eq!(enemy_packet(&old, Some(1)), Some((old.as_slice(), 5)));
        assert_eq!(enemy_packet(&new, Some(1)), Some((&new[1..], 6)));
        assert_eq!(enemy_record_max_hp(&old), Some(7));
        assert_eq!(enemy_record_max_hp(&new[1..]), Some(25));
        assert!(enemy_packet(&new, Some(2)).is_none());
        assert!(enemy_packet(&new[..new.len() - 1], None).is_none());
        assert!(enemy_packet(&[0; 7], Some(1)).is_none());
        assert!(enemy_packet(&[ENEMY_MAX_HP_MARKER], Some(0)).is_some());
        assert!(enemy_packet(&[], Some(0)).is_some());
        assert_eq!(enemy_record_max_hp(&[1, 2, 7, 0, 0, 6]), None);
    }
    #[test]
    fn authoritative_max_health_reconciles_without_healing_or_partial_mutation() {
        let mut session = super::tests::test_session();
        let runtime = &mut session.runtime;
        assert!(runtime.sync_campaign_enemy_max_hp(&[90]));
        assert_eq!(runtime.enemies()[0].health().vitals().hp(), 60);
        assert_eq!(runtime.enemies()[0].health().vitals().max_hp(), 90);
        assert!(!runtime.sync_campaign_enemy_max_hp(&[50]));
        assert!(!runtime.sync_campaign_enemy_max_hp(&[]));
        assert_eq!(runtime.enemies()[0].health().vitals().max_hp(), 90);
    }
}
