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
        self.advance_with_recovery(delta_seconds, movement_intent, 1.0)
    }

    /// Advance exertion with a temporary multiplier applied only to resting
    /// recovery. Sprint drain is unchanged by the multiplier.
    pub fn advance_with_recovery(
        &mut self,
        delta_seconds: f32,
        movement_intent: f32,
        recovery_multiplier: f32,
    ) -> f32 {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return self.energy;
        }
        let intent = if movement_intent.is_finite() {
            movement_intent.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let recovery = if recovery_multiplier.is_finite() {
            recovery_multiplier.clamp(1.0, 2.5)
        } else {
            1.0
        };
        let dt = delta_seconds.min(0.1);
        if intent > 0.08 {
            self.energy -= 0.105 * intent * dt;
        } else {
            self.energy += 0.075 * recovery * dt;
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
    fn recovery_multiplier_only_accelerates_rest_and_never_sprint_drain() {
        let mut normal = Stamina { energy: 0.25 };
        let mut boosted = normal;
        for _ in 0..120 {
            normal.advance_with_recovery(1.0 / 120.0, 0.0, 1.0);
            boosted.advance_with_recovery(1.0 / 120.0, 0.0, 1.75);
        }
        assert!(boosted.energy() > normal.energy());

        let mut normal_drain = Stamina { energy: 1.0 };
        let mut boosted_drain = normal_drain;
        for _ in 0..120 {
            normal_drain.advance_with_recovery(1.0 / 120.0, 1.0, 1.0);
            boosted_drain.advance_with_recovery(1.0 / 120.0, 1.0, 1.75);
        }
        assert_eq!(boosted_drain.energy(), normal_drain.energy());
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
