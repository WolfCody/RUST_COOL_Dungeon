// SPDX-License-Identifier: GPL-3.0-or-later
//! Final duel in the unobstructed 32 × 30 Red Moon court.
//! All clocks run on the simulation tick. No wall clock, campaign RNG or heap use.
//! Pose IDs are also consumed by the world-space wolf rig and the warning HUD.
mod hunt;
use crate::controller::Vec2;
use crate::{
    hitscan::{resolve_hitscan, CylinderHitbox},
    AimRay,
};
use dungeon_core::red_moon_floor::{
    fang_half_width, CLAW_CONTACT, CLAW_HALF_WIDTH, CLAW_LANES, CLAW_REACH, CRESCENT_CONTACT,
    CROSS_BAR, CROSS_CONTACT, CROSS_HALF, CROSS_REACH, CROSS_SPAN, CROWN_CONTACT,
    CROWN_INNER_RADIUS, CROWN_OUTER_RADIUS, FALL_CONTACT, FALL_RADIUS, FANG_CONTACT, FANG_REACH,
    REAP_CONTACT, REAP_HALF_ANGLE, REAP_REACH, SPIN_CONTACT, SPIN_RADIUS,
};
use std::f32::consts::FRAC_PI_2;

pub const MAX_HP: i32 = 100_000;
const LEGACY_TAG: i32 = 0x524d_0001;
const V2_TAG: i32 = 0x524d_0002;
const V3_TAG: i32 = 0x524d_0003;
const V4_TAG: i32 = 0x524d_0004;
const V5_TAG: i32 = 0x524d_0005;
const V6_TAG: i32 = 0x524d_0006;
const V7_TAG: i32 = 0x524d_0007;
const V8_TAG: i32 = 0x524d_0008;
const V9_TAG: i32 = 0x524d_0009;
const V10_TAG: i32 = 0x524d_000a;
const SAVE_TAG: i32 = 0x524d_000b;
pub const FINAL_BELL_HP: i32 = 15_000;
pub const FINAL_BELL: i32 = 58;
const REGEN_LIMIT: f32 = 5000.;
const MAX_INTERCEPTS: u8 = 4;
pub const BLADE_LOCK: i32 = 52;
const WIND_FANG: i32 = 50;
const WIND_CLAWS: i32 = 43;
const WIND_FALL: i32 = 45;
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
const RAISE: i32 = 20;
const CAST: i32 = 21;
const DUST: i32 = 22;
const WIND_CURSE: i32 = 23;
const WIND_WAVE: i32 = 25;
const WIND_COUNTER: i32 = 27;
const WIND_DASH: i32 = 29;
const FLARE: i32 = 31;
const WIND_CROSS: i32 = 53;
const CROSS_HIT: i32 = 54;
const WIND_REAP: i32 = 55;
const ECLIPSE: i32 = 57;
const ALTAR_RUN_SPEED: f32 = 5.5;
const ALTAR_ARRIVAL: f32 = 0.57;
use dungeon_core::red_moon_floor::BELL_APPROACH_END as ALTAR_APPROACH_BEAT;
const MAX_BELL_SECONDS: f32 = 7.;
const WIND_CROWN: i32 = 32;
pub const CROWN_CONTACT_ACTION: i32 = 33;
const WIND_CRESCENT: i32 = 34;
pub const KNEEL: i32 = 36;
pub const OFFER: i32 = 37;
pub const RELEASE: i32 = 38;
pub const HANDOVER: i32 = 39;
pub const TRIBUTE: i32 = 47;
pub const PARDON: i32 = 48;
pub const REWARD: i32 = 49;
const CAST_SECONDS: f32 = 1.50;
const DUST_SECONDS: f32 = 1.45;
const CURSE_HALF_WIDTH: f32 = 0.65;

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

