//! Android-owned handles for the Rust real-time first-person simulation.
//!
//! A single JNI call advances a bounded group of fixed simulation steps. The
//! Android layer supplies controls and the static map snapshot; Rust owns the
//! controller, weapon, hitscan, enemy brains, health and damage resolution.

use dungeon_core::character_damage::CharacterVitals;
use dungeon_fps::clock::FixedStepClock;
use dungeon_fps::{
    CombatProfile, ControlInput, ControllerConfig, EnemyBrain, EnemyConfig, FpsEnemySense,
    FpsEnemyUnit, FpsRuntime, FpsStepInput, FpsTargetState, GridCollision, PlayerController,
    Vec2, WeaponInput, WeaponState, AK47_GAMEPLAY_PROFILE,
};
use dungeon_render::raycast::{GridRaycaster, RaySide};
use jni::objects::{JBooleanArray, JClass, JFloatArray};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::JNIEnv;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

const SIMULATION_HZ: u32 = 120;
const MAX_FRAME_SECONDS: f64 = 0.25;
const MAX_STEPS_PER_FRAME: u32 = 8;
const MAX_MAP_CELLS: usize = 65_536;
const MAX_RAY_DISTANCE: f32 = 64.0;
const ENEMY_SIGHT_RANGE: f32 = 8.0;
const ENEMY_RADIUS: f32 = 0.4;
const LEGACY_OUTPUT_FLOATS: usize = 19;
const OUTPUT_FLOATS: usize = 20;
const COLUMN_FLOATS: usize = 3;

static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);
static SESSIONS: OnceLock<Mutex<HashMap<jlong, AndroidFpsSession>>> = OnceLock::new();

struct FpsSessionConfig {
    width: usize,
    height: usize,
    solid: Vec<bool>,
    player_position: Vec2,
    player_yaw: f32,
    enemy_position: Vec2,
    player_hp: i32,
    enemy_hp: i32,
}

struct AndroidFpsSession {
    width: usize,
    height: usize,
    solid: Vec<bool>,
    runtime: FpsRuntime,
    clock: FixedStepClock,
    pending_look_x: f32,
    pending_look_y: f32,
    pending_reload: bool,
    last_frame: Option<dungeon_fps::FpsRuntimeFrame>,
    interpolation_alpha: f32,
    dropped_seconds: f32,
    last_step_count: f32,
    viewmodel_bob_phase: f32,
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

impl AndroidFpsSession {
    fn new(config: FpsSessionConfig) -> Result<Self, String> {
        let FpsSessionConfig {
            width,
            height,
            solid,
            player_position,
            player_yaw,
            enemy_position,
            player_hp,
            enemy_hp,
        } = config;
        let collision =
            GridCollision::new(width, height, &solid).map_err(|error| error.to_string())?;
        if !collision.can_occupy(player_position, 0.22) {
            return Err("player spawn is inside a solid cell or outside the map".to_owned());
        }
        if !collision.can_occupy(enemy_position, ENEMY_RADIUS) {
            return Err("enemy spawn is inside a solid cell or outside the map".to_owned());
        }

        let raycaster =
            GridRaycaster::new(width, height, &solid).map_err(|error| error.to_string())?;
        let player = PlayerController::new(
            player_position,
            player_yaw,
            ControllerConfig::default(),
        )
        .map_err(|error| error.to_string())?;
        let player_health = FpsTargetState::new(1, CharacterVitals::new(player_hp, player_hp));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 30, 90)
            .map_err(|error| error.to_string())?;
        let brain = EnemyBrain::new(7, enemy_position, EnemyConfig::default())
            .map_err(|error| error.to_string())?;
        let enemy_health = FpsTargetState::new(7, CharacterVitals::new(enemy_hp, enemy_hp));
        let enemy = FpsEnemyUnit::new(brain, enemy_health, ENEMY_RADIUS, 0.5, 0.8)
            .map_err(|error| error.to_string())?;
        let runtime = FpsRuntime::new(
            player,
            player_health,
            weapon,
            CombatProfile {
                max_range: 12.0,
                damage: 18,
            },
            vec![enemy],
        )
        .map_err(|error| error.to_string())?;

        // Validate that the map accepts rays from the initial camera location.
        raycaster
            .cast(
                [player_position.x, player_position.y],
                [0.0, 1.0],
                MAX_RAY_DISTANCE,
            )
            .map_err(|error| error.to_string())?;

