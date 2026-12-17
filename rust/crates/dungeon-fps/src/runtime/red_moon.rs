// SPDX-License-Identifier: GPL-3.0-or-later
//! The court has no campaign mob slot. Its unique opponent remains outside
//! generic AI, synchronization, kill rewards and billboard generation.
use super::*;
use crate::red_moon_boss::RedMoonBoss;

pub(super) const ID: u64 = 0x524d_4f4f;

impl FpsRuntime {
    pub fn start_red_moon(&mut self) {
        self.red_moon.get_or_insert_with(RedMoonBoss::new);
    }

    pub fn red_moon_boss(&self) -> Option<&RedMoonBoss> {
        self.red_moon.as_ref()
    }

    pub fn restore_red_moon(&mut self, words: &[i32]) -> bool {
        let Some(boss) = RedMoonBoss::restore(words) else {
            return false;
        };
        self.red_moon = Some(boss);
        true
    }

    pub fn choose_red_moon(&mut self, choice: i32) -> bool {
        let Some(boss) = self.red_moon.as_mut() else {
            return false;
        };
        let before = boss.dialogue();
        boss.choose(choice);
        boss.dialogue() != before
    }

    pub(super) fn moon_hitbox(&self) -> Option<CylinderHitbox> {
        let boss = self.red_moon.as_ref().filter(|b| b.hp > 0)?;
        Some(CylinderHitbox {
            target_id: ID,
            center: Vec3::new(boss.pos.x, boss.pos.y, 1.0),
            radius: 0.47,
            half_height: 1.0,
        })
    }

    pub(super) fn strike_moon(
        &mut self,
        amount: u16,
        kind: FpsDamageKind,
        feedback: &mut Vec<FpsDamageFeedback>,
    ) -> bool {
        let source_id = self.player_id();
        let Some(boss) = self.red_moon.as_mut().filter(|b| b.hp > 0) else {
            return false;
        };
        let hp_before = boss.hp;
        let lost = boss.hit(amount);
        if boss.hp == 0 {
            self.adrenaline.register_kill();
        }
        feedback.push(FpsDamageFeedback {
            event: FpsDamageEvent {
                source_id,
                target_id: ID,
                damage: lost,
                kind,
            },
            hp_before,
            hp_after: boss.hp,
            damage_absorbed: 0,
            damage_after_shields: i32::from(lost),
            target_died: boss.hp == 0,
        });
        lost > 0
    }

    pub(super) fn tick_moon(&mut self, dt: f32, aim: AimRay, attacks: &mut Vec<EnemyAttackEvent>) {
        let target = self.moon_hitbox();
        let Some(boss) = self.red_moon.as_mut() else {
            return;
        };
        let player = self.player.position();
        if let Some(body) = target {
            boss.react_aim(aim, body);
        }
        let amount = boss.tick(dt, player);
        if amount == 0 {
            return;
        }
        // A feint, dodge or missed rush must never grant a free riposte.
        if let Some(blade) = &mut self.berserk {
            if blade.deflect_moon(player, self.player.yaw_radians(), boss.pos) {
                boss.parried();
                self.parry.event = Some(ParryEvent::Guard);
                return;
            }
        }
        // Reuse normal armor, shield, interrupt, stress and damage feedback.
        attacks.push(EnemyAttackEvent {
            enemy_id: ID,
            target_id: self.player_id(),
            damage: amount,
            style: EnemyAttackStyle::Melee,
            status_effect: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::ControllerConfig;
    use crate::weapon::AK47_GAMEPLAY_PROFILE;
    use dungeon_core::character_damage::CharacterVitals;
    const STEP: f32 = 1. / 120.;

    fn duel(y: f32) -> FpsRuntime {
        let player =
            PlayerController::new(Vec2::new(15.5, y), 0., ControllerConfig::default()).unwrap();
        let mut runtime = FpsRuntime::new(
            player,
            FpsTargetState::new(1, CharacterVitals::new(100, 100)),
            WeaponState::new(AK47_GAMEPLAY_PROFILE, 30, 30).unwrap(),
            CombatProfile {
                max_range: 30.,
                damage: 18,
            },
            vec![],
        )
        .unwrap();
        runtime.start_red_moon();
        runtime
    }

    fn input(trigger_held: bool) -> FpsStepInput<'static> {
        FpsStepInput {
            delta_seconds: STEP,
            controls: ControlInput::default(),
            weapon: WeaponInput { trigger_held },
            aim_ray_override: None,
            wall_distance: None,
            muzzle_position: None,
            enemy_senses: &[],
            player_defense_skill: 5,
            player_defense_roll_multiplier: 1.,
            enemy_attack_roll_multipliers: &[],
        }
    }

    #[test]
    fn court_hitscan_respects_occlusion_and_roundtrips_outside_the_roster() {
        let map = [false; 32 * 30];
        let collision = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(10.5);
        let mut blocked = game.clone();
        let mut shot = input(true);
        shot.wall_distance = Some(2.);
        assert!(blocked.step(shot, collision).unwrap().shot.is_none());
        assert_eq!(blocked.red_moon_boss().unwrap().hp, 10000);
        let frame = game.step(input(true), collision).unwrap();
        assert!(frame.enemies.is_empty());
        assert_eq!(frame.shot.unwrap().hit.target_id, ID);
        assert_eq!(frame.damage.len(), 1);
        let saved = game.red_moon_boss().unwrap().save();
        assert!(game.red_moon_boss().unwrap().hp < 10000);
        assert!(blocked.restore_red_moon(&saved));
        assert_eq!(blocked.red_moon_boss(), game.red_moon_boss());
        assert!(!blocked.restore_red_moon(&[]));
        assert_eq!(blocked.red_moon_boss(), game.red_moon_boss());
    }

    #[test]
    fn centering_aim_triggers_lateral_evasion_without_retroactively_canceling_a_shot() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(10.5);
        assert!(game.choose_red_moon(1));
        assert!(game.choose_red_moon(2));
        let mut away = game.clone();
        away.player.apply_recoil(0., std::f32::consts::PI).unwrap();
        for _ in 0..240 {
            let before = game.clone();
            game.step(input(false), grid).unwrap();
            away.step(input(false), grid).unwrap();
            let wolf = game.red_moon_boss().unwrap();
            if (wolf.pos.x - 15.5).abs() > 0.0001 {
                assert!((away.red_moon_boss().unwrap().pos.x - 15.5).abs() < 0.001);
                let mut armed = before;
                let shot = armed.step(input(true), grid).unwrap();
                assert_eq!(shot.shot.unwrap().hit.target_id, ID);
                assert!(armed.red_moon_boss().unwrap().hp < 10000);
                for _ in 0..42 {
                    game.step(input(false), grid).unwrap();
                }
                assert!((game.red_moon_boss().unwrap().pos.x - 15.5).abs() > 1.7);
                return;
            }
        }
        panic!("Aimed duel never broke the sightline");
    }

    #[test]
    fn lethal_shotgun_volley_groups_all_pellets_and_releases_target() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(16.);
        game.replace_weapon(
            WeaponState::new(crate::weapon::JACK_THE_RIPPER_GAMEPLAY_PROFILE, 6, 36).unwrap(),
        );
        game.red_moon.as_mut().unwrap().hp = 10;
        let volley = game.step(input(true), grid).unwrap();
        assert_eq!(volley.pellet_traces.len(), 10);
        assert_eq!(volley.damage.len(), 1);
        assert!(volley.damage[0].target_died);
        assert!(game.moon_hitbox().is_none());
        for _ in 0..300 {
            let later = game.step(input(true), grid).unwrap();
            assert!(later.shot.is_none() && later.damage.is_empty());
        }
        assert!(game.red_moon_boss().unwrap().defeated());
    }