const MOVES: [Strike; 15] = [
    Strike {
        wind: WIND_SLASH,
        warning: 0.37,
        duration: 0.50,
        contact: 0.36,
        reach: dungeon_core::red_moon_floor::DUEL_REACH,
        min_dot: 0.22,
        damage: 18,
    },
    Strike {
        wind: WIND_SLAM,
        warning: 0.62,
        duration: 0.64,
        contact: 0.45,
        reach: dungeon_core::red_moon_floor::DUEL_REACH,
        min_dot: 0.71,
        damage: 33,
    },
    Strike {
        wind: WIND_THRUST,
        warning: 0.50,
        duration: 0.50,
        contact: 0.78,
        reach: dungeon_core::red_moon_floor::DUEL_REACH,
        min_dot: 0.8,
        damage: 24,
    },
    Strike {
        wind: WIND_SPIN,
        warning: 0.44,
        duration: 0.64,
        contact: SPIN_CONTACT,
        reach: SPIN_RADIUS,
        min_dot: -1.0,
        damage: 32,
    },
    Strike {
        wind: WIND_CURSE,
        warning: 0.63,
        duration: 0.40,
        contact: 0.48,
        reach: 32.,
        min_dot: 0.,
        damage: 25,
    },
    Strike {
        wind: WIND_WAVE,
        warning: 1.16,
        duration: 0.52,
        contact: 0.52,
        reach: 4.5,
        min_dot: -1.,
        damage: 28,
    },
    Strike {
        wind: WIND_COUNTER,
        warning: 0.15,
        duration: 0.4,
        contact: 0.38,
        reach: 2.6,
        min_dot: 0.15,
        damage: 26,
    },
    Strike {
        wind: WIND_DASH,
        warning: 0.43,
        duration: 0.42,
        contact: 0.74,
        reach: dungeon_core::red_moon_floor::DUEL_REACH,
        min_dot: 0.30,
        damage: 24,
    },
    // Late-phase spell: the center around Dzek is a genuine safe opening.
    // Staying at the usual dodge distance is punished, not approaching him.
    Strike {
        wind: WIND_CROWN,
        warning: 0.92,
        duration: 0.58,
        contact: CROWN_CONTACT,
        reach: CROWN_OUTER_RADIUS,
        min_dot: -1.,
        damage: 31,
    },
    // A lateral feint into a broad cut. Only the first part of the tell
    // can change direction; the commitment remains readable and parryable.
    Strike {
        wind: WIND_CRESCENT,
        warning: 0.74,
        duration: 0.54,
        contact: CRESCENT_CONTACT,
        reach: 2.65,
        min_dot: 0.08,
        damage: 37,
    },
    Strike {
        wind: WIND_CLAWS,
        warning: 0.76,
        duration: 0.50,
        contact: CLAW_CONTACT,
        reach: CLAW_REACH,
        min_dot: 0.,
        damage: 36,
    },
    Strike {
        wind: WIND_FALL,
        warning: 0.88,
        duration: 0.62,
        contact: FALL_CONTACT,
        reach: FALL_RADIUS,
        min_dot: -1.,
        damage: 44,
    },
    Strike {
        wind: WIND_FANG,
        warning: 0.76,
        duration: 0.56,
        contact: FANG_CONTACT,
        reach: FANG_REACH,
        min_dot: 0.,
        damage: 34,
    },
    Strike {
        wind: WIND_CROSS,
        warning: 0.97,
        duration: 0.52,
        contact: CROSS_CONTACT,
        reach: CROSS_REACH,
        min_dot: 0.,
        damage: 42,
    },
    Strike {
        wind: WIND_REAP,
        warning: 0.72,
        duration: 0.62,
        contact: REAP_CONTACT,
        reach: REAP_REACH,
        min_dot: 0.,
        damage: 48,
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

/// Find the nearest legal point when a movement step meets both a wall and
/// the player's separation circle. Clamp first; projecting and then clamping
/// independently could push Dzek directly back into the player at the edge.
fn bounded_separation(wanted: Vec2, old: Vec2, player: Vec2, fallback: Vec2) -> Vec2 {
    const X: [f32; 2] = [1.5, 30.5];
    const Y: [f32; 2] = [1.5, 28.5];
    const R: f32 = 0.77001;
    let desired = Vec2::new(wanted.x.clamp(X[0], X[1]), wanted.y.clamp(Y[0], Y[1]));
    let away = direction(player, desired);
    let d = away.length();
    if d >= R {
        return desired;
    }
    let old_away = direction(player, old);
    let normal = if d > 0.001 {
        Vec2::new(away.x / d, away.y / d)
    } else if old_away.length() > 0.001 {
        let len = old_away.length();
        Vec2::new(old_away.x / len, old_away.y / len)
    } else {
        fallback
    };
    let mut best = Vec2::new(player.x + normal.x * R, player.y + normal.y * R);
    let legal = |p: Vec2| p.x >= X[0] && p.x <= X[1] && p.y >= Y[0] && p.y <= Y[1];
    if legal(best) {
        return best;
    }
    let mut score = f32::INFINITY;
    let mut consider = |p: Vec2| {
        if !legal(p) {
            return;
        }
        let cost = direction(desired, p).length();
        // Deterministic tie-break: prefer the previous side of the player.
        let old_distance = direction(old, p).length();
        let tie = cost + old_distance * 0.00001;
        if tie < score {
            score = tie;
            best = p;
        }
    };
    // If the radial projection lies beyond the rectangle, the closest
    // feasible point lies at a circle/edge intersection.
    for x in X {
        let dx = x - player.x;
        if dx.abs() <= R {
            let dy = (R * R - dx * dx).max(0.).sqrt();
            consider(Vec2::new(x, player.y + dy));
            consider(Vec2::new(x, player.y - dy));
        }
    }
    for y in Y {
        let dy = y - player.y;
        if dy.abs() <= R {
            let dx = (R * R - dy * dy).max(0.).sqrt();
            consider(Vec2::new(player.x + dx, y));
            consider(Vec2::new(player.x - dx, y));
        }
    }
    // Cardinal candidates also cover exact coincidence and tangent rounding.
    for (x, y) in [(R, 0.), (-R, 0.), (0., R), (0., -R)] {
        consider(Vec2::new(player.x + x, player.y + y));
    }
    best
}

// Six resolved attacks. Each byte records the move and the actual outcome.
// The first three retain the original phase I–III decision policy.
#[derive(Default, Debug, Clone, Copy, PartialEq)]
struct DuelRead([u8; 3], [u8; 3]);

impl DuelRead {
    const HIT: u8 = 1;
    const EVADED: u8 = 2;
    const LEFT: u8 = 3;
    const RIGHT: u8 = 4;
    const RETREAT: u8 = 5;
    const PARRIED: u8 = 6;
    const WARDED: u8 = 7;

    fn pack(self) -> i32 {
        let [a, b, c] = self.0;
        i32::from_le_bytes([a, b, c, 0]) << 4
    }
    fn unpack(word: i32, extended: Option<i32>) -> Option<Self> {
        let word_bits = word as u32;
        let older = extended.map_or(0, |data| (((data as u32) >> 12) << 4) | (word_bits >> 28));
        let [a, b, c, padding] = if extended.is_some() {
            ((word_bits & 0x0fff_ffff) >> 4).to_le_bytes()
        } else {
            (word >> 4).to_le_bytes()
        };
        let [d, e, f, _] = older.to_le_bytes();
        let bytes = [a, b, c, d, e, f];
        (padding == 0
            && bytes.iter().all(|&value| {
                value == 0
                    || ((1..=MOVES.len()).contains(&usize::from(value >> 4))
                        && (Self::HIT..=Self::WARDED).contains(&(value & 15)))
            }))
        .then_some(Self([a, b, c], [d, e, f]))
    }
    fn older(self) -> u32 {
        let [a, b, c] = self.1;
        u32::from_le_bytes([a, b, c, 0])
    }

    fn weighted(self, response: u8) -> f32 {
        const WEIGHTS: [f32; 6] = [1.0, 0.82, 0.65, 0.48, 0.32, 0.18];
        self.0
            .into_iter()
            .chain(self.1)
            .zip(WEIGHTS)
            .filter(|(e, _)| e & 15 == response)
            .map(|(_, w)| w)
            .sum()
    }

    fn terminal_side(self) -> f32 {
        match self.0.map(|e| e & 15) {
            [Self::LEFT, Self::RIGHT, Self::LEFT] => return -1.,
            [Self::RIGHT, Self::LEFT, Self::RIGHT] => return 1.,
            _ => {}
        }
        let difference = self.weighted(Self::LEFT) - self.weighted(Self::RIGHT);
        if difference.abs() >= 1.25 {
            difference.signum()
        } else {
            0.
        }
    }

    fn terminal_adjustment(self, index: usize, distance: f32, last: i32) -> f32 {
        let wind = MOVES[index].wind;
        let guard = self.weighted(Self::PARRIED);
        let retreat = self.weighted(Self::RETREAT);
        let ward = self.weighted(Self::WARDED);
        let side = self.terminal_side().abs();
        let mut score = 0.;
        for (age, entry) in self.0.into_iter().chain(self.1).enumerate() {
            if usize::from(entry >> 4) != index + 1 {
                continue;
            }
            let weight = [1., 0.82, 0.65, 0.48, 0.32, 0.18][age];
            score += weight
                * match entry & 15 {
                    Self::HIT => 2.0,
                    Self::PARRIED | Self::WARDED => -9.0,
                    _ => -4.0,
                };
        }
        if guard >= 1.25 && distance <= 4.2 {
            score += match wind {
                WIND_CRESCENT if last != WIND_CRESCENT => 13. * guard.min(2.4),
                WIND_SLAM | WIND_FALL => 6.5 * guard.min(2.4),
                _ => 0.,
            };
        }
        if retreat >= 1.25
            && matches!(wind, WIND_DASH | WIND_FANG | WIND_THRUST)
            && (wind != WIND_THRUST || distance <= 5.)
        {
            score += 7. * retreat.min(2.4);
        }
        if side != 0. {
            score += match wind {
                WIND_REAP | WIND_CRESCENT => 13.,
                WIND_CROSS | WIND_SPIN => 8.,
                WIND_THRUST | WIND_CURSE => -6.,
                _ => 0.,
            };
        }
        if ward >= 1.25 {
            score += match wind {
                WIND_CURSE | WIND_WAVE | WIND_CROWN | WIND_CLAWS | WIND_CROSS => -9. * ward,
                WIND_CRESCENT | WIND_REAP | WIND_DASH => 4. * ward.min(2.),
                _ => 0.,
            };
        }
        score
    }

    fn observe(&mut self, wind: i32, response: u8) {
        if let Some(i) = MOVES.iter().position(|s| s.wind == wind) {
            self.1 = [self.0[2], self.1[0], self.1[1]];
            self.0 = [((i + 1) as u8) << 4 | response, self.0[0], self.0[1]];
        }
    }
    fn defended(&mut self, action: i32, response: u8) {
        // The incoming hit receipt is resolved by the runtime on this tick.
        let latest = self.0[0];
        if latest & 15 == Self::HIT && MOVES[usize::from(latest >> 4) - 1].wind + 1 == action {
            self.0[0] = (latest & 0xf0) | response;
        }
    }
    fn count(self, how: u8) -> i32 {
        self.0.into_iter().filter(|v| v & 15 == how).count() as i32
    }
    fn side(self) -> f32 {
        // A repeated zigzag predicts the minority side, not the majority.
        match self.0.map(|v| v & 15) {
            [Self::LEFT, Self::RIGHT, Self::LEFT] => return -1.,
            [Self::RIGHT, Self::LEFT, Self::RIGHT] => return 1.,
            _ => {}
        }
        ((self.count(Self::LEFT) - self.count(Self::RIGHT)) as f32 * 0.5).trunc()
    }
    fn adjustment(self, index: usize, range: f32) -> f32 {
        let mut score = 0.;
        for (age, prev) in self.0.into_iter().enumerate() {
            if usize::from(prev >> 4) == index + 1 {
                let weight = 1. - 0.3 * age as f32;
                score += weight
                    * match prev & 15 {
                        Self::HIT => 0.7,
                        Self::PARRIED | Self::WARDED => -5.,
                        _ => -3.5,
                    };
            }
        }
        // The existing phase, line-of-attack and cooldown gates still apply.
        let wind = MOVES[index].wind;
        if self.count(Self::PARRIED) >= 2 {
            score += match wind {
                WIND_FALL | WIND_CROWN | WIND_CROSS => 6.,
                WIND_CRESCENT | WIND_SLAM => 2.5,
                _ => 0.,
            };
        }
        if self.side() != 0. {
            score += match wind {
                WIND_SPIN if range <= SPIN_RADIUS => 7.,
                WIND_CROSS if (range - CROSS_BAR).abs() < CROSS_HALF => 6.,
                WIND_WAVE | WIND_CROWN | WIND_CLAWS | WIND_CRESCENT | WIND_REAP => 4.,
                WIND_THRUST | WIND_CURSE => -3.,
                _ => 0.,
            };
        }
        if self.count(Self::RETREAT) >= 2 && matches!(wind, WIND_DASH | WIND_FANG | WIND_THRUST) {
            score += if range > 3.8 && wind == WIND_THRUST {
                0.
            } else {
                5.
            };
        }
        score
    }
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
    read: DuelRead,
    spare: i32, // 0 unavailable, 1 offered, 2 declined, 3 accepted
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
    counter_cd: f32,
    magic_cd: f32,
    spoken: u32,
    heal_uses: u16,
    intercepts: u8,
    protected_heal: bool,
    parries: u32,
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
            read: DuelRead::default(),
            spare: 0,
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
            counter_cd: 0.,
            magic_cd: 0.,
            spoken: 0,
            heal_uses: 0,
            intercepts: 0,
            protected_heal: false,
            parries: 0,
        }
    }

    pub fn time(&self) -> f32 {
        self.time
    }
    pub fn phase(&self) -> i32 {
        self.phase
    }

    /// Phase IV changes decisions, not the damage/regen tier or reaction speed.
    fn combat_tier(&self) -> i32 {
        self.phase.min(3)
    }

    fn read_side(&self) -> f32 {
        if self.phase == 4 {
            self.read.terminal_side()
        } else {
            self.read.side()
        }
    }
    // The terminal decision policy must use the same six observations
    // during pursuit, forecast and actual combo execution.
    fn habit_weight(&self, response: u8) -> f32 {
        if self.phase == 4 {
            self.read.weighted(response)
        } else {
            self.read.count(response) as f32
        }
    }

    fn practiced(&self, response: u8) -> bool {
        self.habit_weight(response) >= if self.phase == 4 { 1.25 } else { 2. }
    }

    fn combo_limit(&self) -> i32 {
        if self.phase == 4 && self.practiced(DuelRead::PARRIED) {
            3
        } else {
            self.phase
        }
    }

    pub fn offer_spare(&mut self) {
        if self.action == TALK && self.line == 1 && self.spare == 0 {
            self.spare = 1;
        }
    }
    pub fn borrowed(&self) -> bool {
        self.spare == 3 && self.sealed()
    }
    pub fn dialogue(&self) -> i32 {
        if self.spare == 1 {
            34
        } else {
            self.line
        }
    }
    pub fn progress(&self) -> f32 {
        (self.elapsed / self.duration).min(1.)
    }
    /// Normalize the longer walk from a far corner back to the authored
    /// staging timeline. Only the approach expands; handoff beats keep
    /// their intended screen time. Duration and elapsed are already saved.
    pub fn weapon_stage_progress(&self) -> f32 {
        if !matches!(self.action, FLARE | ECLIPSE) {
            return self.progress();
        }
        let approach = self.altar_approach_seconds();
        if self.elapsed <= approach {
            ALTAR_APPROACH_BEAT * (self.elapsed / approach).clamp(0., 1.)
        } else {
            ALTAR_APPROACH_BEAT
                + (1. - ALTAR_APPROACH_BEAT)
                    * ((self.elapsed - approach) / (self.duration - approach)).clamp(0., 1.)
        }
    }

    fn bell_seconds(action: i32) -> f32 {
        if action == FLARE {
            2.3
        } else {
            2.85
        }
    }

    fn altar_approach_seconds(&self) -> f32 {
        self.duration
            - self.duration.min(Self::bell_seconds(self.action)) * (1. - ALTAR_APPROACH_BEAT)
    }

    fn altar_step(&mut self, dt: f32) {
        let [x, y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
        let to = direction(self.pos, Vec2::new(x, y));
        let distance = to.length();
        if distance < 0.001 {
            return;
        }
        self.yaw = to.y.atan2(to.x);
        let left = (self.altar_approach_seconds() - self.elapsed).clamp(0., dt);
        if distance > ALTAR_ARRIVAL && left > 0. {
            // Use the same player capsule separation and court bounds as
            // a normal boss step; the cutscene doesn't shove or hit the player.
            self.step(
                ALTAR_RUN_SPEED.min((distance - ALTAR_ARRIVAL) / left),
                0.,
                left,
            );
        }
    }
    pub fn defeated(&self) -> bool {
        self.hp == 0
            && matches!(self.action, DEATH | RELEASE | HANDOVER | REWARD)
            && self.elapsed >= self.duration
    }
    /// Only a fully completed cleansing, not merely a zero-HP checkpoint.
    pub fn freed(&self) -> bool {
        self.action == RELEASE && self.defeated()
    }

    pub fn visible(&self) -> bool {
        !self.defeated()
    }

    pub fn sealed(&self) -> bool {
        !self.defeated()
    }

    pub(super) fn changing_phase(&self) -> bool {
        matches!(self.action, FLARE | ECLIPSE | FINAL_BELL)
    }

    pub fn cinematic(&self) -> bool {
        self.changing_phase()
            || matches!(self.action, RAISE | CAST | DUST)
            || (matches!(
                self.action,
                KNEEL | OFFER | RELEASE | HANDOVER | TRIBUTE | PARDON | REWARD
            ) && !self.defeated())
    }

    /// Disintegration progress is derived from the persisted pose, not real time.
    pub fn ritual_dust(&self) -> f32 {
        let total = CAST_SECONDS + DUST_SECONDS;
        match self.action {
            TALK | RAISE | TRIBUTE | PARDON | REWARD => 0.,
            CAST => self.elapsed / total,
            DUST => (CAST_SECONDS + self.elapsed) / total,
            _ => 1.,
        }
    }

    pub fn magic_contact(&self) -> bool {
        matches!(self.action, 24 | 26 | CROWN_CONTACT_ACTION | 44 | CROSS_HIT)
    }

    pub fn locked(&self) -> bool {
        self.action == BLADE_LOCK
    }

    /// Crossing a committed contact is an edge, not a level. A successful
    /// parry has already replaced the strike with a stagger/lock by this point.
    pub fn judgment(&self, previous: (i32, f32)) -> Option<(f32, usize)> {
        let strike = strike(self.action)?;
        let count = match strike.wind {
            WIND_SLAM | WIND_SPIN | WIND_CRESCENT | WIND_REAP => 1,
            WIND_DASH if self.phase >= 2 => 2,
            WIND_FANG => 3,
            _ => return None,
        };
        (previous.0 == self.action
            && self.action == strike.wind + 1
            && previous.1 < strike.contact
            && self.progress() >= strike.contact
            && self.contact(strike) > 0)
            .then_some((strike.contact, count))
    }

    /// A ward never starts the weapon counter or increments the blade streak.
    pub(crate) fn ward(&mut self, amount: u16) -> u16 {
        self.read.defended(self.action, DuelRead::WARDED);
        match self.action {
            26 | CROWN_CONTACT_ACTION | CROSS_HIT => amount.div_ceil(2),
            24 | 44 => {
                // No recovery or stun. Alternate ranged lanes outside rush range.
                self.combo = 0;
                let next = if direction(self.pos, self.player).length() <= 7.5 {
                    MOVES[7]
                } else if self.action == 24
                    && direction(self.pos, self.player).length() <= CLAW_REACH
                {
                    MOVES[10]
                } else {
                    MOVES[4]
                };
                self.last_move = next.wind;
                self.start(next.wind, next.warning);
                0
            }
            _ => amount,
        }
    }

    pub(crate) fn cross_blades(&mut self) {
        self.parried();
        if self.action == STAGGER
            && self.phase >= 2
            && self.parries % 4 == 0
            && direction(self.pos, self.player).length() <= 2.45
        {
            self.line = 0;
            self.speech = 0.;
            self.start(BLADE_LOCK, 1.48);
        }
    }

    pub fn glow(&self) -> f32 {
        let warning = match self.attack_lead() {
            Some(t) => (1. - t).clamp(0.1, 1.),
            None if matches!(self.action, HOWL | FLARE | ECLIPSE | CAST | DUST) => 1.,
            _ => 0.,
        };
        warning.max(self.flash)
    }

    /// Time to the next actual contact, including blade travel after the tell.
    pub fn attack_lead(&self) -> Option<f32> {
        let s = strike(self.action)?;
        let contact = if self.action == s.wind {
            self.cut_duration(s)
        } else {
            self.duration
        } * s.contact;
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

    pub(crate) fn reject_grant(&mut self) -> bool {
        if !self.sealed() {
            return false;
        }
        if self.action != TALK && !self.cinematic() && self.hp > 0 {
            self.line = 28;
            self.speech = 2.6;
        }
        true
    }

    // Only committed, usable healing items reach this roll. Mix the saved
    // simulation clock and sequence so loading a checkpoint cannot reroll it.
    pub(crate) fn intercept(&mut self, kit: bool) -> bool {
        if self.hp <= 0 || self.action == TALK || self.cinematic() {
            return false;
        }
        // A retreating healer keeps the item. Spend the reaction on a
        // committed, dodgeable rush instead of also rolling for theft.
        let away = direction(self.pos, self.player);
        let range = away.length();
        if self.phase >= 2
            && !self.protected_heal
            && self.counter_cd <= 0.
            && matches!(self.action, RUN | LEFT | RIGHT | RECOVER | GUARD)
            && (2.6..=7.8).contains(&range)
            && self.velocity.x * away.x + self.velocity.y * away.y > range * 0.45
        {
            self.yaw = away.y.atan2(away.x);
            self.counter_cd = 2.;
            self.combo = 0;
            self.last_move = WIND_DASH;
            self.start(WIND_DASH, MOVES[7].warning);
            return false;
        }
        self.heal_uses = self.heal_uses.saturating_add(1);
        if self.heal_uses <= 2 {
            if self.heal_uses == 2 {
                self.line = 29;
                self.speech = 2.4;
            }
            return false;
        }
        // A successful theft guarantees the next heal. Never cancel a
        // committed attack, a blade lock, or an earned counter window.
        if std::mem::take(&mut self.protected_heal)
            || self.intercepts >= MAX_INTERCEPTS
            || self.hp == MAX_HP
            || !matches!(
                self.action,
                RUN | LEFT | RIGHT | GUARD | DODGE_LEFT | DODGE_RIGHT | RECOVER
            )
        {
            return false;
        }
        let mut x =
            self.time.to_bits() ^ self.decisions.rotate_left(13) ^ u32::from(self.heal_uses);
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        let odds_bits = if self.phase == 4 && self.read.weighted(DuelRead::RETREAT) >= 1.25 {
            31 // adaptive, but still only checks after a real committed heal.
        } else {
            30
        };
        if x >> odds_bits != 0 {
            return false;
        }
        self.intercepts += 1;
        self.protected_heal = true;
        if self.phase < 4 {
            self.hp = MAX_HP.min(self.hp + if kit { 300 } else { 500 });
        }
        self.line = if kit { 27 } else { 26 };
        self.speech = 2.3;
        self.start(if kit { 42 } else { 41 }, 0.85);
        true
    }

    fn engage(&mut self) {
        // Attacking instead of answering declines the loan.
        if self.spare == 1 {
            self.spare = 2;
        }
        self.line = 10;
        self.speech = 0.;
        self.start(RAISE, 1.65);
    }

    fn ritual_tick(&mut self, dt: f32) {
        self.elapsed += dt;
        if self.elapsed < self.duration {
            return;
        }
        let carry = self.elapsed - self.duration;
        match self.action {
            RAISE => {
                self.start(CAST, CAST_SECONDS);
                self.line = 11;
            }
            CAST => {
                self.start(DUST, DUST_SECONDS);
                self.line = 12;
            }
            _ => {
                self.start(RUN, 0.28);
                self.line = 0;
                self.combo = 0;
            }
        }
        self.elapsed = carry;
    }

    fn say_once(&mut self, line: i32) {
        let mask = 1 << (line - 13);
        if self.line == 0 && self.spoken & mask == 0 {
            self.spoken |= mask;
            self.line = line;
            self.speech = 2.25;
        }
    }

    /// Choice 1 asks for the wolf's story on the second page. Choice 2 challenges him.
    pub fn gold_reward(&self) -> u32 {
        if self.action == REWARD && self.defeated() {
            1_000_000
        } else {
            0
        }
    }

    pub fn choose(&mut self, choice: i32) {
        if self.spare == 1 {
            match choice {
                1 => self.spare = 3,
                2 => self.spare = 2,
                _ => (),
            }
            return;
        }
        // The bridge verifies the actual backpack again on confirmation.
        // Opening the prompt does not commit the campaign to this route.
        if self.action == TALK {
            match (self.line, choice) {
                (1, 3) => {
                    self.line = 30;
                    return;
                }
                (30, 1) => {
                    self.line = 1;
                    return;
                }
                (30, 3) => {
                    self.hp = 0;
                    self.speech = 0.;
                    self.line = 31;
                    self.start(TRIBUTE, 2.8);
                    return;
                }
                (30, _) => return,
                _ => {}
            }
        }
        if !matches!(choice, 1 | 2) {
            return;
        }
        if self.action == OFFER {
            if self.elapsed >= self.duration {
                self.speech = 0.;
                if choice == 2 {
                    self.line = 25;
                    self.start(RELEASE, 3.);
                } else {
                    self.line = 24;
                    self.start(HANDOVER, 2.8);
                }
            }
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

    /// Reactive counters only spend a ready guard. An advertised strike, a
    /// successful player parry or a phase change always leaves a real opening.
    pub fn hit_melee(&mut self, damage: u16, slow: bool) -> u16 {
        let perfect = self.action == GUARD && self.elapsed <= 0.18;
        let spam = self.pressure >= 1.55 && matches!(self.action, RUN | LEFT | RIGHT | RECOVER);
        if (slow || perfect || spam)
            && damage > 0
            && self.counter_cd <= 0.
            && matches!(self.action, GUARD | RUN | LEFT | RIGHT | RECOVER)
            && direction(self.pos, self.player).length() <= 2.65
        {
            let delta = direction(self.pos, self.player);
            self.yaw = delta.y.atan2(delta.x);
            self.counter_cd = 2.9 - self.combat_tier() as f32 * 0.4;
            self.combo = 0;
            self.last_move = WIND_COUNTER;
            self.say_once(15);
            self.pressure = 0.;
            self.start(WIND_COUNTER, if spam { 0.29 } else { MOVES[6].warning });
            return 0;
        }
        self.hit(damage)
    }

    /// An attempted attack can skip the conversation, never the disarm ritual.
    /// Cap the receipt at the wire type's maximum before changing the HP pool.
    pub fn hit(&mut self, damage: u16) -> u16 {
        if self.hp == 0 || damage == 0 {
            return 0;
        }
        if self.action == TALK {
            self.engage();
        }
        if self.cinematic() {
            return 0;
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
        self.delay = 2.75;
        self.flash = 1.;
        let lost = self.hp.min(dealt).min(i32::from(u16::MAX));
        self.hp -= lost;
        if self.hp == 0 {
            self.start(KNEEL, 2.2);
            let to = direction(self.pos, self.player);
            if to.length() > 0.01 {
                self.yaw = to.y.atan2(to.x);
            }
            self.line = match self.route {
                1 => 7,
                2 => 8,
                _ => 9,
            };
            self.speech = 0.;
        }
        lost as u16
    }

    pub fn parried(&mut self) {
        if self.hp > 0 && !self.magic_contact() && strike(self.action).is_some() {
            self.read.defended(self.action, DuelRead::PARRIED);
            self.counters = (self.counters + 1.).min(3.);
            self.combo = 0;
            self.parries = Self::pack_parries(self.parries.saturating_add(1));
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
            Some(s)
                if self.action == s.wind
                    && self.progress()
                        < if matches!(
                            s.wind,
                            WIND_CRESCENT | WIND_CLAWS | WIND_FANG | WIND_REAP | WIND_CROSS
                        ) {
                            0.45
                        } else {
                            0.78
                        } =>
            {
                if matches!(
                    s.wind,
                    WIND_THRUST | WIND_CURSE | WIND_DASH | WIND_CLAWS | WIND_FANG
                ) {
                    0.30
                } else {
                    0.19
                }
            }
            Some(_) => return,
            None if self.action == STAGGER => return,
            None => 0.,
        };
        // Pursue the intercept point. Repeated sidesteps bias only the
        // early tell, so reversing at the last moment beats the prediction.
        let pursuit = self.action == RUN && to.length() > 3.;
        let mut aim = to;
        if pursuit || lead > 0. {
            let side = self.read_side();
            let forward = (to.x * self.velocity.x + to.y * self.velocity.y) / to.length().max(0.1);
            let horizon = if pursuit {
                (to.length() / (6.2 + self.combat_tier() as f32 * 0.8 - forward.clamp(-3., 3.)))
                    .min(0.65)
            } else {
                // Trust a sustained strafe more than a fresh reversal. A late
                // direction change after aim lock still beats the attack.
                let confidence = if lateral.abs() > 1.5 && lateral * self.orbit > 2. {
                    1.
                } else if side * lateral > 0.3 || self.practiced(DuelRead::RETREAT) && forward > 0.5
                {
                    0.92
                } else {
                    0.64
                };
                (self.attack_lead().unwrap_or(0.) * confidence).clamp(lead, 0.78)
            };
            let offset = if lateral.abs() < 1. && !pursuit {
                0.70 * side / to.length().max(1.)
            } else {
                0.
            };
            let range = to.length();
            // Tangent extrapolation overshoots a tight orbit. Once both
            // instantaneous and filtered motion agree, follow a bounded arc
            // instead. A reversal breaks this read; never turn after lock.
            let predicted = if !pursuit
                && self.phase >= 2
                && (1.25..=3.25).contains(&range)
                && lateral * self.orbit > 3.
                && forward.abs() < 1.4
            {
                let turn = (lateral * horizon / range).clamp(-1.24, 1.24);
                let (s, c) = turn.sin_cos();
                let scale = (range + forward * horizon).max(0.8) / range;
                Vec2::new(
                    self.pos.x + (to.x * c - to.y * s) * scale,
                    self.pos.y + (to.y * c + to.x * s) * scale,
                )
            } else {
                Vec2::new(
                    player.x + self.velocity.x * horizon - to.y * offset,
                    player.y + self.velocity.y * horizon + to.x * offset,
                )
            };
            aim.x = predicted.x.clamp(0.22, 31.78) - self.pos.x;
            aim.y = predicted.y.clamp(0.22, 29.78) - self.pos.y;
        }
        if aim.length() > 0.01 {
            self.yaw = aim.y.atan2(aim.x);
        }
    }

    fn step(&mut self, forward: f32, side: f32, dt: f32) {
        let (s, c) = self.yaw.sin_cos();
        let next = Vec2::new(
            self.pos.x + (forward * c - side * s) * dt,
            self.pos.y + (forward * s + side * c) * dt,
        );
        self.pos = bounded_separation(next, self.pos, self.player, Vec2::new(-c, -s));
    }

    fn open_flank(&self, preferred: bool) -> bool {
        let (s, c) = self.yaw.sin_cos();
        let wall_loss = |sign: f32| {
            let x = self.pos.x - sign * s * 2.15;
            let y = self.pos.y + sign * c * 2.15;
            (x - x.clamp(1.5, 30.5)).abs() + (y - y.clamp(1.5, 28.5)).abs()
        };
        let delta = wall_loss(1.) - wall_loss(-1.);
        if delta.abs() < 0.01 {
            preferred
        } else {
            delta < 0.
        }
    }

    // Phase III adds a separate pressure policy to the existing clips. Every
    // member of a combo has its own windup, reachable contact and response
    // window; the animation, warning and save IDs remain the same.
    fn late_exchange_score(&self, attack: Strike, range: f32, forward: f32) -> f32 {
        if self.phase < 3 {
            return 0.;
        }
        let wind = attack.wind;
        let guard = self.read.weighted(DuelRead::PARRIED);
        let retreat = self.read.weighted(DuelRead::RETREAT);
        let last_outcome = self.read.0[0] & 15;
        let mut score = 0.;
        // The dual-blade phase can no longer be trivialized by repeatedly
        // raising an early guard. Heavy tells still permit a precise parry.
        if guard >= 1.25 {
            score += guard.min(2.5)
                * match wind {
                    WIND_SLAM if range <= 2.75 => 8.,
                    WIND_CRESCENT if range <= 3.25 => 7.,
                    WIND_FALL if range <= FALL_RADIUS => 6.,
                    WIND_REAP if range <= REAP_REACH => 7.5,
                    _ => 0.,
                };
        }
        // Do not cast into a reliable ward just because it is available.
        if self.read.weighted(DuelRead::WARDED) >= 1.25 {
            score += match wind {
                WIND_DASH | WIND_FANG | WIND_REAP => 5.,
                WIND_CURSE | WIND_WAVE | WIND_CLAWS | WIND_CROSS | WIND_CROWN => -7.,
                _ => 0.,
            };
        }
        // A stationary opponent who repeatedly deflects the long cuts
        // should not keep the knight orbiting outside counter range forever.
        // Close the distance with the original dodgeable tell; a successful
        // precise parry still earns an opening.
        if guard >= 1.25
            && (2.85..=7.8).contains(&range)
            && self.velocity.length() < 1.2
            && self.last_move != WIND_DASH
            && wind == WIND_DASH
        {
            score += 24. * guard.min(2.5);
        }
        if retreat >= 1.25 && (3.5..=9.).contains(&range) && forward >= -0.5 {
            score += match wind {
                WIND_FANG => 10.,
                WIND_DASH => 6.,
                _ => 0.,
            };
        }
        if self.combo > 0 {
            // New two- and three-part variations in phases III–IV:
            // opposite blades -> delayed breaker, pursuit -> close sweep,
            // ring escape -> crossing seal. The geometry/range gate in
            // decide() is still authoritative; these are preferences only.
            score += match (self.last_move, wind) {
                (WIND_SLASH, WIND_CRESCENT) if range <= 2.65 => 16.,
                (WIND_CRESCENT, WIND_FALL | WIND_SLAM) if range <= FALL_RADIUS => 15.,
                (WIND_CRESCENT, WIND_REAP) if range <= REAP_REACH && self.orbit.abs() > 0.8 => 15.,
                (WIND_DASH | WIND_FANG, WIND_SPIN | WIND_REAP)
                    if range <= SPIN_RADIUS && self.orbit.abs() > 0.8 =>
                {
                    13.
                }
                (WIND_DASH | WIND_FANG, WIND_THRUST) if (2.25..=5.8).contains(&range) => 12.,
                (WIND_FALL, WIND_CROSS | WIND_CROWN) if last_outcome == DuelRead::RETREAT => 20.,
                (WIND_REAP | WIND_FALL, WIND_DASH | WIND_FANG)
                    if last_outcome == DuelRead::RETREAT && range > 3.2 =>
                {
                    12.
                }
                (WIND_CROSS | WIND_CROWN, WIND_REAP)
                    if range <= REAP_REACH
                        && matches!(
                            last_outcome,
                            DuelRead::WARDED | DuelRead::LEFT | DuelRead::RIGHT
                        ) =>
                {
                    13.
                }
                _ => 0.,
            };
        }
        // Keep a varied repertoire even when one successful move has high
        // base utility. Repetition across all six reads is not a new state.
        let recent = self
            .read
            .0
            .into_iter()
            .chain(self.read.1)
            .filter(|&v| v >> 4 != 0 && MOVES[usize::from(v >> 4) - 1].wind == wind)
            .count();
        score -= (recent.saturating_sub(1) as f32) * 3.5;
        if wind == self.last_move {
            score -= 5.;
        }
        score
    }

    fn decide(&mut self) {
        self.decisions = self.decisions.wrapping_add(1);
        let delta = direction(self.pos, self.player);
        let distance = delta.length();
        let forward = (self.velocity.x * delta.x + self.velocity.y * delta.y) / distance.max(0.01);
        let preferred = if self.read_side() != 0. {
            self.read_side() > 0.
        } else if self.orbit.abs() > 0.8 {
            self.orbit > 0.
        } else {
            self.decisions & 1 == 0
        };
        let left = self.open_flank(preferred);
        // Do not spend the whole duel sidestepping a player glued to our back.
        // The wide circular cut is a real, parryable radial contact.
        if distance <= SPIN_RADIUS
            && self.orbit.abs() >= 1.15
            && self.last_move != WIND_SPIN
            && !(self.phase >= 3
                && self.last_move != WIND_REAP
                && (self.read_side() != 0. || self.read.weighted(DuelRead::PARRIED) >= 1.25))
        {
            self.last_move = WIND_SPIN;
            self.yaw = delta.y.atan2(delta.x);
            self.start(
                WIND_SPIN,
                MOVES[3].warning - 0.04 * (self.combat_tier() - 1) as f32,
            );
            return;
        }
        if self.defense_cd <= 0. && self.pressure >= 1.55 {
            self.defense_cd = 3.3 - self.combat_tier() as f32 * 0.45;
            self.pressure = 0.;
            if distance > 2.6 {
                self.start(if left { DODGE_LEFT } else { DODGE_RIGHT }, 0.28);
            } else {
                self.start(GUARD, 0.66);
            }
            return;
        }
        // Two opposite diagonals. A successful parry replaces the strike
        // with STAGGER before the follow-up can be scheduled.
        if self.phase == 2 && self.combo == 1 && self.last_move == WIND_SLASH && distance <= 2.65 {
            self.last_move = WIND_CRESCENT;
            self.start(WIND_CRESCENT, 0.28);
            return;
        }
        // Keep pressure on retreating players without repeatedly casting from safety.
        let cast = self.magic_cd <= 0.
            && !matches!(
                self.last_move,
                WIND_CURSE | WIND_WAVE | WIND_CROWN | WIND_CLAWS | WIND_CROSS
            );
        // If the target keeps retreating after a spell, cut off the escape
        // lane. Never chain Fangs, or punish the first lateral dodge.
        let pursuit = self.phase >= 2
            && (!cast || self.phase >= 3 && self.read.weighted(DuelRead::RETREAT) >= 1.25)
            && self.last_move != WIND_FANG
            && (3.5..=9.).contains(&distance)
            && (forward > 1.1 || self.practiced(DuelRead::RETREAT) && forward >= 0.)
            && self.orbit.abs() < 1.3;
        if distance > 7.5 && (!cast || distance > 32.) && !pursuit {
            self.start(RUN, 0.32);
            return;
        }
        if self.combo == 0
            && distance < 2.7
            && self.orbit.abs() < 1.15
            && self.decisions % 4 == 0
            && (self.phase < 3 || self.read.weighted(DuelRead::PARRIED) < 1.25)
        {
            self.start(if left { LEFT } else { RIGHT }, 0.32);
            return;
        }
        // Score the attack repertoire against recent player behavior. Spacing,
        // retreat, circle-strafing and repeated parries change the preferred move.
        let mut scores = [
            if self.phase >= 2
                && self.combo == 0
                && distance < 2.15
                && self.last_move != WIND_CRESCENT
            {
                8.5
            } else if distance < 2.15 {
                3.
            } else {
                0.
            },
            2.7 + 1.8 * self.counters - self.orbit.abs(),
            if (2.25..=5.8).contains(&distance) {
                10.
            } else {
                forward * 1.7
            },
            1. + self.orbit.abs() * 1.6,
            if !cast {
                f32::NEG_INFINITY
            } else if distance > 7.5 {
                30.
            } else if distance > 4.5 {
                10. + forward
            } else {
                0.
            },
            if cast && distance <= 4.5 && (self.combo > 0 || self.pressure > 0.6) {
                4. + self.orbit.abs() + self.combat_tier() as f32
            } else {
                f32::NEG_INFINITY
            },
            // The riposte is reactive only. It cannot be selected without an incoming hit.
            f32::NEG_INFINITY,
            if distance > 5.8 {
                15.
            } else if distance > 2.25 {
                9.75 + forward
            } else {
                0.
            },
            if self.phase >= 2
                && cast
                && (CROWN_INNER_RADIUS + 0.25..=CROWN_OUTER_RADIUS).contains(&distance)
            {
                // Strong answer to backpedaling or orbiting just beyond the blade.
                12.8 + forward.max(0.) * 0.6 + self.orbit.abs() * 0.5
            } else {
                f32::NEG_INFINITY
            },
            if self.phase >= 3 && distance <= 3.6 {
                5.2 + self.counters * 2.0 + self.orbit.abs() * 0.8
            } else {
                f32::NEG_INFINITY
            },
            // Cut across a retreat or the middle of a long strafe. Never
            // repeat a spell, even after a long chase resets its cooldown.
            if self.phase >= 2
                && cast
                && (3.0..=CLAW_REACH).contains(&distance)
                && (forward > 0.9
                    || self.orbit.abs() > 1.3
                    || self.read_side() != 0.
                    || distance > 7.5)
            {
                34. + forward.max(0.)
            } else {
                f32::NEG_INFINITY
            },
            // A delayed landing punishes a habitual early guard. An escape
            // beyond the ring, or a parry on landing, still works.
            if self.phase >= 3
                && distance <= FALL_RADIUS
                && self.last_move != WIND_FALL
                && (self.last_move == WIND_CRESCENT
                    || self.combo >= 1
                    || self.pressure >= 0.8
                    || self.read.weighted(DuelRead::PARRIED) >= 1.25)
            {
                14. + self.counters
            } else {
                f32::NEG_INFINITY
            },
            if pursuit { 38. } else { f32::NEG_INFINITY },
            // Close the familiar lateral exit at the intersection. Don't
            // chase a ward specialist with spells when the blade can reach.
            if self.phase >= 2
                && cast
                && (2.35..=CROSS_REACH).contains(&distance)
                && (self.practiced(DuelRead::PARRIED)
                    || self.read_side() != 0.
                    || (distance - CROSS_BAR).abs() < 0.94
                    || self.decisions % 5 == 0)
            {
                let intercept = (distance + forward * 0.78 - CROSS_BAR).abs();
                if intercept < 0.93 {
                    36.
                } else {
                    16.
                }
            } else {
                f32::NEG_INFINITY
            },
            // A guard against magic, a sidestep or a repeated close orbit
            // opens the delayed sweep. A retreat has a real way out.
            if self.phase >= 3
                && distance <= REAP_REACH
                && self.last_move != WIND_REAP
                && (self.combo > 0
                    || self.orbit.abs() > 0.85
                    || self.read.0[0] & 15 == DuelRead::WARDED
                    || self.last_move == WIND_SPIN
                    || self.read.weighted(DuelRead::PARRIED) >= 1.25)
            {
                if self.read.0[0] & 15 == DuelRead::WARDED || self.read_side() != 0. {
                    25.
                } else {
                    12.
                }
            } else {
                f32::NEG_INFINITY
            },
        ];
        if self.phase == 4 {
            // Enable the fast opening at believable range, not at arbitrary
            // map coordinates. It still has its full original warning.
            if (1.35..=4.1).contains(&distance) && self.last_move != WIND_CRESCENT {
                scores[9] += 7.;
            }
            // Guard specialists can bait the heavy follow-up. It is a real
            // independent windup, never a hit on the first blade contact.
            if self.last_move == WIND_CRESCENT
                && self.combo > 0
                && distance <= 2.6
                && self.counters < 0.95
            {
                scores[1] += 23.;
            }
        }
        let mut best = f32::NEG_INFINITY;
        let mut selected = MOVES[0];
        for (index, attack) in MOVES.iter().enumerate() {
            if !scores[index].is_finite() {
                continue;
            }
            let variety = ((self.decisions.wrapping_add(index as u32)) % 4) as f32 * 0.38;
            let repeat = if attack.wind == self.last_move {
                3.
            } else {
                0.
            };
            let score = scores[index] + variety - repeat
                + self.late_exchange_score(*attack, distance, forward)
                + if self.phase == 4 {
                    self.read
                        .terminal_adjustment(index, distance, self.last_move)
                } else {
                    self.read.adjustment(index, distance)
                }
                + self.hunt_score(*attack);
            if score > best {
                selected = *attack;
                best = score;
            }
        }
        self.last_move = selected.wind;
        if matches!(
            selected.wind,
            WIND_CURSE | WIND_WAVE | WIND_CROWN | WIND_CLAWS | WIND_CROSS
        ) {
            self.magic_cd = 3.7 - self.combat_tier() as f32 * 0.55;
            if !matches!(selected.wind, WIND_CLAWS | WIND_CROSS) {
                self.say_once(match selected.wind {
                    WIND_CURSE => 13,
                    WIND_WAVE => 14,
                    _ => 21,
                });
            }
        } else if selected.wind == WIND_DASH {
            self.say_once(16);
        } else if selected.wind == WIND_CRESCENT {
            self.say_once(22);
        }
        self.start(selected.wind, self.warning_time(selected));
    }

    fn cut_duration(&self, s: Strike) -> f32 {
        if self.phase >= 2 && s.wind == WIND_SLASH {
            0.32
        } else {
            s.duration
        }
    }

    pub(crate) fn breaks_guard(&self) -> bool {
        // The Crescent becomes a dual-blade guard breaker in phase III.
        // Early/held guards buckle; the normal precise deflect stays intact.
        // Keep the legacy phase-I overhead and phase-II parry rules.
        self.phase != 2 && matches!(self.action, 11 | 46 | 56)
            || self.phase >= 3 && self.action == WIND_CRESCENT + 1
    }

    fn contact(&self, s: Strike) -> u16 {
        let delta = direction(self.pos, self.player);
        let d = delta.length();
        let (sin, cos) = self.yaw.sin_cos();
        if self.phase >= 3 && s.wind == WIND_CRESCENT {
            use dungeon_core::red_moon_floor::{DUAL_CRESCENT_HALF_ANGLE, DUAL_CRESCENT_REACH};
            // The second blade sweeps with the first, so crossing either
            // side of the widened frontal arc still creates one receipt.
            return if d <= DUAL_CRESCENT_REACH
                && delta.x * cos + delta.y * sin >= DUAL_CRESCENT_HALF_ANGLE.cos() * d
            {
                s.damage + 5 * (self.combat_tier() - 1) as u16
            } else {
                0
            };
        }
        if matches!(s.wind, WIND_CROSS | WIND_REAP) {
            let along = delta.x * cos + delta.y * sin;
            let across = delta.y * cos - delta.x * sin;
            let inside = if s.wind == WIND_CROSS {
                (along >= 0. && along <= s.reach && across.abs() <= CROSS_HALF)
                    || ((along - CROSS_BAR).abs() <= CROSS_HALF && across.abs() <= CROSS_SPAN)
            } else {
                d <= s.reach && along >= REAP_HALF_ANGLE.cos() * d
            };
            return if inside {
                s.damage + 5 * (self.combat_tier() - 1) as u16
            } else {
                0
            };
        }
        if s.wind == WIND_FANG {
            let along = delta.x * cos + delta.y * sin;
            let across = delta.y * cos - delta.x * sin;
            return if (0.0..=s.reach).contains(&along) && across.abs() <= fang_half_width(along) {
                s.damage + 5 * (self.combat_tier() - 1) as u16
            } else {
                0
            };
        }
        if s.wind == WIND_CLAWS {
            let along = delta.x * cos + delta.y * sin;
            let across = delta.y * cos - delta.x * sin;
            if !(0.0..=CLAW_REACH).contains(&along)
                || !CLAW_LANES
                    .iter()
                    .any(|lane| (across - lane).abs() <= CLAW_HALF_WIDTH)
            {
                return 0;
            }
            return s.damage + 5 * (self.combat_tier() - 1) as u16;
        }
        if s.wind == WIND_CROWN && d < CROWN_INNER_RADIUS {
            return 0;
        }
        if s.wind == WIND_CURSE && (delta.x * sin - delta.y * cos).abs() > CURSE_HALF_WIDTH {
            return 0;
        }
        if d <= s.reach && (s.min_dot < 0. || delta.x * cos + delta.y * sin >= s.min_dot * d) {
            s.damage + 5 * (self.combat_tier() - 1) as u16
        } else {
            0
        }
    }

    fn record_exchange(&mut self, s: Strike, damage: u16) {
        let delta = direction(self.pos, self.player);
        let (sin, cos) = self.yaw.sin_cos();
        let along = delta.x * cos + delta.y * sin;
        let across = delta.y * cos - delta.x * sin;
        let outcome = if damage > 0 {
            DuelRead::HIT
        } else if along
            > if self.phase >= 3 && s.wind == WIND_CRESCENT {
                dungeon_core::red_moon_floor::DUAL_CRESCENT_REACH
            } else {
                s.reach
            }
            && along > across.abs()
        {
            DuelRead::RETREAT
        } else if across > 0.5 {
            DuelRead::LEFT
        } else if across < -0.5 {
            DuelRead::RIGHT
        } else {
            DuelRead::EVADED
        };
        self.read.observe(s.wind, outcome);
    }

    fn regenerate(&mut self, dt: f32) {
        if self.delay > 0. || self.hp >= MAX_HP || self.regen >= REGEN_LIMIT {
            return;
        }
        // Save whole healing already paid out plus the fractional remainder.
        // Crossing a phase boundary never replenishes this reserve.
        let paid = self.regen as i32;
        self.regen = (self.regen + dt * (28. + 15. * self.combat_tier() as f32))
            .min(REGEN_LIMIT)
            .min((paid + MAX_HP - self.hp) as f32);
        self.hp += self.regen as i32 - paid;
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
            if self.elapsed >= self.duration && matches!(self.action, TRIBUTE | PARDON) {
                self.line += 1;
                self.start(self.action + 1, 3.);
            }
            if self.action == KNEEL && self.elapsed >= self.duration {
                self.start(OFFER, 1.5);
                self.line = 23;
                self.speech = 0.;
            }
            if self.defeated() && self.action != DEATH {
                self.line = 0;
            }
            return 0;
        }
        if self.locked() {
            self.player = player;
            self.elapsed = (self.elapsed + dt).min(self.duration);
            if self.elapsed >= self.duration || direction(self.pos, player).length() > 2.65 {
                self.start(STAGGER, 1.55);
            }
            return 0;
        }
        self.track(player, dt);
        if self.action == TALK {
            self.elapsed = (self.elapsed + dt) % self.duration;
            return 0;
        }
        if self.changing_phase() {
            // The animation advances on the saved encounter clock. The
            // knight cannot heal, hit or consume a second threshold here.
            if self.action != FINAL_BELL {
                self.altar_step(dt);
            }
            self.elapsed += dt;
            self.delay = (self.delay - dt).max(0.);
            if self.elapsed >= self.duration {
                self.speech = 0.;
                self.line = 0;
                self.start(RECOVER, 0.48);
            }
            return 0;
        }
        if self.cinematic() {
            self.ritual_tick(dt);
            return 0;
        }
        self.counter_cd = (self.counter_cd - dt).max(0.);
        self.magic_cd = (self.magic_cd - dt).max(0.);
        self.evade_cd = (self.evade_cd - dt).max(0.);
        self.pressure = (self.pressure - dt * 0.55).max(0.);
        self.counters = (self.counters - dt * 0.08).max(0.);
        self.defense_cd = (self.defense_cd - dt).max(0.);
        self.delay = (self.delay - dt).max(0.);
        let next_phase = if self.hp <= FINAL_BELL_HP {
            4
        } else if self.hp <= 30_000 {
            3
        } else if self.hp <= 66_000 {
            2
        } else {
            1
        };
        if next_phase > self.phase {
            self.phase += 1;
            self.line = if self.phase == 4 { 35 } else { self.phase + 3 };
            self.combo = 0;
            if self.phase == 4 {
                self.start(FINAL_BELL, 2.18);
            } else {
                let action = if self.phase == 2 { FLARE } else { ECLIPSE };
                let base = Self::bell_seconds(action);
                let [x, y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
                let distance = direction(self.pos, Vec2::new(x, y)).length();
                let walking = ((distance - ALTAR_ARRIVAL) / ALTAR_RUN_SPEED).max(0.);
                let extra = (walking - base * ALTAR_APPROACH_BEAT).max(0.);
                self.start(action, (base + extra).min(MAX_BELL_SECONDS));
            }
            self.speech = self.duration;
            return 0;
        }
        if self.phase < 4 {
            self.regenerate(dt);
        }
        if self.hp <= 8000 {
            self.say_once(18);
        } else if self.hp <= 25_000 {
            self.say_once(17);
        }
        if self.parries >= 3 {
            self.say_once(19);
        }
        if self.delay == 0. && self.hp < MAX_HP && self.regen < REGEN_LIMIT {
            self.say_once(20);
        }
        let old = self.elapsed;
        self.elapsed = (old + dt).min(self.duration);
        let mut damage = 0;
        match self.action {
            RECOVER
                if self.phase >= 2
                    && self.last_move == WIND_CRESCENT
                    && direction(self.pos, self.player).length() < 2.6 =>
            {
                let ease = |p: f32| p * p * (3. - 2. * p);
                let travel = 1.18 * (ease(self.progress()) - ease(old / self.duration));
                self.step(-travel / dt, 0., dt);
            }
            RUN => self.step(6.2 + self.combat_tier() as f32 * 0.8, 0., dt),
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
            WIND_CRESCENT => {
                // One bounded lateral feint during the first 45% of windup,
                // followed by a visible tell. Integrate displacement rather
                // than multiplying a peak velocity by variable frame time.
                let ease = |p: f32| {
                    let t = (p / 0.45).clamp(0., 1.);
                    t * t * (3. - 2. * t)
                };
                let sign = self.feint_sign();
                let travel = 0.94 * (ease(self.progress()) - ease(old / self.duration));
                self.step(0., sign * travel / dt, dt);
            }
            _ => {}
        }
        if let Some(s) = strike(self.action) {
            if self.action == s.wind {
                if self.elapsed >= self.duration {
                    let duration = self.cut_duration(s);
                    self.start(s.wind + 1, duration);
                }
            } else {
                let contact = s.contact * self.duration;
                if old < contact {
                    let speed = s.travel_speed();
                    let remaining = (direction(self.pos, self.player).length() - 0.92).max(0.);
                    self.step(
                        (remaining / dt).min(speed),
                        0.,
                        self.elapsed.min(contact) - old,
                    );
                    if self.elapsed >= contact {
                        damage = self.contact(s);
                        self.record_exchange(s, damage);
                    }
                }
                if self.elapsed >= self.duration {
                    self.combo += 1;
                    if self.combo < self.combo_limit() {
                        self.decide();
                    } else {
                        self.combo = 0;
                        self.start(RECOVER, 0.69 - 0.10 * self.combat_tier() as f32);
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
        if to.length() < 0.1 || (to.length() <= SPIN_RADIUS && self.orbit.abs() >= 1.15) {
            return;
        }
        self.yaw = to.y.atan2(to.x);
        let left = self.open_flank(if self.orbit.abs() > 0.3 {
            self.orbit < 0.
        } else {
            self.decisions & 1 == 0
        });
        self.evade_cd = 1.775 - 0.225 * self.combat_tier() as f32;
        self.defense_cd = self.defense_cd.max(self.evade_cd);
        self.start(if left { DODGE_LEFT } else { DODGE_RIGHT }, 0.27);
    }

    /// Lossless versioned campaign state. Version 4 retains the 32-word JNI layout.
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
            self.route
                | (self.spare << 2)
                | self.read.pack()
                | ((self.read.older() & 15) << 28) as i32,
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
            bits(self.counter_cd),
            bits(self.magic_cd),
            // v10 uses four free bits below the legacy item use counter.
            (self.spoken
                | (u32::from(self.intercepts) << 10)
                | (u32::from(self.protected_heal) << 13)
                | (u32::from(self.heal_uses) << 16)) as i32,
            (((self.read.older() >> 4) << 12) | Self::pack_parries(self.parries)) as i32,
        ]
    }

    fn pack_parries(parries: u32) -> u32 {
        // Beyond a realistic duel, preserve the minimum count and mod-four
        // cadence used by the rare blade lock instead of overflowing the save.
        if parries <= 4095 {
            parries
        } else {
            4092 | (parries & 3)
        }
    }

    pub fn restore(words: &[i32]) -> Option<Self> {
        if words.len() != 32
            || !matches!(
                words[0],
                LEGACY_TAG
                    | V2_TAG
                    | V3_TAG
                    | V4_TAG
                    | V5_TAG
                    | V6_TAG
                    | V7_TAG
                    | V8_TAG
                    | V9_TAG
                    | V10_TAG
                    | SAVE_TAG
            )
        {
            return None;
        }
        let f = |i: usize| f32::from_bits(words[i] as u32);
        if words[0] < V8_TAG && words[5] > 51 {
            return None;
        }
        if words[0] < V7_TAG && (words[5] > 49 || words[21] > WIND_FALL) {
            return None;
        }
        if words[0] == V5_TAG && (words[5] > 42 || words[21] > WIND_CRESCENT) {
            return None;
        }
        if words[0] < V5_TAG && (words[5] > 39 || words[14] > 25 || words[30] as u32 > 0x3ff) {
            return None;
        }
        let legacy = words[0] == LEGACY_TAG;
        if legacy && (!(0..=10_000).contains(&words[1]) || words[5] > 19 || words[14] > 9) {
            return None;
        }
        if words[0] == V2_TAG && (words[5] > 31 || words[14] > 20 || words[30] as u32 > 0xff) {
            return None;
        }
        if words[0] == V3_TAG && (words[5] > 35 || words[14] > 22) {
            return None;
        }
        let mut b = Self {
            hp: if legacy { words[1] * 10 } else { words[1] },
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
            route: words[15] & 3,
            spare: (words[15] >> 2) & 3,
            read: DuelRead::unpack(words[15], (words[0] >= SAVE_TAG).then_some(words[31]))?,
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
            counter_cd: f(28),
            magic_cd: f(29),
            spoken: words[30] as u32 & 0x3ff,
            intercepts: ((words[30] as u32 >> 10) & 7) as u8,
            protected_heal: words[30] & 0x2000 != 0,
            heal_uses: (words[30] as u32 >> 16) as u16,
            parries: if words[0] >= SAVE_TAG {
                words[31] as u32 & 0xfff
            } else {
                Self::pack_parries(words[31] as u32)
            },
        };
        let valid = (0..=MAX_HP).contains(&b.hp)
            && (1.5..=30.5).contains(&b.pos.x)
            && (1.5..=28.5).contains(&b.pos.y)
            && b.yaw.is_finite()
            && matches!(b.action, 1..=39 | 41..=FINAL_BELL)
            && (b.action != FINAL_BELL || b.phase == 4 && b.line == 35)
            && (b.action != ECLIPSE || b.phase == 3)
            && (b.hp == 0)
                == matches!(
                    b.action,
                    DEATH | KNEEL | OFFER | RELEASE | HANDOVER | TRIBUTE | PARDON | REWARD
                )
            && (b.action != OFFER || b.line == 23)
            && (b.action != RELEASE || matches!(b.line, 0 | 25))
            && (b.action != HANDOVER || matches!(b.line, 0 | 24))
            && (b.action == TALK) == matches!(b.line, 1..=4 | 30)
            && (b.line < 31 || b.action == b.line + 16 || b.action == FINAL_BELL && b.line == 35)
            && (!(TRIBUTE..=REWARD).contains(&b.action)
                || b.line == b.action - 16
                || (b.action == REWARD && b.line == 0 && b.defeated()))
            && (0.1..=if b.changing_phase() {
                MAX_BELL_SECONDS
            } else {
                3.
            })
                .contains(&b.duration)
            && (0.0..=b.duration).contains(&b.elapsed)
            && b.time.is_finite()
            && b.time >= 0.
            && (0.0..=32.).contains(&b.player.x)
            && (0.0..=30.).contains(&b.player.y)
            && b.velocity.x.abs() <= 6.01
            && b.velocity.y.abs() <= 6.01
            && (1..=if words[0] >= SAVE_TAG { 4 } else { 3 }).contains(&b.phase)
            && ((0..=33).contains(&b.line) || b.action == FINAL_BELL && b.line == 35)
            && (0..=2).contains(&b.route)
            && (0..=3).contains(&b.spare)
            && (words[0] >= V9_TAG || (0..=2).contains(&words[15]))
            && (b.spare != 1 || b.action == TALK && b.line == 1)
            && (0.0..=REGEN_LIMIT).contains(&b.regen)
            && (words[0] >= V10_TAG || (b.regen < 1. && words[30] & 0xfc00 == 0))
            && words[30] & 0xc000 == 0
            && b.intercepts <= MAX_INTERCEPTS
            && (!b.protected_heal || b.intercepts > 0)
            && [
                b.delay,
                b.pressure,
                b.flash,
                b.defense_cd,
                b.speech,
                b.counters,
                b.evade_cd,
                b.counter_cd,
                b.magic_cd,
            ]
            .iter()
            .all(|&v| (0.0..=7.).contains(&v))
            && matches!(
                b.last_move,
                0 | WIND_SLASH
                    | WIND_SLAM
                    | WIND_THRUST
                    | WIND_SPIN
                    | WIND_CURSE
                    | WIND_WAVE
                    | WIND_DASH
                    | WIND_COUNTER
                    | WIND_CROWN
                    | WIND_CRESCENT
                    | WIND_CLAWS
                    | WIND_FALL
                    | WIND_FANG
                    | WIND_CROSS
                    | WIND_REAP
            )
            && (0..=if b.phase == 4 && words[0] >= SAVE_TAG {
                3
            } else {
                2
            })
                .contains(&b.combo)
            && b.orbit.abs() <= 9.;
        if !valid {
            return None;
        }
        // An ongoing v1 duel has not yet played the mandatory disarm. Never
        // replay it for a defeated wolf or overwrite an unfinished conversation.
        if legacy && b.hp > 0 && b.action != TALK {
            b.engage();
        }
        Some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec3;
    const DT: f32 = 1. / 60.;
    const SPAWN: Vec2 = Vec2::new(15.5, 10.5);
    #[test]
    fn court_edges_and_corners_keep_the_boss_separate_after_clamping() {
        let positions = [1.35, 1.5, 1.7, 2., 15.5, 30., 30.5, 30.7];
        let rows = [1.35, 1.5, 1.7, 2., 14.5, 28., 28.5, 28.7];
        for x in positions {
            for y in rows {
                let player = Vec2::new(x, y);
                for a in 0..32 {
                    let angle = a as f32 * std::f32::consts::TAU / 32.;
                    let (sin, cos) = angle.sin_cos();
                    let wished = Vec2::new(x + cos * 0.19, y + sin * 0.19);
                    let old = Vec2::new(
                        (x + cos * 0.85).clamp(1.5, 30.5),
                        (y + sin * 0.85).clamp(1.5, 28.5),
                    );
                    let result = bounded_separation(wished, old, player, Vec2::new(cos, sin));
                    assert!((1.5..=30.5).contains(&result.x) && (1.5..=28.5).contains(&result.y));
                    assert!(
                        direction(player, result).length() >= 0.76999,
                        "{player:?} -> {result:?}"
                    );
                    assert_eq!(
                        result,
                        bounded_separation(wished, old, player, Vec2::new(cos, sin))
                    );
                }
            }
        }
        let player = Vec2::new(1.7, 1.7);
        let mirrored = Vec2::new(32. - player.x, 30. - player.y);
        let a = bounded_separation(
            Vec2::new(1.45, 1.5),
            Vec2::new(2.2, 1.5),
            player,
            Vec2::new(1., 0.),
        );
        let b = bounded_separation(
            Vec2::new(32. - 1.45, 30. - 1.5),
            Vec2::new(32. - 2.2, 30. - 1.5),
            mirrored,
            Vec2::new(-1., 0.),
        );
        assert!((a.x + b.x - 32.).abs() < 0.0001 && (a.y + b.y - 30.).abs() < 0.0001);
    }

    #[test]
    fn healing_rush_never_interrupts_a_stun_or_steals_the_item() {
        let mut b = RedMoonBoss::new();
        b.phase = 2;
        b.line = 0;
        b.hp = 50000;
        b.velocity = Vec2::new(0., -2.);
        b.start(STAGGER, 1.);
        assert!(!b.intercept(true));
        assert_eq!(b.action, STAGGER);
        b.start(RUN, 0.3);
        assert!(!b.intercept(false));
        assert_eq!(b.action, WIND_DASH);
        assert!(b.attack_lead().unwrap() > 0.42);
        assert_eq!(b.hp, 50000);
        assert_eq!(RedMoonBoss::restore(&b.save()).unwrap().save(), b.save());
    }

    #[test]
    fn rapid_jabs_trigger_one_counter_and_cross_cut_can_be_interrupted() {
        let mut b = RedMoonBoss::new();
        b.phase = 2;
        b.line = 0;
        b.hp = 50000;
        b.player = Vec2::new(15.5, 16.);
        b.start(RUN, 0.3);
        for _ in 0..2 {
            assert!(b.hit_melee(10, false) > 0);
        }
        assert_eq!(b.hit_melee(10, false), 0);
        assert_eq!(b.action, WIND_COUNTER);
        assert!(b.hit_melee(10, false) > 0);
        b.pressure = 0.;
        b.combo = 1;
        b.last_move = WIND_SLASH;
        b.decide();
        assert_eq!(b.action, WIND_CRESCENT);
        b.start(WIND_CRESCENT + 1, MOVES[9].duration);
        b.parried();
        assert_eq!(b.action, STAGGER);
    }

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
    fn cross_uses_two_finite_bars_and_a_ward_while_reap_can_be_parried() {
        let mut b = RedMoonBoss::new();
        b.phase = 3;
        b.pos = Vec2::new(10., 10.);
        b.yaw = 0.;
        let cross = strike(WIND_CROSS).unwrap();
        b.start(CROSS_HIT, cross.duration);
        b.player = Vec2::new(10. + CROSS_BAR, 14.);
        assert_eq!(b.contact(cross), 52);
        assert_eq!(b.ward(52), 26);
        b.parried();
        assert_eq!(b.action, CROSS_HIT);
        for (x, y, hit) in [
            (3., 2., false),
            (7., 0.4, true),
            (10.2, 0., false),
            (CROSS_BAR, 5., false),
            (-1., 0., false),
        ] {
            b.player = Vec2::new(10. + x, 10. + y);
            assert_eq!(b.contact(cross) > 0, hit);
        }
        let reap = strike(WIND_REAP).unwrap();
        b.start(WIND_REAP + 1, reap.duration);
        b.elapsed = reap.duration * 0.6;
        b.player = Vec2::new(7., 10.);
        assert_eq!(b.contact(reap), 0);
        b.player = Vec2::new(10., 13.);
        assert_eq!(b.contact(reap), 58);
        assert_eq!(b.judgment((b.action, 0.4)), Some((REAP_CONTACT, 1)));
        b.parried();
        assert_eq!(b.action, STAGGER);
    }

    #[test]
    fn alternating_escapes_and_a_ward_change_the_next_commitment() {
        let mut b = RedMoonBoss::new();
        b.pos = Vec2::new(10., 10.);
        b.player = Vec2::new(10. + CROSS_BAR, 10.);
        b.phase = 2;
        b.magic_cd = 0.;
        for side in [DuelRead::LEFT, DuelRead::RIGHT, DuelRead::LEFT] {
            b.read.observe(WIND_SLAM, side);
        }
        assert_eq!(b.read.side(), -1.);
        b.decide();
        assert_eq!(b.action, WIND_CROSS);
        b.phase = 3;
        b.player.x = 12.7;
        b.read.observe(WIND_CROSS, DuelRead::WARDED);
        b.decide();
        assert_eq!(b.action, WIND_REAP);
        b.elapsed = b.duration * 0.47;
        let yaw = b.yaw;
        b.track(Vec2::new(11., 12.), DT);
        assert_eq!(b.yaw, yaw);
    }

    #[test]
    fn third_bell_dual_crescent_widens_contact_and_guard_pressure_reaches_stationary_player() {
        use dungeon_core::red_moon_floor::{DUAL_CRESCENT_HALF_ANGLE, DUAL_CRESCENT_REACH};
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.pos = Vec2::new(10., 10.);
        b.yaw = 0.;
        let crescent = strike(WIND_CRESCENT).unwrap();
        for phase in [2, 3, 4] {
            b.phase = phase;
            b.hp = [100_000, 50_000, 24_000, 12_000][phase as usize - 1];
            b.start(WIND_CRESCENT + 1, crescent.duration);
            for sign in [-1., 1.] {
                let a = sign * (DUAL_CRESCENT_HALF_ANGLE - 0.02);
                b.player = Vec2::new(10. + 3.2 * a.cos(), 10. + 3.2 * a.sin());
                assert_eq!(b.contact(crescent) > 0, phase >= 3);
                let a = sign * (DUAL_CRESCENT_HALF_ANGLE + 0.05);
                b.player = Vec2::new(10. + 2.4 * a.cos(), 10. + 2.4 * a.sin());
                assert_eq!(b.contact(crescent), 0);
            }
            b.player = Vec2::new(10. + DUAL_CRESCENT_REACH + 0.01, 10.);
            assert_eq!(b.contact(crescent), 0);
            assert_eq!(b.breaks_guard(), phase >= 3);
        }
        b.phase = 3;
        b.hp = 24000;
        b.player = Vec2::new(13.78, 10.);
        b.last_move = WIND_REAP;
        b.read.observe(WIND_REAP, DuelRead::PARRIED);
        b.read.observe(WIND_CROSS, DuelRead::HIT);
        b.read.observe(WIND_REAP, DuelRead::PARRIED);
        b.read.observe(WIND_CROSS, DuelRead::HIT);
        b.read.observe(WIND_REAP, DuelRead::PARRIED);
        b.read.observe(WIND_CROSS, DuelRead::HIT);
        b.decide();
        assert_eq!(b.action, WIND_DASH);
        let lead = b.attack_lead().unwrap();
        assert!(lead > 0.4);
        let copy = RedMoonBoss::restore(&b.save()).unwrap();
        assert_eq!(copy, b);
    }

    #[test]
    fn third_bell_expands_followup_routes_and_retains_the_fourth_combo_checkpoint() {
        let mut b = RedMoonBoss::new();
        b.phase = 3;
        b.hp = 24_000;
        b.line = 0;
        b.combo = 1;
        b.last_move = WIND_SLASH;
        let crescent = strike(WIND_CRESCENT).unwrap();
        let slam = strike(WIND_SLAM).unwrap();
        assert!(b.late_exchange_score(crescent, 2., 0.) > b.late_exchange_score(slam, 2., 0.));
        b.last_move = WIND_CRESCENT;
        let fall = strike(WIND_FALL).unwrap();
        assert!(b.late_exchange_score(fall, 2., 0.) > b.late_exchange_score(crescent, 2., 0.));
        b.last_move = WIND_FANG;
        let thrust = strike(WIND_THRUST).unwrap();
        assert!(b.late_exchange_score(thrust, 4., 1.) > b.late_exchange_score(slam, 4., 1.));
        b.last_move = WIND_FALL;
        b.read.observe(WIND_FALL, DuelRead::RETREAT);
        let cross = strike(WIND_CROSS).unwrap();
        assert!(b.late_exchange_score(cross, 4., 0.) > b.late_exchange_score(slam, 4., 0.));
        b.phase = 4;
        b.hp = 12000;
        b.combo = 3;
        b.start(WIND_DASH, 0.4);
        assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
    }

    #[test]
    fn both_bells_restore_mid_shot_without_damage_regen_or_retrigger() {
        let mut b = RedMoonBoss::new();
        b.start(RUN, 0.35);
        for (hp, shot) in [(66000, FLARE), (30000, ECLIPSE)] {
            b.hp = hp;
            b.tick(DT, SPAWN);
            assert_eq!(b.action, shot);
            for _ in 0..60 {
                assert_eq!(b.tick(DT, SPAWN), 0);
            }
            assert!(b.cinematic());
            assert_eq!(b.hit(1000), 0);
            let mut copy = RedMoonBoss::restore(&b.save()).unwrap();
            for _ in 0..180 {
                assert_eq!(b.tick(DT, SPAWN), 0);
                copy.tick(DT, SPAWN);
                assert_eq!(b, copy);
                if !b.cinematic() {
                    break;
                }
            }
            assert_eq!((b.hp, b.action), (hp, RECOVER));
            b.tick(DT, SPAWN);
            assert!(!b.cinematic());
        }
    }

    #[test]
    fn theft_sequence_restores_and_respects_duel_boundaries() {
        let mut b = RedMoonBoss::new();
        assert!(!b.intercept(true));
        assert_eq!(b.heal_uses, 0);
        b.start(RUN, 1.);
        b.line = 0;
        let mut old = b.save();
        old[0] = V4_TAG;
        b = RedMoonBoss::restore(&old).unwrap();
        assert!(!b.intercept(false));
        assert!(!b.intercept(true));
        let mut hits = 0;
        let original = b;
        for i in 0..1000 {
            b = original;
            b.hp = 90000;
            b.time = i as f32;
            let mut copy = RedMoonBoss::restore(&b.save()).unwrap();
            let kit = i % 2 == 0;
            let hit = b.intercept(kit);
            assert_eq!(copy.intercept(kit), hit);
            assert_eq!(copy.save(), b.save());
            if hit {
                hits += 1;
                assert_eq!(b.hp, if kit { 90300 } else { 90500 });
            }
        }
        assert!((210..290).contains(&hits));
        let before = b.hp;
        assert!(b.reject_grant());
        assert_eq!(b.hp, before);
        b.hp = 0;
        b.start(OFFER, 1.);
        assert!(!b.intercept(true));
        assert!(b.reject_grant());
        assert_eq!(b.hp, 0);
    }

    #[test]
    fn unlimited_supplies_and_reloads_cannot_reset_the_seven_thousand_ceiling() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.hp = 12000;
        for i in 0..600 {
            b.start(RUN, 1.);
            b.time = i as f32;
            if b.intercept(false) {
                assert!(i >= 2);
                assert!(b.protected_heal);
                b = RedMoonBoss::restore(&b.save()).unwrap();
                b.start(RUN, 1.);
                assert!(!b.intercept(true));
                assert!(!b.protected_heal);
            }
            b.phase = 1 + i % 3;
            b.regenerate(0.45);
            b = RedMoonBoss::restore(&b.save()).unwrap();
        }
        assert_eq!(b.intercepts, MAX_INTERCEPTS);
        assert_eq!((b.hp, b.regen), (19000, REGEN_LIMIT));
        b.hp -= 100;
        b.regenerate(1.);
        assert_eq!(b.hp, 18900);
        let mut corrupt = b.save();
        corrupt[30] |= 7 << 10;
        assert!(RedMoonBoss::restore(&corrupt).is_none());
    }

    #[test]
    fn no_theft_during_telegraphs_or_stagger_and_v9_story_survives_migration() {
        let mut b = RedMoonBoss::new();
        b.offer_spare();
        b.choose(1);
        let mut old = b.save();
        old[0] = V9_TAG;
        let mut b = RedMoonBoss::restore(&old).unwrap();
        assert!(b.borrowed());
        b.hp = 50000;
        b.heal_uses = 2;
        for action in [STAGGER, BLADE_LOCK, WIND_FANG, WIND_SPIN + 1, 41, 42] {
            b.start(action, 1.);
            for _ in 0..128 {
                assert!(!b.intercept(true));
            }
            assert_eq!(b.action, action);
        }
        assert_eq!(b.hp, 50000);
    }

    #[test]
    fn kneeling_knight_holds_offer_and_both_endings_resume_exactly() {
        for choice in [1, 2] {
            let mut b = RedMoonBoss::new();
            b.line = 0;
            b.start(RUN, 0.2);
            b.hit(u16::MAX);
            b.hit(u16::MAX);
            assert_eq!(b.action, KNEEL);
            for _ in 0..300 {
                assert_eq!(b.tick(DT, SPAWN), 0);
                assert!(!b.defeated());
                assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
            }
            assert_eq!(b.action, OFFER);
            assert_eq!(b.progress(), 1.);
            assert_eq!(b.line, 23);
            for _ in 0..600 {
                b.tick(DT, SPAWN);
            }
            assert!(b.sealed() && b.cinematic() && !b.defeated());
            b.choose(choice);
            assert_eq!(b.action, if choice == 1 { HANDOVER } else { RELEASE });
            assert!(!b.freed());
            for _ in 0..240 {
                let mut restored = RedMoonBoss::restore(&b.save()).unwrap();
                b.tick(DT, SPAWN);
                restored.tick(DT, SPAWN);
                assert_eq!(b, restored);
            }
            assert!(b.defeated() && !b.sealed() && !b.cinematic());
            assert_eq!(b.freed(), choice == 2);
            assert_eq!(
                RedMoonBoss::restore(&b.save()).unwrap().freed(),
                choice == 2
            );
        }
    }

    #[test]
    fn sustained_close_circle_triggers_radial_reprisals_in_every_phase() {
        for phase in 1..=3 {
            for sign in [-1., 1.] {
                for speed in [2.1, 3.9] {
                    let mut b = RedMoonBoss::new();
                    b.phase = phase;
                    b.hp = [100_000, 50_000, 20_000][phase as usize - 1];
                    b.line = 0;
                    b.start(RUN, 0.2);
                    let mut hits = 0;
                    let mut spins = 0;
                    for k in 0..600 {
                        let angle = sign * k as f32 * DT * speed;
                        let player =
                            Vec2::new(b.pos.x + 1.65 * angle.cos(), b.pos.y + 1.65 * angle.sin());
                        let previous = b.action;
                        hits += usize::from(b.tick(DT, player) > 0);
                        if b.action == WIND_SPIN && previous != WIND_SPIN {
                            spins += 1;
                        }
                    }
                    assert!(
                    spins >= 2 && hits >= 3,
                    "phase={phase}, sign={sign}, speed={speed}: {spins} spins / {hits} contacts"
                );
                }
            }
        }
    }

    #[test]
    fn tracks_real_crosshair_then_slips_and_can_be_retargeted() {
        let mut b = RedMoonBoss::new();
        aim(&mut b, 0., 0.);
        assert_eq!(b.action, TALK);
        b.choose(1);
        b.choose(2);
        for _ in 0..278 {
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
                assert_eq!(b.dialogue(), 10);
            } else {
                assert_eq!(b.hit(u16::MAX), 0);
            }
            let mut stages = [false; 3];
            let mut last_dust = 0.;
            while b.cinematic() {
                assert!(b.sealed());
                assert_eq!(b.dialogue(), b.action - 10);
                stages[(b.action - 20) as usize] = true;
                assert_eq!(b.hit_melee(70, true), 0);
                assert_eq!(b.hp, 100_000);
                assert!(b.ritual_dust() >= last_dust);
                last_dust = b.ritual_dust();
                assert_eq!(b.tick(DT, SPAWN), 0);
            }
            assert_eq!(stages, [true; 3]);
            assert_eq!(b.ritual_dust(), 1.);
            assert_eq!(b.hit(u16::MAX), u16::MAX);
            assert_eq!(b.hit(u16::MAX), 34465);
            assert!(b.sealed());
            assert_eq!(b.dialogue(), end);
            assert!(!b.defeated());
            aim(&mut b, 0., 0.);
            assert_eq!(b.action, KNEEL);
            for _ in 0..500 {
                if b.action == OFFER {
                    b.choose(1);
                }
                assert_eq!(b.tick(DT, SPAWN), 0);
            }
            assert_eq!(b.hit(5), 0);
            assert!(b.defeated());
            assert!(!b.sealed());
            assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
        }
    }

    #[test]
    fn damage_interrupts_regeneration_and_enrage_never_reverts() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.start(RUN, 0.32);
        assert_eq!(b.hit(4250), 34000);
        for _ in 0..150 {
            b.tick(DT, SPAWN);
        }
        assert_eq!((b.hp, b.phase()), (66000, 2));
        for _ in 0..74 {
            b.tick(DT, SPAWN);
        }
        assert!((66055..=66059).contains(&b.hp));
        assert_eq!(b.phase(), 2);
        b.hit(5000);
        b.tick(DT, SPAWN);
        assert_eq!(b.phase(), 3);
        assert_eq!(b.action, ECLIPSE);
        let hp = b.hp;
        for _ in 0..150 {
            b.tick(DT, SPAWN);
        }
        assert_eq!(b.hp, hp);
    }

    #[test]
    fn both_weapon_transitions_walk_to_the_same_center_and_restore_mid_approach() {
        for phase in [2, 3] {
            let mut b = RedMoonBoss::new();
            b.phase = phase - 1;
            b.hp = if phase == 2 { 66_000 } else { 30_000 };
            b.line = 0;
            b.pos = Vec2::new(27., 25.);
            b.start(RUN, 0.32);
            let player = Vec2::new(7., 7.);
            assert_eq!(b.tick(DT, player), 0);
            assert_eq!(b.phase(), phase);
            assert!(b.duration > RedMoonBoss::bell_seconds(b.action));
            let mut restored = None;
            let mut ticks = 0;
            while b.changing_phase() {
                assert_eq!(b.tick(DT, player), 0);
                assert!((0.0..=1.0).contains(&b.weapon_stage_progress()));
                if let Some(copy) = &mut restored {
                    let copy: &mut RedMoonBoss = copy;
                    assert_eq!(copy.tick(DT, player), 0);
                    assert_eq!(*copy, b);
                } else if ticks == 20 {
                    restored = RedMoonBoss::restore(&b.save());
                    assert!(restored.is_some());
                }
                ticks += 1;
                assert!(ticks < 500);
            }
            let [x, y] = dungeon_core::red_moon_floor::DUEL_WEAPON_ALTAR;
            assert!(direction(b.pos, Vec2::new(x, y)).length() < 0.61);
        }
    }

    #[test]
    fn last_bell_starts_at_15000_and_cannot_replenish_health_or_deal_damage() {
        let mut b = RedMoonBoss::new();
        b.phase = 3;
        b.hp = FINAL_BELL_HP + 1;
        b.line = 0;
        b.pos = Vec2::new(22., 21.);
        b.start(RUN, 0.32);
        b.tick(DT, SPAWN);
        assert_eq!(b.phase(), 3);
        b.hp = FINAL_BELL_HP;
        b.tick(DT, SPAWN);
        assert_eq!((b.phase(), b.action, b.dialogue()), (4, FINAL_BELL, 35));
        let pos = b.pos;
        while b.action == FINAL_BELL {
            assert_eq!(b.tick(DT, SPAWN), 0);
            assert_eq!(b.pos, pos);
            assert_eq!(b.hp, FINAL_BELL_HP);
            assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
        }
        for _ in 0..180 {
            b.tick(DT, SPAWN);
        }
        assert_eq!(b.phase(), 4);
        assert_eq!(b.hp, FINAL_BELL_HP);
        assert_eq!(b.combat_tier(), 3);
    }

    #[test]
    fn six_real_outcomes_survive_save_and_the_seventh_evicts_the_oldest() {
        let mut b = RedMoonBoss::new();
        let responses = [
            DuelRead::HIT,
            DuelRead::EVADED,
            DuelRead::LEFT,
            DuelRead::RIGHT,
            DuelRead::RETREAT,
            DuelRead::PARRIED,
            DuelRead::WARDED,
        ];
        for (i, response) in responses.into_iter().enumerate() {
            b.read.observe(MOVES[i].wind, response);
        }
        let decoded = RedMoonBoss::restore(&b.save()).unwrap();
        assert_eq!(decoded.read, b.read);
        assert_eq!(decoded.read.0.map(|v| v & 15), [7, 6, 5]);
        assert_eq!(decoded.read.1.map(|v| v & 15), [4, 3, 2]);
        let mut old = b.save();
        old[0] = V10_TAG;
        old[15] &= 0x0fff_ffff;
        old[31] = 19;
        let migrated = RedMoonBoss::restore(&old).unwrap();
        assert_eq!(migrated.read.0, b.read.0);
        assert_eq!(migrated.read.1, [0; 3]);
        assert_eq!(migrated.parries, 19);
    }

    #[test]
    fn phase_four_adapts_to_changed_habits_and_penalizes_wasted_attacks() {
        let mut read = DuelRead::default();
        let crescent = MOVES.iter().position(|s| s.wind == WIND_CRESCENT).unwrap();
        let curse = MOVES.iter().position(|s| s.wind == WIND_CURSE).unwrap();
        for _ in 0..3 {
            read.observe(WIND_SLASH, DuelRead::PARRIED);
        }
        assert!(read.terminal_adjustment(crescent, 2.2, WIND_SLASH) > 15.);
        for _ in 0..3 {
            read.observe(WIND_CURSE, DuelRead::WARDED);
        }
        assert!(read.terminal_adjustment(curse, 4., WIND_THRUST) < -20.);
        for _ in 0..3 {
            read.observe(WIND_REAP, DuelRead::RIGHT);
        }
        assert_eq!(read.terminal_side(), -1.);
        for _ in 0..3 {
            read.observe(WIND_SLASH, DuelRead::LEFT);
        }
        assert_eq!(read.terminal_side(), 1.);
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
                let target = if s.wind == WIND_CROWN {
                    Vec2::new(15.5, 14.5)
                } else {
                    Vec2::new(15.5, 16.)
                };
                let damage = b.tick(DT, target);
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
        let mut phases = [false; 4];
        for frame in 0..(60 * 600) {
            let old = b.action;
            aim(&mut b, 0., 0.);
            if old != b.action && matches!(b.action, DODGE_LEFT | DODGE_RIGHT) {
                sidesteps += 1;
            }
            if b.tick(DT, SPAWN) > 0 && !b.magic_contact() {
                b.parried();
                if direction(SPAWN, b.pos).length() <= 2.45 {
                    counter_at = Some(frame + 58);
                }
            }
            phases[b.phase() as usize - 1] = true;
            if counter_at == Some(frame) {
                assert_eq!(b.action, STAGGER);
                assert!(direction(SPAWN, b.pos).length() <= 2.45);
                b.hit(70);
            }
            if b.action == OFFER {
                b.choose(1);
            }
            if b.defeated() {
                break;
            }
        }
        assert!(sidesteps > 1);
        assert_eq!(phases, [true; 4], "{b:?}");
        assert!(b.defeated(), "{b:?}");
    }

    #[test]
    fn pressure_guard_break_and_adaptive_attack_selection() {
        let mut b = RedMoonBoss::new();
        b.player = Vec2::new(15.5, 16.);
        b.line = 0;
        b.start(RUN, 0.22);
        b.hit(20);
        b.hit(20);
        b.decide();
        assert_eq!(b.action, GUARD);
        assert_eq!(b.hit(20), 32);
        assert_eq!(b.hit(54), 432);
        assert_eq!(b.action, STAGGER);
        b.orbit = 3.;
        b.magic_cd = 2.;
        b.decide();
        assert_eq!(b.action, WIND_SPIN);
        b.orbit = 0.;
        b.counters = 3.;
        b.decide();
        assert_eq!(b.action, WIND_SLAM);
        b.player = Vec2::new(15.5, 13.);
        b.combo = 1;
        b.decide();
        assert_eq!(b.action, WIND_DASH);
        b.decide();
        assert_eq!(b.action, WIND_THRUST);
    }

    #[test]
    fn legacy_migration_preserves_ratio_choices_and_defeat_without_replaying_completed_fights() {
        let mut v1 = RedMoonBoss::new().save();
        v1[0] = LEGACY_TAG;
        v1[1] = 10_000;
        v1[14] = 2;
        v1[15] = 1;
        let intro = RedMoonBoss::restore(&v1).unwrap();
        assert_eq!((intro.hp, intro.line, intro.route), (MAX_HP, 2, 1));
        v1[1] = 3215;
        v1[5] = RUN;
        v1[14] = 0;
        v1[13] = 2;
        let live = RedMoonBoss::restore(&v1).unwrap();
        assert_eq!((live.hp, live.phase(), live.action), (32_150, 2, RAISE));
        v1[1] = 0;
        v1[5] = DEATH;
        v1[6] = v1[7];
        let dead = RedMoonBoss::restore(&v1).unwrap();
        assert!(dead.defeated());
        v1[1] = i32::MAX;
        assert!(RedMoonBoss::restore(&v1).is_none());
    }

    #[test]
    fn slow_heavy_attack_is_countered_but_a_parry_preserves_a_riposte() {
        let mut b = RedMoonBoss::new();
        b.player = Vec2::new(15.5, 16.);
        b.line = 0;
        b.start(GUARD, 0.42);
        assert_eq!(b.hit_melee(54, true), 0);
        assert_eq!(b.action, WIND_COUNTER);
        assert_eq!(b.line, 15);
        assert!(b.attack_lead().unwrap() < 0.31);
        assert_eq!(b.hit_melee(54, true), 432);
        b.parried();
        assert_eq!(b.action, STAGGER);
        assert_eq!(b.hit_melee(70, true), 840);
    }

    #[test]
    fn red_magic_locks_a_line_or_a_ring_and_honors_range() {
        let mut b = RedMoonBoss::new();
        b.player = Vec2::new(15.5, 3.);
        b.line = 0;
        b.decide();
        assert_eq!(b.action, WIND_CURSE);
        assert_eq!(b.line, 13);
        b.start(WIND_CURSE + 1, 0.4);
        assert!(b.magic_contact());
        assert!(b.contact(MOVES[4]) > 0);
        b.player.x += 0.66;
        assert_eq!(b.contact(MOVES[4]), 0);
        b.magic_cd = 0.;
        b.last_move = WIND_DASH;
        b.player = Vec2::new(15.5, 16.);
        b.combo = 1;
        b.line = 0;
        b.decide();
        assert_eq!(b.action, WIND_WAVE);
        assert_eq!(b.line, 14);
        b.start(WIND_WAVE + 1, 0.52);
        assert!(b.magic_contact());
        b.player = Vec2::new(15.5, 13.);
        assert!(b.contact(MOVES[5]) > 0);
        b.player.y -= 0.01;
        assert_eq!(b.contact(MOVES[5]), 0);
    }
    #[test]
    fn crown_punishes_midrange_but_has_two_safe_zones_and_exactly_one_contact() {
        let mut b = RedMoonBoss::new();
        b.phase = 2;
        b.hp = 50_000;
        b.line = 0;
        b.player = Vec2::new(15.5, 14.5);
        b.decide();
        assert_eq!(b.action, WIND_CROWN);
        assert_eq!(b.line, 21);
        let s = strike(b.action).unwrap();
        b.start(CROWN_CONTACT_ACTION, s.duration);
        assert!(b.magic_contact());
        for (distance, hit) in [
            (0.9, false),
            (2.09, false),
            (2.12, true),
            (5.55, true),
            (5.61, false),
        ] {
            b.player = Vec2::new(b.pos.x, b.pos.y - distance);
            assert_eq!(b.contact(s) > 0, hit, "radius {distance}");
        }
        let actor = Vec2::new(15.5, 14.5);
        let mut hits = 0;
        for _ in 0..60 {
            let old = b.action;
            let mut restored = RedMoonBoss::restore(&b.save()).expect("v3 checkpoint");
            let damage = b.tick(DT, actor);
            assert_eq!(restored.tick(DT, actor), damage);
            assert_eq!(restored, b);
            hits += usize::from(damage > 0);
            if old != b.action {
                break;
            }
        }
        assert_eq!(hits, 1);
    }

    #[test]
    fn final_phase_feint_moves_then_commits_and_can_be_deflected() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.hp = 20_000;
        b.phase = 3;
        b.counters = 3.;
        b.magic_cd = 2.;
        b.player = Vec2::new(15.5, 15.5);
        b.decide();
        assert_eq!(b.action, WIND_CRESCENT);
        assert_eq!(b.line, 22);
        let player = b.player;
        let before = b.pos;
        for _ in 0..24 {
            b.tick(DT, player);
        }
        assert!(direction(before, b.pos).length() > 0.55);
        assert_eq!(b.action, WIND_CRESCENT);
        let committed = b.yaw;
        let pos = b.pos;
        b.tick(DT, Vec2::new(17., 15.5));
        assert_eq!(b.yaw, committed);
        assert_eq!(b.pos, pos);
        b.parried();
        assert_eq!(b.action, STAGGER);
        assert!(b.hit_melee(54, true) > 0);
    }

    #[test]
    fn the_knight_learns_a_side_then_forgets_it_and_respects_the_lock() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.yaw = 0.;
        b.start(RUN, 0.32);
        b.player = Vec2::new(b.pos.x + 1.4, b.pos.y + 1.3);
        let attack = MOVES[2];
        for _ in 0..2 {
            b.record_exchange(attack, 0);
        }
        assert_eq!(b.read.side(), 1.);
        assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
        b.player.y = b.pos.y;
        b.decide();
        assert_eq!(b.action, WIND_SPIN);
        b.start(WIND_THRUST, 0.5);
        b.track(b.player, DT);
        assert!(b.yaw > 0.);
        b.elapsed = 0.46;
        let locked = b.yaw;
        b.track(Vec2::new(b.player.x, b.player.y - 1.), DT);
        assert_eq!(b.yaw, locked);
        for _ in 0..3 {
            b.record_exchange(attack, 0);
        }
        assert_eq!(b.read.side(), -1.);
        b.pos.y = 28.4;
        b.yaw = 0.;
        assert!(!b.open_flank(true));
        b.pos.y = 1.6;
        assert!(b.open_flank(false));
    }

    #[test]
    fn parry_history_changes_the_next_attack_and_is_checked_on_restore() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.start(WIND_THRUST + 1, 0.5);
        b.player = Vec2::new(b.pos.x + 3.4, b.pos.y);
        b.magic_cd = 2.;
        let mut fresh = b;
        fresh.decide();
        assert_eq!(fresh.action, WIND_THRUST);
        for _ in 0..2 {
            b.start(WIND_THRUST + 1, 0.5);
            b.record_exchange(MOVES[2], 24);
            b.parried();
        }
        b.decide();
        assert_eq!(b.action, WIND_DASH);
        let mut save = b.save();
        assert_eq!(RedMoonBoss::restore(&save), Some(b));
        save[15] |= 1 << 30;
        assert!(RedMoonBoss::restore(&save).is_none());
        let mut opening = RedMoonBoss::new();
        opening.offer_spare();
        opening.hit(30);
        assert!(opening.cinematic() && !opening.borrowed());
        assert_eq!(opening.dialogue(), 10);
        assert_eq!(RedMoonBoss::restore(&opening.save()), Some(opening));
    }

    #[test]
    fn judgment_only_fires_once_at_heavy_contact() {
        let mut b = RedMoonBoss::new();
        b.player = Vec2::new(b.pos.x + 1., b.pos.y);
        b.yaw = 0.;
        b.phase = 3;
        for m in MOVES {
            b.start(m.wind + 1, m.duration);
            b.elapsed = (m.contact + 0.01) * m.duration;
            let result = b.judgment((b.action, 0.));
            if matches!(b.action, 11 | 19 | 30 | 35 | 51 | 56) {
                assert!(result.is_some(), "{}", b.action);
            } else {
                assert!(result.is_none())
            }
            assert!(b.judgment((b.action, b.progress())).is_none());
        }
    }

    #[test]
    fn fourth_close_parry_locks_then_releases_on_the_same_tick_after_restore() {
        let mut b = RedMoonBoss::new();
        b.phase = 2;
        b.hp = 45000;
        b.line = 0;
        b.parries = 3;
        b.player = Vec2::new(b.pos.x, b.pos.y - 1.4);
        b.start(WIND_SLASH + 1, 0.5);
        b.elapsed = 0.20;
        assert!(b.judgment((b.action, 0.)).is_none());
        b.cross_blades();
        assert!(b.locked());
        assert!(b.judgment((b.action, 0.)).is_none());
        let mut copy = RedMoonBoss::restore(&b.save()).unwrap();
        for _ in 0..100 {
            assert_eq!(b.tick(DT, b.player), 0);
            copy.tick(DT, b.player);
            assert_eq!(b, copy);
        }
        assert_eq!(b.action, STAGGER);
    }

    #[test]
    fn eclipse_fang_locks_before_the_cut_and_can_be_parried() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.hp = 24000;
        b.phase = 3;
        b.player = Vec2::new(b.pos.x, b.pos.y - 6.);
        b.velocity.y = -3.;
        b.last_move = WIND_CLAWS;
        b.decide();
        assert_eq!(b.action, WIND_FANG);
        while b.progress() < 0.54 {
            assert_eq!(b.tick(DT, b.player), 0);
        }
        let mut escaped = RedMoonBoss::restore(&b.save()).unwrap();
        let mut deflected = escaped;
        let lock = b.yaw;
        let side = Vec2::new(b.player.x + 1.8, b.player.y);
        let mut total = 0;
        for _ in 0..90 {
            total += b.tick(DT, b.player);
            assert_eq!(escaped.tick(DT, side), 0);
            assert_eq!(escaped.yaw, lock);
            if deflected.tick(DT, b.player) > 0 {
                assert!(!deflected.magic_contact());
                deflected.parried();
                assert_eq!(deflected.action, STAGGER);
                assert_eq!(total, 44);
                assert_eq!(RedMoonBoss::restore(&b.save()), Some(b));
                return;
            }
        }
        panic!("missing Fang contact");
    }

    #[test]
    fn pursuit_and_delayed_slam_have_real_safe_zones_and_replay() {
        let mut boss = RedMoonBoss::new();
        boss.line = 0;
        boss.phase = 2;
        boss.hp = 50000;
        boss.player = Vec2::new(boss.pos.x, boss.pos.y - 6.);
        boss.velocity.y = -3.;
        boss.decide();
        assert_eq!(boss.action, WIND_CLAWS);
        boss.yaw = -FRAC_PI_2;
        let claws = strike(WIND_CLAWS).unwrap();
        for (x, hit) in [
            (-1.8, true),
            (-0.9, false),
            (0., true),
            (0.9, false),
            (1.8, true),
        ] {
            boss.player.x = boss.pos.x + x;
            assert_eq!(boss.contact(claws) > 0, hit);
        }
        boss.phase = 3;
        boss.hp = 20_000;
        boss.last_move = WIND_CRESCENT;
        boss.counters = 3.;
        boss.player = Vec2::new(boss.pos.x, boss.pos.y - 1.5);
        boss.decide();
        assert_eq!(boss.action, WIND_FALL);
        let mut clone = RedMoonBoss::restore(&boss.save()).unwrap();
        let mut landed = 0;
        for _ in 0..(1.25 / DT) as usize {
            let target = boss.player;
            landed += boss.tick(DT, target);
            assert_eq!(clone.tick(DT, Vec2::new(target.x, target.y - 3.)), 0);
        }
        assert_eq!(landed, 54);
    }

    #[test]
    fn crown_confirmation_and_all_three_shots_resume_without_disarming() {
        let mut boss = RedMoonBoss::new();
        boss.choose(3);
        assert_eq!(boss.line, 30);
        assert_eq!(RedMoonBoss::restore(&boss.save()), Some(boss));
        boss.choose(1);
        assert_eq!(boss.line, 1);
        boss.choose(3);
        boss.choose(3);
        for action in [TRIBUTE, PARDON, REWARD] {
            assert_eq!(boss.action, action);
            for _ in 0..190 {
                let copy = RedMoonBoss::restore(&boss.save()).unwrap();
                assert_eq!(copy, boss);
                assert_eq!(boss.ritual_dust(), 0.);
                assert_eq!(boss.gold_reward(), 0);
                assert!(boss.cinematic() && boss.sealed());
                assert_eq!(boss.tick(DT, boss.player), 0);
                if boss.action != action || boss.defeated() {
                    break;
                }
            }
        }
        assert_eq!(boss.gold_reward(), 1_000_000);
        assert!(!boss.freed() && !boss.sealed());
        assert_eq!(RedMoonBoss::restore(&boss.save()), Some(boss));
    }

    #[test]
    fn v2_save_keeps_existing_ritual_and_duel_progress() {
        let mut b = RedMoonBoss::new();
        b.line = 0;
        b.hp = 54_321;
        b.phase = 2;
        b.start(WIND_DASH, 0.5);
        b.spoken = 0x80;
        let mut words = b.save();
        words[0] = V2_TAG;
        assert_eq!(RedMoonBoss::restore(&words), Some(b));
        words[5] = WIND_CROWN;
        assert!(RedMoonBoss::restore(&words).is_none());
    }
}
