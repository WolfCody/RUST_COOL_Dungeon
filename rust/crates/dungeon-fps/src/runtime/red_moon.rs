// SPDX-License-Identifier: GPL-3.0-or-later
//! The court has no campaign mob slot. Its unique opponent remains outside
//! generic AI, synchronization, kill rewards and billboard generation.
use super::*;
use crate::red_moon_boss::RedMoonBoss;

pub(super) const ID: u64 = 0x524d_4f4f;

impl FpsRuntime {
    pub fn start_red_moon_lab(&mut self) {
        self.start_red_moon();
        self.player.enable_lab_step();
    }

    pub fn start_red_moon(&mut self) {
        if self.red_moon.is_none() {
            self.enter_duel(RedMoonBoss::new());
        }
    }

    pub fn red_moon_sealed(&self) -> bool {
        self.red_moon_boss().is_some_and(RedMoonBoss::sealed)
    }

    pub fn red_moon_cinematic(&self) -> bool {
        self.red_moon_boss().is_some_and(RedMoonBoss::cinematic)
    }

    fn enter_duel(&mut self, boss: RedMoonBoss) {
        self.red_moon = Some(boss);
        if self.red_moon_sealed() {
            // The borrowed blade never consumes a magazine or an inventory slot.
            self.cancel_uncommitted_cast();
            self.equip_berserk(true);
            self.enemy_projectiles = ProjectileSystem::with_first_id(1 << 63);
        }
    }

    pub fn red_moon_boss(&self) -> Option<&RedMoonBoss> {
        self.red_moon.as_ref()
    }

    pub fn restore_red_moon(&mut self, words: &[i32]) -> bool {
        let Some(boss) = RedMoonBoss::restore(words) else {
            return false;
        };
        self.enter_duel(boss);
        true
    }

