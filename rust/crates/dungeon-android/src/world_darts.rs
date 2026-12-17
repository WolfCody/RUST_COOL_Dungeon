//! Session-owned in-world tavern darts. Java owns only the campaign gold balance.
use super::*;

const BOARD_X: f32 = 18.5;
const RADIUS: f32 = 0.35;
const BULL: f32 = 0.025;
const SPEED: f32 = 13.0;
const GRAVITY: f32 = 4.8;
const WINDUP: u16 = 22;
const RECOVERY: u16 = 75;
const MAX_FLIGHT: u16 = 90;

#[derive(Clone, Copy)]
struct Flight {
    tip: Vec3,
    velocity: Vec3,
    ticks: u16,
}

#[derive(Default)]
pub(super) struct Darts {
    board: Option<Vec3>,
    action: u16,
    flight: Option<Flight>,
    stuck: Option<(Vec3, Vec3, f32)>,
    streak: u8,
    reward: u8,
    result: bool,
}

impl Darts {
    pub(super) fn equipped(&self) -> bool {
        self.board.is_some()
    }

    pub(super) fn pose(&self) -> Option<f32> {
        self.board.map(|_| {
            if self.action == 0 {
                -1.0
            } else {
                f32::from(self.action - 1) / 120.0
            }
        })
    }

    fn result(&mut self, bull: bool) {
        if bull && self.streak < 7 {
            self.reward += 1 << self.streak;
            self.streak += 1;
        } else if !bull {
            self.streak = 0;
        }
        self.result = true;
        self.flight = None;
    }

    fn status(&mut self) -> i32 {
        let pending = std::mem::take(&mut self.reward);
        let result = std::mem::take(&mut self.result);
        i32::from(self.equipped())
            | i32::from(self.streak) << 1
            | i32::from(pending) << 4
            | i32::from(result) << 11
    }

    pub(super) fn visual(&self) -> Option<(Vec3, Vec3, f32)> {
        self.flight
            .and_then(|p| {
                p.velocity
                    .normalized()
                    .ok()
                    .map(|dir| (p.tip, dir, f32::from(p.ticks) * 0.25))
            })
            .or(self.stuck)
    }

    fn tick(&mut self, aim: AimRay, dt: f32, mut trace: impl FnMut(AimRay, f32) -> Option<f32>) {
        let Some(board) = self.board else {
            return;
        };
        if self.action > 0 {
            if self.action == WINDUP {
                // The actual release samples current camera aim, not the windup frame.
                let distance = board.y - aim.origin.y;
                if (1.45..=4.25).contains(&distance)
                    && (aim.origin.x - BOARD_X).abs() <= 2.25
                    && aim.direction.y > 0.1
                {
                    let direction = aim.direction;
                    self.stuck = None;
                    self.flight = Some(Flight {
                        tip: aim.origin,
                        velocity: point(Vec3::default(), direction, SPEED),
                        ticks: 0,
                    });
                } else {
                    self.result(false);
                }
            }
            self.action = if self.action >= RECOVERY {
                0
            } else {
                self.action + 1
            };
        }
        let Some(mut dart) = self.flight else {
            return;
        };
        let from = dart.tip;
        let mut to = point(from, dart.velocity, dt);
        to.z -= 0.5 * GRAVITY * dt * dt;
        let delta = Vec3::new(to.x - from.x, to.y - from.y, to.z - from.z);
        let Ok(direction) = delta.normalized() else {
            self.result(false);
            return;
        };
        let distance = delta.length();
        let board_contact = if from.y < board.y && to.y >= board.y {
            let t = (board.y - from.y) / delta.y;
            let tip = point(from, delta, t);
            let error = (tip.x - board.x).hypot(tip.z - board.z);
            (error <= RADIUS).then_some((t * distance, tip, error))
        } else {
            None
        };
        let world_contact = trace(
            AimRay {
                origin: from,
                direction,
            },
            distance,
        );
        if let Some((_, tip, error)) = board_contact
            .filter(|(at, _, _)| world_contact.map_or(true, |world| *at <= world + 1e-4))
        {
            self.stuck = Some((tip, direction, f32::from(dart.ticks) * 0.25));
            self.result(error <= BULL);
        } else if world_contact.is_some() || dart.ticks >= MAX_FLIGHT {
            self.result(false);
        } else {
            dart.tip = to;
            dart.velocity.z -= GRAVITY * dt;
            dart.ticks += 1;
            self.flight = Some(dart);
        }
    }
}

fn point(from: Vec3, dir: Vec3, t: f32) -> Vec3 {
    Vec3::new(from.x + dir.x * t, from.y + dir.y * t, from.z + dir.z * t)
}

impl AndroidFpsSession {
    fn dart_access(&self) -> bool {
        self.live
            && self.depth == 0
            && self.branch == 0
            && self.surface_vehicle.is_none()
            && surface_town::surface_car_row(self.width, self.height).is_some()
            && self.runtime.player_health().vitals().is_alive()
            && !self.runtime.incapacitated()
    }

