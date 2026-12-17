// SPDX-License-Identifier: GPL-3.0-or-later
//! Final duel in the unobstructed 32 × 30 Red Moon court.
//! All clocks run on the simulation tick. No wall clock, campaign RNG or heap use.
//! Pose IDs are also consumed by the world-space wolf rig and the warning HUD.
use crate::controller::Vec2;
use crate::{
    hitscan::{resolve_hitscan, CylinderHitbox},
    AimRay,
};
use std::f32::consts::FRAC_PI_2;

pub const MAX_HP: i32 = 10_000;
const SAVE_TAG: i32 = 0x524d_0001;
const TALK: i32 = 1;
const RUN: i32 = 2;
const LEFT: i32 = 3;
const RIGHT: i32 = 4;
const GUARD: i32 = 5;
const DODGE_LEFT: i32 = 6;
const DODGE_RIGHT: i32 = 7;
const HOWL: i32 = 14;
const STAGGER: i32 = 15;
const RECOVER: i32 = 16;
const DEATH: i32 = 17;
const WIND_SLASH: i32 = 8;
const WIND_SLAM: i32 = 10;
const WIND_THRUST: i32 = 12;
const WIND_SPIN: i32 = 18;

// Each attack uses consecutive IDs for anticipation and follow-through.
#[derive(Clone, Copy)]
struct Strike {
    wind: i32,
    warning: f32,
    duration: f32,
    contact: f32,
    reach: f32,
    min_dot: f32,
    damage: u16,
}

const MOVES: [Strike; 4] = [
    Strike {
        wind: WIND_SLASH,
        warning: 0.52,
        duration: 0.50,
        contact: 0.36,
        reach: 2.12,
        min_dot: 0.22,
        damage: 13,
    },
    Strike {
        wind: WIND_SLAM,
        warning: 0.82,
        duration: 0.64,
        contact: 0.45,
        reach: 2.4,
        min_dot: 0.71,
        damage: 25,
    },
    Strike {
        wind: WIND_THRUST,
        warning: 0.71,
        duration: 0.50,
        contact: 0.78,
        reach: 2.1,
        min_dot: 0.8,
        damage: 19,
    },
    Strike {
        wind: WIND_SPIN,
        warning: 0.73,
        duration: 0.76,
        contact: 0.50,
        reach: 2.45,
        min_dot: -1.0,
        damage: 17,
    },
];

fn strike(action: i32) -> Option<Strike> {
    MOVES
        .iter()
        .copied()
        .find(|s| action == s.wind || action == s.wind + 1)
}

