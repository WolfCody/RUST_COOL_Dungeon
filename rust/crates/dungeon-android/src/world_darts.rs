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
const RETAINED: usize = 12;
pub(super) const SCENE_DART_VERTICES: usize = 48;

#[derive(Clone, Copy)]
struct Flight {
    tip: Vec3,
    velocity: Vec3,
    ticks: u16,
}

type DartVisual = (Vec3, Vec3, f32);

#[derive(Default)]
pub(super) struct Darts {
    board: Option<Vec3>,
    equipped: bool,
    action: u16,
    flight: Option<Flight>,
    stuck: [Option<DartVisual>; RETAINED],
    next_stuck: usize,
    streak: u8,
    reward: u8,
    result: bool,
}

impl Darts {
    pub(super) fn equipped(&self) -> bool {
        self.equipped
    }

    pub(super) fn pose(&self) -> Option<f32> {
        self.equipped.then(|| {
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
            | i32::from(self.board.is_some()) << 12
            | i32::from(self.visuals().next().is_some()) << 13
    }

    pub(super) fn visuals(&self) -> impl Iterator<Item = DartVisual> + '_ {
        self.flight
            .and_then(|p| {
                p.velocity
                    .normalized()
                    .ok()
                    .map(|dir| (p.tip, dir, f32::from(p.ticks) * 0.25))
            })
            .into_iter()
            .chain(self.stuck.iter().flatten().copied())
    }

    pub(super) fn append_scene_geometry(
        &self,
        buffer: &mut Vec<f32>,
    ) -> Result<(), dungeon_render::world_mesh::WorldMeshError> {
        for (tip, dir, roll) in self.visuals() {
            if buffer.is_empty() {
                buffer.resize(12, 0.0);
                buffer[5] = 1.0; // no grenade mesh or pulse-light on a darts-only packet
            }
            if buffer.len() + SCENE_DART_VERTICES * 12 > (1 + 4608) * 12 {
                break;
            }
            dungeon_render::world_mesh::throwable::tavern_dart(
                buffer,
                [tip.x, tip.y, tip.z],
                [dir.x, dir.y, dir.z],
                roll,
            )?;
        }
        Ok(())
    }

    fn stick(&mut self, tip: Vec3, direction: Vec3, roll: f32) {
        self.stuck[self.next_stuck] = Some((tip, direction, roll));
        self.next_stuck = (self.next_stuck + 1) % RETAINED;
    }

    fn stow(&mut self) {
        self.equipped = false;
        self.action = 0;
    }

    fn clear_room(&mut self) {
        let reward = self.reward;
        let result = self.result;
        *self = Self {
            reward,
            result,
            ..Self::default()
        };
    }

    fn tick(
        &mut self,
        aim: AimRay,
        dt: f32,
        mut trace: impl FnMut(AimRay, f32) -> Option<(f32, bool)>,
    ) {
        let Some(board) = self.board else {
            return;
        };
        if self.action > 0 {
            if self.action == WINDUP {
                // The actual release samples current camera aim, not the windup frame.
                let distance = board.y - aim.origin.y;
                if (1.45..=4.25).contains(&distance) && (aim.origin.x - BOARD_X).abs() <= 2.25 {
                    let direction = aim.direction;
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
            .filter(|(at, _, _)| world_contact.map_or(true, |(world, _)| *at <= world + 1e-4))
        {
            self.stick(tip, direction, f32::from(dart.ticks) * 0.25);
            self.result(error <= BULL);
        } else if let Some((at, wall)) = world_contact {
            if wall {
                self.stick(
                    point(from, direction, at),
                    direction,
                    f32::from(dart.ticks) * 0.25,
                );
            }
            self.result(false);
        } else if dart.ticks >= MAX_FLIGHT {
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
            self.darts.stow();
            return self.darts.status();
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
                self.darts.equipped = true;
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
        // The interior is x17–21, from the north entrance at y12 to
        // either serialized south wall. The doorway itself counts as outside.
        if !(17.0..22.0).contains(&pos.x)
            || !(12.0..board.y + 0.081).contains(&pos.y)
            || !self.live
            || self.depth != 0
            || self.branch != 0
            || self.surface_vehicle.is_some()
        {
            self.darts.clear_room();
            return;
        }
        if !self.runtime.player_health().vitals().is_alive() || self.runtime.incapacitated() {
            self.darts.stow();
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
                .map(|at| {
                    // Use the terrain immediately beyond contact to distinguish
                    // an actual masonry face from a floor, door, shelf or prop.
                    let behind = point(ray.origin, ray.direction, at + 0.012);
                    let before = point(ray.origin, ray.direction, (at - 0.012).max(0.0));
                    let wall = at > 0.0
                        && (behind.x.floor() != before.x.floor()
                            || behind.y.floor() != before.y.floor())
                        && behind.x >= 0.0
                        && behind.x < self.width as f32
                        && behind.y >= 0.0
                        && behind.y < self.height as f32
                        && matches!(
                            self.tile_types[behind.y as usize * self.width + behind.x as usize],
                            4 | 12
                        );
                    (at, wall)
                })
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
                assert!(darts.stuck.iter().any(Option::is_some));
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
        assert_eq!(session.dart_command(2, wall) & 1, 1);
        session
            .runtime
            .sync_campaign_snapshot(Vec2::new(18.5, 14.5), 100, true, &[])
            .unwrap();
        let look = |session: &mut AndroidFpsSession, dx, dy| {
            session
                .step_with_defense(
                    1.0 / 120.0,
                    FrameControls {
                        move_forward: 0.0,
                        move_right: 0.0,
                        look_x: dx,
                        look_y: dy,
                        sprint: false,
                        trigger_held: false,
                    },
                    false,
                    false,
                    0,
                    FpsHitModifiers {
                        player_defense_skill: 5,
                        player_defense_roll_multiplier: 1.0,
                        enemy_attack_roll_multipliers: &[],
                    },
                )
                .unwrap();
        };
        for _ in 0..4 {
            look(&mut session, 0.0, -28.875);
        }
        assert_eq!(session.dart_command(1, 0) & 1, 1);
        for _ in 0..25 {
            look(&mut session, 0.0, 0.0);
        }
        assert!(session.darts.flight.is_some());
        assert_ne!(session.dart_command(0, 0) & (1 << 13), 0);
        let mut packet = Vec::new();
        session.darts.append_scene_geometry(&mut packet).unwrap();
        assert_eq!(packet[5], 1.0);
        assert_eq!(packet.len(), (1 + SCENE_DART_VERTICES) * 12);
        assert!(packet.iter().all(|v| v.is_finite()));
        for _ in 0..90 {
            look(&mut session, 0.0, 0.0);
        }
        assert!(session.darts.flight.is_none());
        assert_eq!((session.dart_command(0, 0) >> 4) & 127, 1);
        assert_eq!((session.dart_command(0, 0) >> 4) & 127, 0);
        let board_dart = session.darts.visuals().next().unwrap().0;
        assert!((board_dart.y - 16.919).abs() < 1e-5);

        // Same legal stand, aim just next to the board into the real plaster.
        for _ in 0..3 {
            look(&mut session, 20.0, 0.0);
        }
        assert_eq!(session.dart_command(1, 0) & 1, 1);
        for _ in 0..110 {
            look(&mut session, 0.0, 0.0);
        }
        assert_eq!((session.dart_command(0, 0) >> 4) & 127, 0);
        let wall_dart = session.darts.visuals().nth(1).unwrap().0;
        assert!((wall_dart.y - 17.0).abs() < 1e-5);

        assert_eq!(session.dart_command(-1, 0) & 1, 0);
        assert_ne!(session.dart_command(0, 0) & (1 << 13), 0);
        packet.clear();
        session.darts.append_scene_geometry(&mut packet).unwrap();
        assert_eq!(packet.len(), (1 + 2 * SCENE_DART_VERTICES) * 12);

        session
            .runtime
            .sync_campaign_snapshot(Vec2::new(18.5, 16.5), 100, true, &[])
            .unwrap();
        for _ in 0..3 {
            look(&mut session, -20.0, 0.0);
        }
        assert_eq!(session.dart_command(2, wall) & 1, 1);
        assert_eq!(session.darts.visuals().count(), 2);
        session
            .runtime
            .sync_campaign_snapshot(Vec2::new(18.5, 10.5), 100, true, &[])
            .unwrap();
        super::super::tests::input(&mut session, 0, 1.0 / 120.0);
        assert_eq!(session.dart_command(0, 0) & 1, 0);
        assert!(session.darts.visuals().next().is_none());
    }

    #[test]
    fn retained_darts_have_fixed_capacity_and_evict_oldest() {
        let (mut darts, _) = fixture(16.);
        for i in 0..RETAINED + 3 {
            darts.stick(Vec3::new(i as f32, 16.0, 1.0), Vec3::new(0., 1., 0.), 0.);
        }
        assert_eq!(darts.visuals().count(), RETAINED);
        assert!(darts.visuals().all(|(tip, _, _)| tip.x >= 3.0));
    }

    #[test]
    fn earlier_obstacle_and_unsafe_distance_never_pay_gold() {
        let (mut darts, mut aim) = fixture(17.);
        darts.action = 1;
        darts.streak = 3;
        for _ in 0..110 {
            darts.tick(aim, DT, |_, _| Some((0., false)));
        }
        assert_eq!(darts.streak, 0);
        assert_eq!(darts.reward, 0);
        assert!(darts.stuck.iter().all(Option::is_none));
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
        assert!(darts.stuck.iter().all(Option::is_none));
    }
}