        Ok(Self {
            width,
            height,
            solid,
            runtime,
            clock: FixedStepClock::new(
                SIMULATION_HZ,
                MAX_FRAME_SECONDS,
                MAX_STEPS_PER_FRAME,
            )
            .map_err(|error| error.to_string())?,
            pending_look_x: 0.0,
            pending_look_y: 0.0,
            pending_reload: false,
            last_frame: None,
            interpolation_alpha: 0.0,
            dropped_seconds: 0.0,
            last_step_count: 0.0,
            viewmodel_bob_phase: 0.0,
        })
    }

    fn wall_distance(&self) -> Result<Option<f32>, String> {
        let controller = self.runtime.player_controller();
        let ray = controller.aim_ray().map_err(|error| error.to_string())?;
        let horizontal = ray.direction.x.hypot(ray.direction.y);
        if horizontal <= f32::EPSILON {
            return Ok(None);
        }

        let raycaster = GridRaycaster::new(self.width, self.height, &self.solid)
            .map_err(|error| error.to_string())?;
        raycaster
            .cast(
                [ray.origin.x, ray.origin.y],
                [ray.direction.x, ray.direction.y],
                MAX_RAY_DISTANCE * horizontal,
            )
            .map(|hit| hit.map(|wall| wall.distance / horizontal))
            .map_err(|error| error.to_string())
    }

    fn enemy_senses(&self) -> Result<Vec<FpsEnemySense>, String> {
        let controller = self.runtime.player_controller();
        let player_position = controller.position();
        let raycaster = GridRaycaster::new(self.width, self.height, &self.solid)
            .map_err(|error| error.to_string())?;
        let mut senses = Vec::with_capacity(self.runtime.enemies().len());

        for enemy in self.runtime.enemies() {
            let enemy_position = enemy.brain().position();
            let dx = enemy_position.x - player_position.x;
            let dy = enemy_position.y - player_position.y;
            let distance = dx.hypot(dy);
            let visible = if distance <= f32::EPSILON || distance > ENEMY_SIGHT_RANGE {
                false
            } else {
                let wall = raycaster
                    .cast(
                        [player_position.x, player_position.y],
                        [dx, dy],
                        distance + ENEMY_RADIUS,
                    )
                    .map_err(|error| error.to_string())?;
                wall.map_or(true, |hit| hit.distance + ENEMY_RADIUS >= distance)
            };

            senses.push(FpsEnemySense {
                enemy_id: enemy.id(),
                player_visible: visible,
                noise: None,
            });
        }

        Ok(senses)
    }

    fn step(
        &mut self,
        frame_seconds: f64,
        controls: FrameControls,
        reload_pressed: bool,
    ) -> Result<(), String> {
        if !frame_seconds.is_finite() || frame_seconds < 0.0 {
            return Err("frame delta must be finite and non-negative".to_owned());
        }

        self.pending_reload |= reload_pressed;
        let advance = self
            .clock
            .advance(frame_seconds)
            .map_err(|error| error.to_string())?;
        self.interpolation_alpha = advance.interpolation_alpha;
        self.dropped_seconds = advance.dropped_seconds as f32;
        self.last_step_count = advance.fixed_steps as f32;

        let accumulated_look_x = self.pending_look_x + controls.look_x;
        let accumulated_look_y = self.pending_look_y + controls.look_y;
        if advance.fixed_steps == 0 {
            self.pending_look_x = accumulated_look_x;
            self.pending_look_y = accumulated_look_y;
            return Ok(());
        }

        let movement_intensity = controls
            .move_forward
            .hypot(controls.move_right)
            .clamp(0.0, 1.0);
        self.viewmodel_bob_phase = (self.viewmodel_bob_phase
            + self.clock.step_seconds() as f32
                * advance.fixed_steps as f32
                * movement_intensity
                * 8.2)
            .rem_euclid(core::f32::consts::TAU);

        let look_x_per_step = accumulated_look_x / advance.fixed_steps as f32;
        let look_y_per_step = accumulated_look_y / advance.fixed_steps as f32;
        self.pending_look_x = 0.0;
        self.pending_look_y = 0.0;

        if self.pending_reload {
            // An empty magazine or an active reload is a normal no-op input.
            let _ = self.runtime.start_reload();
            self.pending_reload = false;
        }

        let fixed_delta = self.clock.step_seconds() as f32;
        let collision =
            GridCollision::new(self.width, self.height, &self.solid).map_err(|e| e.to_string())?;

        for _ in 0..advance.fixed_steps {
            let senses = self.enemy_senses()?;
            let wall_distance = self.wall_distance()?;
            let frame = self
                .runtime
                .step(
                    FpsStepInput {
                        delta_seconds: fixed_delta,
                        controls: ControlInput {
                            move_forward: controls.move_forward,
                            move_right: controls.move_right,
                            sprint: controls.sprint,
                            look_delta_x: look_x_per_step,
                            look_delta_y: look_y_per_step,
                        },
                        weapon: WeaponInput {
                            trigger_held: controls.trigger_held,
                        },
                        wall_distance,
                        enemy_senses: &senses,
                    },
                    collision,
                )
                .map_err(|error| error.to_string())?;
            self.last_frame = Some(frame);
        }

        Ok(())
    }

