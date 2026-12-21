//! Campaign-specific, session-local effects. No level generation or save I/O.
use super::corrosive_cloud::{CorrosiveCloud, CorrosivePolicy};
use super::*;
use dungeon_core::grid::Grid;
use dungeon_core::lift_lab::CampaignRide;
use dungeon_fps::consumable::{ExoticDrinkKind, PotionImpact};
use dungeon_render::world_mesh::throwable;
use dungeon_render::world_mesh::transit;

#[derive(Clone, Copy)]
struct PotionFlight {
    appearance: u8,
    impact: PotionImpact,
    corrosive: Option<CorrosivePolicy>,
}

const MAX_POTION_FIELDS: usize = 4;
const PURITY_CELL_CAPACITY: usize = 49;
const POTION_AFFECT_PERIOD: u16 = 30;

#[derive(Clone, Copy)]
struct PotionField {
    origin: Vec3,
    impact: PotionImpact,
    ticks: u16,
}

#[derive(Default)]
pub(super) struct Expedition {
    lift: Option<CampaignRide>,
    item: dungeon_fps::throwable::Throwable,
    potion: Option<PotionFlight>,
    bomb_field: Option<PotionImpact>,
    fields: [Option<PotionField>; MAX_POTION_FIELDS],
    corrosion: CorrosiveCloud,
    purity_cells: Vec<jint>,
    sound: bool,
    identifies_potion: bool,
    pub(super) baseline: [[bool; 3]; 8],
    vertices: Vec<f32>,
}

impl AndroidFpsSession {
    pub(super) fn throw_busy(&self) -> bool {
        self.expedition.item.busy()
    }