    pub fn offer_spare(&mut self) {
        if let Some(boss) = self.red_moon.as_mut() {
            boss.offer_spare();
        }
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
        let slow = match kind {
            FpsDamageKind::PlayerCounter => false,
            FpsDamageKind::PlayerMelee => amount > 26 || self.player.velocity().length() < 1.,
            _ => return false,
        };
        let lost = boss.hit_melee(amount, slow);
        if lost == 0 {
            return false;
        }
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
        let mut amount = boss.tick(dt, player);
        if amount == 0 {
            return;
        }
        // A feint, dodge or missed rush must never grant a free riposte.
        let mut warded = false;
        if let Some(blade) = &mut self.berserk {
            if blade.deflect_moon(
                player,
                self.player.yaw_radians(),
                boss.pos,
                boss.magic_contact(),
                boss.breaks_guard(),
            ) {
                self.parry.event = Some(ParryEvent::Guard);
                if !boss.magic_contact() {
                    boss.cross_blades();
                    return;
                }
                warded = true;
                amount = boss.ward(amount);
                if amount == 0 {
                    return;
                }
            }
        }
        // A ward absorbs the debuff even if the wave deals chip damage. Use the same
        // resistance, armor, cleansing and campaign slots as ordinary casters.
        let (style, status_effect) = if boss.magic_contact() {
            let effect = match boss.action {
                24 => EnemyStatusEffect::Weakness,
                crate::red_moon_boss::CROWN_CONTACT_ACTION => EnemyStatusEffect::Cripple,
                _ => EnemyStatusEffect::Vulnerable,
            };
            // The crown's Cripple is inflicted by magic, unlike normal
            // physical Cripple. Preserve the existing physical status rules.
            (
                EnemyAttackStyle::MagicBolt,
                (!warded && self.anti_magic_remaining <= 0.).then_some(effect),
            )
        } else {
            (EnemyAttackStyle::Melee, None)
        };
        attacks.push(EnemyAttackEvent {
            enemy_id: ID,
            target_id: self.player_id(),
            damage: amount,
            style,
            status_effect,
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

    fn challenge(game: &mut FpsRuntime) {
        assert!(game.choose_red_moon(2));
        assert!(game.choose_red_moon(2));
        assert!(game.red_moon_cinematic());
    }

    #[test]
    fn poison_clock_waits_until_the_wolf_finishes_his_farewell() {
        use crate::red_moon_boss::OFFER;
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(16.);
        let mut checkpoint = game.red_moon_boss().unwrap().save();
        checkpoint[1] = 0;
        checkpoint[5] = OFFER;
        checkpoint[6] = 1.5_f32.to_bits() as i32;
        checkpoint[7] = checkpoint[6];
        checkpoint[14] = 23;
        assert!(game.restore_red_moon(&checkpoint));
        assert_eq!(
            game.apply_status_effect(1, StatusKind::Poison, 5., 5, 7),
            Ok(true)
        );
        let before = *game.player_realtime_status();
        for _ in 0..1200 {
            let frame = game.step(input(false), grid).unwrap();
            assert_eq!(frame.player_hp, 100);
            assert!(frame.damage.is_empty());
        }
        assert_eq!(*game.player_realtime_status(), before);
        assert!(game.choose_red_moon(1));
        while game.red_moon_cinematic() {
            assert_eq!(game.step(input(false), grid).unwrap().player_hp, 100);
        }
        for _ in 0..121 {
            game.step(input(false), grid).unwrap();
        }
        assert!(game.player_health.vitals().hp() < 100);
    }

    #[test]
    fn oathbound_wolf_rejects_every_status_and_non_blade_damage() {
        let mut game = duel(16.);
        let before = game.red_moon_boss().unwrap().save();
        for kind in StatusKind::ALL {
            assert_eq!(game.apply_status_effect(ID, kind, 10., 20, 1), Ok(false));
        }
        let mut feedback = Vec::new();
        for kind in [
            FpsDamageKind::PlayerFirearm,
            FpsDamageKind::PlayerPulse,
            FpsDamageKind::Burning,
            FpsDamageKind::Poison,
            FpsDamageKind::Corrosion,
            FpsDamageKind::EnemyProjectile,
            FpsDamageKind::EnemyMagicBolt,
            FpsDamageKind::EnemyMelee,
        ] {
            assert!(!game.strike_moon(1000, kind, &mut feedback));
        }
        assert!(feedback.is_empty());
        assert_eq!(game.red_moon_boss().unwrap().save(), before);
        assert!(game.enemies().is_empty());
    }

    #[test]
    fn seal_lends_a_sword_and_preserves_stowed_loadout_across_restore() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(10.5);
        assert_eq!(game.red_moon_boss().unwrap().hp, 100_000);
        assert!(game.red_moon_sealed());
        let stowed =
            WeaponState::new(crate::weapon::JACK_THE_RIPPER_GAMEPLAY_PROFILE, 4, 36).unwrap();
        game.replace_weapon(stowed);
        game.equip_berserk(false);
        assert!(game.start_reload().is_err());
        for _ in 0..60 {
            let frame = game.step(input(true), grid).unwrap();
            assert!(frame.shot.is_none() && frame.weapon.shot.is_none());
            assert!(frame.pellet_traces.is_empty() && frame.enemies.is_empty());
        }
        assert_eq!(game.weapon(), stowed);
        assert!(game.berserk.is_some());
        challenge(&mut game);
        let mut step = input(true);
        step.controls.move_forward = 1.;
        step.controls.jump_pressed = true;
        let player = game.player.position();
        for _ in 0..120 {
            game.press_heavy_strike();
            game.press_parry();
            let frame = game.step(step, grid).unwrap();
            assert_eq!(frame.player_position, player);
            assert!(frame.damage.is_empty());
            assert_eq!(game.parry_status(), 0);
        }
        assert!(!game.start_waterskin());
        assert_eq!(game.start_drink(false, 1), Err(UseError::CastBusy));
        assert_eq!(game.start_scroll(None, 123), Err(UseError::CastBusy));
        let save = game.red_moon_boss().unwrap().save();
        let mut restored = duel(10.5);
        restored.red_moon = None;
        restored.equip_berserk(false);
        assert!(restored.restore_red_moon(&save));
        assert_eq!(restored.red_moon_boss(), game.red_moon_boss());
        assert!(!restored.restore_red_moon(&[]));
        assert_eq!(restored.red_moon_boss(), game.red_moon_boss());
        assert!(restored.red_moon_cinematic() && restored.berserk.is_some());
        assert_eq!(restored.red_moon_boss().unwrap().hp, 100_000);
    }

    #[test]
    fn opening_blade_skip_cannot_damage_the_wolf_or_skip_the_ritual() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        for heavy in [false, true] {
            let mut game = duel(16.);
            if heavy {
                game.press_heavy_strike();
            }
            for i in 0..150 {
                let frame = game.step(input(i == 0 && !heavy), grid).unwrap();
                assert!(frame.damage.is_empty());
            }
            assert!(game.red_moon_cinematic());
            assert_eq!(game.red_moon_boss().unwrap().hp, 100_000);
            assert!(!game.choose_red_moon(2));
        }
    }

    #[test]
    fn unguarded_player_dies_and_magic_uses_campaign_status_slots() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        let mut unguarded = duel(6.5);
        challenge(&mut unguarded);
        let mut magic = false;
        for _ in 0..(120 * 120) {
            let mut protected = unguarded.clone();
            let frame = unguarded.step(input(false), grid).unwrap();
            assert!(frame.damage.len() <= 1);
            if frame
                .damage
                .first()
                .is_some_and(|hit| hit.event.kind == FpsDamageKind::EnemyMagicBolt)
            {
                magic = true;
                let effect = if unguarded.red_moon_boss().unwrap().action == 24 {
                    EnemyStatusEffect::Weakness
                } else {
                    EnemyStatusEffect::Vulnerable
                };
                assert!(unguarded.player_status_effect_remaining(effect) > 0.);
                protected.start_anti_magic();
                let before = protected.player_health.vitals().hp();
                assert_eq!(
                    protected.step(input(false), grid).unwrap().player_hp,
                    before
                );
                assert_eq!(protected.player_status_effect_remaining(effect), 0.);
            }
            if !frame.player_alive {
                break;
            }
        }
        assert!(!unguarded.player_health.vitals().is_alive());
        assert!(magic);
    }

