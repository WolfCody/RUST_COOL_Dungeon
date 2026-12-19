// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated live-fire lab. Only observations, never hidden player coordinates,
//! survive a decision tick. Movement and fire still use the live collision grid.
use super::*;
use crate::enemy::EnemyMode;
use crate::navigation::find_navigation_path;
use crate::trauma::Condition;

pub const COUNT: usize = 4;
pub const FIRST: u64 = 301;
pub const SPAWNS: [Vec2; COUNT] = [
    Vec2::new(12.5, 12.5),
    Vec2::new(6.5, 14.5),
    Vec2::new(20.5, 15.5),
    Vec2::new(14.5, 22.5),
];
const POSTS: [Vec2; 12] = [
    Vec2::new(11.5, 11.5),
    Vec2::new(15.5, 11.5),
    Vec2::new(7.5, 9.5),
    Vec2::new(19.5, 9.5),
    Vec2::new(5.5, 17.5),
    Vec2::new(21.5, 17.5),
    Vec2::new(10.5, 16.5),
    Vec2::new(16.5, 16.5),
    Vec2::new(10.5, 21.5),
    Vec2::new(16.5, 21.5),
    Vec2::new(4.5, 5.5),
    Vec2::new(22.5, 5.5),
];
fn diff(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new(a.x - b.x, a.y - b.y)
}
fn offset(a: Vec2, b: Vec2, k: f32) -> Vec2 {
    Vec2::new(a.x + b.x * k, a.y + b.y * k)
}
fn unit(a: Vec2) -> Vec2 {
    let d = a.length().max(0.0001);
    Vec2::new(a.x / d, a.y / d)
}
fn dot(a: Vec2, b: Vec2) -> f32 {
    a.x * b.x + a.y * b.y
}
fn side(a: Vec2) -> Vec2 {
    Vec2::new(-a.y, a.x)
}
fn clear(grid: GridCollision<'_>, a: Vec2, b: Vec2) -> bool {
    let d = diff(b, a);
    grid.projectile_obstruction_distance(
        AimRay {
            origin: Vec3::new(a.x, a.y, 1.2),
            direction: Vec3::new(d.x, d.y, 0.),
        },
        d.length(),
    )
    .is_none()
}
fn heard(grid: GridCollision<'_>, a: Vec2, n: NoiseStimulus) -> bool {
    let distance = diff(n.position, a).length();
    let reach = n.intensity * 20.;
    if distance > reach {
        return false;
    }
    let mut walls = 0;
    let mut inside = false;
    let count = (distance * 3.).ceil() as usize;
    for i in 1..count {
        let solid = !grid.can_occupy(
            offset(a, diff(n.position, a), i as f32 / count as f32),
            0.015,
        );
        if solid && !inside {
            walls += 1
        }
        inside = solid;
    }
    distance + walls as f32 * 4.5 <= reach
}
fn peek(grid: GridCollision<'_>, p: Vec2, t: Vec2) -> f32 {
    if clear(grid, p, t) {
        return 0.;
    }
    let right = side(unit(diff(t, p)));
    for lean in [-0.39, 0.39] {
        let eye = offset(p, right, lean);
        if grid.can_occupy(eye, 0.085) && clear(grid, p, eye) && clear(grid, eye, t) {
            return lean;
        }
    }
    0.
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agent {
    pub pos: Vec2,
    pub face: Vec2,
    pub lean: f32,
    pub stride: f32,
    pub flash: f32,
    pub reload: f32,
    pub plates: [f32; 2],
    pub down: f32,
    goal: Vec2,
    waypoint: Vec2,
    memory: Option<Vec2>,
    seen: f32,
    think: f32,
    route: f32,
    track: f32,
    cooldown: f32,
    burst: u8,
    mag: u8,
    duck: f32,
    radio: f32,
    seed: u32,
    patrol: usize,
}
impl Agent {
    fn new(i: usize) -> Self {
        let pos = SPAWNS[i];
        Self {
            pos,
            face: Vec2::new(0., -1.),
            lean: 0.,
            stride: 0.,
            flash: 0.,
            reload: 0.,
            plates: [19., 36.],
            down: 0.,
            goal: pos,
            waypoint: pos,
            memory: None,
            seen: 0.,
            think: i as f32 * 0.13,
            route: 0.,
            track: 0.,
            cooldown: 0.4,
            burst: 0,
            mag: 12,
            duck: 0.,
            radio: 0.,
            seed: 771 + i as u32 * 307,
            patrol: i * 3,
        }
    }
    pub fn eye(&self) -> Vec2 {
        offset(self.pos, side(self.face), self.lean)
    }
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    fn interrupted(&self) -> bool {
        self.duck > 0. || self.reload > 0.
    }
    fn receive(&mut self, raw: u16, head: bool, z: f32) -> u16 {
        self.duck = 0.32;
        self.track = 0.;
        self.burst = 0;
        if z < 0.74 {
            return raw;
        }
        let plate = &mut self.plates[usize::from(!head)];
        let stopped = (*plate).min(raw as f32 * 0.57);
        *plate -= stopped;
        raw.saturating_sub(stopped.round() as u16).max(1)
    }
    fn choose(&mut self, i: usize, g: GridCollision<'_>, posts: &[Agent; COUNT], visible: bool) {
        let Some(t) = self.memory else {
            if diff(self.goal, self.pos).length() < 0.45 {
                self.patrol = (self.patrol + 5) % POSTS.len();
                self.goal = POSTS[self.patrol];
            }
            return;
        };
        let hide = self.interrupted();
        let flanking = (i == 1 || i == 2) && self.seen > 1.;
        let mut best = f32::NEG_INFINITY;
        if visible && !hide && diff(t, self.pos).length() > 3. && self.lean.abs() > 0.15 {
            self.goal = self.pos;
            return;
        }
        for p in POSTS.into_iter().chain([t, self.pos]) {
            if !g.can_occupy(p, 0.23)
                || posts
                    .iter()
                    .enumerate()
                    .any(|(j, a)| j != i && a.down == 0. && diff(a.goal, p).length() < 0.8)
            {
                continue;
            }
            let dist = diff(t, p).length();
            let travel = diff(p, self.pos).length();
            let exposed = clear(g, p, t);
            let cover = (!exposed && peek(g, p, t) != 0.) as u8 as f32;
            let mut score = -0.67 * travel;
            if hide {
                score += if exposed { -12. } else { 3. };
            } else if !visible && !flanking {
                score -= dist * 1.6;
            } else {
                let lane = if i == 1 { t.x - 5. } else { t.x + 5. };
                score += cover * 9. + if exposed { 2. } else { 0. } - (dist - 7.).abs() * 0.56;
                if flanking {
                    score -= (p.x - lane).abs() * 0.88;
                }
            }
            if score > best {
                best = score;
                self.goal = p
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drill {
    pub team: [Agent; COUNT],
    pub patient: Condition,
    pub time: f32,
    pub cleared: bool,
    pub reports: u32,
    pub shooter: usize,
    pub fire_origin: Vec2,
    pub aim_offset: Vec2,
    last_noise: f32,
    contact: Option<(Vec2, f32)>,
}
impl Default for Drill {
    fn default() -> Self {
        Self {
            team: std::array::from_fn(Agent::new),
            patient: Condition::default(),
            time: 0.,
            cleared: false,
            reports: 0,
            shooter: 0,
            fire_origin: Vec2::default(),
            aim_offset: Vec2::default(),
            last_noise: 0.,
            contact: None,
        }
    }
}
impl FpsRuntime {
    /// Initialise the flat range before its first tick, keeping campaign
    /// controller dimensions and monster hitboxes untouched.
    pub fn start_gun_test(&mut self) -> Result<(), ControllerError> {
        self.player = PlayerController::new(
            self.player.position(),
            self.player.yaw_radians(),
            crate::controller::ControllerConfig {
                eye_height: 1.18,
                ..Default::default()
            },
        )?;
        for e in &mut self.enemies {
            e.hitbox_radius = 0.275;
            e.hitbox_half_height = 0.75;
            e.hitbox_center_height = 0.77;
        }
        self.gun_test = Some(Drill::default());
        Ok(())
    }
}
impl Drill {
    pub(super) fn plate_hit(&mut self, id: u64, amount: u16, head: bool, z: f32) -> u16 {
        self.team
            .get_mut(id.wrapping_sub(FIRST) as usize)
            .map_or(amount, |a| a.receive(amount, head, z))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick(
        &mut self,
        dt: f32,
        grid: GridCollision<'_>,
        enemies: &mut [FpsEnemyUnit],
        hero: Vec2,
        speed: f32,
        sprint: bool,
        sound: Option<NoiseStimulus>,
        frames: &mut Vec<FpsEnemyFrame>,
    ) -> Result<(), FpsRuntimeError> {
        if !self.cleared && self.patient.vitality() > 0 {
            self.time += dt;
        }
        let peers = self.team;
        let target = offset(hero, self.aim_offset, 1.);
        let radio = self
            .contact
            .filter(|&(_, t)| self.time - t < 1.35 && self.time - t > 0.37);
        if !self.cleared {
            self.patient.step(dt, sprint && speed > 1.);
        }
        let noise = sound.filter(|n| n.intensity > 0.85 || self.time >= self.last_noise);
        if noise.is_some() {
            self.last_noise = self.time + 0.37;
        }
        let mut standing = 0;
        for (i, (a, enemy)) in self.team.iter_mut().zip(enemies).enumerate() {
            a.flash = (a.flash - dt).max(0.);
            let alive = enemy.health.vitals().is_alive();
            let old = a.pos;
            let mut sees = false;
            if !alive {
                a.down = (a.down + dt * 3.5).min(1.);
                a.flash = 0.;
            } else if self.patient.vitality() > 0 {
                standing += 1;
                a.duck = (a.duck - dt).max(0.);
                a.cooldown -= dt;
                a.radio -= dt;
                if a.reload > 0. {
                    a.reload = (a.reload - dt).max(0.);
                    if a.reload == 0. {
                        a.mag = 12;
                    }
                }
                a.seen = (a.seen - dt).max(0.);
                if a.seen == 0. {
                    a.memory = None;
                }
                let delta = diff(target, a.eye());
                let dist = delta.length();
                sees = dist < 19.
                    && (dist < 2.1 || dot(unit(delta), a.face) > 0.32)
                    && clear(grid, a.eye(), target);
                if sees {
                    a.memory = Some(target);
                    a.seen = 5.4;
                    if a.radio <= 0.
                        && a.track > 0.24
                        && self.contact.map_or(true, |(_, t)| self.time - t > 1.35)
                    {
                        self.contact = Some((target, self.time));
                        a.radio = 3.;
                    }
                } else if let Some(n) = noise.filter(|n| heard(grid, a.pos, *n)) {
                    // A sound indicates a tile, not the target's exact subcell coordinates.
                    a.memory = Some(Vec2::new(
                        n.position.x.floor() + 0.5,
                        n.position.y.floor() + 0.5,
                    ));
                    a.seen = 3.8;
                    a.think = 0.;
                } else if let Some((last, _)) = radio.filter(|_| a.seen < 1.) {
                    a.memory = Some(last);
                    a.seen = 2.8;
                    a.think = 0.;
                }
                a.think -= dt;
                if a.think <= 0. {
                    a.choose(i, grid, &peers, sees);
                    a.think = 0.55 + a.dice() * 0.33;
                    a.route = 0.;
                }
                let goal = a.memory.unwrap_or(a.goal);
                let mut bearing = diff(goal, a.pos);
                if bearing.length() < 0.45 {
                    bearing = Vec2::new((self.time * 1.9).cos(), (self.time * 1.9).sin());
                }
                let angle = a.face.y.atan2(a.face.x);
                let change = bearing.y.atan2(bearing.x) - angle;
                let angle = angle + change.sin().atan2(change.cos()).clamp(-dt * 4.7, dt * 4.7);
                a.face = Vec2::new(angle.cos(), angle.sin());
                let wanted = if a.memory.is_some()
                    && !a.interrupted()
                    && dot(a.face, unit(bearing)) > 0.95
                {
                    peek(grid, a.pos, goal)
                } else {
                    0.
                };
                a.lean += (wanted - a.lean).clamp(-dt * 1.95, dt * 1.95);
                if !grid.can_occupy(a.eye(), 0.08) || !clear(grid, a.pos, a.eye()) {
                    a.lean = 0.;
                }
                let hold = !a.interrupted() && (wanted != 0. || (sees && a.burst > 0));
                if !hold && diff(a.goal, a.pos).length() > 0.21 {
                    a.route -= dt;
                    if a.route <= 0. || diff(a.waypoint, a.pos).length() < 0.08 {
                        a.route = 0.37;
                        a.waypoint = if grid.can_traverse(a.pos, a.goal, 0.23)
                            && clear(grid, a.pos, a.goal)
                        {
                            a.goal
                        } else {
                            find_navigation_path(grid, a.pos, a.goal, 0.23)
                                .ok()
                                .flatten()
                                .and_then(|p| p.first().copied())
                                .unwrap_or(a.goal)
                        };
                    }
                    let dir = unit(diff(a.waypoint, a.pos));
                    let step = dt
                        * if a.memory.is_none() {
                            0.81
                        } else if sees {
                            1.36
                        } else {
                            2.18
                        };
                    for v in [dir, side(dir), offset(Vec2::default(), side(dir), -1.)] {
                        let next = offset(a.pos, v, step);
                        if grid.can_occupy(next, 0.23)
                            && diff(next, hero).length() > 0.72
                            && peers.iter().enumerate().all(|(j, b)| {
                                j == i || b.down > 0. || diff(next, b.pos).length() > 0.65
                            })
                        {
                            a.pos = next;
                            a.stride += step * 6.;
                            break;
                        }
                    }
                }
                if a.lean != 0. && (!grid.can_occupy(a.eye(), 0.08) || !clear(grid, a.pos, a.eye()))
                {
                    a.lean = 0.;
                }
                let eye = a.eye();
                let line = diff(target, eye);
                let facing = unit(line);
                let lane_free = peers.iter().enumerate().all(|(j, b)| {
                    let v = diff(b.eye(), eye);
                    let d = dot(v, facing);
                    j == i
                        || b.down > 0.
                        || d < 0.
                        || d > line.length()
                        || dot(v, side(facing)).abs() > 0.43
                });
                if sees
                    && lane_free
                    && !a.interrupted()
                    && dot(facing, a.face) > 0.987
                    && clear(grid, eye, target)
                {
                    a.track += dt;
                    if a.cooldown <= 0. && a.track > 0.36 + 0.018 * dist {
                        if a.burst == 0 {
                            a.burst = if dist > 10. { 2 } else { 3 };
                        }
                        a.flash = 0.084;
                        self.reports = self.reports.wrapping_add(1);
                        self.shooter = i;
                        self.fire_origin = eye;
                        let moving = diff(old, a.pos).length() / dt.max(0.001);
                        let cone = 0.31 + 0.038 * dist + speed * 0.065 + moving * 0.085;
                        let x = (a.dice() * 2. - 1.) * cone;
                        let z = 1.06 + (a.dice() * 2. - 1.) * (0.6 + cone * 0.54);
                        if x.abs() < 0.33
                            && (0.04..1.72).contains(&z)
                            && !(z > 1.45 && x.abs() > 0.17)
                        {
                            let part = if z > 1.45 {
                                0
                            } else if z < 0.72 {
                                5 + usize::from(x > 0.)
                            } else if x.abs() > 0.22 {
                                3 + usize::from(x > 0.)
                            } else if z < 1. {
                                2
                            } else {
                                1
                            };
                            self.patient.wound(part, 16. + a.dice() * 8., enemy.id());
                        }
                        a.burst -= 1;
                        a.mag -= 1;
                        a.cooldown = if a.burst > 0 {
                            0.119
                        } else {
                            0.72 + a.dice() * 0.52
                        };
                        if a.mag == 0 {
                            a.reload = 2.45;
                            a.burst = 0;
                            a.think = 0.;
                        }
                    }
                } else {
                    a.track = 0.;
                    a.burst = 0;
                }
                enemy
                    .brain
                    .sync_campaign_position(a.eye())
                    .map_err(FpsRuntimeError::Enemy)?;
            }
            let mode = if !alive {
                EnemyMode::Dead
            } else if a.interrupted() {
                EnemyMode::Recovering
            } else if sees {
                EnemyMode::WindingUp
            } else if a.memory.is_some() {
                EnemyMode::Investigating
            } else {
                EnemyMode::Idle
            };
            frames.push(FpsEnemyFrame {
                enemy_id: enemy.id(),
                health: enemy.health.vitals().hp(),
                alive,
                visible: alive && clear(grid, target, a.eye()),
                scanned: false,
                brain: EnemyFrame {
                    mode,
                    position: a.eye(),
                    velocity: Vec2::new(
                        (a.pos.x - old.x) / dt.max(0.001),
                        (a.pos.y - old.y) / dt.max(0.001),
                    ),
                    facing: a.face,
                    attack_windup_started: false,
                    attack: None,
                    target_position: a.memory,
                },
            });
        }
        self.cleared = standing == 0 && self.patient.vitality() > 0;
        if self.cleared {
            self.patient.cancel();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_dampen_steps_but_not_a_nearby_report() {
        let mut solid = [false; 64];
        solid[3 * 8 + 4] = true;
        let grid = GridCollision::new(8, 8, &solid).unwrap();
        let ear = Vec2::new(2.5, 3.5);
        let mut sound = NoiseStimulus {
            source_id: 42,
            position: Vec2::new(6.5, 3.5),
            intensity: 0.32,
        };
        assert!(!clear(grid, ear, sound.position));
        assert!(!heard(grid, ear, sound));
        sound.intensity = 1.;
        assert!(heard(grid, ear, sound));
        assert_eq!(peek(grid, ear, sound.position), 0.);
        assert_eq!(peek(grid, ear, Vec2::new(2.5, 6.5)), 0.);
    }
    #[test]
    fn depleted_plate_exposes_body_and_preserves_helmet() {
        let mut drill = Drill::default();
        let protected = drill.plate_hit(FIRST, 25, false, 1.09);
        for _ in 0..5 {
            drill.plate_hit(FIRST, 25, false, 1.09);
        }
        assert!(drill.plate_hit(FIRST, 25, false, 1.09) > protected);
        assert_eq!(drill.team[0].plates[0], 19.);
        assert_eq!(drill.team[1].plates[1], 36.);
    }
}
