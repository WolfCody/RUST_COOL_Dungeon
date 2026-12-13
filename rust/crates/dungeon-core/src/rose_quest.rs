// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign rules for returning the Sad Ghost's rose on the surface.

/// Stable save values. Missing data defaults to `NotStarted` (zero).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(i32)]
pub enum RoseQuestPhase {
    #[default]
    NotStarted = 0,
    AscendedWithRose = 1,
    Reunited = 2,
}

impl RoseQuestPhase {
    /// Unknown save values are not eligible for any quest transition.
    pub const fn from_saved(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::NotStarted),
            1 => Some(Self::AscendedWithRose),
            2 => Some(Self::Reunited),
            _ => None,
        }
    }

    pub const fn to_saved(self) -> i32 {
        self as i32
    }

    /// Called only on the actual surface arrival, not on intermediate floors
    /// or when the ordinary ending is selected from the Amulet scene.
    pub const fn on_surface_arrival(
        self,
        completed_ascension: bool,
        ghost_quest_completed: bool,
        has_restored_uncursed_rose: bool,
    ) -> Self {
        if matches!(self, Self::NotStarted)
            && completed_ascension
            && ghost_quest_completed
            && has_restored_uncursed_rose
        {
            Self::AscendedWithRose
        } else {
            self
        }
    }

    pub const fn can_reunite(
        self,
        on_surface: bool,
        interacting_with_widow: bool,
        has_restored_uncursed_rose: bool,
    ) -> bool {
        matches!(self, Self::AscendedWithRose)
            && on_surface
            && interacting_with_widow
            && has_restored_uncursed_rose
    }

    /// Proposes the next phase; the caller commits it only after handing over
    /// the eligible rose. A completed reunion is terminal and unrewardable.
    pub const fn reunite(
        self,
        on_surface: bool,
        interacting_with_widow: bool,
        has_restored_uncursed_rose: bool,
    ) -> Self {
        if self.can_reunite(
            on_surface,
            interacting_with_widow,
            has_restored_uncursed_rose,
        ) {
            Self::Reunited
        } else {
            self
        }
    }
}