    fn state_snapshot(&self) -> [jfloat; OUTPUT_FLOATS] {
        let controller = self.runtime.player_controller();
        let player = controller.position();
        let weapon = self.runtime.weapon();
        let enemy = self.runtime.enemies().first();
        let enemy_position = enemy.map(|unit| unit.brain().position()).unwrap_or_default();
        let enemy_hp = enemy
            .map(|unit| unit.health().vitals().hp())
            .unwrap_or_default();
        let enemy_alive = enemy.is_some_and(|unit| unit.health().vitals().is_alive());
        let frame = self.last_frame.as_ref();

        [
            player.x,
            player.y,
            controller.yaw_radians(),
            controller.pitch_radians(),
            self.runtime.player_health().vitals().hp() as f32,
            weapon.magazine() as f32,
            weapon.reserve() as f32,
            weapon.recoil(),
            enemy_position.x,
            enemy_position.y,
            enemy_hp as f32,
            self.interpolation_alpha,
            self.dropped_seconds,
            self.last_step_count,
            frame.is_some_and(|value| value.shot.is_some()) as u8 as f32,
            self.runtime.player_health().vitals().is_alive() as u8 as f32,
            enemy_alive as u8 as f32,
            frame.is_some_and(|value| value.weapon.reloading) as u8 as f32,
            frame.is_some_and(|value| value.weapon.empty) as u8 as f32,
            self.viewmodel_bob_phase,
        ]
    }
}

fn get_session_mut(
    guard: &mut HashMap<jlong, AndroidFpsSession>,
    handle: jlong,
) -> Result<&mut AndroidFpsSession, &'static str> {
    guard.get_mut(&handle).ok_or("FPS session handle is invalid or closed")
}