    fn dart_command(&mut self, command: i32, cell: i32) -> i32 {
        if command == -1 {
            self.darts = Darts::default();
            return 0;
        }
        if command != 0 && !self.dart_access() {
            return 0;
        }
        if command == 2
            && !self.darts.equipped()
            && !self.runtime.hands_busy()
            && !self.throw_busy()
            && !self.runtime.weapon().is_reloading()
            && crate::tavern::at_board(
                self.width as i32,
                self.height as i32,
                (self.runtime.player_controller().position().y.floor() as i32) * self.width as i32
                    + self.runtime.player_controller().position().x.floor() as i32,
                cell,
            )
            && self.facing_cell() == cell
            && self.solid.get(cell as usize) == Some(&true)
        {
            let y = (cell as usize / self.width) as f32;
            if let Some(floor) = self.height_field.floor_at(BOARD_X, y - 0.5) {
                self.darts.board = Some(Vec3::new(BOARD_X, y - 0.081, floor.height + 1.65));
                self.gpu_weapon_key = None;
            }
        }
        if command == 1
            && self.darts.equipped()
            && self.darts.action == 0
            && self.darts.flight.is_none()
            && self.darts.streak < 7
        {
            self.darts.action = 1;
        }
        self.darts.status()
    }

    pub(super) fn advance_darts(&mut self, dt: f32) {
        let Some(board) = self.darts.board else {
            return;
        };
        let player = self.runtime.player_controller();
        let pos = player.position();
        if !self.dart_access()
            || (pos.x - BOARD_X).abs() > 2.55
            || pos.y < board.y - 4.5
            || pos.y > board.y
        {
            let receipt = self.darts.status();
            self.darts = Darts {
                reward: ((receipt >> 4) & 127) as u8,
                result: (receipt & 2048) != 0,
                ..Darts::default()
            };
            return;
        }
        if let Ok(aim) = player.aim_ray() {
            self.darts.tick(aim, dt, |ray, distance| {
                world_surface_distance_with_fractures(
                    &self.height_field,
                    self.width,
                    self.height,
                    &self.solid,
                    &self.tile_types,
                    ray,
                    distance,
                    Some(&FractureRayContext {
                        panels: &self.world_mesh.door_panels,
                        progress: &self.door_progress,
                        damaged: &self.fractured_doors,
                    }),
                )
                .unwrap_or(Some(0.0))
            });
        }
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeWorldDarts(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    command: jint,
    cell: jint,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |session| session.dart_command(command, cell))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    fn fixture(row: f32) -> (Darts, AimRay) {
        let target_y = row - 0.081;
        let distance = 2.6;
        let aim = AimRay::from_angles(
            Vec3::new(BOARD_X, target_y - distance, 1.65),
            0.0,
            (0.5 * GRAVITY * distance / (SPEED * SPEED)).atan(),
        )
        .unwrap();
        (
            Darts {
                board: Some(Vec3::new(BOARD_X, target_y, 1.65)),
                ..Default::default()
            },
            aim,
        )
    }

    #[test]
    fn active_camera_throw_hits_either_tavern_and_pays_once() {
        for row in [16., 17.] {
            let (mut darts, aim) = fixture(row);
            for i in 0..7 {
                darts.action = 1;
                for _ in 0..WINDUP - 1 {
                    darts.tick(aim, DT, |_, _| None);
                }
                assert!(darts.flight.is_none());
                for _ in 0..105 {
                    darts.tick(aim, DT, |_, _| None);
                }
                let receipt = darts.status();
                assert_eq!((receipt >> 4) & 127, 1 << i);
                assert_eq!((receipt >> 1) & 7, i + 1);
                assert_eq!((darts.status() >> 4) & 127, 0);
                assert!(darts.stuck.is_some());
            }
        }
    }

    #[test]
    fn real_expanded_town_board_arms_and_uses_fixed_step() {
        let mut config = super::super::tests::town_config(Vec2::new(18.5, 16.5));
        config.player_yaw = 0.0;
        let mut session = AndroidFpsSession::new(config).unwrap();
        session.live = true;
        let wall = 17 * session.width as i32 + 18;
        assert_eq!(session.dart_command(2, wall + 1), 0);
        assert_eq!(session.dart_command(2, wall), 1);
        session
            .runtime
            .sync_campaign_snapshot(Vec2::new(18.5, 14.5), 100, true, &[])
            .unwrap();
        assert_eq!(session.dart_command(1, 0), 1);
        for _ in 0..25 {
            super::super::tests::input(&mut session, 0, 1.0 / 120.0);
        }
        assert!(session.darts.visual().is_some());
        session
            .runtime
            .sync_campaign_snapshot(Vec2::new(18.5, 10.5), 100, true, &[])
            .unwrap();
        super::super::tests::input(&mut session, 0, 1.0 / 120.0);
        assert_eq!(session.dart_command(0, 0) & 1, 0);
        assert!(session.darts.visual().is_none());
    }

    #[test]
    fn earlier_obstacle_and_unsafe_distance_never_pay_gold() {
        let (mut darts, mut aim) = fixture(17.);
        darts.action = 1;
        darts.streak = 3;
        for _ in 0..110 {
            darts.tick(aim, DT, |_, _| Some(0.));
        }
        assert_eq!(darts.streak, 0);
        assert_eq!(darts.reward, 0);
        assert!(darts.stuck.is_none());
        aim.origin.y += 2.0;
        darts.action = 1;
        for _ in 0..110 {
            darts.tick(aim, DT, |_, _| None);
        }
        assert!(darts.flight.is_none());
        assert_eq!(darts.reward, 0);
    }

    #[test]
    fn release_uses_latest_camera_aim_instead_of_windup_direction() {
        let (mut darts, aim) = fixture(16.);
        darts.action = 1;
        for _ in 0..WINDUP - 1 {
            darts.tick(aim, DT, |_, _| None);
        }
        let aim = AimRay::from_angles(aim.origin, 0.19, 0.0).unwrap();
        for _ in 0..110 {
            darts.tick(aim, DT, |_, _| None);
        }
        assert_eq!(darts.reward, 0);
        assert!(darts.stuck.is_none());
    }
}
