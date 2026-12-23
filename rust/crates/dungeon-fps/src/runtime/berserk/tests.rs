use super::*;
use crate::weapon::AK102_GAMEPLAY_PROFILE;
use crate::{ControllerConfig, EnemyConfig, EnemyMode};
use dungeon_core::character_damage::CharacterVitals;

const STEP: f32 = 1.0 / 120.0;

fn arena(targets: &[(f32, f32)]) -> (FpsRuntime, Vec<FpsEnemySense>) {
    let mut enemies = vec![];
    let mut senses = vec![];
    for (i, &(x, y)) in targets.iter().enumerate() {
        let id = i as u64 + 2;
        let config = EnemyConfig {
            move_speed: 0.,
            ..Default::default()
        };
        let brain = EnemyBrain::new(id, Vec2::new(5.5 + x, 5.5 + y), config).unwrap();
        let hp = FpsTargetState::new(id, CharacterVitals::new(50, 50));
        enemies.push(FpsEnemyUnit::new(brain, hp, 0.3, 0.6, 0.6).unwrap());
        senses.push(FpsEnemySense {
            enemy_id: id,
            player_visible: true,
            ..Default::default()
        });
    }
    let player =
        PlayerController::new(Vec2::new(5.5, 5.5), 0., ControllerConfig::default()).unwrap();
    let mut game = FpsRuntime::new(
        player,
        FpsTargetState::new(1, CharacterVitals::new(100, 100)),
        WeaponState::new(AK102_GAMEPLAY_PROFILE, 2, 20).unwrap(),
        CombatProfile {
            damage: 18,
            max_range: 12.,
        },
        enemies,
    )
    .unwrap();
    game.equip_berserk(true);
    (game, senses)
}

fn tick(senses: &[FpsEnemySense], swing: bool) -> FpsStepInput<'_> {
    FpsStepInput {
        delta_seconds: STEP,
        controls: ControlInput::default(),
        weapon: WeaponInput {
            trigger_held: swing,
        },
        aim_ray_override: None,
        wall_distance: None,
        muzzle_position: None,
        enemy_senses: senses,
        player_defense_skill: 0,
        player_defense_roll_multiplier: 1.,
        enemy_attack_roll_multipliers: &[],
    }
}

#[test]
fn sweep_is_a_single_pass_from_right_to_left_without_shots_or_ammo() {
    let (mut game, senses) = arena(&[(-1., 1.2), (1., 1.2), (0., 1.4), (0., -1.4), (0., 3.)]);
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    let stowed = game.weapon();
    assert_eq!(game.add_reserve_ammo(10), 0);
    assert!(game.start_reload().is_err());
    let mut hits = vec![];
    let mut cues = vec![];
    for step in 1..=168 {
        let frame = game.step(tick(&senses, step == 1), grid).unwrap();
        assert!(
            frame.weapon.shot.is_none() && frame.tracer.is_none() && frame.pellet_traces.is_empty()
        );
        assert_eq!(frame.weapon, WeaponFrame::default());
        for hit in frame.damage {
            assert!((60..=88).contains(&step));
            assert_eq!(hit.event.kind, FpsDamageKind::PlayerMelee);
            assert_eq!(hit.event.damage, 26);
            hits.push(hit.event.target_id);
        }
        if let Some(cue) = game.blade_event() {
            cues.push((step, cue));
        }
    }
    assert_eq!(hits, [3, 4, 2]);
    assert_eq!(cues[0], (56, BladeEvent::Sweep));
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[1].1, BladeEvent::Hit);
    assert_eq!(game.weapon(), stowed);
    assert_eq!(game.blade_frame(), 0.);
}