/// Create an FPS session from the legacy Android adapter's map and spawn snapshot.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeCreate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    blocking: JBooleanArray<'_>,
    player_x: jfloat,
    player_y: jfloat,
    player_yaw: jfloat,
    enemy_x: jfloat,
    enemy_y: jfloat,
    player_hp: jint,
    enemy_hp: jint,
) -> jlong {
    if width <= 0 || height <= 0 {
        throw_argument(&mut env, "FPS world dimensions must be positive");
        return 0;
    }
    let width = width as usize;
    let height = height as usize;
    let Some(area) = width.checked_mul(height) else {
        throw_argument(&mut env, "FPS world dimensions overflow");
        return 0;
    };
    if area > MAX_MAP_CELLS {
        throw_argument(&mut env, "FPS world exceeds the supported map size");
        return 0;
    }
    if [player_x, player_y, player_yaw, enemy_x, enemy_y]
        .iter()
        .any(|value| !value.is_finite())
    {
        throw_argument(&mut env, "FPS spawn values must be finite");
        return 0;
    }

    let array_len = match env.get_array_length(&blocking) {
        Ok(value) => value as usize,
        Err(_) => return 0,
    };
    if array_len != area {
        throw_argument(&mut env, "FPS blocking array must match width * height");
        return 0;
    }

    let mut raw = vec![0_u8; area];
    if env
        .get_boolean_array_region(&blocking, 0, &mut raw)
        .is_err()
    {
        return 0;
    }
    let solid = raw.into_iter().map(|value| value != 0).collect();
    let session = match AndroidFpsSession::new(FpsSessionConfig {
        width,
        height,
        solid,
        player_position: Vec2::new(player_x, player_y),
        player_yaw,
        enemy_position: Vec2::new(enemy_x, enemy_y),
        player_hp,
        enemy_hp,
    }) {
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

fn checked_map_area(width: usize, height: usize) -> Result<usize, &'static str> {
    if width < 10 || height < 10 {
        return Err("FPS demo arena dimensions must be at least 10 by 10");
    }
    let area = width
        .checked_mul(height)
        .ok_or("FPS demo arena dimensions overflow")?;
    if area > MAX_MAP_CELLS {
        return Err("FPS demo arena exceeds the supported map size");
    }
    Ok(area)
}

fn build_demo_arena(width: usize, height: usize) -> Result<Vec<bool>, &'static str> {
    let area = checked_map_area(width, height)?;
    let mut solid = vec![false; area];
    for y in 0..height {
        for x in 0..width {
            solid[y * width + x] = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
        }
    }

    // A short concrete divider with a deliberately offset doorway gives the
    // first-person test room readable cover without blocking the spawn lane.
    let divider_x = width / 2;
    let doorway_y = height / 2 + 1;
    for y in 3..height.saturating_sub(2) {
        if y != doorway_y {
            solid[y * width + divider_x] = true;
        }
    }

    // A pair of low cover blocks creates useful DDA edges and AI line-of-sight changes.
    let cover_x = width.saturating_sub(4);
    if height > 8 && cover_x > 1 {
        solid[3 * width + cover_x] = true;
        solid[3 * width + cover_x - 1] = true;
        solid[(height - 4) * width + 2] = true;
    }
    Ok(solid)
}

/// Create a bounded FPS world with one player and one AI enemy.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCreate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jlong {
    // This deliberately isolated test arena is generated here in Rust.
    // The Android scene submits only input snapshots; it does not author the
    // collision map, player/enemy spawns, weapon parameters or combat state.
    const WIDTH: usize = 12;
    const HEIGHT: usize = 12;
    let solid = match build_demo_arena(WIDTH, HEIGHT) {
        Ok(map) => map,
        Err(error) => {
            throw_argument(&mut env, error);
            return 0;
        }
    };
    let session = match AndroidFpsSession::new(FpsSessionConfig {
        width: WIDTH,
        height: HEIGHT,
        solid,
        player_position: Vec2::new(2.5, 2.5),
        player_yaw: 0.0,
        enemy_position: Vec2::new(2.5, 7.5),
        player_hp: 100,
        enemy_hp: 60,
    }) {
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

fn step_session<'local>(
    env: &mut JNIEnv<'local>,
    handle: jlong,
    frame_seconds: jfloat,
    move_forward: jfloat,
    move_right: jfloat,
    look_x: jfloat,
    look_y: jfloat,
    sprint: jboolean,
    trigger_held: jboolean,
    reload_pressed: jboolean,
    output: &JFloatArray<'local>,
    expected_output_len: usize,
) -> jboolean {
    let output_len = match env.get_array_length(output) {
        Ok(value) => value as usize,
        Err(_) => return 0,
    };
    if output_len != expected_output_len {
        let expected = if expected_output_len == LEGACY_OUTPUT_FLOATS {
            "FPS state output array must contain exactly 19 floats"
        } else {
            "FPS state output array must contain exactly 20 floats"
        };
        throw_argument(env, expected);
        return 0;
    }

    let controls = FrameControls {
        move_forward,
        move_right,
        look_x,
        look_y,
        sprint: sprint != 0,
        trigger_held: trigger_held != 0,
    };
    if [frame_seconds, move_forward, move_right, look_x, look_y]
        .iter()
        .any(|value| !value.is_finite())
    {
        throw_argument(env, "FPS input contains a non-finite value");
        return 0;
    }

    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(env, error);
            return 0;
        }
    };
    if let Err(error) = session.step(f64::from(frame_seconds), controls, reload_pressed != 0) {
        throw_argument(env, error);
        return 0;
    }

    let snapshot = session.state_snapshot();
    if env
        .set_float_array_region(output, 0, &snapshot[..expected_output_len])
        .is_err()
    {
        return 0;
    }
    1
}

