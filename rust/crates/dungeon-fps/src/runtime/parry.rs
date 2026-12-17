//! Edge-triggered melee. Only the staged simulation consumes input, so a
//! rejected tick neither spends the press nor grants a second reward.
use super::*;

const WINDOW: f32 = 0.180;
const PERFECT: f32 = 0.080;
const COUNTER: f32 = 0.300;
const RECOVERY: f32 = 0.450;
const STREAK_WINDOW: f64 = 3.0;
const STREAK_CAP: u8 = 3;
const BONUS_PER_LINK: u16 = 2;

// These clocks drive only the viewmodel. A fast rise is followed by a
// longer release, with zero slope at both endpoints and the peak.
const MOTION_TIME: f32 = 0.200;
const RISE: f32 = 0.050;

fn pulse(remaining: f32) -> f32 {
    if remaining == 0.0 {
        return 0.0;
    }
    let time = remaining.abs();
    let t = ((MOTION_TIME - time) / RISE)
        .min(time / (MOTION_TIME - RISE))
        .clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)).copysign(remaining)
}

/// Successful actions on the last committed tick. Consumers aggregate
/// these across fixed ticks, never by polling the longer animation pulses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParryEvent {
    Guard,
    Counter { perfect: bool },
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct Parry {
    pub(super) event: Option<ParryEvent>,
    pending: bool,
    remaining: f32,
    counter: Option<(u64, bool)>,
    motion: [f32; 2],
    streak: u8,
    streak_left: f64,
}

impl Parry {
    pub(super) fn break_streak(&mut self) {
        self.streak = 0;
        self.streak_left = 0.0;
    }

    pub(super) fn confirm_counter(&mut self, perfect: bool, damaged: bool) {
        if damaged {
            self.streak = (self.streak + 1).min(STREAK_CAP);
            self.streak_left = STREAK_WINDOW;
        } else {
            self.break_streak();
        }
        self.event = Some(ParryEvent::Counter { perfect });
    }

    fn miss(&mut self) {
        self.break_streak();
        self.close_window();
    }

    fn close_window(&mut self) {
        self.counter = None;
        self.remaining = 0.0;
    }

    pub(super) fn target(self) -> Option<u64> {
        self.counter.map(|(id, _)| id)
    }
}

impl FpsRuntime {
    /// Number of consecutive confirmed counters, capped at three.
    pub fn counter_streak(&self) -> u8 {
        self.parry.streak
    }

    pub fn parry_event(&self) -> Option<ParryEvent> {
        self.parry.event
    }

    /// Fixed-time viewmodel offsets. The first channel lifts the guard.
    /// The second drives a counter forward (+) or a missed guard back (-).
    /// Reading this multiple times between simulation ticks is side-effect free.
    pub fn parry_motion(&self) -> [f32; 2] {
        self.parry.motion.map(pulse)
    }

    /// Queue one touch edge. Multiple presses before a fixed tick coalesce.
    pub fn press_parry(&mut self) {
        if self.player_health.vitals().is_alive() && !self.hands_busy() {
            self.parry.pending = true;
        }
    }

    /// HUD states: 0 idle, 1 parry, 2 perfect, 3 counter, 4 perfect counter, 5 recovery.
    /// Berserk uses 1/2 for raise/active guard, 3 for the automatic response,
    /// 5 for a missed guard, 6 for sweep and 7 for heavy strike.
    pub fn parry_status(&self) -> u8 {
        if !self.player_health.vitals().is_alive() {
            return 0;
        }
        if let Some(blade) = self.berserk {
            return blade.status();
        }
        if let Some((_, perfect)) = self.parry.counter {
            return if perfect { 4 } else { 3 };
        }
        if self.parry.remaining > 0.0 {
            return 5;
        }
        match self
            .moon_guard()
            .map(|p| (0, p))
            .or_else(|| self.parry_candidate(None))
        {
            Some((_, true)) => 2,
            Some((_, false)) => 1,
            None => 0,
        }
    }

    fn moon_in_reach(&self) -> bool {
        let Some(boss) = self.red_moon_boss().filter(|b| b.hp > 0) else {
            return false;
        };
        let (sin, cos) = self.player.yaw_radians().sin_cos();
        let player = self.player.position();
        let (dx, dy) = (boss.pos.x - player.x, boss.pos.y - player.y);
        dx.hypot(dy) <= BERSERK_HEAVY_REACH
            && (dx * cos - dy * sin).atan2(dx * sin + dy * cos).abs() <= 1.18
    }

    fn moon_guard(&self) -> Option<bool> {
        let lead = self.red_moon_boss()?.attack_lead()?;
        (lead > 0. && lead <= WINDOW && self.moon_in_reach()).then_some(lead <= PERFECT)
    }

