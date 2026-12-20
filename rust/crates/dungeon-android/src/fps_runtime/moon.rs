// SPDX-License-Identifier: GPL-3.0-or-later
//! One immutable vertex upload, then one small palette + checkpoint per court frame.
use super::*;
use dungeon_render::{moon_avatar, world_mesh::red_moon as court};

const SAVE: usize = 32;
const HUD: usize = moon_avatar::PALETTE_FLOATS;
const FRAME: usize = HUD + 20;
const ARMED_FRAME: usize = FRAME + moon_avatar::WEAPON_PALETTE_FLOATS;

// Cinematic presentation follows only the saved boss clock, not wall time.
// Ease in/out on the first/last beats of the ritual so resuming a save
// reconstructs exactly the same camera and letterbox.
fn cinematic_weight(action: i32, progress: f32) -> f32 {
    let smooth = |v: f32| {
        let t = v.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    match action {
        31 | 57 => smooth(progress / 0.22) * smooth((1. - progress) / 0.24),
        58 => 0.65 * smooth(progress / 0.26) * smooth((1. - progress) / 0.3),
        20 => smooth(progress * 2.),
        21 => 1.,
        22 => smooth((1. - progress) * 2.),
        47 => smooth(progress * 2.),
        48 => 1.,
        49 => smooth((1. - progress) * 2.5),
        36 => smooth(progress * 2.),
        37 => 1.,
        38 | 39 => smooth((1. - progress) * 3.),
        _ => 0.,
    }
}

// Edge-trigger the existing Berserk recordings on fixed ticks, including
// ticks that would otherwise be skipped by a slow display frame.
pub(super) fn action_audio(flags: u32, phase: i32, action: i32) -> u32 {
    use dungeon_audio::live::*;
    let katana = dungeon_core::red_moon_floor::leads_with_katana(phase, action);
    let code = match action {
        2..=4 | 6 | 7 | 29 => STONE_STEP,
        8 | 10 | 12 | 18 | 20 | 36 => WOLF_GROWL,
        16 | 37 => WOLF_BREATH,
        23 | 25 | 32 | 43 | 45 | 50 | 53 | 55 => RUNE_DRONE,
        15 | 27 | 28 | 52 if katana => return KatanaCue::Clang.event(flags),
        27 => return boss_event(flags, BladeSound::Clang as u32),
        9 | 11 | 13 | 19 | 30 | 35 | 44 | 51 | 54 | 56 if katana => {
            return KatanaCue::Sweep.event(flags)
        }
        _ => return boss_event(flags, blade_cue(action)),
    };
    court_event(flags, code)
}

fn blade_cue(action: i32) -> u32 {
    let sound = match action {
        5..=7 => BladeSound::Raise,
        9 | 19 => BladeSound::Sweep,
        11 | 51 | 56 => BladeSound::Heavy,
        13 => BladeSound::Fast,
        14 => BladeSound::Draw,
        15 => BladeSound::Clang,
        17 | 26 | 33 | 46 | 54 => BladeSound::Slam,
        20 | 23 | 32 | 43 | 53 => BladeSound::Raise,
        21 | 24 => BladeSound::Draw,
        22 | 28 | 52 => BladeSound::Clang,
        30 | 35 | 44 => BladeSound::Fast,
        34 | 45 | 48 | 50 | 55 => BladeSound::Draw,
        _ => return 0,
    };
    sound as u32
}

/// Short gameplay cues fire once from an authoritative step boundary.
pub(super) fn handoff_audio(flags: u32, action: i32, old: f32, now: f32) -> u32 {
    use dungeon_audio::live::{boss_event, KatanaCue};
    use dungeon_core::red_moon_floor::{BELL_DRAW_SOUND, BELL_PLANT_CONTACT, BELL_RECLAIM_CONTACT};
    let crossed = |marker: f32| old < marker && now >= marker;
    match action {
        31 if crossed(BELL_PLANT_CONTACT) => boss_event(flags, BladeSound::Slam as u32),
        31 if crossed(BELL_DRAW_SOUND) => KatanaCue::Draw.event(flags),
        57 if crossed(BELL_RECLAIM_CONTACT) => boss_event(flags, BladeSound::Clang as u32),
        58 if crossed(0.5) => KatanaCue::Clang.event(flags),
        _ => flags,
    }
}

// Cue indices match the Android streaming table. Town keeps its own spatial jukebox.
const MOON_THRESHOLD: jint = 32;
fn floor_score(depth: i32, branch: i32) -> jint {
    const MAIN: [jint; 28] = [
        0,
        1,
        13,
        14,
        15,
        16,
        4,
        17,
        18,
        19,
        20,
        5,
        21,
        22,
        23,
        24,
        6,
        25,
        26,
        27,
        28,
        7,
        29,
        30,
        31,
        8,
        MOON_THRESHOLD,
        9,
    ];
    match depth {
        11..=15 if branch != 0 => [33, 34, 10, 35, 36][(depth - 11) as usize],
        _ => MAIN[depth.clamp(0, 27) as usize],
    }
}

#[test]
fn floor_playlist() {
    let mut seen = std::collections::BTreeSet::new();
    assert_eq!(floor_score(0, 0), 0);
    for cue in (1..=27)
        .map(|d| floor_score(d, 0))
        .chain((11..=15).map(|d| floor_score(d, 1)))
    {
        assert!(
            (1..=36).contains(&cue) && seen.insert(cue),
            "duplicate or missing cue {cue}"
        );
    }
    assert_eq!(floor_score(13, 1), 10);
    assert_eq!(floor_score(25, 0), 8);
}

impl AndroidFpsSession {
    /// Select a streamed asset using the committed simulation state. No
    /// second combat clock, including after restoring a phase-III save.
    fn score(&self) -> jint {
        if !self.runtime.player_health().vitals().is_alive() {
            return 0;
        }
        match self.runtime.red_moon_boss() {
            Some(boss) if boss.action == 1 || boss.hp == 0 => MOON_THRESHOLD,
            Some(boss) if boss.phase() >= 2 => 3,
            Some(_) => 2,
            None if self.moon_court => MOON_THRESHOLD,
            None if self.depth == 0 && (self.width, self.height) == (20, 18) => 11,
            None if self.depth > 0 => floor_score(self.depth, self.branch),
            _ => 0, // Keep Wolf Haven's spatial jukebox and equipment labs independent.
        }
    }

    fn enter_moon(&mut self, cleared: bool, words: &[i32]) -> bool {
        // A pre-expansion Amulet save can also have depth 26.
        if self.depth != 26
            || self.branch != 0
            || self.width != court::WIDTH
            || self.height != court::HEIGHT
            || self.moon_court
        {
            return false;
        }
        let Ok(mesh) = court::build() else {
            return false;
        };
        self.world_mesh = mesh;
        self.moon_court = true;
        // Cleared levels stay traversable on the way back, even after save upgrades.
        if !cleared && !self.runtime.restore_red_moon(words) {
            self.runtime.start_red_moon();
        }
        if self.runtime.red_moon_sealed() {
            self.select_weapon(ViewmodelKind::Berserk);
        }
        true
    }

    // Authored frontal three-quarter shot. The court has an open interior;
    // clamp the presentation camera to its traversable perimeter. Gameplay
    // position, world hit rays and controller yaw are never modified.
    pub(super) fn moon_camera(&self, pose: CameraPose) -> Option<(CameraPose, f32)> {
        let boss = self.runtime.red_moon_boss().filter(|b| b.cinematic())?;
        let weight = cinematic_weight(boss.action, boss.progress());
        let player = self.runtime.player_controller().position();
        let x = player.x - boss.pos.x;
        let y = player.y - boss.pos.y;
        let front = if x.hypot(y) > 0.1 {
            y.atan2(x)
        } else {
            boss.yaw
        };
        let t = boss.weapon_stage_progress();
        let ease = |start: f32, end: f32| {
            let a = ((t - start) / (end - start)).clamp(0., 1.);
            a * a * (3. - 2. * a)
        };
        // The second bell follows the salute; for the last bell pull away
        // as the chains part. Bias the entire orbit inward near the walls.
        let front = if matches!(boss.action, 31 | 57) {
            let half_x = court::WIDTH as f32 * 0.5;
            let half_y = court::HEIGHT as f32 * 0.5;
            let inward = (half_y - boss.pos.y).atan2(half_x - boss.pos.x);
            let margin =
                (half_x - (boss.pos.x - half_x).abs()).min(half_y - (boss.pos.y - half_y).abs());
            let delta = (inward - front + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            front + delta * ((4.5 - margin) / 2.).clamp(0., 1.)
        } else {
            front
        };
        let angle = front
            + match boss.action {
                31 => -0.55 + 0.94 * t,
                57 => 0.49 - 0.86 * t,
                58 => -0.31 + 0.45 * t,
                20 => -0.62 + 0.56 * ease(0., 1.),
                21 => -0.06 + 0.20 * boss.progress(),
                47 => -0.42 + 0.24 * boss.progress(),
                48 => -0.18 + 0.36 * boss.progress(),
                49 => 0.18 + 0.22 * boss.progress(),
                36 => -0.32 + 0.56 * ease(0., 1.),
                37..=39 => 0.24,
                _ => 0.14 + 0.08 * boss.progress(),
            };
        let radius = match boss.action {
            31 => 4.05 - 2.1 * ease(0., 0.56) + 1.2 * ease(0.66, 1.),
            57 => 2.8 - 1.35 * ease(0., 0.32) + 2.2 * ease(0.38, 0.68),
            20 => 6.3 - 1.6 * ease(0., 1.),
            21 => 4.7,
            47 => 4.4 - 1.7 * boss.progress(),
            48 => 2.7 - 0.65 * boss.progress(),
            49 => 2.05 + 2.8 * boss.progress(),
            36 => 4.1 - 1.6 * ease(0., 1.),
            37 => 2.5,
            38 | 39 => 2.5 + 1.6 * ease(0., 1.),
            _ => 4.7 + 0.5 * boss.progress(),
        };
        let (sin, cos) = angle.sin_cos();
        let target_x = (boss.pos.x + radius * cos).clamp(1.5, court::WIDTH as f32 - 1.5);
        let target_y = (boss.pos.y + radius * sin).clamp(1.5, court::HEIGHT as f32 - 1.5);
        let x = pose.position.x + (target_x - pose.position.x) * weight;
        let y = pose.position.y + (target_y - pose.position.y) * weight;
        let (height, focus) = match boss.action {
            31 => (0.65 + 0.90 * ease(0.04, 0.58), 1.49),
            57 => (
                0.69 + 0.55 * ease(0.27, 0.52),
                1.19 + 0.33 * ease(0.26, 0.5),
            ),
            20 => (0.38 + 0.90 * ease(0., 1.), 1.55 - 0.35 * ease(0., 1.)),
            36 => (1.48 - 0.44 * ease(0., 1.), 1.35 - 0.44 * ease(0.1, 0.85)),
            37..=39 => (1.04, 0.91),
            _ => (1.28, 1.20),
        };
        let z = pose.position.z + (height - pose.position.z) * weight;
        let dx = boss.pos.x - x;
        let dy = boss.pos.y - y;
        let yaw = dx.atan2(dy);
        let pitch = (focus - z).atan2(dx.hypot(dy).max(0.1));
        let turn = (yaw - pose.yaw_radians + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let shot = CameraPose::new(
            CameraVec3::new(x, y, z),
            pose.yaw_radians + turn * weight,
            pose.pitch_radians + (pitch - pose.pitch_radians) * weight,
            1.52,
        )
        .ok()?;
        Some((shot, weight))
    }

    #[cfg(test)]
    fn moon_frame(&self, frame: &mut [f32; FRAME]) -> Option<[i32; SAVE]> {
        self.moon_frame_with_weapons(frame, &mut [0.; moon_avatar::WEAPON_PALETTE_FLOATS])
    }

    fn moon_frame_with_weapons(
        &self,
        frame: &mut [f32; FRAME],
        weapons: &mut [f32; moon_avatar::WEAPON_PALETTE_FLOATS],
    ) -> Option<[i32; SAVE]> {
        if !self.moon_court {
            return None;
        }
        let Some(boss) = self.runtime.red_moon_boss() else {
            frame[HUD + 5] = 1.;
            return Some([0; SAVE]);
        };
        if boss.visible()
            && !moon_avatar::write_combat_palette(
                moon_avatar::CombatPose {
                    position: [boss.pos.x, boss.pos.y, 0.],
                    yaw: boss.yaw,
                    action: boss.action,
                    progress: boss.progress(),
                    time: boss.time(),
                    phase: boss.phase(),
                    stage_progress: boss.weapon_stage_progress(),
                },
                &mut frame[..HUD],
                weapons,
            )
        {
            return None;
        }
        frame[HUD..].copy_from_slice(&[
            boss.hp as f32,
            boss.phase() as f32,
            boss.dialogue() as f32,
            boss.action as f32,
            boss.progress(),
            u8::from(boss.defeated()) as f32,
            boss.glow(),
            u8::from(boss.cinematic()) as f32,
            boss.ritual_dust(),
            boss.pos.x,
            boss.pos.y,
            0.,
            boss.yaw,
            boss.time(),
            u8::from(boss.sealed()) as f32,
            cinematic_weight(boss.action, boss.progress()),
            boss.gold_reward() as f32,
            self.runtime.player_controller().lab_step_readiness(),
            u8::from(self.judgment.active()) as f32,
            u8::from(boss.borrowed()) as f32,
        ]);
        Some(boss.save())
    }
}

// Chapter access is derived from the existing campaign checkpoint. Visiting
// a side branch, returning to town or loading an old run cannot erase entries.
fn watch_archive(deepest: i32, amulet: bool) -> i32 {
    if amulet {
        return 8;
    }
    1 + [5, 6, 11, 16, 21, 26].partition_point(|&at| at <= deepest) as i32
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_watchArchive(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    deepest: jint,
    amulet: jboolean,
) -> jint {
    watch_archive(deepest, amulet != 0)
}

#[test]
fn watch_only_unlocks_the_reply_after_receiving_the_amulet() {
    for (page, at) in [5, 6, 11, 16, 21, 26].into_iter().enumerate() {
        assert_eq!(watch_archive(at - 1, false), page as i32 + 1);
        assert_eq!(watch_archive(at, false), page as i32 + 2);
    }
    assert_eq!(watch_archive(27, false), 7);
    assert_eq!(watch_archive(0, true), 8);
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeEnterMoon(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    cleared: jboolean,
    saved: JIntArray<'_>,
) -> jboolean {
    let mut words = [0; SAVE];
    if !saved.is_null()
        && env.get_array_length(&saved).ok() == Some(SAVE as i32)
        && env.get_int_array_region(&saved, 0, &mut words).is_err()
    {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    session.enter_moon(cleared != 0, &words) as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    choice: jint,
    output: JFloatArray<'_>,
    saved: JIntArray<'_>,
) -> jboolean {
    if output.is_null() {
        return 0;
    }
    let size = env.get_array_length(&output).unwrap_or(0) as usize;
    if (!(FRAME - 2..=FRAME).contains(&size) && size != ARMED_FRAME)
        || (!saved.is_null() && env.get_array_length(&saved).ok() != Some(SAVE as i32))
    {
        return 0;
    }
    let mut frame = [0.; FRAME];
    let mut weapons = [0.; moon_avatar::WEAPON_PALETTE_FLOATS];
    let words = {
        let mut guard = sessions();
        let Ok(session) = get_session_mut(&mut guard, handle) else {
            return 0;
        };
        if matches!(choice, 1..=3) && session.runtime.choose_red_moon(choice) {
            session.refresh_training();
        }
        if session.operator.is_some()
            && session.active_weapon == ViewmodelKind::Berserk
            && session.runtime.personal_blade == 0
            && !session.runtime.red_moon_sealed()
        {
            session.refresh_training();
        }
        let Some(words) = session.moon_frame_with_weapons(&mut frame, &mut weapons) else {
            return 0;
        };
        words
    };
    if !saved.is_null() && env.set_int_array_region(&saved, 0, &words).is_err() {
        return 0;
    }
    if size == ARMED_FRAME
        && env
            .set_float_array_region(&output, FRAME as i32, &weapons)
            .is_err()
    {
        return 0;
    }
    env.set_float_array_region(&output, 0, &frame[..size.min(FRAME)])
        .is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonWeaponVertices(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    part: jint,
) -> jfloatArray {
    let Some(data) = moon_avatar::weapon_vertices(part) else {
        return std::ptr::null_mut();
    };
    let Ok(output) = env.new_float_array(data.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonVertices(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jfloatArray {
    let data = moon_avatar::vertices();
    let Ok(output) = env.new_float_array(data.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonCapeVertices(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jfloatArray {
    let data = dungeon_render::moon_cape::vertices();
    let Ok(output) = env.new_float_array(data.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&output, 0, data).is_err() {
        return std::ptr::null_mut();
    }
    output.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonCapePose(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    boss: JFloatArray<'_>,
    action: jint,
    progress: jfloat,
    time: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    use dungeon_render::moon_cape;
    if env
        .get_array_length(&boss)
        .ok()
        .map_or(true, |n| n < 9 * 16)
        || env.get_array_length(&output).ok() != Some(moon_cape::PALETTE_FLOATS as i32)
    {
        return 0;
    }
    let mut torso = [0.; 16];
    let mut palette = [0.; moon_cape::PALETTE_FLOATS];
    if env
        .get_float_array_region(&boss, 8 * 16, &mut torso)
        .is_err()
        || !moon_cape::write_palette(&torso, action, progress, time, &mut palette)
    {
        return 0;
    }
    env.set_float_array_region(&output, 0, &palette).is_ok() as jboolean
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeScore(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
) -> jint {
    let mut guard = sessions();
    get_session_mut(&mut guard, handle).map_or(0, |session| session.score())
}

/// Effects are bounded, deterministic triangles; Java only uploads the live prefix.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeMoonFx(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    combined: JFloatArray<'_>,
    aspect: jfloat,
    packet: JFloatArray<'_>,
    output: JFloatArray<'_>,
) -> jint {
    use dungeon_render::moon_fx;
    if ![x, y, z].iter().all(|v| v.is_finite())
        || env.get_array_length(&output).ok() != Some(moon_fx::MAX_FLOATS as i32)
    {
        return 0;
    }
    let mut frame = [0.; FRAME];
    let mut vertices = [0.; moon_fx::MAX_FLOATS];
    let mut cuts = [0.; dungeon_render::moon_slash::WORDS];
    let mut vp = [0.; 16];
    let project = !combined.is_null() && !packet.is_null();
    if project
        && (env.get_array_length(&packet).ok() != Some(16)
            || env.get_array_length(&combined).ok() != Some(16)
            || env.get_float_array_region(&combined, 0, &mut vp).is_err())
    {
        return 0;
    }
    let n = {
        let mut guard = sessions();
        let Ok(session) = get_session_mut(&mut guard, handle) else {
            return 0;
        };
        let mut weapons = [0.; moon_avatar::WEAPON_PALETTE_FLOATS];
        if session
            .moon_frame_with_weapons(&mut frame, &mut weapons)
            .is_none()
            || frame[HUD + 5] != 0.
        {
            return 0;
        }
        // The FX scratch palette is independent of the skinned body upload.
        if dungeon_core::red_moon_floor::leads_with_katana(frame[161] as i32, frame[163] as i32) {
            frame[144..160].copy_from_slice(&weapons[..16]);
        }
        let player = session.runtime.player_controller();
        let pos = player.position();
        let mut n = moon_fx::write(
            &frame,
            [x, y, z],
            [pos.x, pos.y, player.floor_height()],
            &mut vertices,
        );
        if project && n <= vertices.len() {
            n += session
                .judgment
                .present([x, y, z], &vp, aspect, &mut cuts, &mut vertices[n..]);
        }
        n
    };
    if project && env.set_float_array_region(&packet, 0, &cuts).is_err() {
        return 0;
    }
    if n > vertices.len()
        || env
            .set_float_array_region(&output, 0, &vertices[..n])
            .is_err()
    {
        return 0;
    }
    n as jint
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFreeDzekPose(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    time: jfloat,
    output: JFloatArray<'_>,
) -> jboolean {
    if env.get_array_length(&output).ok() != Some(HUD as i32) {
        return 0;
    }
    let mut palette = [0.; HUD];
    if !moon_avatar::write_free_dzek([x, y, z], time, &mut palette) {
        return 0;
    }
    env.set_float_array_region(&output, 0, &palette).is_ok() as jboolean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_sounds_are_edges_not_per_frame_state() {
        use dungeon_core::red_moon_floor::{
            BELL_DRAW_SOUND, BELL_PLANT_CONTACT, BELL_RECLAIM_CONTACT,
        };
        let lane = dungeon_audio::live::BOSS_CUE_SHIFT;
        for (action, marker, cue) in [
            (31, BELL_PLANT_CONTACT, 8),
            (31, BELL_DRAW_SOUND, 11),
            (57, BELL_RECLAIM_CONTACT, 6),
            (58, 0.5, 7),
        ] {
            assert_eq!(
                handoff_audio(0, action, marker - 0.001, marker),
                cue << lane
            );
            assert_eq!(handoff_audio(0, action, marker, marker + 0.001), 0);
        }
        assert_eq!(action_audio(0, 1, 9), 3 << lane);
        assert_eq!(action_audio(0, 2, 9), 2 << lane);
        assert_eq!(action_audio(0, 3, 52), 7 << lane);
        // The fourth phase can still swing the reclaimed greatsword.
        assert_eq!(action_audio(0, 4, 19), 3 << lane);
        assert_eq!(action_audio(0, 4, 9), 2 << lane);
        assert_eq!(
            action_audio(0, 4, 8),
            dungeon_audio::live::WOLF_GROWL << lane
        );
    }

    #[test]
    fn campaign_tick_sends_one_katana_draw_in_the_audio_snapshot() {
        let mut court = red_moon_session().unwrap();
        // Enter the same live 3D campaign scene as the player, and restore
        // its checkpoint at the start of the existing second Bell handoff.
        let mut checkpoint = court.runtime.red_moon_boss().unwrap().save();
        checkpoint[1] = 66_000;
        checkpoint[5] = 31;
        checkpoint[6] = 0f32.to_bits() as i32;
        checkpoint[7] = 2.3f32.to_bits() as i32;
        checkpoint[13] = 2;
        checkpoint[14] = 5;
        assert!(court.runtime.restore_red_moon(&checkpoint));
        let idle = FrameControls {
            move_forward: 0.,
            move_right: 0.,
            look_x: 0.,
            look_y: 0.,
            sprint: false,
            trigger_held: false,
        };
        let mut sequence = Vec::new();
        for _ in 0..(3 * SIMULATION_HZ as usize) {
            court
                .step(1.0 / f64::from(SIMULATION_HZ), idle, false, false)
                .unwrap();
            let extra = court.state_snapshot()[EXTRA_AUDIO_FLAGS_INDEX] as u32;
            let code = (extra >> dungeon_audio::live::BOSS_CUE_SHIFT) & 15;
            if code != 0 {
                sequence.push(code);
            }
            if court.runtime.red_moon_boss().unwrap().action != 31 {
                break;
            }
        }
        use dungeon_audio::live::{KatanaCue, STONE_STEP, WOLF_BREATH};
        // Two steps to the altar, Berserk plant, one draw, then recovery.
        assert_eq!(
            sequence,
            [
                STONE_STEP,
                STONE_STEP,
                8,
                KatanaCue::Draw as u32,
                WOLF_BREATH
            ]
        );
    }

    #[test]
    fn bell_shots_ease_back_to_the_player_and_reproduce_after_restore() {
        let mut lab = red_moon_session().unwrap();
        let pose = CameraPose::new(CameraVec3::new(15.5, 10.5, 1.41), 0.2, -0.1, 1.52).unwrap();
        for (action, phase) in [(31, 2), (57, 3)] {
            let mut saved = lab.runtime.red_moon_boss().unwrap().save();
            saved[1] = if phase == 2 { 66000 } else { 30000 };
            saved[5] = action;
            saved[7] = 2f32.to_bits() as i32;
            saved[13] = phase;
            saved[14] = phase + 3;
            for progress in [0f32, 0.5, 1.] {
                saved[6] = (progress * 2.).to_bits() as i32;
                assert!(lab.runtime.restore_red_moon(&saved));
                assert_eq!(lab.score(), 3);
                let (shot, weight) = lab.moon_camera(pose).unwrap();
                if progress == 0.5 {
                    assert_eq!(weight, 1.);
                    assert_ne!(shot.position, pose.position);
                    assert!(lab.runtime.restore_red_moon(&saved));
                    assert_eq!(lab.moon_camera(pose).unwrap().0.position, shot.position);
                } else {
                    assert_eq!(weight, 0.);
                    assert_eq!(shot.position, pose.position);
                    assert_eq!(shot.yaw_radians, pose.yaw_radians);
                    assert_eq!(shot.pitch_radians, pose.pitch_radians);
                }
            }
        }
    }

    #[test]
    fn sealed_swap_cycles_only_the_two_blades_and_restores_the_selected_one() {
        let mut lab = red_moon_session().unwrap();
        lab.switch_weapon();
        assert_eq!(lab.active_weapon, ViewmodelKind::Katana);
        let saved = lab.campaign_loadout();
        lab.switch_weapon();
        assert_eq!(lab.active_weapon, ViewmodelKind::Berserk);
        assert!(lab.restore_campaign_loadout(saved));
        assert_eq!(lab.active_weapon, ViewmodelKind::Katana);
        assert_eq!(lab.campaign_loadout(), saved);
        assert!(lab.runtime.choose_red_moon(2));
        assert!(lab.runtime.choose_red_moon(2));
        lab.switch_weapon();
        assert_eq!(lab.active_weapon, ViewmodelKind::Katana);
    }

    #[test]
    fn court_frame_and_resume_do_not_allocate_enemy_slots() {
        let mut lab = red_moon_session().unwrap();
        let mut frame = [0.; FRAME];
        let start = lab.moon_frame(&mut frame).unwrap();
        assert_eq!(frame[HUD], 100000.);
        assert_eq!(frame[HUD + 2], 1.);
        assert!(lab.runtime.choose_red_moon(1));
        let saved = lab.moon_frame(&mut frame).unwrap();
        assert_ne!(saved, start);
        assert!(frame.iter().all(|x| x.is_finite()));
        assert_eq!(frame[HUD + 2], 2.);
        assert!(lab.runtime.restore_red_moon(&start));
        assert_eq!(lab.moon_frame(&mut frame), Some(start));
        assert!(lab.runtime.enemies().is_empty());
        assert!(!lab.enter_moon(false, &saved));
    }
}