/// Advance the authoritative runtime through the legacy 19-float Android facade.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeStep(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    frame_seconds: jfloat,
    move_forward: jfloat,
    move_right: jfloat,
    look_x: jfloat,
    look_y: jfloat,
    sprint: jboolean,
    trigger_held: jboolean,
    reload_pressed: jboolean,
    output: JFloatArray<'_>,
) -> jboolean {
    step_session(
        &mut env,
        handle,
        frame_seconds,
        move_forward,
        move_right,
        look_x,
        look_y,
        sprint,
        trigger_held,
        reload_pressed,
        &output,
        LEGACY_OUTPUT_FLOATS,
    )
}

/// Advance the authoritative runtime through the 20-float scene facade.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeStep(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    frame_seconds: jfloat,
    move_forward: jfloat,
    move_right: jfloat,
    look_x: jfloat,
    look_y: jfloat,
    sprint: jboolean,
    trigger_held: jboolean,
    reload_pressed: jboolean,
    output: JFloatArray<'_>,
) -> jboolean {
    step_session(
        &mut env,
        handle,
        frame_seconds,
        move_forward,
        move_right,
        look_x,
        look_y,
        sprint,
        trigger_held,
        reload_pressed,
        &output,
        OUTPUT_FLOATS,
    )
}

fn cast_columns<'local>(
    env: &mut JNIEnv<'local>,
    handle: jlong,
    field_of_view: jfloat,
    max_distance: jfloat,
    output: &JFloatArray<'local>,
) -> jboolean {
    if !field_of_view.is_finite()
        || field_of_view <= 0.0
        || field_of_view >= core::f32::consts::PI
        || !max_distance.is_finite()
        || max_distance <= 0.0
    {
        throw_argument(env, "FPS raycast field of view or distance is invalid");
        return 0;
    }

    let output_len = match env.get_array_length(output) {
        Ok(value) => value as usize,
        Err(_) => return 0,
    };
    if output_len == 0 || output_len % COLUMN_FLOATS != 0 {
        throw_argument(env, "FPS ray output length must be a positive multiple of 3");
        return 0;
    }

    let mut guard = sessions();
    let session = match get_session_mut(&mut guard, handle) {
        Ok(session) => session,
        Err(error) => {
            throw_state(env, error);
            return 0;
        }
    };
    let controller = session.runtime.player_controller();
    let player = controller.position();
    let yaw = controller.yaw_radians();
    let raycaster = match GridRaycaster::new(session.width, session.height, &session.solid) {
        Ok(value) => value,
        Err(error) => {
            throw_state(env, error.to_string());
            return 0;
        }
    };

    let columns = output_len / COLUMN_FLOATS;
    let mut data = vec![0.0_f32; output_len];
    let half_fov = field_of_view * 0.5;
    for column in 0..columns {
        let normalized = (column as f32 + 0.5) / columns as f32;
        let offset = (normalized * 2.0 - 1.0) * half_fov;
        let angle = yaw + offset;
        let direction = [angle.sin(), angle.cos()];
        let base = column * COLUMN_FLOATS;
        match raycaster.cast([player.x, player.y], direction, max_distance) {
            Ok(Some(hit)) => {
                data[base] = hit.distance * offset.cos();
                data[base + 1] = hit.texture_u;
                data[base + 2] = match hit.side {
                    RaySide::Vertical => 0.0,
                    RaySide::Horizontal => 1.0,
                };
            }
            Ok(None) => {
                data[base] = -1.0;
                data[base + 1] = 0.0;
                data[base + 2] = -1.0;
            }
            Err(error) => {
                throw_state(env, error.to_string());
                return 0;
            }
        }
    }

    if env.set_float_array_region(output, 0, &data).is_err() {
        return 0;
    }
    1
}

/// Cast DDA wall columns through the legacy Android bridge.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeCastColumns(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    field_of_view: jfloat,
    max_distance: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    cast_columns(&mut env, handle, field_of_view, max_distance, &output)
}

/// Cast DDA wall columns through the scene bridge.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCastColumns(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    field_of_view: jfloat,
    max_distance: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    cast_columns(&mut env, handle, field_of_view, max_distance, &output)
}