#[test]
fn heavy_uses_contact_frame_nearest_visible_body_and_respects_walls() {
    for wall in [false, true] {
        let (mut game, mut senses) = arena(&[(0., 2.4), (0., 1.9), (0., 1.8), (1.3, 0.6)]);
        senses[2].player_visible = false;
        let mut map = [false; 144];
        map[6 * 12 + 5] = wall;
        let grid = GridCollision::new(12, 12, &map).unwrap();
        game.press_heavy_strike();
        for step in 1..132 {
            let frame = game.step(tick(&senses, step == 1), grid).unwrap();
            assert!(frame.damage.is_empty());
            assert_eq!(
                game.blade_event(),
                (step == 116).then_some(BladeEvent::Heavy)
            );
        }
        let before = game.clone();
        let mut invalid = tick(&senses, false);
        invalid.delta_seconds = f32::NAN;
        assert!(game.step(invalid, grid).is_err());
        assert_eq!(game, before);
        let frame = game.step(tick(&senses, false), grid).unwrap();
        if wall {
            assert!(frame.damage.is_empty());
            assert_eq!(game.blade_event(), Some(BladeEvent::Slam));
        } else {
            assert_eq!(frame.damage.len(), 1);
            assert_eq!(frame.damage[0].event.target_id, 3);
            assert_eq!(frame.damage[0].event.damage, 55);
            assert_eq!(game.enemies()[1].brain().mode(), EnemyMode::Dead);
            assert_eq!(game.blade_event(), Some(BladeEvent::Hit));
        }
        assert!(game
            .step(tick(&senses, false), grid)
            .unwrap()
            .damage
            .is_empty());
        assert_eq!(game.blade_event(), None);
    }
}

#[test]
fn timed_guard_and_automatic_riposte_recheck_the_original_target() {
    for lost in [false, true] {
        let (mut game, mut senses) = arena(&[(0., 0.85), (0., 1.5)]);
        let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
        game.press_parry();
        let mut guard = None;
        let mut counter = None;
        let mut cues = vec![];
        for step in 1..=150 {
            let frame = game.step(tick(&senses, false), grid).unwrap();
            if let Some(cue) = game.blade_event() {
                cues.push((step, cue));
            }
            match game.parry_event() {
                Some(ParryEvent::Guard) => {
                    assert!(guard.replace(step).is_none());
                    assert!((20..=72).contains(&step));
                    senses[0].player_visible = !lost;
                }
                Some(ParryEvent::Counter { perfect }) => {
                    assert!(perfect && counter.replace(step).is_none());
                    assert_eq!(frame.damage.len(), 1);
                    assert_eq!(frame.damage[0].event.kind, FpsDamageKind::PlayerCounter);
                    assert_eq!(frame.damage[0].event.target_id, 2);
                }
                None => assert!(frame.damage.is_empty()),
            }
        }
        let guard = guard.unwrap();
        assert_eq!(
            cues[..3],
            [
                (1, BladeEvent::Raise),
                (guard + 8, BladeEvent::Clang),
                (guard + 100, BladeEvent::Fast)
            ]
        );
        assert_eq!(counter, (!lost).then_some(guard + 116));
        assert_eq!(game.counter_streak(), u8::from(!lost));
        assert_eq!(game.player_health().vitals().hp(), 100);
        assert_eq!(game.enemies()[1].health().vitals().hp(), 50);
    }
}

#[test]
fn late_guard_rear_attack_and_cancelled_swing_do_not_grant_free_hits() {
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    for (pos, press) in [((0., 0.8), 25), ((0., -0.8), 1)] {
        let (mut game, senses) = arena(&[pos]);
        for step in 1..=45 {
            if step == press {
                game.press_parry();
            }
            game.step(tick(&senses, false), grid).unwrap();
            assert_eq!(game.parry_event(), None);
        }
        assert!(game.player_health().vitals().hp() < 100);
    }
    let (mut game, senses) = arena(&[(0., 1.6)]);
    game.press_heavy_strike();
    for _ in 0..120 {
        game.step(tick(&senses, false), grid).unwrap();
    }
    game.equip_berserk(false);
    game.equip_berserk(true);
    for _ in 0..140 {
        assert!(game
            .step(tick(&senses, false), grid)
            .unwrap()
            .damage
            .is_empty());
        assert_eq!(game.blade_event(), None);
    }
}