    fn lift_command(&mut self, cmd: i32, cell: i32, dt: f32) -> i32 {
        if !self.live
            || self.throw_busy()
            || self.branch != 0
            || !self.runtime.player_health().vitals().is_alive()
        {
            self.expedition.lift = None;
            return 0;
        }
        match cmd {
            -2 => self.expedition.lift = None,
            -1 if self.expedition.lift.is_none() => {
                self.clock.reset();
                self.expedition.lift = CampaignRide::arrive(self.depth);
            }
            1 | 2 if self.expedition.lift.is_none() => {
                let player = self.runtime.player_controller();
                let pos = player.position();
                let here = pos.x as usize + pos.y as usize * self.width;
                let Some(&tile) = self.tile_types.get(cell as usize) else {
                    return 0;
                };
                if !player.grounded()
                    || self.solid[cell as usize]
                    || (here != cell as usize && self.facing_cell() != cell)
                {
                    return 0;
                }
                self.expedition.lift =
                    CampaignRide::depart(self.depth, tile).filter(|r| r.destination == cmd);
                self.clock.reset();
            }
            0 => {
                let Some(ride) = self.expedition.lift.as_mut() else {
                    return 0;
                };
                if let Ok(frame) = self.clock.advance(f64::from(dt)) {
                    for _ in 0..frame.fixed_steps {
                        ride.tick();
                    }
                }
                if ride.finished() {
                    self.expedition.lift = None;
                    self.clock.reset();
                }
            }
            _ => {}
        }
        match self.expedition.lift {
            Some(ride) if ride.sealed_at_destination() => 2,
            Some(_) => 1,
            None => 0,
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCampaignLift(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    cmd: jint,
    cell: jint,
    dt: jfloat,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |s| s.lift_command(cmd, cell, dt))
}

/// A small header followed by the occupied world-vertex prefix. Empty
/// frames return zero without touching the retained Java array.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCopySceneFx(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    out: JFloatArray<'_>,
) -> jint {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let fx = &mut session.expedition;
    fx.vertices.clear();
    if let Some(ride) = fx.lift {
        fx.vertices.resize(12, 0.);
        fx.vertices[0] = ride.height() + 1.54;
        if transit::cabin(&mut fx.vertices, ride).is_err() {
            return 0;
        }
    } else if let Some(pose) = fx.item.pose() {
        let p = pose.position;
        fx.vertices.resize(12, 0.);
        fx.vertices[..5].copy_from_slice(&[
            p.x,
            p.y,
            p.z,
            pose.spin.to_degrees(),
            pose.pulse.map_or(-1., |t| 1. - t),
        ]);
        if let Some(potion) = fx.potion {
            fx.vertices[5] = 1.;
            let result = if let Some(t) = pose.pulse {
                throwable::potion_cloud(
                    &mut fx.vertices,
                    [p.x, p.y, p.z],
                    t,
                    potion.impact.radius(),
                    potion.impact.tint(),
                )
            } else {
                throwable::potion_bottle(&mut fx.vertices, [p.x, p.y, p.z], potion.appearance)
            };
            if result.is_err() {
                return 0;
            }
        } else if let Some(t) = pose.pulse {
            if throwable::pulse(&mut fx.vertices, [p.x, p.y, p.z], t).is_err() {
                return 0;
            }
        } else {
            for (i, q) in pose.trail.iter().enumerate() {
                if throwable::spark(&mut fx.vertices, [q.x, q.y, q.z], 0.018 - i as f32 * 0.001)
                    .is_err()
                {
                    return 0;
                }
            }
        }
    }
    if fx.lift.is_none() {
        // Header type 1 suppresses grenade model/light while only a cloud lives.
        if fx.vertices.is_empty()
            && (fx.fields.iter().any(Option::is_some) || fx.corrosion.visible())
        {
            fx.vertices.resize(12, 0.);
            fx.vertices[5] = 1.;
        }
        for field in fx.fields.iter().flatten() {
            let origin = field.origin;
            if throwable::potion_cloud(
                &mut fx.vertices,
                [origin.x, origin.y, origin.z],
                1.0 - f32::from(field.ticks) / f32::from(field.impact.area_ticks()),
                field.impact.radius(),
                field.impact.tint(),
            )
            .is_err()
            {
                return 0;
            }
        }
    }
    if fx.lift.is_none() && fx.corrosion.visible() {
        // At most 16 occupied cells and two motes per cell; stays under the dynamic upload cap.
        for (cell, &volume) in fx
            .corrosion
            .cells()
            .iter()
            .enumerate()
            .filter(|(_, volume)| **volume > 0)
            .take(16)
        {
            if fx.vertices.len() + 72 * 12 > (1 + 4608) * 12 {
                break;
            }
            let x = (cell % session.width) as f32 + 0.5;
            let y = (cell / session.width) as f32 + 0.5;
            let z = session
                .height_field
                .floor_at(x, y)
                .map_or(0., |tile| tile.height);
            if throwable::corrosion_motes(&mut fx.vertices, [x, y, z], volume as f32 / 25.).is_err()
            {
                return 0;
            }
        }
    }
    if fx.lift.is_none()
        && session
            .darts
            .append_scene_geometry(&mut fx.vertices)
            .is_err()
    {
        return 0;
    }
    let n = fx.vertices.len();
    if n == 0
        || env
            .get_array_length(&out)
            .map_or(true, |size| size < n as i32)
        || env.set_float_array_region(&out, 0, &fx.vertices).is_err()
    {
        return 0;
    }
    (n - 12) as i32
}

impl AndroidFpsSession {
    fn reserve_throw(&mut self, count: i32) -> i32 {
        self.reserve_payload(count, None)
    }

    fn reserve_bomb(&mut self, count: i32, effect: i32) -> i32 {
        let impact = match effect {
            1 => PotionImpact::Flame,
            2 => PotionImpact::Frost,
            3 => PotionImpact::Confusion,
            4 => PotionImpact::Paralysis,
            _ => return 0,
        };
        let token = self.reserve_throw(count);
        if token > 0 {
            self.expedition.bomb_field = Some(impact);
        }
        token
    }

