//! Damage-driven stress response for the hardcore FPS simulation.
//!
//! Stress is a bounded state variable driven by real HP loss, not UI events.
//! It decays exponentially and modestly widens authoritative weapon spread.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StressResponse {
    intensity: f32,
}

impl StressResponse {
    /// Register actual damage applied to the player.
    pub fn register_damage(&mut self, damage: u16) {
        if damage == 0 {
            return;
        }
        let impulse = (f32::from(damage) / 70.0).clamp(0.0, 0.42);
        self.intensity = (self.intensity + impulse * (1.0 - self.intensity)).clamp(0.0, 1.0);
    }

    /// Advance stress using a four-second half-life. Invalid time is ignored.
    pub fn advance(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }
        self.intensity *= (-core::f32::consts::LN_2 * delta_seconds.min(0.25) / 4.0).exp();
        if self.intensity < 0.0001 {
            self.intensity = 0.0;
        }
    }

    pub const fn intensity(self) -> f32 {
        self.intensity
    }

    /// Maximum 32% spread increase at full stress; no random aim displacement.
    pub fn spread_multiplier(self) -> f32 {
        1.0 + 0.32 * self.intensity
    }

    /// Normalized low-frequency bodycam micro-jitter amplitude.
    pub fn camera_jitter(self) -> f32 {
        0.008 * self.intensity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_increases_stress_and_repeated_damage_has_diminishing_returns() {
        let mut stress = StressResponse::default();
        stress.register_damage(18);
        let first = stress.intensity();
        stress.register_damage(18);
        assert!(first > 0.0);
        assert!(stress.intensity() > first);
        assert!(stress.intensity() < first * 2.0);
    }

    #[test]
    fn stress_decays_smoothly_without_negative_values() {
        let mut stress = StressResponse::default();
        stress.register_damage(35);
        let before = stress.intensity();
        stress.advance(1.0);
        assert!(stress.intensity() < before);
        for _ in 0..1_000 {
            stress.advance(0.1);
        }
        assert_eq!(stress.intensity(), 0.0);
    }

    #[test]
    fn invalid_delta_and_zero_damage_are_noops() {
        let mut stress = StressResponse::default();
        stress.register_damage(12);
        let before = stress;
        stress.register_damage(0);
        stress.advance(f32::NAN);
        assert_eq!(stress, before);
    }
}