#[test]
fn hud_tracks_guard_and_uninterrupted_counter_on_the_simulation_clock() {
    let (mut game, senses) = arena(&[]);
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    game.press_parry();
    for step in 1..=104 {
        game.step(tick(&senses, false), grid).unwrap();
        let expected = match step {
            1..=19 => 1,
            20..=71 => 2,
            72..=103 => 5,
            _ => 0,
        };
        assert_eq!(game.parry_status(), expected, "step {step}");
        assert!((game.blade_action_progress() - (step % 104) as f32 / 104.).abs() < 1e-5);
    }
    game.berserk.as_mut().unwrap().start(Action::Deflect);
    for step in 1..192 {
        game.step(tick(&senses, false), grid).unwrap();
        assert_eq!(game.parry_status(), 3);
        assert!((game.blade_action_progress() - step as f32 / 192.).abs() < 1e-5);
    }
    game.equip_berserk(false);
    assert_eq!(game.blade_action_progress(), 0.);
}

#[test]
fn katana_cross_cut_and_precise_thrust_preserve_stowed_ammo() {
    let (mut game, senses) = arena(&[(0., 1.7), (0.85, 2.)]);
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    game.equip_blade(true, true);
    let ammo = game.weapon();
    let mut hits = vec![];
    for _ in 0..140 {
        let frame = game.step(tick(&senses, true), grid).unwrap();
        for hit in frame.damage {
            hits.push((hit.event.target_id, hit.event.damage, game.rising_cut()));
        }
    }
    assert_eq!(hits, [(2, 19, true), (2, 19, false)]);
    game.press_heavy_strike();
    let mut targets = vec![];
    for _ in 0..130 {
        for hit in game.step(tick(&senses, false), grid).unwrap().damage {
            targets.push(hit.event.target_id);
        }
    }
    assert_eq!(targets, [2]);
    assert_eq!(game.weapon(), ammo);
}

#[test]
fn late_guard_breaks_only_against_heavy_steel() {
    for (age, heavy, success) in [(2., true, true), (9., true, false), (9., false, true)] {
        let mut blade = Berserk {
            action: Action::Guard,
            frame: PARRY_WINDOW_START + age,
            ..Default::default()
        };
        assert_eq!(
            blade.deflect_moon(Vec2::default(), 0., Vec2::new(0., 1.), false, heavy),
            success
        );
        assert_eq!(blade.target().is_some(), success);
        assert_ne!(blade.status(), 2);
    }
}

#[test]
fn wolf_chain_cast_reaches_a_single_distant_target_and_preserves_ammo() {
    let (mut game, senses) = arena(&[(0., 6.5), (0.1, 7.0), (0., 7.7)]);
    game.personal_blade = 7;
    let stowed = game.weapon();
    let grid = GridCollision::new(16, 16, &[false; 256]).unwrap();
    game.press_heavy_strike();
    let mut hits = Vec::new();
    for step in 0..80 {
        let frame = game.step(tick(&senses, false), grid).unwrap();
        assert!(frame.weapon.shot.is_none());
        for hit in frame.damage {
            assert!((5..25).contains(&step));
            hits.push(hit.event.target_id);
        }
    }
    assert_eq!(hits, [2]);
    assert_eq!(game.weapon(), stowed);
    assert!(!game.blade_action_busy());
}

#[test]
fn wolf_blood_moon_chord_hits_once_per_visible_target_and_updates_clock() {
    let (mut game, senses) = arena(&[(-1., 1.5), (1., 1.5), (0., 2.6), (0., -1.4), (0., 3.6)]);
    game.personal_blade = 7;
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    game.press_heavy_strike();
    let mut hits = Vec::new();
    for step in 0..240 {
        let frame = game.step(tick(&senses, step == 0), grid).unwrap();
        assert!(frame.weapon.shot.is_none());
        for hit in frame.damage {
            assert!((153..=156).contains(&step));
            hits.push(hit.event.target_id);
        }
        if (1..232).contains(&step) {
            assert!(game.blade_frame() >= 360.);
        }
    }
    hits.sort_unstable();
    assert_eq!(hits, [2, 3, 4]);
    assert!(!game.blade_action_busy());
}

