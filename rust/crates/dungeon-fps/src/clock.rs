//! Bounded fixed-step clock for deterministic real-time simulation.

/// Result of consuming one rendered frame's elapsed time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameAdvance {
    /// Number of fixed simulation updates the host should execute.
    pub fixed_steps: u32,
    /// Fraction of the next fixed step used for render interpolation.
    pub interpolation_alpha: f32,
    /// Elapsed time intentionally discarded to avoid a catch-up spiral.
    pub dropped_seconds: f64,
}

/// A fixed-step accumulator with an explicit catch-up budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedStepClock {
    step_seconds: f64,
    accumulator: f64,
    max_frame_seconds: f64,
    max_steps_per_frame: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    InvalidRate,
    InvalidLimits,
    InvalidDelta,
}

impl FixedStepClock {
    pub fn new(
        updates_per_second: u32,
        max_frame_seconds: f64,
        max_steps_per_frame: u32,
    ) -> Result<Self, ClockError> {
        if updates_per_second == 0 {
            return Err(ClockError::InvalidRate);
        }
        if !max_frame_seconds.is_finite() || max_frame_seconds <= 0.0 || max_steps_per_frame == 0 {
            return Err(ClockError::InvalidLimits);
        }
        Ok(Self {
            step_seconds: 1.0 / f64::from(updates_per_second),
            accumulator: 0.0,
            max_frame_seconds,
            max_steps_per_frame,
        })
    }

    pub fn step_seconds(self) -> f64 {
        self.step_seconds
    }

    pub fn advance(&mut self, frame_seconds: f64) -> Result<FrameAdvance, ClockError> {
        if !frame_seconds.is_finite() || frame_seconds < 0.0 {
            return Err(ClockError::InvalidDelta);
        }

        let accepted = frame_seconds.min(self.max_frame_seconds);
        let mut dropped = frame_seconds - accepted;
        self.accumulator += accepted;

        let available_steps = (self.accumulator / self.step_seconds).floor() as u64;
        let fixed_steps = available_steps.min(u64::from(self.max_steps_per_frame)) as u32;
        self.accumulator -= f64::from(fixed_steps) * self.step_seconds;

        if available_steps > u64::from(fixed_steps) {
            let retained_fraction = self.accumulator.rem_euclid(self.step_seconds);
            dropped += self.accumulator - retained_fraction;
            self.accumulator = retained_fraction;
        }

        Ok(FrameAdvance {
            fixed_steps,
            interpolation_alpha: (self.accumulator / self.step_seconds) as f32,
            dropped_seconds: dropped,
        })
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}

impl core::fmt::Display for ClockError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidRate => f.write_str("simulation update rate must be greater than zero"),
            Self::InvalidLimits => {
                f.write_str("fixed-step clock limits must be finite and positive")
            },
            Self::InvalidDelta => f.write_str("frame delta must be finite and non-negative"),
        }
    }
}

impl std::error::Error for ClockError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_partial_frames_into_fixed_steps() {
        let mut clock = FixedStepClock::new(120, 0.25, 8).unwrap();
        assert_eq!(clock.advance(1.0 / 240.0).unwrap().fixed_steps, 0);
        let next = clock.advance(1.0 / 240.0).unwrap();
        assert_eq!(next.fixed_steps, 1);
        assert!((next.interpolation_alpha).abs() < 0.0001);
    }

    #[test]
    fn caps_catch_up_and_reports_dropped_time() {
        let mut clock = FixedStepClock::new(120, 0.25, 8).unwrap();
        let frame = clock.advance(0.5).unwrap();
        assert_eq!(frame.fixed_steps, 8);
        assert!(frame.dropped_seconds >= 0.4);
        assert!((0.0..1.0).contains(&frame.interpolation_alpha));
    }

    #[test]
    fn rejects_invalid_frame_deltas() {
        let mut clock = FixedStepClock::new(60, 0.25, 8).unwrap();
        assert_eq!(clock.advance(f64::NAN), Err(ClockError::InvalidDelta));
        assert_eq!(clock.advance(-0.1), Err(ClockError::InvalidDelta));
    }
}