    #[test]
    fn crown_cripple_respects_safe_zones_and_anti_magic_after_restore() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        for (y, protected, hit) in [
            (14.5, false, true),
            (16.5, false, false),
            (10.5, false, false),
            (14.5, true, false),
        ] {
            let mut game = duel(y);
            let mut checkpoint = game.red_moon_boss().unwrap().save();
            checkpoint[1] = 50_000;
            checkpoint[5] = crate::red_moon_boss::CROWN_CONTACT_ACTION;
            checkpoint[6] = 0;
            checkpoint[7] = 0.58_f32.to_bits() as i32;
            checkpoint[9] = 15.5_f32.to_bits() as i32;
            checkpoint[10] = y.to_bits() as i32;
            checkpoint[13] = 2;
            checkpoint[14] = 0;
            assert!(game.restore_red_moon(&checkpoint));
            if protected {
                game.start_anti_magic();
            }
            let mut landed = 0;
            for _ in 0..50 {
                let frame = game.step(input(false), grid).unwrap();
                landed += frame
                    .damage
                    .iter()
                    .filter(|d| d.damage_after_shields > 0)
                    .count();
            }
            assert_eq!(landed, usize::from(hit), "y={y}, protected={protected}");
            assert_eq!(
                game.player_status_effect_remaining(EnemyStatusEffect::Cripple) > 0.,
                hit,
                "y={y}, protected={protected}"
            );
            assert_eq!(
                game.player_status_effect_remaining(EnemyStatusEffect::Weakness),
                0.
            );
            assert_eq!(
                game.player_status_effect_remaining(EnemyStatusEffect::Vulnerable),
                0.
            );
        }
    }

    #[test]
    fn blocking_spells_never_grants_riposte_or_stun() {
        let map = [false; 32 * 30];
        let grid = GridCollision::new(32, 30, &map).unwrap();
        for (action, duration) in [(26, 0.52_f32), (33, 0.58), (24, 0.4), (44, 0.6)] {
            let mut game = duel(14.5);
            let mut save = game.red_moon_boss().unwrap().save();
            save[1] = 50000;
            save[5] = action;
            save[6] = 0;
            save[7] = duration.to_bits() as i32;
            save[9] = 15.5_f32.to_bits() as i32;
            save[10] = 14.5_f32.to_bits() as i32;
            save[13] = 2;
            save[14] = 0;
            assert!(game.restore_red_moon(&save));
            let mut open = game.clone();
            let mut result = [0; 2];
            game.press_parry();
            for (i, g) in [&mut game, &mut open].into_iter().enumerate() {
                for _ in 0..46 {
                    let frame = g.step(input(false), grid).unwrap();
                    for d in frame.damage {
                        result[i] += i32::from(d.event.damage);
                    }
                }
            }
            assert!(result[1] > 0);
            assert_eq!(
                result[0],
                if matches!(action, 26 | 33) {
                    (result[1] + 1) / 2
                } else {
                    0
                },
                "action {action}"
            );
            let boss = game.red_moon_boss().unwrap();
            assert!(!matches!(boss.action, 15 | 52));
            if matches!(action, 24 | 44) {
                assert_eq!(boss.action, 29);
            }
            assert_ne!(game.parry_status(), 3);
        }
    }

    #[test]
    fn dual_blade_crescent_breaks_early_guard_but_precise_deflect_remains() {
        let grid = GridCollision::new(32, 30, &[false; 32 * 30]).unwrap();
        // Restoring into the windup provides the same contact clock as a
        // live dual-blade fight. The player only uses the actual parry input.
        for (phase, hp) in [(2, 50000), (3, 24000), (4, 12000)] {
            for (action, cut, contact) in [
                (34, 0.54_f32, dungeon_core::red_moon_floor::CRESCENT_CONTACT),
                (10, 0.64_f32, 0.45),
                (45, 0.62_f32, dungeon_core::red_moon_floor::FALL_CONTACT),
                (55, 0.62_f32, dungeon_core::red_moon_floor::REAP_CONTACT),
            ] {
                for (lead, early) in [(0.43_f32, true), (0.235, false)] {
                    let mut game = duel(16.);
                    let mut save = game.red_moon_boss().unwrap().save();
                    let warning = 0.8_f32;
                    save[1] = hp;
                    save[5] = action;
                    save[6] = (warning + cut * contact - lead).to_bits() as i32;
                    save[7] = warning.to_bits() as i32;
                    save[9] = 15.5_f32.to_bits() as i32;
                    save[10] = 16_f32.to_bits() as i32;
                    save[13] = phase;
                    save[14] = 0;
                    // If lead cuts into the contact phase, use its exact
                    // persisted normalized frame rather than an invalid save.
                    if f32::from_bits(save[6] as u32) > warning {
                        save[5] = action + 1;
                        save[6] = (cut * contact - lead).to_bits() as i32;
                        save[7] = cut.to_bits() as i32;
                    }
                    assert!(game.restore_red_moon(&save));
                    game.press_parry();
                    let mut saw_guard = false;
                    let mut lost = 0;
                    for _ in 0..60 {
                        let frame = game.step(input(false), grid).unwrap();
                        saw_guard |= game.parry_event() == Some(ParryEvent::Guard);
                        for event in frame.damage {
                            lost += i32::from(event.event.damage);
                        }
                    }
                    if early && phase >= 3 {
                        assert!(lost > 0 && !saw_guard, "phase={phase} action={action}");
                    } else {
                        assert_eq!(lost, 0, "phase={phase} action={action}");
                        assert!(saw_guard, "phase={phase} action={action}");
                    }
                }
            }
        }
    }

    #[test]
    fn timed_guards_and_leaving_waves_can_win_the_complete_duel_and_unlock_firearms() {
        // The loaned sword and all seven personal blades must finish a full
        // campaign duel with the same timing and no invulnerability.
        for profile in 0..=7 {
            win_duel(profile);
        }
    }

    fn win_duel(profile: u8) {
        let map = [false; 32 * 30];
        let collision = GridCollision::new(32, 30, &map).unwrap();
        let mut game = duel(10.5);
        game.equip_blade(true, profile == 5);
        game.personal_blade = if profile == 5 { 0 } else { profile };
        challenge(&mut game);
        let mut guards = 0;
        let mut counters = 0;
        for _ in 0..(720 * 120) {
            let boss = game.red_moon_boss().unwrap();
            if boss.action == crate::red_moon_boss::OFFER {
                game.choose_red_moon(1);
            }
            let boss = game.red_moon_boss().unwrap();
            if boss.defeated() {
                break;
            }
            let pos = game.player.position();
            let delta = Vec2::new(boss.pos.x - pos.x, boss.pos.y - pos.y);
            let yaw = delta.x.atan2(delta.y) - game.player.yaw_radians();
            let wave = matches!(boss.action, 25 | 26);
            let parry = !wave && boss.attack_lead().is_some_and(|s| s < 0.235);
            game.player.apply_recoil(0., yaw).unwrap();
            if parry && game.parry_status() == 0 {
                game.press_parry();
            }
            let mut step = input(false);
            if wave {
                step.controls.move_forward = -1.;
                step.controls.sprint = true;
            } else if delta.length() > 1.6 {
                step.controls.move_forward = 1.;
            }
            let frame = game.step(step, collision).unwrap();
            assert!(
                frame.player_alive,
                "{guards} {counters} {:?}",
                game.red_moon_boss()
            );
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
        assert!(guards >= 100 && counters >= 100);
        eprintln!(
            "{guards} guards {counters} counters in {} s",
            game.red_moon_boss().unwrap().time()
        );
        assert!(!game.red_moon_sealed());
        game.equip_berserk(false);
        assert!(game
            .step(input(true), collision)
            .unwrap()
            .weapon
            .shot
            .is_some());
    }
}
