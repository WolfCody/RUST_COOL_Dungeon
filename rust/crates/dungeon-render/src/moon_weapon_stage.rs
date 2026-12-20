// SPDX-License-Identifier: GPL-3.0-or-later
//! Weapon handoffs use the saved boss phase and transition progress.
//! No extra mutable state: loading in the middle cannot spawn a second sword.

pub use dungeon_core::red_moon_floor::BELL_APPROACH_END as APPROACH_END;
pub const PLANT_BEGIN: f32 = 0.47;
pub use dungeon_core::red_moon_floor::BELL_PLANT_CONTACT as PLANT_CONTACT;
pub const DRAW_BEGIN: f32 = 0.67;
pub const DRAW_END: f32 = 0.90;
pub const RECLAIM_BEGIN: f32 = 0.52;
pub use dungeon_core::red_moon_floor::BELL_RECLAIM_CONTACT as RECLAIM_CONTACT;
pub const RECLAIM_END: f32 = 0.91;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Fight,
    PlantAndDraw,
    Reclaim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponStage {
    /// 0 = Berserk in the right hand, 1 = planted world mount.
    pub greatsword_to_altar: f32,
    /// 0 = katana fully sheathed, 1 = katana fully clear.
    pub katana_draw: f32,
    /// 0 = anchored at the altar, 1 = Berserk in the left hand.
    pub greatsword_to_left: f32,
    /// Smooth transition stride envelope; not a movement delta.
    pub approach_stride: f32,
}

fn ease(age: f32, start: f32, end: f32) -> f32 {
    let x = ((age - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub fn stage(phase: i32, beat: Beat, progress: f32) -> WeaponStage {
    let t = if progress.is_finite() {
        progress.clamp(0., 1.)
    } else {
        0.
    };
    match (phase, beat) {
        (2, Beat::PlantAndDraw) => WeaponStage {
            greatsword_to_altar: ease(t, PLANT_BEGIN, PLANT_CONTACT),
            katana_draw: ease(t, DRAW_BEGIN, DRAW_END),
            greatsword_to_left: 0.,
            approach_stride: ease(t, 0., 0.07) * (1. - ease(t, 0.35, APPROACH_END)),
        },
        (3, Beat::Reclaim) => WeaponStage {
            greatsword_to_altar: 1.,
            katana_draw: 1.,
            greatsword_to_left: ease(t, RECLAIM_CONTACT, RECLAIM_END),
            approach_stride: ease(t, 0., 0.07) * (1. - ease(t, 0.35, APPROACH_END)),
        },
        _ => WeaponStage {
            greatsword_to_altar: if phase >= 2 { 1. } else { 0. },
            katana_draw: if phase >= 2 { 1. } else { 0. },
            greatsword_to_left: if phase >= 3 { 1. } else { 0. },
            approach_stride: 0.,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mounts(s: WeaponStage) -> [f32; 3] {
        [s.greatsword_to_altar, s.katana_draw, s.greatsword_to_left]
    }

    #[test]
    fn phase_handoffs_join_without_popping_on_recover() {
        let mounted = |phase| mounts(stage(phase, Beat::Fight, 0.));
        for (phase, beat) in [(2, Beat::PlantAndDraw), (3, Beat::Reclaim)] {
            assert_eq!(mounts(stage(phase, beat, 0.)), mounted(phase - 1));
            assert_eq!(mounts(stage(phase, beat, 1.)), mounted(phase));
        }
    }

    #[test]
    fn second_phase_does_not_draw_until_sword_is_planted() {
        let center = stage(2, Beat::PlantAndDraw, PLANT_CONTACT);
        assert_eq!(mounts(center), [1., 0., 0.]);
        let draw = stage(2, Beat::PlantAndDraw, 0.81);
        assert_eq!(draw.greatsword_to_altar, 1.);
        assert!(draw.katana_draw > 0. && draw.katana_draw < 1.);
        assert_eq!(draw.greatsword_to_left, 0.);
    }

    #[test]
    fn third_phase_never_resheathes_katana() {
        for i in 0..=128 {
            assert_eq!(stage(3, Beat::Reclaim, i as f32 / 128.).katana_draw, 1.);
        }
        assert_eq!(
            stage(3, Beat::Reclaim, RECLAIM_BEGIN).greatsword_to_left,
            0.
        );
        assert_eq!(stage(3, Beat::Reclaim, RECLAIM_END).greatsword_to_left, 1.);
    }

    #[test]
    fn resumed_frames_depend_on_checkpoint_inputs_alone() {
        let saved = 0.773f32.to_bits();
        assert_eq!(
            stage(2, Beat::PlantAndDraw, 0.773),
            stage(2, Beat::PlantAndDraw, f32::from_bits(saved))
        );
        assert_eq!(
            stage(3, Beat::Reclaim, f32::NAN),
            stage(3, Beat::Reclaim, 0.)
        );
    }
}
