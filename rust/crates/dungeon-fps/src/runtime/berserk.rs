//! Berserk is a melee slot. All timings are authored 30 Hz frame markers,
//! sampled on the same staged fixed step as movement, AI and damage.
mod clips;

use super::*;
use clips::*;

pub const BERSERK_HEAVY_REACH: f32 = 2.45;
// Game-only clip keys beyond the legacy single-blade skin.
const FANG_CHAIN: (usize, f64) = (300, 56.);
const FANG_MOON: (usize, f64) = (360, 90.);
const FANG_CHAIN_HIT: f64 = 26.;
const FANG_MOON_HIT: f64 = 60.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Action {
    #[default]
    Idle,
    Sweep,
    Heavy,
    Guard,
    Deflect,
    Riposte,
    FangChain,
    FangMoon,
}

impl Action {
    fn clip(self) -> (usize, f64) {
        match self {
            Self::Idle => IDLE,
            Self::Sweep => SWEEP,
            Self::Heavy => HEAVYSTRIKE,
            Self::Guard => PARRY,
            Self::Deflect => PARRYHIT,
            Self::Riposte => RIPOSTE,
            Self::FangChain => FANG_CHAIN,
            Self::FangMoon => FANG_MOON,
        }
    }
}

/// Motion and contact events on the last committed simulation tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BladeEvent {
    Raise,
    Clang,
    Sweep,
    Heavy,
    Fast,
    Hit,
    Slam,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Berserk {
    action: Action,
    frame: f64,
    heavy: bool,
    moon_pending: bool,
    counter: Option<(u64, bool)>,
    event: Option<BladeEvent>,
    hit_sounded: bool,
    swept_moon: bool,
    rising: bool,
}

impl Berserk {
    fn start(&mut self, action: Action) {
        self.action = action;
        self.frame = 0.0;
        self.hit_sounded = false;
        self.swept_moon = false;
    }

    pub(super) fn deflect_moon(
        &mut self,
        player: Vec2,
        yaw: f32,
        pos: Vec2,
        magic: bool,
        breaks_guard: bool,
    ) -> bool {
        if self.status() != 2 {
            return false;
        }
        let (sin, cos) = yaw.sin_cos();
        let (dx, dy) = (pos.x - player.x, pos.y - player.y);
        if (dx * cos - dy * sin).atan2(dx * sin + dy * cos).abs() > 1.18 {
            return false;
        }
        // Allow a well-timed deflection; a held guard buckles on impact.
        if breaks_guard && self.frame > PARRY_WINDOW_START + 5. {
            self.frame = PARRY_WINDOW_END + 0.01;
            self.counter = None;
            self.event = Some(BladeEvent::Clang);
            return false;
        }
        if magic {
            self.counter = None;
            self.frame = PARRY_WINDOW_END + 0.01;
            self.event = Some(BladeEvent::Clang);
            return true;
        }
        self.counter = Some((red_moon::ID, self.frame <= PARRY_WINDOW_START + 3.));
        self.start(Action::Deflect);
        true
    }

    pub(super) fn target(self) -> Option<u64> {
        self.counter.map(|(id, _)| id)
    }

    pub(super) fn status(self) -> u8 {
        match self.action {
            Action::Idle => 0,
            Action::Guard if self.frame < PARRY_WINDOW_START => 1,
            Action::Guard if self.frame <= PARRY_WINDOW_END => 2,
            Action::Deflect | Action::Riposte => 3,
            Action::Guard => 5,
            Action::Sweep => 6,
            Action::Heavy | Action::FangChain | Action::FangMoon => 7,
        }
    }
}

/// Horizontal bearing, measured right from the player's current gaze. Check
/// each body independently so a clear centre line cannot cut through a corner.
fn contact(
    enemy: &FpsEnemyUnit,
    aim: AimRay,
    collision: GridCollision<'_>,
    reach: f32,
) -> Option<(f32, f32)> {
    if !enemy.is_living_hostile() {
        return None;
    }
    hitbox_contact(enemy.hitbox(), aim, collision, reach)
}