    fn reserve_payload(&mut self, count: i32, potion: Option<PotionFlight>) -> i32 {
        let player = self.runtime.player_controller();
        if self.runtime.red_moon_sealed()
            || self.ride.is_some()
            || self.expedition.lift.is_some()
            || self.surface_vehicle.is_some()
            || player.falling_into_chasm()
            || self.runtime.hands_busy()
            || !self.runtime.player_health().vitals().is_alive()
            || (potion.is_none() && throwable::model().is_empty())
        {
            return 0;
        }
        let Ok(aim) = player.aim_ray() else {
            return 0;
        };
        let token = if potion.is_some() {
            self.expedition.item.reserve_with_pulse(count, aim, 1)
        } else {
            self.expedition.item.reserve(count, aim)
        };
        if token > 0 {
            self.expedition.potion = potion;
            self.expedition.bomb_field = None;
        }
        token
    }

    pub(super) fn advance_throw(&mut self) -> Result<(), String> {
        if self.expedition.corrosion.visible() {
            let grid = Grid::new(self.width, self.height).map_err(|error| error.to_string())?;
            self.expedition
                .corrosion
                .step(grid, &self.solid, &mut self.runtime)
                .map_err(|error| error.to_string())?;
        }
        if !self.expedition.item.busy() && self.expedition.fields.iter().all(Option::is_none) {
            return Ok(());
        }
        let trace = |ray: AimRay, len: f32| {
            world_surface_distance(
                &self.height_field,
                self.width,
                self.height,
                &self.solid,
                &self.tile_types,
                ray,
                len,
            )
            .unwrap_or(Some(0.))
        };
        let contact = self.expedition.item.tick(trace);
        for entry in &mut self.expedition.fields {
            let Some(field) = entry.as_mut() else {
                continue;
            };
            field.ticks -= 1;
            if field.ticks == 0 {
                *entry = None;
                continue;
            }
            if field.ticks % POTION_AFFECT_PERIOD == 0 {
                apply_field(&mut self.runtime, &self.height_field, *field, trace)?;
            }
        }
        let Some(origin) = contact else {
            return Ok(());
        };
        self.expedition.sound = true;
        let bomb = self.expedition.potion.is_none();
        let effect = if let Some(potion) = self.expedition.potion.take() {
            self.expedition.item.finish_contact();
            self.expedition.identifies_potion = potion.impact != PotionImpact::Splash;
            if let Some(policy) = potion.corrosive {
                let grid = Grid::new(self.width, self.height).map_err(|error| error.to_string())?;
                let here = Vec2::new(origin.x, origin.y);
                if self
                    .expedition
                    .corrosion
                    .seed(grid, &self.solid, here, policy)
                    .map_err(|error| error.to_string())?
                {
                    self.expedition.corrosion.expose(grid, &mut self.runtime);
                    let player = self.runtime.player_controller();
                    let pos = player.position();
                    let floor = self
                        .height_field
                        .floor_at(origin.x, origin.y)
                        .map_or(origin.z, |ground| ground.height);
                    self.expedition.identifies_potion = self.runtime.player_blindness_remaining()
                        <= 0.0
                        && field_reaches(
                            Vec3::new(pos.x, pos.y, player.floor_height() + 0.8),
                            16.0,
                            Vec3::new(origin.x, origin.y, floor + 0.4),
                            trace,
                        );
                } else {
                    self.expedition.identifies_potion = false;
                }
                return Ok(());
            }
            if potion.impact == PotionImpact::Purity {
                self.expedition.purity_cells =
                    purity_reach(&self.solid, self.width, self.height, origin);
                self.expedition
                    .corrosion
                    .clear(&self.expedition.purity_cells);
                for field in &mut self.expedition.fields {
                    if field.is_some_and(|field| {
                        field.impact != PotionImpact::Purity
                            && field.impact != PotionImpact::Splash
                            && field_reaches(origin, potion.impact.radius(), field.origin, trace)
                    }) {
                        *field = None;
                    }
                }
            }
            Some(potion.impact)
        } else {
            self.runtime
                .apply_pulse(|mut target| {
                    let Some(ground) = self.height_field.floor_at(target.x, target.y) else {
                        return false;
                    };
                    target.z += ground.height;
                    let d = Vec3::new(
                        target.x - origin.x,
                        target.y - origin.y,
                        target.z - origin.z,
                    );
                    let length = d.length();
                    length <= 2.35 + ENEMY_RADIUS
                        && (length < 0.001
                            || trace(
                                AimRay {
                                    origin,
                                    direction: d,
                                },
                                length,
                            )
                            .is_none())
                })
                .map_err(|e| e.to_string())?;
            self.expedition.bomb_field.take()
        };
        if let Some(impact) = effect {
            let field = PotionField {
                origin,
                impact,
                ticks: impact.area_ticks(),
            };
            apply_field(&mut self.runtime, &self.height_field, field, trace)?;
            let slots = &mut self.expedition.fields;
            let slot = slots.iter().position(Option::is_none).unwrap_or_else(|| {
                slots
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, old)| old.map_or(0, |old| old.ticks))
                    .map_or(0, |(index, _)| index)
            });
            slots[slot] = Some(field);
        }
        if bomb {
            self.pulse_shelves(origin);
        }
        Ok(())
    }
}