#[test]
fn wolf_chain_cast_does_not_pass_through_wall() {
    let (mut game, senses) = arena(&[(0., 3.5)]);
    game.personal_blade = 7;
    let mut solid = [false; 144];
    solid[7 * 12 + 5] = true;
    let grid = GridCollision::new(12, 12, &solid).unwrap();
    game.press_heavy_strike();
    for _ in 0..230 {
        assert!(game
            .step(tick(&senses, false), grid)
            .unwrap()
            .damage
            .is_empty());
    }
}

#[test]
fn wolf_quick_cast_alternates_sickles_catches_early_and_rejects_far_body() {
    let (mut game, senses) = arena(&[(0., 3.4), (0., 4.1)]);
    game.personal_blade = 7;
    let stowed = game.weapon();
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    let mut modes = Vec::new();
    for _ in 0..2 {
        let mut hits = Vec::new();
        for step in 0..60 {
            let frame = game.step(tick(&senses, step == 0), grid).unwrap();
            if step == 0 {
                modes.push(game.rising_cut());
            }
            assert!(frame.weapon.shot.is_none());
            for hit in frame.damage {
                assert!((4..=10).contains(&step));
                assert_eq!(hit.event.damage, 25);
                hits.push(hit.event.target_id);
            }
        }
        assert_eq!(hits, [2]);
        assert!(!game.blade_action_busy());
    }
    assert_ne!(modes[0], modes[1]);
    assert_eq!(game.weapon(), stowed);
}

#[test]
fn wolf_buffers_one_follow_up_during_recall() {
    let (mut game, senses) = arena(&[(0., 5.2)]);
    game.personal_blade = 7;
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    let mut hits = Vec::new();
    let mut saw_far = false;
    for step in 0..190 {
        if step == 24 {
            game.press_heavy_strike();
        }
        let frame = game.step(tick(&senses, step == 0), grid).unwrap();
        let key = game.blade_frame();
        saw_far |= (300. ..330.).contains(&key);
        for hit in frame.damage {
            hits.push(hit.event.target_id);
        }
    }
    assert!(saw_far);
    assert_eq!(hits, [2]);
    assert!(!game.blade_action_busy());
}

#[test]
fn wolf_twin_cast_hits_distinct_sides_once_and_preserves_moon_and_ammo() {
    let (mut game, senses) = arena(&[(-1., 4.1), (1., 4.1), (0., 5.2)]);
    game.personal_blade = 7;
    let stowed = game.weapon();
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    game.press_parry();
    let mut hits = Vec::new();
    for step in 0..93 {
        let frame = game.step(tick(&senses, step == 0), grid).unwrap();
        if step < 45 {
            assert!((480. ..502.).contains(&game.blade_frame()));
        }
        assert!(frame.weapon.shot.is_none());
        for hit in frame.damage {
            assert_eq!(hit.event.damage, 35);
            hits.push(hit.event.target_id);
        }
    }
    hits.sort_unstable();
    assert_eq!(hits, [2, 3]);
    assert!(!game.blade_action_busy());
    assert_eq!(game.weapon(), stowed);
}

#[test]
fn wolf_guard_queued_during_recall_without_triggering_twin() {
    let (mut game, senses) = arena(&[]);
    game.personal_blade = 7;
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    for step in 0..90 {
        if step == 16 {
            game.press_parry();
        }
        game.step(tick(&senses, step == 0), grid).unwrap();
        if step < 27 {
            assert!((460. ..474.).contains(&game.blade_frame()));
        } else if step > 29 {
            assert!((195. ..221.).contains(&game.blade_frame()));
        }
    }
    assert_eq!(game.parry_status(), 2);
}