fn hitbox_contact(
    hitbox: CylinderHitbox,
    aim: AimRay,
    collision: GridCollision<'_>,
    reach: f32,
) -> Option<(f32, f32)> {
    let pos = Vec2::new(hitbox.center.x, hitbox.center.y);
    let dx = pos.x - aim.origin.x;
    let dy = pos.y - aim.origin.y;
    let distance = dx.hypot(dy);
    let forward = dx * aim.direction.x + dy * aim.direction.y;
    if forward <= 0.0 || distance > reach {
        return None;
    }
    let floor = collision.floor_height_at(pos).unwrap_or(0.0);
    let dz = floor + hitbox.center.z - aim.origin.z;
    let slope = aim.direction.z / aim.direction.x.hypot(aim.direction.y).max(0.01);
    if (distance * slope - dz).abs() > hitbox.half_height + 0.4 {
        return None;
    }
    let ray = AimRay {
        origin: aim.origin,
        direction: Vec3::new(dx, dy, dz),
    };
    if collision
        .projectile_obstruction_distance(ray, ray.direction.length())
        .is_some()
    {
        return None;
    }
    let right = dx * aim.direction.y - dy * aim.direction.x;
    Some((distance, right.atan2(forward)))
}

impl FpsRuntime {
    /// Swapping out cancels the clip, buffered input and any outstanding counter.
    /// Leave the stowed firearm's magazine and timers untouched.
    pub fn equip_berserk(&mut self, equipped: bool) {
        self.equip_blade(equipped, false);
    }

    pub fn equip_blade(&mut self, equipped: bool, katana: bool) {
        let equipped = equipped || self.red_moon_sealed();
        if self.katana != (equipped && katana) {
            self.katana = equipped && katana;
            self.berserk = None;
        }
        if self.berserk.is_some() != equipped {
            self.berserk = equipped.then(Berserk::default);
            self.parry = parry::Parry::default();
        }
    }

    pub fn rising_cut(&self) -> bool {
        (self.katana || self.personal_blade == 7)
            && self
                .berserk
                .is_some_and(|b| matches!(b.action, Action::Sweep | Action::FangChain) && b.rising)
    }

    pub fn blade_action_busy(&self) -> bool {
        self.berserk
            .is_some_and(|blade| blade.action != Action::Idle)
    }

    pub fn press_heavy_strike(&mut self) {
        if self.hands_busy() || self.red_moon_cinematic() {
            return;
        }
        if let Some(blade) = &mut self.berserk {
            blade.heavy = true;
        }
    }

    pub fn blade_event(&self) -> Option<BladeEvent> {
        self.berserk.and_then(|blade| blade.event)
    }

    /// HUD progress until the next action can start. Deflect flows directly
    /// into riposte, so their shared meter never resets on contact.
    pub fn blade_action_progress(&self) -> f32 {
        let Some(blade) = self.berserk else {
            return 0.;
        };
        let (elapsed, duration) = match blade.action {
            Action::Idle => return 0.,
            Action::Deflect | Action::Riposte => {
                let offset = if blade.action == Action::Riposte {
                    PARRYHIT_RIPOSTE_READY
                } else {
                    0.
                };
                (blade.frame + offset, PARRYHIT_RIPOSTE_READY + RIPOSTE.1)
            }
            action => (blade.frame, action.clip().1),
        };
        (elapsed / duration).clamp(0., 1.) as f32
    }

    /// Absolute fractional key into the packed skin. No render-time game clock.
    pub fn blade_frame(&self) -> f32 {
        self.berserk.map_or(0.0, |blade| {
            blade.action.clip().0 as f32 + blade.frame as f32
        })
    }