fn reset_clock(env: &mut JNIEnv<'_>, handle: jlong) -> jboolean {
    let mut guard = sessions();
    match get_session_mut(&mut guard, handle) {
        Ok(session) => {
            session.clock.reset();
            session.pending_look_x = 0.0;
            session.pending_look_y = 0.0;
            session.last_step_count = 0.0;
            1
        }
        Err(error) => {
            throw_state(env, error);
            0
        }
    }
}

/// Reset the fixed-step accumulator after an Android pause/resume boundary.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeResetClock(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jboolean {
    reset_clock(&mut env, handle)
}

/// Reset the fixed-step accumulator after a scene pause/resume boundary.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeResetClock(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jboolean {
    reset_clock(&mut env, handle)
}

fn destroy_session(handle: jlong) {
    sessions().remove(&handle);
}

/// Release a legacy Android FPS session. Repeated closes are safe.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_android_RustFpsBridge_nativeDestroy(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    destroy_session(handle);
}

/// Release a scene FPS session. Repeated closes are safe.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeDestroy(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    destroy_session(handle);
}

#[cfg(test)]
mod tests {
    use super::*;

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
                solid[y * width + x] =
                    x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            }
        }
        solid
    }

    fn test_session() -> AndroidFpsSession {
        AndroidFpsSession::new(FpsSessionConfig {
            width: 12,
            height: 12,
            solid: open_test_map(),
            player_position: Vec2::new(2.5, 2.5),
            player_yaw: 0.0,
            enemy_position: Vec2::new(2.5, 7.5),
            player_hp: 100,
            enemy_hp: 60,
        })
        .unwrap()
    }

    #[test]
    fn demo_arena_is_generated_in_rust_with_boundary_walls_and_doorway() {
        let map = build_demo_arena(12, 12).unwrap();
        assert_eq!(map.len(), 144);
        assert!(map[0]);
        assert!(map[11]);
        assert!(map[6 * 12 + 6]);
        assert!(!map[7 * 12 + 6]);
        assert!(!map[2 * 12 + 2]);
    }

    #[test]
    fn runtime_session_advances_continuous_movement_on_fixed_steps() {
        let mut session = test_session();
        session
            .step(
                1.0 / 60.0,
                FrameControls {
                    move_forward: 1.0,
                    move_right: 0.0,
                    look_x: 0.0,
                    look_y: 0.0,
                    sprint: false,
                    trigger_held: false,
                },
                false,
            )
            .unwrap();

        assert!(session.runtime.player_controller().position().y > 2.5);
        assert!(session.last_step_count >= 1.0);
        let expected_bob = (2.0_f32 / SIMULATION_HZ as f32) * 8.2;
        assert!((session.viewmodel_bob_phase - expected_bob).abs() < 0.0001);
    }

    #[test]
    fn held_trigger_uses_rust_weapon_hitscan_and_enemy_health() {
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
            )
            .unwrap();

        let frame = session.last_frame.as_ref().unwrap();
        assert!(frame.shot.is_some());
        assert_eq!(session.runtime.enemies()[0].health().vitals().hp(), 42);
        assert_eq!(session.runtime.weapon().magazine(), 29);
    }

    #[test]
    fn both_jni_facades_keep_their_documented_state_buffer_sizes() {
        assert_eq!(COLUMN_FLOATS, 3);
        assert_eq!(LEGACY_OUTPUT_FLOATS, 19);
        assert_eq!(OUTPUT_FLOATS, 20);
    }

    #[test]
    fn map_size_is_bounded_before_buffer_allocation() {
        assert!(MAX_MAP_CELLS >= 12 * 12);
        assert_eq!(12_usize.checked_mul(12), Some(144));
        assert_eq!(MAX_MAP_CELLS, 65_536);
        assert_eq!(OUTPUT_FLOATS, 20);
    }

    #[test]
    fn map_size_validation_accepts_test_arena_and_rejects_invalid_dimensions() {
        assert_eq!(checked_map_area(12, 12), Ok(144));
        assert_eq!(
            checked_map_area(0, 12),
            Err("FPS demo arena dimensions must be at least 10 by 10")
        );
        assert_eq!(
            checked_map_area(12, usize::MAX),
            Err("FPS demo arena dimensions overflow")
        );
        assert_eq!(
            checked_map_area(257, 256),
            Err("FPS demo arena exceeds the supported map size")
        );
    }
}
