//! Campaign-specific, session-local effects. No level generation or save I/O.
use super::*;
use dungeon_core::lift_lab::CampaignRide;
use dungeon_render::world_mesh::transit;

#[derive(Default)]
pub(super) struct Expedition {
    lift: Option<CampaignRide>,
    vertices: Vec<f32>,
}

impl AndroidFpsSession {
    fn lift_command(&mut self, cmd: i32, cell: i32, dt: f32) -> i32 {
        if !self.live || self.branch != 0 || !self.runtime.player_health().vitals().is_alive() {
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