    pub(super) fn advance_berserk(
        &mut self,
        mut blade: Berserk,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
        pressed: bool,
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        use Action::*;
        let dt = input.delta_seconds;
        let heavy = std::mem::take(&mut blade.heavy);
        blade.event = None;
        if self.player.falling_into_chasm() {
            self.berserk = Some(Berserk::default());
            return Ok(());
        }
        if let Some(boss) = self.red_moon.as_ref().filter(|boss| boss.locked()) {
            // Reconstruct the held pose even after a checkpoint restore.
            let t = f64::from(boss.progress());
            blade.action = Deflect;
            blade.counter = Some((red_moon::ID, false));
            blade.frame = 3. + 6. * t + 0.85 * (t * 38.).sin();
            self.berserk = Some(blade);
            return Ok(());
        }
        // The Wolf can chord CUT + CHAIN even while finishing a light attack.
        // Keep the explicit combo request until the next free action, once.
        if self.personal_blade == 7 && heavy && input.weapon.trigger_held {
            blade.moon_pending = true;
        }
        if blade.action == Idle {
            if pressed {
                blade.start(Guard);
                blade.frame = PARRY_RAISE_START;
                blade.event = Some(BladeEvent::Raise);
            } else if self.personal_blade == 7 && blade.moon_pending {
                blade.moon_pending = false;
                blade.start(FangMoon);
            } else if heavy {
                if self.personal_blade == 7 {
                    blade.rising = !blade.rising;
                    blade.start(FangChain);
                } else {
                    blade.start(Heavy);
                }
            } else if input.weapon.trigger_held {
                blade.rising = !blade.rising;
                blade.start(Sweep);
                for enemy in &mut self.enemies {
                    enemy.swept = false;
                }
            }
        }
        let old = blade.frame;
        // Keep the contact markers and the skin on one clock. Guard retains
        // its familiar real-time window even between faster katana cuts.
        // Shared rig and deflect timing. Faster cuts trade reach and damage for recovery.
        let (tempo, light, heavy, reach, thrust, perfect_damage) = match self.personal_blade {
            1 => (0.88, 32, 72, 2.12, 2.35, 68), // Breaching cleaver
            2 => (1.50, 21, 42, 2.04, 2.30, 62), // Sabre
            3 => (1.98, 16, 35, 1.67, 1.92, 80), // Close-in dagger
            4 => (1.12, 20, 62, 1.96, 2.78, 64), // Estoc
            6 => (1.08, 27, 63, 1.95, 2.14, 66), // Ice axe
            7 => (1.22, 25, 51, 2.07, 2.39, 70), // Klyki (Wolf personal blade; existing balanced profile)
            _ => (1., 26, 55, 2.15, BERSERK_HEAVY_REACH, 64),
        };
        let rate = match (self.katana, blade.action) {
            (false, Sweep | Heavy) => tempo,
            (true, Sweep) => 2.4,
            (true, Heavy) => 1.85,
            (true, Riposte) if self.training == FieldTraining::Riposte => 1.8,
            (true, Deflect | Riposte) => 1.5,
            _ => 1.,
        };
        let sweep_damage = if self.katana { 19 } else { light };
        let sweep_damage = self
            .field_tree
            .slash(sweep_damage, self.training, true, false);
        let sweep_reach = if self.katana { 2.0 } else { reach };
        let sweep_reach = sweep_reach + self.field_tree.reach();
        blade.frame += f64::from(dt) * FPS * rate;
        let now = blade.frame;
        let crossed = |key: f64| old < key && now >= key;
        let aim = self.player.aim_ray().map_err(FpsRuntimeError::Controller)?;
        let visible = |i, id| sense_for_enemy(input.enemy_senses, i, id).player_visible;
        match blade.action {
            Guard if now >= PARRY_WINDOW_START && old < PARRY_WINDOW_END => {
                // Resolve the first incoming melee contact just before the AI
                // would deliver it. Do not deflect projectiles or rear attacks.
                let target = self
                    .enemies
                    .iter()
                    .enumerate()
                    .filter_map(|(i, enemy)| {
                        let lead = enemy
                            .brain
                            .melee_windup(self.player_id(), self.player.position())?;
                        if lead > dt + 1e-6
                            || !visible(i, enemy.id())
                            || contact(enemy, aim, collision, BERSERK_HEAVY_REACH)?.1.abs() > 1.18
                        {
                            return None;
                        }
                        Some((i, lead, enemy.id()))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
                if let Some((i, _, id)) = target {
                    let perfect = now <= PARRY_WINDOW_START + 3.0;
                    blade.counter = Some((id, perfect));
                    blade.start(Deflect);
                    self.enemies[i].brain.apply_hit_stagger(
                        ((PARRYHIT_RIPOSTE_READY + RIPOSTE_HIT) / FPS) as f32 + dt,
                    );
                    self.parry.event = Some(ParryEvent::Guard);
                }
            }
            Deflect => {
                if crossed(PARRYHIT_CLANG) {
                    blade.event = Some(BladeEvent::Clang);
                }
                if crossed(PARRYHIT_RIPOSTE_READY) {
                    blade.start(Riposte);
                }
            }
            FangChain | FangMoon => {
                // Timed fantasy attacks share the campaign collision/LOS and
                // damage transaction. No projectile, save or firearm changes.
                let moon = blade.action == FangMoon;
                let hit = if moon { FANG_MOON_HIT } else { FANG_CHAIN_HIT };
                if crossed(if moon { 22. } else { 18. }) {
                    self.player_health
                        .status_effects_mut()
                        .clear(StatusKind::Invisibility);
                    blade.event = Some(BladeEvent::Heavy);
                }
                if moon && crossed(55.) {
                    blade.event = Some(BladeEvent::Sweep);
                }
                if crossed(hit) {
                    let reach = if moon { 2.85 } else { 4.0 } + self.field_tree.reach();
                    let arc = if moon { 1.2 } else { 0.30 };
                    let amount = self.field_tree.slash(
                        if moon { 60 } else { heavy },
                        self.training,
                        false,
                        false,
                    );
                    let mut targets: Vec<_> = self
                        .enemies
                        .iter()
                        .enumerate()
                        .filter_map(|(i, e)| {
                            if !visible(i, e.id()) {
                                return None;
                            }
                            let (d, a) = contact(e, aim, collision, reach)?;
                            (a.abs() <= arc).then_some((i, d, e.id()))
                        })
                        .collect();
                    targets.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
                    let moon_target = self
                        .moon_hitbox()
                        .and_then(|body| hitbox_contact(body, aim, collision, reach))
                        .filter(|(_, a)| a.abs() <= arc);
                    let mut landed = false;
                    if let Some((d, _)) = moon_target {
                        if moon || targets.first().map_or(true, |(_, dist, _)| d < *dist) {
                            landed = self.strike_moon(
                                self.player_status_effects.outgoing_damage(amount),
                                FpsDamageKind::PlayerMelee,
                                damage,
                            );
                            if !moon {
                                targets.clear();
                            }
                        }
                    }
                    for (i, _, _) in targets.into_iter().take(if moon { usize::MAX } else { 1 }) {
                        self.blade_hit(i, amount, None, damage)?;
                        landed = true;
                    }
                    if landed {
                        blade.event = Some(BladeEvent::Hit);
                    }
                }
            }
            Heavy | Sweep | Riposte => {
                let (whoosh, cue) = match blade.action {
                    Heavy => (HEAVYSTRIKE_WHOOSH, BladeEvent::Heavy),
                    Sweep => (SWEEP_WHOOSH, BladeEvent::Sweep),
                    _ => (RIPOSTE_WHOOSH, BladeEvent::Fast),
                };
                if crossed(whoosh) {
                    // A committed swing reveals the player even if it hits nothing.
                    self.player_health
                        .status_effects_mut()
                        .clear(StatusKind::Invisibility);
                    blade.event = Some(cue);
                }
                if blade.action == Sweep && now >= SWEEP_HIT_START && old < SWEEP_HIT_END {
                    // Cover the full interval swept this tick, even during catch-up.
                    let angle = |key: f64| {
                        let span = if key < SWEEP_HIT_PEAK {
                            SWEEP_HIT_PEAK - SWEEP_HIT_START
                        } else {
                            SWEEP_HIT_END - SWEEP_HIT_PEAK
                        };
                        ((SWEEP_HIT_PEAK - key) / span).clamp(-1., 1.) as f32
                    };
                    let arc = if self.personal_blade == 7 && !blade.rising {
                        -angle(old) - 0.16..=-angle(now) + 0.16
                    } else {
                        angle(now) - 0.16..=angle(old) + 0.16
                    };
                    if !blade.swept_moon
                        && self
                            .moon_hitbox()
                            .and_then(|body| hitbox_contact(body, aim, collision, sweep_reach))
                            .is_some_and(|(_, a)| arc.contains(&a))
                    {
                        blade.swept_moon = true;
                        if self.strike_moon(
                            self.player_status_effects.outgoing_damage(sweep_damage),
                            FpsDamageKind::PlayerMelee,
                            damage,
                        ) {
                            blade.event = Some(BladeEvent::Hit);
                            blade.hit_sounded = true;
                        }
                    }
                    for i in 0..self.enemies.len() {
                        let enemy = &self.enemies[i];
                        if enemy.swept || !visible(i, enemy.id()) {
                            continue;
                        }
                        if contact(enemy, aim, collision, sweep_reach)
                            .is_some_and(|(_, a)| arc.contains(&a))
                        {
                            self.enemies[i].swept = true;
                            self.blade_hit(i, sweep_damage, None, damage)?;
                            if !blade.hit_sounded {
                                blade.hit_sounded = true;
                                blade.event = Some(BladeEvent::Hit);
                            }
                        }
                    }
                } else if (blade.action == Heavy && crossed(HEAVYSTRIKE_HIT))
                    || (blade.action == Riposte && crossed(RIPOSTE_HIT))
                {
                    let counter = blade.counter.take();
                    let heavy_reach = if counter.is_some() {
                        BERSERK_HEAVY_REACH
                    } else {
                        thrust
                    };
                    let target = self
                        .enemies
                        .iter()
                        .enumerate()
                        .filter_map(|(i, enemy)| {
                            if !visible(i, enemy.id())
                                || counter.is_some_and(|(id, _)| enemy.id() != id)
                            {
                                return None;
                            }
                            let (distance, angle) = contact(enemy, aim, collision, heavy_reach)?;
                            let arc = if counter.is_some() {
                                1.18
                            } else if self.katana {
                                0.29
                            } else {
                                0.45
                            };
                            (angle.abs() <= arc).then_some((i, distance, enemy.id()))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
                    let perfect = counter.map(|(_, perfect)| perfect);
                    let strength = match (self.katana, perfect) {
                        (true, Some(true)) if self.training == FieldTraining::Riposte => 96,
                        (true, Some(true)) => 82,
                        (true, Some(false)) => 44,
                        (true, None) => 46,
                        (false, Some(true)) => perfect_damage,
                        (false, Some(false)) => 48,
                        (false, None) => heavy,
                    };
                    let strength =
                        self.field_tree
                            .slash(strength, self.training, false, counter.is_some());
                    if self
                        .moon_hitbox()
                        .and_then(|body| hitbox_contact(body, aim, collision, heavy_reach))
                        .is_some_and(|(d, angle)| {
                            angle.abs()
                                <= if counter.is_some() {
                                    1.18
                                } else if self.katana {
                                    0.29
                                } else {
                                    0.45
                                }
                                && !counter.is_some_and(|(id, _)| id != red_moon::ID)
                                && !target.is_some_and(|(_, distance, _)| distance <= d)
                        })
                    {
                        let kind = if perfect.is_some() {
                            FpsDamageKind::PlayerCounter
                        } else {
                            FpsDamageKind::PlayerMelee
                        };
                        let landed = self.strike_moon(
                            self.player_status_effects.outgoing_damage(strength),
                            kind,
                            damage,
                        );
                        if let Some(perfect) = perfect {
                            self.parry.confirm_counter(perfect, landed);
                        }
                        if landed {
                            blade.event = Some(BladeEvent::Hit);
                        } else if counter.is_none() && self.player.grounded() {
                            blade.event = Some(BladeEvent::Slam);
                        }
                    } else if let Some((i, _, _)) = target {
                        self.blade_hit(i, strength, perfect, damage)?;
                        blade.event = Some(BladeEvent::Hit);
                    } else if counter.is_some() {
                        self.parry.break_streak();
                    } else if self.player.grounded() {
                        blade.event = Some(BladeEvent::Slam);
                    }
                }
            }
            _ => {}
        }
        if blade.frame >= blade.action.clip().1 {
            if blade.action == Guard {
                self.parry.break_streak();
            }
            blade.start(Idle);
        }
        self.berserk = Some(blade);
        Ok(())
    }

    fn blade_hit(
        &mut self,
        i: usize,
        amount: u16,
        counter: Option<bool>,
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        let enemy = &mut self.enemies[i];
        let event = FpsDamageEvent {
            source_id: self.player_health.target_id(),
            target_id: enemy.id(),
            kind: if counter.is_some() {
                FpsDamageKind::PlayerCounter
            } else {
                FpsDamageKind::PlayerMelee
            },
            damage: self.player_status_effects.outgoing_damage(amount),
        };
        let result = enemy
            .health
            .apply_damage_event(event, DamageModifiers::neutral())
            .map_err(FpsRuntimeError::Damage)?;
        if result.target_died {
            enemy.brain.mark_dead();
            self.adrenaline.register_kill();
            self.enemy_alert_network
                .report_ally_down(enemy.id(), enemy.brain.position());
        } else {
            enemy
                .brain
                .apply_hit_stagger(if amount > 26 { 0.42 } else { 0.22 });
        }
        if let Some(perfect) = counter {
            self.parry
                .confirm_counter(perfect, result.hp_after < result.hp_before);
        }
        damage.push(FpsDamageFeedback::from_resolution(event, result));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
