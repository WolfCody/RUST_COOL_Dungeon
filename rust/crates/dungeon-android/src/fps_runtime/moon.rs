// SPDX-License-Identifier: GPL-3.0-or-later
//! One immutable vertex upload, then one small palette + checkpoint per court frame.
use super::*;
use dungeon_render::{moon_avatar, world_mesh::red_moon as court};

const SAVE: usize = 32;
const HUD: usize = moon_avatar::PALETTE_FLOATS;
const FRAME: usize = HUD + 7;

// Edge-trigger the existing Berserk recordings on fixed ticks, including
// ticks that would otherwise be skipped by a slow display frame.
pub(super) fn blade_cue(action: i32) -> u32 {
    let sound = match action {
        5..=7 => BladeSound::Raise,
        9 | 19 => BladeSound::Sweep,
        11 => BladeSound::Heavy,
        13 => BladeSound::Fast,
        14 => BladeSound::Draw,
        15 => BladeSound::Clang,
        17 => BladeSound::Slam,
        _ => return 0,
    };
    sound as u32
}

impl AndroidFpsSession {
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
        true
    }

    fn moon_frame(&self, frame: &mut [f32; FRAME]) -> Option<[i32; SAVE]> {
        if !self.moon_court {
            return None;
        }
        let Some(boss) = self.runtime.red_moon_boss() else {
            frame[HUD + 5] = 1.;
            return Some([0; SAVE]);
        };
        if boss.visible()
            && !moon_avatar::write_palette(
                [boss.pos.x, boss.pos.y, 0.],
                boss.yaw,
                boss.action,
                boss.progress(),
                boss.time(),
                &mut frame[..HUD],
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
        ]);
        Some(boss.save())
    }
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
    if output.is_null()
        || env.get_array_length(&output).ok() != Some(FRAME as i32)
        || (!saved.is_null() && env.get_array_length(&saved).ok() != Some(SAVE as i32))
    {
        return 0;
    }
    let mut frame = [0.; FRAME];
    let words = {
        let mut guard = sessions();
        let Ok(session) = get_session_mut(&mut guard, handle) else {
            return 0;
        };
        if matches!(choice, 1 | 2) {
            session.runtime.choose_red_moon(choice);
        }
        let Some(words) = session.moon_frame(&mut frame) else {
            return 0;
        };
        words
    };
    if !saved.is_null() && env.set_int_array_region(&saved, 0, &words).is_err() {
        return 0;
    }
    env.set_float_array_region(&output, 0, &frame).is_ok() as jboolean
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn court_frame_and_resume_do_not_allocate_enemy_slots() {
        let mut lab = red_moon_session().unwrap();
        let mut frame = [0.; FRAME];
        let start = lab.moon_frame(&mut frame).unwrap();
        assert_eq!(frame[HUD], 10000.);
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
