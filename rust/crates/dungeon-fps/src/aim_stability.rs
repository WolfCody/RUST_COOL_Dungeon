//! Movement-driven weapon handling stability for the Rust FPS simulation.
//!
//! The state follows player locomotion with asymmetric response: aim degrades
//! quickly while moving and settles gradually after stopping. It is deliberately
//! independent of render frame rate and feeds the authoritative hitscan spread.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimStability {
    movement_load: f32,
}

impl Default for AimStability {
    fn default() -> Self {
        Self { movement_load: 0.0 }
    }
}

impl AimStability {
    /// Update from horizontal world speed in units per second.
    ///
    /// Returns a bounded spread multiplier. Non-finite speed is treated as a
    /// full movement load (fail closed); invalid/non-positive time is ignored.
    pub fn advance(&mut self, delta_seconds: f32, horizontal_speed: f32) -> f32 {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return self.spread_multiplier();
        }
        let speed = if horizontal_speed.is_finite() {
            horizontal_speed.max(0.0)
        } else {
            6.5
        };
        let target = (speed / 5.5).clamp(0.0, 1.0);
        let response = if target > self.movement_load {
            4.8
        } else {
            1.35
        };
        let blend = 1.0 - (-response * delta_seconds.min(0.1)).exp();
        self.movement_load += (target - self.movement_load) * blend;
        self.movement_load = self.movement_load.clamp(0.0, 1.0);
        self.spread_multiplier()
    }

    pub const fn movement_load(self) -> f32 {
        self.movement_load
    }

    pub fn spread_multiplier(self) -> f32 {
        1.0 + 0.48 * self.movement_load * self.movement_load
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprinting_degrades_aim_and_stopping_recovers_gradually() {
        let mut stability = AimStability::default();
        let rested = stability.spread_multiplier();
        for _ in 0..120 {
            stability.advance(1.0 / 120.0, 5.5);
        }
        let moving = stability.spread_multiplier();
        assert!(moving > rested + 0.35);
        for _ in 0..360 {
            stability.advance(1.0 / 120.0, 0.0);
        }
        assert!(stability.spread_multiplier() < moving);
        assert!(stability.spread_multiplier() < 1.03);
    }

    #[test]
    fn invalid_time_does_not_mutate_state() {
        let mut stability = AimStability::default();
        stability.advance(0.1, 5.5);
        let before = stability;
        assert_eq!(stability.advance(f32::NAN, 0.0), before.spread_multiplier());
        assert_eq!(stability, before);
    }

    #[test]
    fn spread_multiplier_is_bounded() {
        let mut stability = AimStability::default();
        for _ in 0..600 {
            stability.advance(1.0 / 120.0, f32::INFINITY);
        }
        assert!(stability.spread_multiplier() <= 1.48);
        assert!(stability.spread_multiplier() >= 1.0);
    }
}
