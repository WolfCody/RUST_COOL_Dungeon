//! Edge-triggered melee. Only the staged simulation consumes input, so a
//! rejected tick neither spends the press nor grants a second reward.
use super::*;

const WINDOW: f32 = 0.180;
const PERFECT: f32 = 0.080;
const COUNTER: f32 = 0.300;
const RECOVERY: f32 = 0.450;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct Parry {
    pending: bool,
    remaining: f32,
    counter: Option<(u64, bool)>,
}

impl Parry {
    pub(super) fn target(self) -> Option<u64> {
        self.counter.map(|(id, _)| id)
    }
}

impl FpsRuntime {
    /// Queue one touch edge. Multiple presses before a fixed tick coalesce.
    pub fn press_parry(&mut self) {
        if self.player_health.vitals().is_alive() {
            self.parry.pending = true;
        }
    }

    /// HUD states: 0 idle, 1 parry, 2 perfect, 3 counter, 4 perfect counter, 5 recovery.
    pub fn parry_status(&self) -> u8 {
        if !self.player_health.vitals().is_alive() {
            return 0;
        }
        if let Some((_, perfect)) = self.parry.counter {
            return if perfect { 4 } else { 3 };
        }
        if self.parry.remaining > 0.0 {
            return 5;
        }
        match self.parry_candidate(None) {
            Some((_, true)) => 2,
            Some((_, false)) => 1,
            None => 0,
        }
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
                    || !enemy.health.vitals().is_alive()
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
        dt: f32,
        senses: &[FpsEnemySense],
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        if !self.player_health.vitals().is_alive() {
            self.parry = Parry::default();
            return Ok(());
        }
        let pressed = std::mem::take(&mut self.parry.pending);
        if self.parry.remaining > 0.0 {
            self.parry.remaining -= dt;
            if self.parry.remaining <= 1e-6 {
                self.parry = Parry::default();
                // A late counter tap must not become a new parry.
                return Ok(());
            }
            if let Some((id, perfect)) = self.parry.counter {
                let Some((index, enemy)) = self
                    .enemies
                    .iter_mut()
                    .enumerate()
                    .find(|(_, e)| e.id() == id)
                else {
                    self.parry = Parry::default();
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
                if !enemy.health.vitals().is_alive()
                    || !sense_for_enemy(senses, index, id).player_visible
                    || dist > reach
                {
                    self.parry = Parry::default();
                    return Ok(());
                }
                if pressed {
                    self.parry = Parry::default();
                    // A butt strike uses a fixed melee base of 8, independent of ammo
                    // type, pellet count, magazine state and firearm cooldown.
                    let event = FpsDamageEvent {
                        source_id: self.player_health.target_id(),
                        target_id: id,
                        kind: FpsDamageKind::PlayerCounter,
                        damage: self.player_status_effects.outgoing_damage(if perfect {
                            16
                        } else {
                            12
                        }),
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
                    damage.push(FpsDamageFeedback::from_resolution(event, resolution));
                }
            }
        } else if pressed {
            if let Some((index, perfect)) = self.parry_candidate(Some(senses)) {
                let enemy = &mut self.enemies[index];
                enemy.brain.apply_hit_stagger(COUNTER + dt);
                self.parry.counter = Some((enemy.id(), perfect));
                self.parry.remaining = COUNTER;
            } else {
                self.parry.remaining = RECOVERY;
            }
        }
        Ok(())
    }
}