#[test]
fn wolf_crossed_guard_deflects_and_counters_only_the_attacker() {
    let (mut game, senses) = arena(&[(0., 0.85), (0., 1.5)]);
    game.personal_blade = 7;
    let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
    game.press_parry();
    let mut guard = false;
    let mut counter = false;
    for _ in 0..150 {
        let result = game.step(tick(&senses, false), grid).unwrap();
        match game.parry_event() {
            Some(ParryEvent::Guard) => guard = true,
            Some(ParryEvent::Counter { perfect }) => {
                assert!(perfect);
                assert_eq!(result.damage.len(), 1);
                assert_eq!(result.damage[0].event.target_id, 2);
                counter = true;
            }
            None => {}
        }
    }
    assert!(guard && counter);
    assert_eq!(game.player_health().vitals().hp(), 100);
    assert_eq!(game.enemies()[1].health().vitals().hp(), 50);
}

/// The public runtime and authored clip keys must stay in sync at 120Hz.
/// Targets between the old and new envelopes distinguish an actual range
/// increase from a presentation-only change.
#[test]
fn wolf_accelerated_casts_keep_contact_and_recall_on_one_clock() {
    for (action, range, rate, frames) in [
        (Action::FangQuick, 3.5, QUICK.rate, QUICK.frames),
        (Action::FangChain, 7.0, FAR.rate, FAR.frames),
        (Action::FangTwin, 4.7, TWIN.rate, TWIN.frames),
        (Action::FangMoon, 2.2, MOON_RATE, 90.),
    ] {
        for wall in [false, true] {
            let (mut game, senses) = arena(&[(0., range)]);
            game.personal_blade = 7;
            let mut map = [false; 256];
            map[6 * 16 + 5] = wall;
            let grid = GridCollision::new(16, 16, &map).unwrap();
            let mut blade = game.berserk.unwrap();
            blade.start(action);
            game.berserk = Some(blade);
            let mut hits = vec![];
            let mut ticks = 0;
            let mut last = 0.;
            while game.blade_action_busy() && ticks < 500 {
                let blade = game.berserk.unwrap();
                game.advance_berserk(blade, tick(&senses, false), grid, false, &mut hits)
                    .unwrap();
                let key = game.blade_frame();
                if key != 0. {
                    assert!(key >= last);
                    last = key;
                }
                ticks += 1;
            }
            let expected = (f64::from(frames) / (30. * f64::from(STEP) * rate)).ceil() as i32;
            assert!(
                (ticks - expected).abs() <= 1,
                "{action:?} ticks={ticks}, expected={expected}"
            );
            assert_eq!(hits.len(), usize::from(!wall), "{action:?}, wall={wall}");
            assert!(!game.blade_action_busy());
        }
    }
}

#[test]
fn wolf_guard_keeps_same_raise_and_active_window_with_faster_recovery() {
    let mut first = None;
    for species in [0, 7] {
        let (mut game, senses) = arena(&[]);
        game.personal_blade = species;
        let grid = GridCollision::new(12, 12, &[false; 144]).unwrap();
        let mut blade = game.berserk.unwrap();
        blade.start(Action::Guard);
        game.berserk = Some(blade);
        let mut counts = [0; 8];
        while game.blade_action_busy() {
            let status = game.parry_status() as usize;
            counts[status] += 1;
            let blade = game.berserk.unwrap();
            game.advance_berserk(blade, tick(&senses, false), grid, false, &mut Vec::new())
                .unwrap();
        }
        if let Some(normal) = first {
            let normal: [i32; 8] = normal;
            assert_eq!(counts[1], normal[1]);
            assert_eq!(counts[2], normal[2]);
            assert!(counts[5] < normal[5]);
        } else {
            first = Some(counts);
        }
    }
}
