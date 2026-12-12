//! Exertion and recovery state for sustained first-person movement.
//!
//! Movement intent drains stamina; stopping restores it. Exhaustion gently
//! reduces locomotion speed and worsens weapon handling without hard lockouts.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stamina {
    energy: f32,
}

impl Default for Stamina {
    fn default() -> Self {
        Self { energy: 1.0 }
    }
}

impl Stamina {
    pub fn advance(&mut self, delta_seconds: f32, movement_intent: f32) -> f32 {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return self.energy;
        }
        let intent = if movement_intent.is_finite() {
            movement_intent.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dt = delta_seconds.min(0.1);
        if intent > 0.08 {
            self.energy -= 0.105 * intent * dt;
        } else {
            self.energy += 0.075 * dt;
        }
        self.energy = self.energy.clamp(0.0, 1.0);
        self.energy
    }

    pub const fn energy(self) -> f32 {
        self.energy
    }

    /// Exhaustion bottoms out at 76% movement speed rather than immobilizing the player.
    pub fn movement_multiplier(self) -> f32 {
        0.76 + 0.24 * self.energy.sqrt()
    }

    /// Fatigue adds up to 18% spread at complete exhaustion.
    pub fn spread_multiplier(self) -> f32 {
        1.0 + 0.18 * (1.0 - self.energy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sustained_movement_drains_and_rest_recovers_stamina() {
        let mut stamina = Stamina::default();
        for _ in 0..1200 {
            stamina.advance(1.0 / 120.0, 1.0);
        }
        let exhausted = stamina.energy();
        assert!(exhausted < 0.1);
        assert!(stamina.movement_multiplier() < 0.85);
        for _ in 0..1200 {
            stamina.advance(1.0 / 120.0, 0.0);
        }
        assert!(stamina.energy() > exhausted);
    }

    #[test]
    fn stamina_and_penalties_remain_bounded() {
        let mut stamina = Stamina::default();
        for _ in 0..10_000 {
            stamina.advance(0.1, 2.0);
        }
        assert_eq!(stamina.energy(), 0.0);
        assert!(stamina.movement_multiplier() >= 0.76);
        assert!(stamina.spread_multiplier() <= 1.181);
    }

    #[test]
    fn invalid_delta_does_not_change_energy() {
        let mut stamina = Stamina::default();
        stamina.advance(0.1, 1.0);
        let before = stamina;
        stamina.advance(f32::NAN, 0.0);
        assert_eq!(stamina, before);
    }
}
