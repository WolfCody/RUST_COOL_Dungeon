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