fn field_reaches(
    origin: Vec3,
    radius: f32,
    target: Vec3,
    trace: impl Fn(AimRay, f32) -> Option<f32>,
) -> bool {
    let delta = Vec3::new(
        target.x - origin.x,
        target.y - origin.y,
        target.z - origin.z,
    );
    let length = delta.length();
    length <= radius
        && (length < 0.001
            || delta
                .normalized()
                .is_ok_and(|direction| trace(AimRay { origin, direction }, length).is_none()))
}

fn apply_field(
    runtime: &mut FpsRuntime,
    height_field: &HeightField,
    field: PotionField,
    trace: impl Fn(AimRay, f32) -> Option<f32> + Copy,
) -> Result<(), String> {
    let player = runtime.player_controller();
    let pos = player.position();
    let player_hit = field_reaches(
        field.origin,
        field.impact.radius(),
        Vec3::new(pos.x, pos.y, player.floor_height() + 0.65),
        trace,
    );
    runtime
        .apply_potion_area(field.impact, player_hit, |mut target| {
            let Some(ground) = height_field.floor_at(target.x, target.y) else {
                return false;
            };
            target.z += ground.height;
            field_reaches(field.origin, field.impact.radius(), target, trace)
        })
        .map_err(|error| format!("{error:?}"))
}