    #[test]
    fn real_sword_damage_once_per_sweep_or_heavy() {
        let map = [false; 32 * 30];
        let collision = GridCollision::new(32, 30, &map).unwrap();
        for heavy in [false, true] {
            let mut game = duel(16.);
            game.equip_berserk(true);
            if heavy {
                game.press_heavy_strike();
            }
            let mut hits = 0;
            for i in 0..145 {
                let frame = game.step(input(i == 0 && !heavy), collision).unwrap();
                hits += frame.damage.len();
            }
            assert_eq!(hits, 1);
            assert_eq!(
                game.red_moon_boss().unwrap().hp,
                10000 - if heavy { 55 * 8 } else { 26 * 8 }
            );
        }
    }

    #[test]
    fn timed_guards_can_win_the_complete_duel_and_wrong_timing_takes_damage() {
        let map = [false; 32 * 30];
        let collision = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(10.5);
        game.equip_berserk(true);
        assert!(game.choose_red_moon(2));
        assert!(game.choose_red_moon(2));
        let mut unguarded = game.clone();
        for _ in 0..1200 {
            if unguarded.step(input(false), collision).unwrap().player_hp < 100 {
                break;
            }
        }
        assert!(unguarded.player_health.vitals().hp() < 100);
        let mut guards = 0;
        let mut counters = 0;
        for _ in 0..(240 * 120) {
            let boss = game.red_moon_boss().unwrap();
            if boss.defeated() {
                break;
            }
            let pos = game.player.position();
            let delta = Vec2::new(boss.pos.x - pos.x, boss.pos.y - pos.y);
            let yaw = delta.x.atan2(delta.y) - game.player.yaw_radians();
            let parry = boss.attack_lead().is_some_and(|s| s < 0.235);
            game.player.apply_recoil(0., yaw).unwrap();
            if parry && game.parry_status() == 0 {
                game.press_parry();
            }
            let mut step = input(false);
            if delta.length() > 1.6 {
                step.controls.move_forward = 1.;
            }
            let frame = game.step(step, collision).unwrap();
            assert!(frame.player_alive);
            match game.parry_event() {
                Some(ParryEvent::Guard) => guards += 1,
                Some(ParryEvent::Counter { .. }) => counters += 1,
                None => {}
            }
        }
        assert!(
            game.red_moon_boss().unwrap().defeated(),
            "{:?} {guards} {counters}",
            game.red_moon_boss()
        );
        assert!(guards >= 10 && counters >= 10);
    }
}
