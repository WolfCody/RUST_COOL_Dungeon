//! Short combat-focus response after a confirmed player kill.
//!
//! Adrenaline rewards decisive play without granting ammunition or health.
//! It accelerates stamina recovery while resting and softens only the
//! movement/exhaustion component of weapon spread.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CombatAdrenaline {
    remaining_seconds: f32,
}

impl CombatAdrenaline {
    const MAX_DURATION_SECONDS: f32 = 7.0;
    const KILL_EXTENSION_SECONDS: f32 = 2.4;

    /// Extend the focus window after a confirmed player-caused kill.
    /// Closely spaced kills stack duration, capped to avoid permanent uptime.
    pub fn register_kill(&mut self) {
        self.remaining_seconds =
            (self.remaining_seconds + Self::KILL_EXTENSION_SECONDS)
                .min(Self::MAX_DURATION_SECONDS);
    }

    /// Advance on the fixed simulation clock. Invalid deltas are ignored.
    pub fn advance(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }
        self.remaining_seconds = (self.remaining_seconds - delta_seconds).max(0.0);
    }

    pub fn intensity(self) -> f32 {
        (self.remaining_seconds / Self::MAX_DURATION_SECONDS).clamp(0.0, 1.0)
    }

    pub fn stamina_recovery_multiplier(self) -> f32 {
        1.0 + 0.75 * self.intensity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kill_starts_focus_and_successive_kills_extend_it_to_a_cap() {
        let mut focus = CombatAdrenaline::default();
        assert_eq!(focus.intensity(), 0.0);
        focus.register_kill();
        let first = focus.intensity();
        assert!(first > 0.3 && first < 0.35);
        focus.register_kill();
        assert!(focus.intensity() > first);
        focus.register_kill();
        focus.register_kill();
        focus.register_kill();
        assert_eq!(focus.intensity(), 1.0);
    }

    #[test]
    fn focus_decays_and_invalid_time_does_not_mutate_state() {
        let mut focus = CombatAdrenaline::default();
        focus.register_kill();
        let before = focus;
        focus.advance(f32::NAN);
        assert_eq!(focus, before);
        focus.advance(1.0);
        assert!(focus.intensity() < before.intensity());
        focus.advance(20.0);
        assert_eq!(focus.intensity(), 0.0);
    }

    #[test]
    fn focus_only_increases_resting_stamina_recovery() {
        let mut focus = CombatAdrenaline::default();
        assert_eq!(focus.stamina_recovery_multiplier(), 1.0);
        focus.register_kill();
        assert!(focus.stamina_recovery_multiplier() > 1.0);
        assert!(focus.stamina_recovery_multiplier() <= 1.75);
    }
}