/// Dried Rose reaches its normal level cap after ten restored petals.
pub const fn is_restored_rose(rose_level: i32, cursed: bool) -> bool {
    rose_level >= 10 && !cursed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_encoding_stays_compatible_and_unknown_values_fail_closed() {
        assert_eq!(RoseQuestPhase::default().to_saved(), 0);
        assert_eq!(
            RoseQuestPhase::from_saved(0),
            Some(RoseQuestPhase::NotStarted)
        );
        assert_eq!(
            RoseQuestPhase::from_saved(1),
            Some(RoseQuestPhase::AscendedWithRose)
        );
        assert_eq!(
            RoseQuestPhase::from_saved(2),
            Some(RoseQuestPhase::Reunited)
        );
        for invalid in [i32::MIN, -1, 3, i32::MAX] {
            assert_eq!(RoseQuestPhase::from_saved(invalid), None);
        }
    }

    #[test]
    fn partial_or_cursed_rose_does_not_qualify() {
        for level in [i32::MIN, -1, 0, 9] {
            assert!(!is_restored_rose(level, false));
        }
        assert!(is_restored_rose(10, false));
        assert!(!is_restored_rose(10, true));
    }

    #[test]
    fn surface_arrival_needs_completed_ascension_and_original_quest_and_rose() {
        for ascended in [false, true] {
            for original_quest in [false, true] {
                for has_rose in [false, true] {
                    let actual = RoseQuestPhase::NotStarted.on_surface_arrival(
                        ascended,
                        original_quest,
                        has_rose,
                    );
                    let expected = if ascended && original_quest && has_rose {
                        RoseQuestPhase::AscendedWithRose
                    } else {
                        RoseQuestPhase::NotStarted
                    };
                    assert_eq!(actual, expected);
                }
            }
        }
    }

    #[test]
    fn handover_requires_ready_phase_surface_widow_and_present_rose() {
        for phase in [
            RoseQuestPhase::NotStarted,
            RoseQuestPhase::AscendedWithRose,
            RoseQuestPhase::Reunited,
        ] {
            for on_surface in [false, true] {
                for widow in [false, true] {
                    for has_rose in [false, true] {
                        let allowed = phase == RoseQuestPhase::AscendedWithRose
                            && on_surface
                            && widow
                            && has_rose;
                        assert_eq!(phase.can_reunite(on_surface, widow, has_rose), allowed);
                        assert_eq!(
                            phase.reunite(on_surface, widow, has_rose),
                            if allowed {
                                RoseQuestPhase::Reunited
                            } else {
                                phase
                            },
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn replaying_surface_arrival_preserves_pending_and_finished_reunions() {
        for phase in [RoseQuestPhase::AscendedWithRose, RoseQuestPhase::Reunited] {
            assert_eq!(phase.on_surface_arrival(true, true, true), phase);
            assert_eq!(phase.on_surface_arrival(false, false, false), phase);
        }
    }
}

/// A presentation-only cue. It never advances the saved quest or consumes RNG.
pub const REUNION_CUE_SECONDS: f32 = 3.05;
pub const REUNION_CUE_CHANNELS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReunionCue {
    /// Dried sprite, fresh sprite, warm light, drifting motes, lift, emphasis.
    pub channels: [f32; REUNION_CUE_CHANNELS],
    pub finished: bool,
}

pub fn reunion_cue(elapsed: f32) -> ReunionCue {
    fn ease(elapsed: f32, start: f32, end: f32) -> f32 {
        let t = ((elapsed - start) / (end - start)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    if !elapsed.is_finite() || elapsed >= REUNION_CUE_SECONDS {
        return ReunionCue {
            channels: [0.0; REUNION_CUE_CHANNELS],
            finished: true,
        };
    }

    let enter = ease(elapsed, 0.10, 0.58);
    let leave = 1.0 - ease(elapsed, 2.48, REUNION_CUE_SECONDS);
    let reveal = ease(elapsed, 0.88, 1.77);
    let light = ease(elapsed, 0.75, 1.57) * (1.0 - ease(elapsed, 1.79, 2.85));
    let motes = ease(elapsed, 0.80, 1.61) * (1.0 - ease(elapsed, 2.21, 2.88));
    ReunionCue {
        channels: [
            enter * (1.0 - reveal) * leave,
            reveal * leave,
            light,
            motes,
            ease(elapsed, 0.48, 2.31),
            reveal * (1.0 - ease(elapsed, 1.92, 2.45)),
        ],
        finished: false,
    }
}

#[cfg(test)]
mod reunion_cue_tests {
    use super::*;

    #[test]
    fn cue_fades_in_reveals_and_returns_control() {
        assert_eq!(reunion_cue(0.0).channels, [0.0; REUNION_CUE_CHANNELS]);
        let quiet = reunion_cue(0.62);
        assert_eq!(quiet.channels[0], 1.0);
        assert_eq!(quiet.channels[1], 0.0);
        let revealed = reunion_cue(1.84);
        assert_eq!(revealed.channels[0], 0.0);
        assert_eq!(revealed.channels[1], 1.0);
        let fading = reunion_cue(2.88);
        assert!(fading.channels[1] > 0.0 && fading.channels[1] < 0.5);
        assert!(reunion_cue(REUNION_CUE_SECONDS).finished);
        assert_eq!(
            reunion_cue(REUNION_CUE_SECONDS).channels,
            [0.0; REUNION_CUE_CHANNELS]
        );
    }

    #[test]
    fn cue_samples_are_deterministic_bounded_and_fail_closed() {
        for sample in -120..=480 {
            let t = sample as f32 / 120.0;
            let cue = reunion_cue(t);
            assert_eq!(cue, reunion_cue(t));
            assert!(cue
                .channels
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value)));
        }
        for t in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(reunion_cue(t).finished);
        }
    }
}