fn direction(from: Vec2, to: Vec2) -> Vec2 {
    Vec2::new(to.x - from.x, to.y - from.y)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RedMoonBoss {
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: i32,
    pub action: i32,
    elapsed: f32,
    duration: f32,
    time: f32,
    player: Vec2,
    velocity: Vec2,
    phase: i32,
    line: i32,
    route: i32,
    delay: f32,
    regen: f32,
    pressure: f32,
    flash: f32,
    defense_cd: f32,
    last_move: i32,
    combo: i32,
    orbit: f32,
    decisions: u32,
    speech: f32,
    counters: f32,
    evade_cd: f32,
}

impl Default for RedMoonBoss {
    fn default() -> Self {
        Self::new()
    }
}

impl RedMoonBoss {
    pub fn new() -> Self {
        Self {
            pos: Vec2::new(15.5, 17.5),
            yaw: -FRAC_PI_2,
            hp: MAX_HP,
            action: TALK,
            elapsed: 0.,
            duration: 1.8,
            time: 0.,
            player: Vec2::new(15.5, 10.5),
            velocity: Vec2::default(),
            phase: 1,
            line: 1,
            route: 0,
            delay: 0.,
            regen: 0.,
            pressure: 0.,
            flash: 0.,
            defense_cd: 0.,
            last_move: 0,
            combo: 0,
            orbit: 0.,
            decisions: 0,
            speech: 0.,
            counters: 0.,
            evade_cd: 0.,
        }
    }

    pub fn time(&self) -> f32 {
        self.time
    }
    pub fn phase(&self) -> i32 {
        self.phase
    }
    pub fn dialogue(&self) -> i32 {
        self.line
    }
    pub fn progress(&self) -> f32 {
        (self.elapsed / self.duration).min(1.)
    }
    pub fn defeated(&self) -> bool {
        self.hp == 0 && self.elapsed >= self.duration
    }
    pub fn visible(&self) -> bool {
        !self.defeated()
    }

    pub fn glow(&self) -> f32 {
        let warning = match self.attack_lead() {
            Some(t) => (1. - t).clamp(0.1, 1.),
            None if self.action == HOWL => 1.,
            _ => 0.,
        };
        warning.max(self.flash)
    }

    /// Time to the next actual contact, including blade travel after the tell.
    pub fn attack_lead(&self) -> Option<f32> {
        let s = strike(self.action)?;
        let contact = s.duration * s.contact;
        if self.action == s.wind {
            Some(self.duration - self.elapsed + contact)
        } else {
            (self.elapsed < contact).then_some(contact - self.elapsed)
        }
    }

    fn start(&mut self, action: i32, duration: f32) {
        self.action = action;
        self.duration = duration;
        self.elapsed = 0.;
    }

    fn engage(&mut self) {
        self.line = 0;
        self.speech = 0.;
        self.start(HOWL, 1.15);
    }

    /// Choice 1 asks for the wolf's story on the second page. Choice 2 challenges him.
    pub fn choose(&mut self, choice: i32) {
        if !matches!(choice, 1 | 2) {
            return;
        }
        match self.line {
            1 => {
                self.route = choice;
                self.line = choice + 1;
            }
            2 | 3 if choice == 1 => {
                self.line = 4;
                self.speech = 5.;
            }
            2..=4 => self.engage(),
            _ => {}
        }
    }

    /// Scale the existing weapon receipts to the duel's 10k HP pool. Heavy blows
    /// break a guard; rapid weak shots invite defense but cannot stunlock him.
    pub fn hit(&mut self, damage: u16) -> u16 {
        if self.hp == 0 || damage == 0 {
            return 0;
        }
        if self.action == TALK {
            self.engage();
        }
        let mut dealt = i32::from(damage) * 8;
        match self.action {
            GUARD if damage >= 50 => self.start(STAGGER, 1.2),
            GUARD => dealt = (dealt / 5).max(1),
            DODGE_LEFT | DODGE_RIGHT if (0.10..0.75).contains(&self.progress()) => dealt /= 4,
            STAGGER => dealt += dealt / 2,
            _ => {}
        }
        self.pressure = (self.pressure + 1.).min(5.);
        self.delay = 3.5;
        self.flash = 1.;
        let lost = self.hp.min(dealt);
        self.hp -= lost;
        if self.hp == 0 {
            self.start(DEATH, 2.2);
            self.line = match self.route {
                1 => 7,
                2 => 8,
                _ => 9,
            };
            self.speech = 7.;
        }
        lost as u16
    }

    pub fn parried(&mut self) {
        if self.hp > 0 && strike(self.action).is_some() {
            self.counters = (self.counters + 1.).min(3.);
            self.combo = 0;
            self.start(STAGGER, 1.55);
        }
    }

    fn track(&mut self, player: Vec2, dt: f32) {
        let delta = direction(self.player, player);
        let blend = (dt * 8.).min(1.);
        self.velocity.x += ((delta.x / dt).clamp(-6., 6.) - self.velocity.x) * blend;
        self.velocity.y += ((delta.y / dt).clamp(-6., 6.) - self.velocity.y) * blend;
        self.player = player;
        let to = direction(self.pos, player);
        let lateral = (self.velocity.y * to.x - self.velocity.x * to.y) / to.length().max(0.1);
        self.orbit += (lateral - self.orbit) * (dt * 2.).min(1.);
        // Commit the last part of the windup. A late dodge can beat prediction.
        let lead = match strike(self.action) {
            Some(s) if self.action == s.wind && self.progress() < 0.55 => {
                if s.wind == WIND_THRUST {
                    0.30
                } else {
                    0.11
                }
            }
            Some(_) => return,
            None if self.action == STAGGER => return,
            None => 0.,
        };
        let aim = Vec2::new(to.x + self.velocity.x * lead, to.y + self.velocity.y * lead);
        if aim.length() > 0.01 {
            self.yaw = aim.y.atan2(aim.x);
        }
    }

    fn step(&mut self, forward: f32, side: f32, dt: f32) {
        let (s, c) = self.yaw.sin_cos();
        let mut next = Vec2::new(
            self.pos.x + (forward * c - side * s) * dt,
            self.pos.y + (forward * s + side * c) * dt,
        );
        let away = direction(self.player, next);
        let d = away.length();
        if d < 0.77 {
            let scale = 0.77 / d.max(0.001);
            next = Vec2::new(
                self.player.x + away.x * scale,
                self.player.y + away.y * scale,
            );
        }
        self.pos = Vec2::new(next.x.clamp(1.5, 30.5), next.y.clamp(1.5, 28.5));
    }

    fn decide(&mut self) {
        self.decisions = self.decisions.wrapping_add(1);
        let delta = direction(self.pos, self.player);
        let distance = delta.length();
        let forward = (self.velocity.x * delta.x + self.velocity.y * delta.y) / distance.max(0.01);
        let left = if self.orbit.abs() > 0.8 {
            self.orbit > 0.
        } else {
            self.decisions & 1 == 0
        };
        if self.defense_cd <= 0. && self.pressure >= 1.55 {
            self.defense_cd = 4.5 - self.phase as f32 * 0.5;
            self.pressure = 0.;
            if distance > 2.6 {
                self.start(if left { DODGE_LEFT } else { DODGE_RIGHT }, 0.39);
            } else {
                self.start(GUARD, 0.66);
            }
            return;
        }
        if distance > 5.8 || (self.last_move == WIND_THRUST && distance > 3.4) {
            self.start(RUN, 0.42);
            return;
        }
        if self.combo == 0 && distance < 2.7 && self.decisions % 4 == 0 {
            self.start(if left { LEFT } else { RIGHT }, 0.43);
            return;
        }
        // Score all four attacks against recent player behavior. Spacing,
        // retreat, circle-strafing and repeated parries change the preferred move.
        let scores = [
            if distance < 2.15 { 3. } else { 0. },
            2.7 + 1.8 * self.counters - self.orbit.abs(),
            if distance > 2.25 { 12. } else { forward * 1.7 },
            1. + self.orbit.abs() * 1.6,
        ];
        let mut best = f32::NEG_INFINITY;
        let mut selected = MOVES[0];
        for (index, attack) in MOVES.iter().enumerate() {
            let variety = ((self.decisions.wrapping_add(index as u32)) % 4) as f32 * 0.38;
            let repeat = if attack.wind == self.last_move {
                3.
            } else {
                0.
            };
            let score = scores[index] + variety - repeat;
            if score > best {
                selected = *attack;
                best = score;
            }
        }
        self.last_move = selected.wind;
        let delay = if selected.wind == WIND_SLAM {
            self.counters * 0.10
        } else {
            0.
        };
        self.start(
            selected.wind,
            selected.warning + delay - 0.06 * (self.phase - 1) as f32,
        );
    }

    fn contact(&self, s: Strike) -> u16 {
        let delta = direction(self.pos, self.player);
        let d = delta.length();
        let (sin, cos) = self.yaw.sin_cos();
        if d <= s.reach && (s.min_dot < 0. || delta.x * cos + delta.y * sin >= s.min_dot * d) {
            s.damage + 2 * (self.phase - 1) as u16
        } else {
            0
        }
    }

    /// Advance one fixed tick. A strike produces at most one damage receipt.
    /// The runtime handles the player's active guard before applying that receipt.
    pub fn tick(&mut self, dt: f32, player: Vec2) -> u16 {
        if !dt.is_finite() || dt <= 0. || !player.x.is_finite() || !player.y.is_finite() {
            return 0;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        self.flash = (self.flash - dt * 6.).max(0.);
        if self.speech > 0. {
            self.speech = (self.speech - dt).max(0.);
            if self.speech == 0. {
                if self.line == 4 {
                    self.engage();
                } else {
                    self.line = 0;
                }
            }
        }
        if self.hp == 0 {
            self.elapsed = (self.elapsed + dt).min(self.duration);
            return 0;
        }
        self.track(player, dt);
        if self.action == TALK {
            self.elapsed = (self.elapsed + dt) % self.duration;
            return 0;
        }
        self.evade_cd = (self.evade_cd - dt).max(0.);
        self.pressure = (self.pressure - dt * 0.55).max(0.);
        self.counters = (self.counters - dt * 0.08).max(0.);
        self.defense_cd = (self.defense_cd - dt).max(0.);
        self.delay = (self.delay - dt).max(0.);
        if self.delay == 0. && self.hp < MAX_HP {
            self.regen += dt * (12. + 8. * self.phase as f32);
            let heal = self.regen as i32;
            self.regen -= heal as f32;
            self.hp = (self.hp + heal).min(MAX_HP);
        }
        let next_phase = if self.hp <= 3000 {
            3
        } else if self.hp <= 6600 {
            2
        } else {
            1
        };
        if next_phase > self.phase {
            self.phase = next_phase;
            self.line = next_phase + 3;
            self.speech = 2.6;
            self.combo = 0;
            self.start(HOWL, 0.93);
        }
        let old = self.elapsed;
        self.elapsed = (old + dt).min(self.duration);
        let mut damage = 0;
        match self.action {
            RUN => self.step(3.7 + self.phase as f32 * 0.55, 0., dt),
            LEFT | RIGHT | DODGE_LEFT | DODGE_RIGHT => {
                let speed = if self.action >= DODGE_LEFT {
                    // Exact smoothstep integral, independent of the display frame rate.
                    let ease = |t: f32| t * t * (3. - 2. * t);
                    2.15 * (ease(self.progress()) - ease(old / self.duration)) / dt
                } else {
                    2.7
                };
                let side = if matches!(self.action, LEFT | DODGE_LEFT) {
                    speed
                } else {
                    -speed
                };
                self.step(0.8, side, dt);
            }
            _ => {}
        }
        if let Some(s) = strike(self.action) {
            if self.action == s.wind {
                if self.elapsed >= self.duration {
                    self.start(s.wind + 1, s.duration);
                }
            } else {
                let contact = s.contact * s.duration;
                if old < contact {
                    let speed = if s.wind == WIND_THRUST { 10. } else { 1.35 };
                    let remaining = (direction(self.pos, self.player).length() - 0.92).max(0.);
                    self.step(
                        (remaining / dt).min(speed),
                        0.,
                        self.elapsed.min(contact) - old,
                    );
                    if self.elapsed >= contact {
                        damage = self.contact(s);
                    }
                }
                if self.elapsed >= self.duration {
                    self.combo += 1;
                    if self.combo < self.phase {
                        self.decide();
                    } else {
                        self.combo = 0;
                        self.start(RECOVER, 1.02 - 0.13 * self.phase as f32);
                    }
                }
            }
        } else if self.elapsed >= self.duration
            || (self.action == RUN && direction(self.pos, self.player).length() < 2.1)
        {
            self.decide();
        }
        damage
    }

    /// Use the controller's real aim and damage cylinder. Never cancel an
    /// advertised blow, a successful parry or an ongoing story sequence.
    pub fn react_aim(&mut self, ray: AimRay, hitbox: CylinderHitbox) {
        if self.hp == 0
            || self.evade_cd > 0.
            || !matches!(self.action, RUN | LEFT | RIGHT | GUARD | RECOVER)
            || !matches!(resolve_hitscan(ray, &[hitbox], 48., None), Ok(Some(_)))
        {
            return;
        }
        let to = direction(self.pos, Vec2::new(ray.origin.x, ray.origin.y));
        if to.length() < 0.1 {
            return;
        }
        self.yaw = to.y.atan2(to.x);
        let (s, c) = self.yaw.sin_cos();
        let room = |sign: f32| {
            let x = self.pos.x - sign * s * 2.15;
            let y = self.pos.y + sign * c * 2.15;
            (x - x.clamp(1.5, 30.5)).abs() + (y - y.clamp(1.5, 28.5)).abs()
        };
        let left = if room(1.) != room(-1.) {
            room(1.) < room(-1.)
        } else {
            // Cut against the shooter's lateral drift rather than leading their aim.
            if self.orbit.abs() > 0.3 {
                self.orbit < 0.
            } else {
                self.decisions & 1 == 0
            }
        };
        self.evade_cd = 2.15 - 0.25 * self.phase as f32;
        self.defense_cd = self.defense_cd.max(self.evade_cd);
        self.start(if left { DODGE_LEFT } else { DODGE_RIGHT }, 0.35);
    }

    /// Lossless versioned campaign state. Keep the final slots for future moves.
    pub fn save(&self) -> [i32; 32] {
        let bits = |v: f32| v.to_bits() as i32;
        [
            SAVE_TAG,
            self.hp,
            bits(self.pos.x),
            bits(self.pos.y),
            bits(self.yaw),
            self.action,
            bits(self.elapsed),
            bits(self.duration),
            bits(self.time),
            bits(self.player.x),
            bits(self.player.y),
            bits(self.velocity.x),
            bits(self.velocity.y),
            self.phase,
            self.line,
            self.route,
            bits(self.delay),
            bits(self.regen),
            bits(self.pressure),
            bits(self.flash),
            bits(self.defense_cd),
            self.last_move,
            self.combo,
            bits(self.orbit),
            self.decisions as i32,
            bits(self.speech),
            bits(self.counters),
            bits(self.evade_cd),
            0,
            0,
            0,
            0,
        ]
    }

    pub fn restore(words: &[i32]) -> Option<Self> {
        if words.len() != 32 || words[0] != SAVE_TAG {
            return None;
        }
        let f = |i: usize| f32::from_bits(words[i] as u32);
        let b = Self {
            hp: words[1],
            pos: Vec2::new(f(2), f(3)),
            yaw: f(4),
            action: words[5],
            elapsed: f(6),
            duration: f(7),
            time: f(8),
            player: Vec2::new(f(9), f(10)),
            velocity: Vec2::new(f(11), f(12)),
            phase: words[13],
            line: words[14],
            route: words[15],
            delay: f(16),
            regen: f(17),
            pressure: f(18),
            flash: f(19),
            defense_cd: f(20),
            last_move: words[21],
            combo: words[22],
            orbit: f(23),
            decisions: words[24] as u32,
            speech: f(25),
            counters: f(26),
            evade_cd: f(27),
        };
        let valid = (0..=MAX_HP).contains(&b.hp)
            && (1.5..=30.5).contains(&b.pos.x)
            && (1.5..=28.5).contains(&b.pos.y)
            && b.yaw.is_finite()
            && (1..=19).contains(&b.action)
            && (b.hp == 0) == (b.action == DEATH)
            && (b.action == TALK) == (1..=4).contains(&b.line)
            && (0.1..=3.).contains(&b.duration)
            && (0.0..=b.duration).contains(&b.elapsed)
            && b.time.is_finite()
            && b.time >= 0.
            && (0.0..=32.).contains(&b.player.x)
            && (0.0..=30.).contains(&b.player.y)
            && b.velocity.x.abs() <= 6.01
            && b.velocity.y.abs() <= 6.01
            && (1..=3).contains(&b.phase)
            && (0..=9).contains(&b.line)
            && (0..=2).contains(&b.route)
            && [
                b.delay,
                b.regen,
                b.pressure,
                b.flash,
                b.defense_cd,
                b.speech,
                b.counters,
                b.evade_cd,
            ]
            .iter()
            .all(|&v| (0.0..=7.).contains(&v))
            && matches!(
                b.last_move,
                0 | WIND_SLASH | WIND_SLAM | WIND_THRUST | WIND_SPIN
            )
            && (0..=2).contains(&b.combo)
            && b.orbit.abs() <= 9.;
        valid.then_some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec3;
    const DT: f32 = 1. / 60.;
    const SPAWN: Vec2 = Vec2::new(15.5, 10.5);
    fn aim(b: &mut RedMoonBoss, dx: f32, dz: f32) {
        let origin = Vec3::new(b.player.x, b.player.y, 1.);
        let body = CylinderHitbox {
            target_id: 1,
            center: Vec3::new(b.pos.x, b.pos.y, 1.),
            radius: 0.47,
            half_height: 1.,
        };
        b.react_aim(
            AimRay {
                origin,
                direction: Vec3::new(b.pos.x - origin.x + dx, b.pos.y - origin.y, dz),
            },
            body,
        );
    }

    #[test]
    fn tracks_real_crosshair_then_slips_and_can_be_retargeted() {
        let mut b = RedMoonBoss::new();
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, TALK);
        b.choose(1);
        b.choose(2);
        for _ in 0..72 {
            b.tick(DT, SPAWN);
        }
        assert_eq!(b.action, RUN);
        aim(&mut b, 0.55, 0.);
        aim(&mut b, 0., 1.2);
        assert_eq!(b.action, RUN);
        aim(&mut b, 0., 0.);
        assert!(matches!(b.action, DODGE_LEFT | DODGE_RIGHT));
        for _ in 0..10 {
            b.tick(DT, SPAWN);
        }
        assert!((b.pos.x - SPAWN.x).abs() > 0.75);
        b.start(RECOVER, 1.);
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, RECOVER);
        for _ in 0..120 {
            b.tick(DT, SPAWN);
        }
        b.start(RUN, 0.5);
        aim(&mut b, 0., 0.);
        assert!(matches!(b.action, DODGE_LEFT | DODGE_RIGHT));
    }

    #[test]
    fn evade_prefers_clear_side_and_cannot_cancel_a_windup_or_stun() {
        let mut b = RedMoonBoss::new();
        b.engage();
        b.start(WIND_SLAM, 0.8);
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, WIND_SLAM);
        b.parried();
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, STAGGER);
        b.start(RUN, 0.5);
        b.pos.x = 30.4;
        b.player.x = 30.4;
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, DODGE_RIGHT);
        for _ in 0..18 {
            b.tick(DT, Vec2::new(30.4, 10.5));
        }
        assert!(b.pos.x < 29.);
    }

    #[test]
    fn nonviolent_intro_routes_and_unskippable_defeat() {
        for (choice, end) in [(1, 7), (2, 8), (0, 9)] {
            let mut b = RedMoonBoss::new();
            for _ in 0..600 {
                assert_eq!(b.tick(DT, SPAWN), 0);
            }
            b.choose(choice);
            assert_eq!(b.dialogue(), 1 + choice);
            if choice != 0 {
                b.choose(1);
                assert_eq!(b.dialogue(), 4);
                for _ in 0..302 {
                    b.tick(DT, SPAWN);
                }
                assert_eq!(b.dialogue(), 0);
            }
            assert_eq!(b.hit(u16::MAX), 10_000);
            assert_eq!(b.dialogue(), end);
            assert!(!b.defeated());
            aim(&mut b, 0., 0.);
            assert_eq!(b.action, DEATH);
            for _ in 0..500 {
                assert_eq!(b.tick(DT, SPAWN), 0);
            }
            assert_eq!(b.hit(5), 0);
            assert!(b.defeated());
            assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
        }
    }

    #[test]
    fn damage_interrupts_regeneration_and_enrage_never_reverts() {
        let mut b = RedMoonBoss::new();
        assert_eq!(b.hit(425), 3400);
        for _ in 0..200 {
            b.tick(DT, SPAWN);
        }
        assert_eq!((b.hp, b.phase()), (6600, 2));
        for _ in 0..74 {
            b.tick(DT, SPAWN);
        }
        assert!((6628..=6631).contains(&b.hp));
        assert_eq!(b.phase(), 2);
        b.hit(500);
        b.tick(DT, SPAWN);
        assert_eq!(b.phase(), 3);
        assert_eq!(b.action, HOWL);
        let hp = b.hp;
        for _ in 0..150 {
            b.tick(DT, SPAWN);
        }
        assert_eq!(b.hp, hp);
    }

    #[test]
    fn every_contact_is_telegraphed_once_and_evade_can_force_miss() {
        for s in MOVES {
            let mut b = RedMoonBoss::new();
            b.engage();
            b.start(s.wind, s.warning);
            let mut hits = 0;
            for _ in 0..120 {
                let lead = b.attack_lead();
                let damage = b.tick(DT, Vec2::new(15.5, 16.));
                if damage > 0 {
                    assert!(lead.is_some_and(|t| t <= DT + 0.001));
                    assert_eq!(damage, s.damage);
                    hits += 1;
                }
                if b.action == RECOVER {
                    break;
                }
            }
            assert_eq!(hits, 1);
            b.start(s.wind + 1, s.duration);
            for _ in 0..48 {
                assert_eq!(b.tick(DT, Vec2::new(22., 16.)), 0);
            }
        }
    }

    #[test]
    fn versioned_resume_matches_every_tick_of_moving_duel() {
        let mut b = RedMoonBoss::new();
        b.choose(2);
        b.choose(2);
        let mut contacts = 0;
        for i in 0..3600 {
            let t = i as f32 * DT;
            let player = Vec2::new(15.5 + 3. * t.sin(), 10.5 + t.cos());
            if i % 220 == 0 {
                b.hit(50);
            }
            if i % 93 == 0 {
                aim(&mut b, 0., 0.);
            }
            let mut copy = RedMoonBoss::restore(&b.save()).expect("valid snapshot");
            let damage = b.tick(DT, player);
            assert_eq!(copy.tick(DT, player), damage);
            assert_eq!(b, copy);
            if damage > 0 {
                contacts += 1;
            }
        }
        assert!(contacts > 3);
        let mut save = b.save();
        save[2] = f32::NAN.to_bits() as i32;
        assert!(RedMoonBoss::restore(&save).is_none());
        assert!(RedMoonBoss::restore(&save[..30]).is_none());
    }

    #[test]
    fn tracking_shooter_cannot_stall_the_fight_and_a_counter_duel_is_winnable() {
        let mut b = RedMoonBoss::new();
        b.choose(1);
        b.choose(2);
        let mut counter_at = None;
        let mut sidesteps = 0;
        let mut phases = [false; 3];
        for frame in 0..(60 * 125) {
            let old = b.action;
            aim(&mut b, 0., 0.);
            if old != b.action && matches!(b.action, DODGE_LEFT | DODGE_RIGHT) {
                sidesteps += 1;
            }
            if b.tick(DT, SPAWN) > 0 {
                b.parried();
                counter_at = Some(frame + 58);
            }
            phases[b.phase() as usize - 1] = true;
            if counter_at == Some(frame) {
                assert_eq!(b.action, STAGGER);
                assert!(direction(SPAWN, b.pos).length() <= 2.45);
                b.hit(70);
            }
            if b.defeated() {
                break;
            }
        }
        assert!(sidesteps > 1);
        assert_eq!(phases, [true; 3]);
        assert!(b.defeated());
    }

    #[test]
    fn pressure_guard_break_and_adaptive_attack_selection() {
        let mut b = RedMoonBoss::new();
        b.player = Vec2::new(15.5, 16.);
        b.hit(20);
        b.hit(20);
        b.decide();
        assert_eq!(b.action, GUARD);
        assert_eq!(b.hit(20), 32);
        assert_eq!(b.hit(54), 432);
        assert_eq!(b.action, STAGGER);
        b.orbit = 3.;
        b.decide();
        assert_eq!(b.action, WIND_SPIN);
        b.orbit = 0.;
        b.counters = 3.;
        b.decide();
        assert_eq!(b.action, WIND_SLAM);
        b.player = Vec2::new(15.5, 13.);
        b.combo = 1;
        b.decide();
        assert_eq!(b.action, WIND_THRUST);
    }
}
