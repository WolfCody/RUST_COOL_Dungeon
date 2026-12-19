// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use dungeon_fps::runtime::guntest::{COUNT, FIRST, SPAWNS};
use dungeon_render::world_mesh::gun_test as map;
const MONITOR: usize = 48 + COUNT * 12;
const PACKET: usize = MONITOR + 4;

fn create() -> Result<AndroidFpsSession, String> {
    let (width, height) = (map::WIDTH, map::HEIGHT);
    let (x, y) = map::SPAWN;
    let solid = map::collision_grid();
    let tile_types = solid.iter().map(|&w| if w { 4 } else { 1 }).collect();
    let mut s = AndroidFpsSession::new_with_live(
        FpsSessionConfig {
            width,
            height,
            world_seed: 516,
            depth: 0,
            branch: 0,
            entrance_cell: y * width + x,
            exit_cell: None,
            solid,
            tile_types,
            height_field: HeightField::flat(width, height, 0., 3.45).map_err(|e| e.to_string())?,
            player_position: Vec2::new(x as f32 + 0.5, y as f32 + 0.5),
            player_yaw: 0.,
            enemy_spawns: SPAWNS
                .into_iter()
                .enumerate()
                .map(|(i, p)| (FIRST + i as u64, p, 65, EnemyConfig::default()))
                .collect(),
            enemy_visual_kinds: vec![0; COUNT],
            item_snapshots: Vec::new(),
            backpack_items: Vec::new(),
            backpack_capacity: None,
            player_hp: 100,
            player_max_hp: 100,
        },
        false,
    )?;
    s.world_mesh = map::build().map_err(|e| e.to_string())?;
    if !s.bind_operator(7, true) {
        return Err("GuNTest: invalid operator".into());
    }
    s.runtime.start_gun_test().map_err(|e| e.to_string())?;
    Ok(s)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeCreateGunTest(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jlong {
    match create() {
        Ok(s) => {
            let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
            if handle <= 0 {
                throw_state(&mut env, "FPS session handle space is exhausted");
                return 0;
            }
            sessions().insert(handle, s);
            handle
        }
        Err(e) => {
            throw_argument(&mut env, e);
            0
        }
    }
}

fn packet(s: &mut AndroidFpsSession, command: i32) -> Option<[f32; PACKET]> {
    let ready = !s.runtime.weapon().is_reloading() && !s.runtime.blade_action_busy();
    let remaining = s
        .runtime
        .enemies()
        .iter()
        .filter(|e| e.health().vitals().is_alive())
        .count();
    let drill = s.runtime.gun_test.as_mut()?;
    if (ready && !drill.cleared) || command == -1 {
        drill.patient.request(command);
    }
    let mut out = [0.; PACKET];
    let mut body = [0.; 40];
    drill.patient.write(&mut body);
    out[..40].copy_from_slice(&body);
    out[40..48].copy_from_slice(&[
        drill.time,
        drill.reports as f32,
        drill.fire_origin.x,
        drill.fire_origin.y,
        remaining as f32,
        drill.cleared as u8 as f32,
        drill.shooter as f32,
        ready as u8 as f32,
    ]);
    out[MONITOR..].copy_from_slice(&drill.patient.monitor());
    for (a, p) in drill.team.iter().zip(out[48..MONITOR].chunks_exact_mut(12)) {
        p.copy_from_slice(&[
            a.pos.x,
            a.pos.y,
            a.face.x,
            a.face.y,
            a.lean,
            a.stride,
            a.flash,
            a.reload,
            a.plates[0],
            a.plates[1],
            a.down,
            0.,
        ]);
    }
    Some(out)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeGunTestFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    command: jint,
    output: JFloatArray<'_>,
) -> jboolean {
    if output.is_null() || env.get_array_length(&output).ok() != Some(PACKET as i32) {
        return 0;
    }
    let Some(data) = get_session_mut(&mut sessions(), handle)
        .ok()
        .and_then(|s| packet(s, command))
    else {
        return 0;
    };
    env.set_float_array_region(&output, 0, &data).is_ok() as jboolean
}
#[cfg(test)]
mod tests {
    use super::*;
    fn step(s: &mut AndroidFpsSession, forward: f32, fire: bool) {
        s.step(
            1. / 60.,
            FrameControls {
                move_forward: forward,
                move_right: 0.,
                look_x: 0.,
                look_y: 0.,
                sprint: false,
                trigger_held: fire,
            },
            false,
            false,
        )
        .unwrap();
    }
    #[test]
    fn sandbox_never_attaches_to_campaign_or_red_moon() {
        let mut g = create().unwrap();
        assert!(packet(&mut super::super::tests::test_session(), 1).is_none());
        assert!(packet(&mut red_moon_session().unwrap(), 1).is_none());
        assert_eq!(g.active_weapon, ViewmodelKind::Ak102);
        assert!(g.world_mesh.vertex_count() < 65000);
        let collision =
            GridCollision::with_height_field(g.width, g.height, &g.solid, &g.height_field).unwrap();
        for pos in SPAWNS {
            assert!(dungeon_fps::find_navigation_path(
                collision,
                g.runtime.player_controller().position(),
                pos,
                0.23
            )
            .unwrap()
            .is_some());
        }
        for _ in 0..60 {
            step(&mut g, 0., false);
        }
        assert_eq!(packet(&mut g, 0).unwrap()[41], 0.);
        assert_eq!(g.runtime.player_health().vitals().hp(), 100);
    }
    #[test]
    fn simulated_engagement_moves_squad_and_wounds_player() {
        let mut g = create().unwrap();
        let mut tilted = false;
        for n in 0..1800 {
            if !g.runtime.player_health().vitals().is_alive() {
                break;
            }
            step(&mut g, if n < 118 { 1. } else { 0. }, n < 24);
            let team = g.runtime.gun_test.unwrap().team;
            tilted |= team.iter().any(|a| a.lean.abs() > 0.15);
            for a in team {
                assert!(!g.solid[a.pos.x as usize + a.pos.y as usize * g.width]);
            }
        }
        let frame = packet(&mut g, 0).unwrap();
        assert!(tilted);
        assert!(frame[41] > 0. && frame[37] < 100.);
        assert_eq!(g.runtime.player_health().vitals().hp(), frame[37] as i32);
    }
}