/// A bounded, wall-aware packet of legacy cloud cells for the campaign adapter.
fn purity_reach(solid: &[bool], width: usize, height: usize, origin: Vec3) -> Vec<jint> {
    let x = origin.x.floor() as i32;
    let y = origin.y.floor() as i32;
    let cell = |x: i32, y: i32| {
        if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
            return None;
        }
        let cell = y as usize * width + x as usize;
        (solid.get(cell) == Some(&false)).then_some(cell as jint)
    };
    let Some(start) = cell(x, y) else {
        return Vec::new();
    };
    let mut cells = Vec::with_capacity(PURITY_CELL_CAPACITY);
    cells.push(start);
    let mut queue = [(0_i32, 0_i32, 0_u8); PURITY_CELL_CAPACITY];
    queue[0] = (x, y, 0);
    let mut i = 0;
    while i < cells.len() {
        let (x, y, depth) = queue[i];
        i += 1;
        if depth >= 3 {
            continue;
        }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if let Some(next) = cell(nx, ny).filter(|next| !cells.contains(next)) {
                queue[cells.len()] = (nx, ny, depth + 1);
                cells.push(next);
            }
        }
    }
    cells
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativePollPotionPurity(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    cells: JIntArray<'_>,
) -> jint {
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    let waiting = &mut session.expedition.purity_cells;
    let count = waiting.len() as jint;
    if count == 0
        || env.get_array_length(&cells).map_or(true, |len| len < count)
        || env.set_int_array_region(&cells, 0, waiting).is_err()
    {
        return 0;
    }
    waiting.clear();
    count
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveThrow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    count: jint,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |s| s.reserve_throw(count))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveBomb(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    count: jint,
    effect: jint,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |s| s.reserve_bomb(count, effect))
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReservePotionThrow(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    potions: JIntArray<'_>,
    scrolls: JIntArray<'_>,
    appearance: jint,
    count: jint,
) -> jint {
    let Some(book) = tactical_mapping(&mut env, &potions, &scrolls) else {
        return 0;
    };
    let Some(source) = tactical_entry(1, 0, appearance, count) else {
        return 0;
    };
    let Some(impact) = book
        .resolve(source.appearance)
        .and_then(PotionImpact::from_identity)
    else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live {
        return 0;
    }
    session.reserve_payload(
        count,
        Some(PotionFlight {
            appearance: source.appearance.label,
            impact,
            corrosive: None,
        }),
    )
}

