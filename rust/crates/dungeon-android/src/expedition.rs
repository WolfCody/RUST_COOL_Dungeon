//! Campaign-specific, session-local effects. No level generation or save I/O.
use super::*;
use dungeon_core::lift_lab::CampaignRide;
use dungeon_render::world_mesh::throwable;
use dungeon_render::world_mesh::transit;

#[derive(Default)]
pub(super) struct Expedition {
    lift: Option<CampaignRide>,
    item: dungeon_fps::throwable::Throwable,
    sound: bool,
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
        if let Some(t) = pose.pulse {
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
        let player = self.runtime.player_controller();
        if self.ride.is_some()
            || self.expedition.lift.is_some()
            || self.surface_vehicle.is_some()
            || player.falling_into_chasm()
            || !self.runtime.player_health().vitals().is_alive()
            || throwable::model().is_empty()
        {
            return 0;
        }
        player
            .aim_ray()
            .map_or(0, |aim| self.expedition.item.reserve(count, aim))
    }

    pub(super) fn advance_throw(&mut self) -> Result<(), String> {
        if !self.expedition.item.busy() {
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
        let Some(origin) = self.expedition.item.tick(trace) else {
            return Ok(());
        };
        self.expedition.sound = true;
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
        self.pulse_shelves(origin);
        Ok(())
    }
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
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeConfirmThrow(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    token: jint,
    consumed: jboolean,
) -> jboolean {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle)
        .is_ok_and(|s| s.expedition.item.confirm(token, consumed != 0)) as jboolean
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
        i32::from(s.expedition.item.busy()) | (i32::from(mem::take(&mut s.expedition.sound)) << 1)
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
            .is_ok_and(|s| s.live && s.runtime.player_health().vitals().is_alive())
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