    // Windups already require visibility. Recheck current perception when
    // resolving a press, before the AI update can commit the incoming hit.
    fn parry_candidate(&self, senses: Option<&[FpsEnemySense]>) -> Option<(usize, bool)> {
        let player = self.player.position();
        self.enemies
            .iter()
            .enumerate()
            .filter_map(|(i, enemy)| {
                let lead = enemy.brain.melee_windup(self.player_id(), player)?;
                if lead > WINDOW
                    || lead <= 0.0
                    || !enemy.is_living_hostile()
                    || senses.is_some_and(|s| !sense_for_enemy(s, i, enemy.id()).player_visible)
                {
                    return None;
                }
                Some((lead, enemy.id(), i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
            .map(|(lead, _, i)| (i, lead <= PERFECT))
    }

    pub(super) fn advance_parry(
        &mut self,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        if !self.player_health.vitals().is_alive() {
            self.parry = Parry::default();
            self.berserk = self.berserk.map(|_| Default::default());
            return Ok(());
        }
        let dt = input.delta_seconds;
        let senses = input.enemy_senses;
        self.parry.event = None;
        if self.parry.streak > 0 {
            self.parry.streak_left -= f64::from(dt);
            if self.parry.streak_left <= 0.0 {
                self.parry.break_streak();
            }
        }
        for clock in &mut self.parry.motion {
            if *clock != 0.0 {
                let left = clock.abs() - dt;
                *clock = if left > 1e-6 {
                    left.copysign(*clock)
                } else {
                    0.0
                };
            }
        }
        let pressed = std::mem::take(&mut self.parry.pending);
        if let Some(blade) = self.berserk {
            return self.advance_berserk(blade, input, collision, pressed, damage);
        }
        if self.parry.remaining > 0.0 {
            self.parry.remaining -= dt;
            if self.parry.remaining <= 1e-6 {
                self.parry.miss();
                // A late counter tap must not become a new parry.
                return Ok(());
            }
            if let Some((id, perfect)) = self.parry.counter {
                if id == red_moon::ID && self.red_moon.is_some() {
                    if !self.moon_in_reach() {
                        self.parry.miss();
                    } else if pressed {
                        self.parry.close_window();
                        let bonus =
                            BONUS_PER_LINK * u16::from(self.parry.streak.min(STREAK_CAP - 1));
                        let base = if perfect { 16 } else { 12 };
                        let landed = self.strike_moon(
                            self.player_status_effects.outgoing_damage(base + bonus),
                            FpsDamageKind::PlayerCounter,
                            damage,
                        );
                        self.parry.confirm_counter(perfect, landed);
                        self.parry.motion[1] = MOTION_TIME;
                    }
                    return Ok(());
                }
                let Some((index, enemy)) = self
                    .enemies
                    .iter_mut()
                    .enumerate()
                    .find(|(_, e)| e.id() == id)
                else {
                    self.parry.miss();
                    return Ok(());
                };
                let pos = enemy.brain.position();
                let player = self.player.position();
                let dist = Vec2::new(pos.x - player.x, pos.y - player.y).length();
                let config = enemy.brain.config();
                let reach = if config.attack_style == EnemyAttackStyle::MagicBolt {
                    config.melee_range.min(config.attack_range)
                } else {
                    config.attack_range
                };
                if !enemy.is_living_hostile()
                    || !sense_for_enemy(senses, index, id).player_visible
                    || dist > reach
                {
                    self.parry.miss();
                    return Ok(());
                }
                if pressed {
                    self.parry.close_window();
                    let next = (self.parry.streak + 1).min(STREAK_CAP);
                    let bonus = BONUS_PER_LINK * u16::from(next - 1);
                    let base = if perfect { 16 } else { 12 };
                    let event = FpsDamageEvent {
                        source_id: self.player_health.target_id(),
                        target_id: id,
                        kind: FpsDamageKind::PlayerCounter,
                        damage: self.player_status_effects.outgoing_damage(base + bonus),
                    };
                    let resolution = enemy
                        .health
                        .apply_damage_event(event, DamageModifiers::neutral())
                        .map_err(FpsRuntimeError::Damage)?;
                    if resolution.target_died {
                        enemy.brain.mark_dead();
                        self.adrenaline.register_kill();
                        self.enemy_alert_network.report_ally_down(id, pos);
                    } else {
                        enemy.brain.apply_hit_stagger(0.2);
                    }
                    self.parry
                        .confirm_counter(perfect, resolution.hp_after < resolution.hp_before);
                    self.parry.motion[1] = MOTION_TIME;
                    damage.push(FpsDamageFeedback::from_resolution(event, resolution));
                }
            }
        } else if pressed {
            if let Some(perfect) = self.moon_guard() {
                if let Some(boss) = self.red_moon.as_mut() {
                    boss.parried();
                }
                self.parry.counter = Some((red_moon::ID, perfect));
                self.parry.remaining = COUNTER;
                self.parry.event = Some(ParryEvent::Guard);
                self.parry.motion[0] = MOTION_TIME;
            } else if let Some((index, perfect)) = self.parry_candidate(Some(senses)) {
                let enemy = &mut self.enemies[index];
                enemy.brain.apply_hit_stagger(COUNTER + dt);
                self.parry.counter = Some((enemy.id(), perfect));
                self.parry.remaining = COUNTER;
                self.parry.event = Some(ParryEvent::Guard);
                self.parry.motion[0] = MOTION_TIME;
            } else {
                self.parry.break_streak();
                self.parry.remaining = RECOVERY;
                self.parry.motion[1] = -MOTION_TIME;
            }
        }
        Ok(())
    }
}