fn corrosive_policy(
    session: &AndroidFpsSession,
    depth: jint,
    immune: jlong,
) -> Option<CorrosivePolicy> {
    let bits = u64::try_from(immune).ok()?;
    if !(0..=30).contains(&depth) || bits >> (session.runtime.enemies().len() + 1) != 0 {
        return None;
    }
    Some(CorrosivePolicy {
        depth,
        immune: bits,
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeReserveCorrosiveThrow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    appearance: jint,
    count: jint,
    depth: jint,
    immune: jlong,
) -> jint {
    let Ok(appearance) = u8::try_from(appearance) else {
        return 0;
    };
    if appearance >= 12 {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live {
        return 0;
    }
    let Some(policy) = corrosive_policy(session, depth, immune) else {
        return 0;
    };
    session.reserve_payload(
        count,
        Some(PotionFlight {
            appearance,
            impact: PotionImpact::Corrosive,
            corrosive: Some(policy),
        }),
    )
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmCorrosiveDrink(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jlong,
    depth: jint,
    immune: jlong,
) -> jboolean {
    let Ok(token) = u64::try_from(token) else {
        return 0;
    };
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if !session.live
        || !session.runtime.player_health().vitals().is_alive()
        || !session
            .runtime
            .exotic_drink_receipt()
            .is_some_and(|receipt| {
                receipt.token == token && receipt.kind == ExoticDrinkKind::CorrosiveGas
            })
    {
        return 0;
    }
    let Some(policy) = corrosive_policy(session, depth, immune) else {
        return 0;
    };
    let Ok(grid) = Grid::new(session.width, session.height) else {
        return 0;
    };
    let origin = session.runtime.player_controller().position();
    if !session
        .expedition
        .corrosion
        .seed(grid, &session.solid, origin, policy)
        .unwrap_or(false)
    {
        return 0;
    }
    session
        .expedition
        .corrosion
        .expose(grid, &mut session.runtime);
    u8::from(session.runtime.acknowledge_scroll_receipt(token))
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmThrow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jint,
    consumed: jboolean,
) -> jboolean {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).is_ok_and(|s| {
        let accepted = s
            .expedition
            .item
            .confirm(token, consumed != 0 && !s.runtime.red_moon_sealed());
        if !s.expedition.item.busy() {
            s.expedition.potion = None;
        }
        accepted
    }) as jboolean
}

/// Return bit zero while the animation is active. Read the sound edge once
/// per update, independently of the legacy event mask and its 24-bit limit.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeThrowStatus(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |s| {
        i32::from(s.expedition.item.busy())
            | (i32::from(mem::take(&mut s.expedition.sound)) << 1)
            | (i32::from(
                s.expedition.fields.iter().any(Option::is_some) || s.expedition.corrosion.visible(),
            ) << 2)
            | (i32::from(mem::take(&mut s.expedition.identifies_potion)) << 3)
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeThrowModel(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    out: JFloatArray<'_>,
) -> jint {
    let data = throwable::model();
    if env
        .get_array_length(&out)
        .map_or(true, |size| (size as usize) < data.len())
        || env.set_float_array_region(&out, 0, data).is_err()
    {
        return 0;
    }
    data.len() as i32
}

impl AndroidFpsSession {
    fn pulse_shelves(&mut self, origin: Vec3) {
        if !self.live || self.depth != 0 {
            return;
        }
        // Resolve the whole set against the same grid before clearing any
        // cell. Shelves behind another shelf stay protected for this pulse.
        let hits = GROCERY_SHELVES.map(|cell| {
            if !self.is_breakable_shelf(cell) {
                return false;
            }
            let d = Vec3::new(
                (cell % self.width) as f32 + 0.5 - origin.x,
                (cell / self.width) as f32 + 0.5 - origin.y,
                self.height_field.floor_heights()[cell] + 0.9 - origin.z,
            );
            if d.length() > 1.85 {
                return false;
            }
            let Ok(direction) = d.normalized() else {
                return false;
            };
            let ray = AimRay { origin, direction };
            world_surface_distance(
                &self.height_field,
                self.width,
                self.height,
                &self.solid,
                &self.tile_types,
                ray,
                d.length(),
            )
            .ok()
            .flatten()
            .and_then(|distance| self.shelf_contact(ray, distance))
                == Some(cell)
        });
        for (cell, hit) in GROCERY_SHELVES.into_iter().zip(hits) {
            if hit {
                self.damage_shelf(cell);
            }
        }
    }

    fn reset_shelves(&mut self) -> bool {
        if !self.live
            || self.depth != 0
            || self.branch != 0
            || self.grocery_mask == 0
            || self.expedition.item.busy()
            || self.ride.is_some()
            || self.surface_vehicle.is_some()
            || !self.runtime.player_health().vitals().is_alive()
        {
            return false;
        }
        for cell in GROCERY_SHELVES {
            if !self.grocery_gone(cell) {
                continue;
            }
            let (x, y) = (cell % self.width, cell / self.width);
            let overlaps = |p: Vec2, r: f32| {
                let dx = p.x - p.x.clamp(x as f32, x as f32 + 1.);
                let dy = p.y - p.y.clamp(y as f32, y as f32 + 1.);
                dx * dx + dy * dy <= r * r
            };
            if self.tile_types.get(cell) != Some(&27)
                || self.static_occupied_cells.contains(&cell)
                || overlaps(
                    self.runtime.player_controller().position(),
                    ControllerConfig::default().collision_radius,
                )
                || self
                    .item_snapshots
                    .iter()
                    .any(|i| i.cell_x as usize == x && i.cell_y as usize == y)
                || self.runtime.enemies().iter().any(|e| {
                    e.health().vitals().is_alive()
                        && overlaps(e.brain().position(), e.brain().config().collision_radius)
                })
            {
                return false;
            }
        }
        for (i, cell) in GROCERY_SHELVES.into_iter().enumerate() {
            if self.grocery_gone(cell) {
                self.solid[cell] = true;
                [
                    self.ballistica_solid[cell],
                    self.ballistica_passable[cell],
                    self.ballistica_avoid[cell],
                ] = self.expedition.baseline[i];
            }
        }
        self.grocery = None;
        self.grocery_cleared = 0;
        self.grocery_mask = 0;
        self.pending_shelf = None;
        true
    }
}

/// Read the complete overlay after a multi-cell event, or request a guarded
/// reset. No allocation or world-mesh upload is needed on a normal impact.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeShelfOverlay(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    reset: jboolean,
    out: JIntArray<'_>,
) -> jboolean {
    if env.get_array_length(&out).ok() != Some(8) {
        return 0;
    }
    let mut guard = sessions();
    let Ok(s) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if reset != 0 && !s.reset_shelves() {
        return 0;
    }
    let cells = GROCERY_SHELVES.map(|c| if s.grocery_gone(c) { c as i32 } else { 0 });
    env.set_int_array_region(&out, 0, &cells).is_ok() as jboolean
}

/// A previous campaign can opt in too. The grant is acknowledged only if
/// the actual campaign backpack accepted the stack.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeThrowAllowance(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    claimed: jboolean,
) -> jint {
    let mut guard = sessions();
    if claimed == 0
        && get_session_mut(&mut guard, handle)
            .is_ok_and(|s| s.live && !s.moon_court && s.runtime.player_health().vitals().is_alive())
    {
        4
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{input, test_session, town_config};
    use super::*;

    #[test]
    fn throw_hits_once_independently_of_frame_rate_and_never_crosses_a_wall() {
        for blocked in [false, true] {
            for hz in [30, 60, 120] {
                let mut s = test_session();
                let initial = s.runtime.weapon().magazine();
                if blocked {
                    let wall = 6 * s.width + 2;
                    s.tile_types[wall] = 4;
                    s.solid[wall] = true;
                }
                let id = s.reserve_throw(1);
                assert!(s.expedition.item.confirm(id, true));
                let mut edges = 0;
                for _ in 0..2 * hz {
                    // Keep the target stationary for this geometry test.
                    for _ in 0..120 / hz {
                        s.advance_throw().unwrap();
                    }
                    edges += usize::from(mem::take(&mut s.expedition.sound));
                }
                assert_eq!(edges, 1);
                assert!(!s.expedition.item.busy());
                assert_eq!(
                    s.runtime.enemies()[0].health().vitals().hp(),
                    if blocked { 60 } else { 30 }
                );
                assert_eq!(s.runtime.weapon().magazine(), initial);
            }
        }
    }

    #[test]
    fn field_bombs_keep_the_selected_payload_until_detonation() {
        for (id, impact) in [
            (1, PotionImpact::Flame),
            (2, PotionImpact::Frost),
            (3, PotionImpact::Confusion),
            (4, PotionImpact::Paralysis),
        ] {
            let mut s = test_session();
            assert_eq!(s.reserve_bomb(1, 99), 0);
            let token = s.reserve_bomb(1, id);
            assert!(token > 0);
            assert!(s.expedition.item.confirm(token, true));
            assert_eq!(s.reserve_bomb(1, 1), 0);
            for _ in 0..600 {
                s.advance_throw().unwrap();
                if s.expedition.sound {
                    break;
                }
            }
            assert!(s.expedition.sound);
            assert!(s.expedition.bomb_field.is_none());
            assert!(s
                .expedition
                .fields
                .iter()
                .flatten()
                .any(|f| f.impact == impact));
        }
    }

    #[test]
    fn potion_clouds_allow_next_throw_and_purity_clears_overlapping_fields() {
        let mut s = test_session();
        let throw_at_same_target = |s: &mut AndroidFpsSession, impact| {
            let token = s.reserve_payload(
                1,
                Some(PotionFlight {
                    appearance: 0,
                    impact,
                    corrosive: None,
                }),
            );
            assert!(token > 0);
            assert!(s.expedition.item.confirm(token, true));
            for _ in 0..240 {
                s.advance_throw().unwrap();
                if mem::take(&mut s.expedition.sound) {
                    assert!(!s.expedition.item.busy());
                    return token;
                }
            }
            panic!("no contact");
        };
        let first = throw_at_same_target(&mut s, PotionImpact::Toxic);
        assert!(s
            .expedition
            .fields
            .iter()
            .flatten()
            .any(|f| f.impact == PotionImpact::Toxic));
        let second = throw_at_same_target(&mut s, PotionImpact::Paralysis);
        assert!(second > first);
        assert!(s
            .expedition
            .fields
            .iter()
            .flatten()
            .any(|f| f.impact == PotionImpact::Toxic));
        assert!(s
            .expedition
            .fields
            .iter()
            .flatten()
            .any(|f| f.impact == PotionImpact::Paralysis));
        let third = throw_at_same_target(&mut s, PotionImpact::Purity);
        assert!(third > second);
        assert_eq!(s.expedition.fields.iter().flatten().count(), 1);
        assert_eq!(
            s.expedition.fields.iter().flatten().next().unwrap().impact,
            PotionImpact::Purity
        );
        assert!(!s.expedition.purity_cells.is_empty());
    }

    #[test]
    fn purity_cells_are_bounded_and_do_not_reach_through_walls() {
        let mut solid = [false; 49];
        for i in 0..7 {
            solid[i * 7 + 3] = true;
        }
        let cells = purity_reach(&solid, 7, 7, Vec3::new(2.5, 3.5, 0.1));
        assert!(cells.contains(&23));
        assert!(cells.iter().all(|cell| cell % 7 < 3) && cells.len() <= PURITY_CELL_CAPACITY);
        assert!(purity_reach(&solid, 7, 7, Vec3::new(3.5, 3.5, 0.1)).is_empty());
    }

    #[test]
    fn shop_pulse_reconciles_multiple_shelves_without_world_rebuild() {
        for live in [false, true] {
            let mut s =
                AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), live).unwrap();
            let rev = s.world_mesh_revision;
            let base = s.solid.clone();
            let flags = s.ballistica_solid.clone();
            let origin = Vec3::new(12.5, 71.5, 1.);
            s.static_occupied_cells.push(GROCERY_SHELVES[1]);
            for _ in 0..2 {
                s.pulse_shelves(origin);
            }
            if !live {
                assert_eq!(s.grocery_mask, 0);
                continue;
            }
            assert!(s.grocery_gone(GROCERY_SHELVES[0]));
            assert!(!s.grocery_gone(GROCERY_SHELVES[1]));
            assert!(s.grocery_gone(GROCERY_SHELVES[2]));
            assert!(s.solid[GROCERY_SHELVES[1]]);
            assert!(!s.solid[GROCERY_SHELVES[2]]);
            assert!(s.state_snapshot()[DEBRIS_COUNT] <= DEBRIS_CAPACITY as f32);
            let mask = s.grocery_mask;
            s.static_occupied_cells.push(GROCERY_SHELVES[0]);
            assert!(!s.reset_shelves());
            assert_eq!(s.grocery_mask, mask);
            s.static_occupied_cells.clear();
            assert!(s.reset_shelves());
            assert_eq!(s.solid, base);
            assert_eq!(s.ballistica_solid, flags);
            assert_eq!(s.state_snapshot()[DEBRIS_COUNT], 0.);
            assert!(!s.reset_shelves());
            assert_eq!(s.world_mesh_revision, rev);
        }
    }

    #[test]
    fn shop_throw_runs_through_the_actual_fixed_step_loop() {
        let mut expected = None;
        for hz in [30, 60, 120] {
            let mut s =
                AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), true).unwrap();
            for _ in 0..2 {
                let id = s.reserve_throw(2);
                assert!(s.expedition.item.confirm(id, true));
                for _ in 0..hz {
                    input(&mut s, 0, 1. / f64::from(hz));
                }
            }
            assert!(s.grocery_gone(GROCERY_SHELVES[1]));
            assert_eq!(*expected.get_or_insert(s.grocery_mask), s.grocery_mask);
            let mut restored =
                AndroidFpsSession::new_with_live(town_config(Vec2::new(12.5, 71.5)), true).unwrap();
            restored.restore_shelves(i32::from(s.grocery_mask));
            assert_eq!(s.solid, restored.solid);
        }
    }
}
