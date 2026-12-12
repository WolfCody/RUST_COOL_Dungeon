//! Deterministic near-miss suppression for the bodycam FPS simulation.
//!
//! Suppression is driven by hostile projectile/near-miss events supplied by
//! the authoritative combat layer. It never performs collision or damage.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuppressionConfig {
    /// Radius in world units at which a passing round causes full intensity.
    pub full_effect_radius: f32,
    /// Radius beyond which a passing round has no effect.
    pub max_effect_radius: f32,
    /// Seconds for intensity to decay by the configured fraction.
    pub decay_half_life: f32,
    /// Maximum accumulated intensity.
    pub max_intensity: f32,
}

impl Default for SuppressionConfig {
    fn default() -> Self {
        Self {
            full_effect_radius: 0.35,
            max_effect_radius: 3.5,
            decay_half_life: 1.1,
            max_intensity: 1.0,
        }
    }
}

impl SuppressionConfig {
    pub fn validate(self) -> Result<Self, SuppressionError> {
        if !self.full_effect_radius.is_finite()
            || !self.max_effect_radius.is_finite()
            || !self.decay_half_life.is_finite()
            || !self.max_intensity.is_finite()
            || self.full_effect_radius <= 0.0
            || self.max_effect_radius <= self.full_effect_radius
            || self.decay_half_life <= 0.0
            || self.max_intensity <= 0.0
        {
            return Err(SuppressionError::InvalidConfig);
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressionError {
    InvalidConfig,
    InvalidDistance,
    InvalidDelta,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SuppressionFrame {
    /// Normalized panic/suppression intensity in [0, 1].
    pub intensity: f32,
    /// Aim instability multiplier; 1.0 means unaffected.
    pub aim_spread_multiplier: f32,
    /// Camera micro-jitter amplitude in normalized presentation units.
    pub camera_jitter: f32,
    /// Audio low-pass blend in [0, 1].
    pub audio_muffle: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuppressionState {
    config: SuppressionConfig,
    intensity: f32,
}

impl SuppressionState {
    pub fn new(config: SuppressionConfig) -> Result<Self, SuppressionError> {
        Ok(Self {
            config: config.validate()?,
            intensity: 0.0,
        })
    }

    pub const fn intensity(self) -> f32 {
        self.intensity
    }

    /// Register a bullet passing at the measured closest-approach distance.
    /// Multiple near misses combine with diminishing returns.
    pub fn register_near_miss(&mut self, distance: f32) -> Result<f32, SuppressionError> {
        if !distance.is_finite() || distance < 0.0 {
            return Err(SuppressionError::InvalidDistance);
        }
        if distance >= self.config.max_effect_radius {
            return Ok(self.intensity);
        }
        let t = ((distance - self.config.full_effect_radius)
            / (self.config.max_effect_radius - self.config.full_effect_radius))
            .clamp(0.0, 1.0);
        let impulse = (1.0 - t) * self.config.max_intensity;
        self.intensity = (self.intensity + impulse * (1.0 - self.intensity))
            .clamp(0.0, self.config.max_intensity);
        Ok(self.intensity)
    }

    /// Advance suppression using exponential decay, stable across frame rates.
    pub fn advance(&mut self, delta_seconds: f32) -> Result<SuppressionFrame, SuppressionError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(SuppressionError::InvalidDelta);
        }
        let decay = core::f32::consts::LN_2 * delta_seconds / self.config.decay_half_life;
        self.intensity *= (-decay).exp();
        if self.intensity < 0.0001 {
            self.intensity = 0.0;
        }
        let x = (self.intensity / self.config.max_intensity).clamp(0.0, 1.0);
        Ok(SuppressionFrame {
            intensity: x,
            aim_spread_multiplier: 1.0 + 1.35 * x * x,
            camera_jitter: 0.012 * x,
            audio_muffle: 0.65 * x,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_near_miss_suppresses_more_than_distant_one() {
        let mut close = SuppressionState::new(SuppressionConfig::default()).unwrap();
        let mut distant = close;
        close.register_near_miss(0.1).unwrap();
        distant.register_near_miss(2.5).unwrap();
        assert!(close.intensity() > distant.intensity());
    }

    #[test]
    fn suppression_decays_and_never_exceeds_one() {
        let mut state = SuppressionState::new(SuppressionConfig::default()).unwrap();
        state.register_near_miss(0.0).unwrap();
        let before = state.intensity();
        let frame = state.advance(0.5).unwrap();
        assert!(frame.intensity < before);
        assert!(frame.aim_spread_multiplier >= 1.0);
        assert!(frame.audio_muffle <= 1.0);
    }

    #[test]
    fn invalid_inputs_are_rejected_without_mutation() {
        let mut state = SuppressionState::new(SuppressionConfig::default()).unwrap();
        assert_eq!(
            state.register_near_miss(f32::NAN),
            Err(SuppressionError::InvalidDistance)
        );
        assert_eq!(state.advance(0.0), Err(SuppressionError::InvalidDelta));
        assert_eq!(state.intensity(), 0.0);
    }
}
