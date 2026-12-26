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
        let carried = self.accumulator;
        self.accumulator += accepted;

        // Split once, before applying the catch-up budget. Taking a remainder
        // after subtracting the budget can retain an entire extra tick when
        // the elapsed time is an exact multiple (e.g. 75 ms at 120 Hz).
        let available = (self.accumulator / self.step_seconds).floor();
        let fixed_steps = available.min(f64::from(self.max_steps_per_frame)) as u32;
        let remainder = if available.is_finite() {
            self.accumulator - available * self.step_seconds
        } else {
            self.accumulator % self.step_seconds
        };
        self.accumulator = remainder.clamp(0.0, self.step_seconds);
        if available > f64::from(fixed_steps) {
            dropped +=
                accepted - f64::from(fixed_steps) * self.step_seconds + carried - self.accumulator;
        }

        // Conversion to f32 can round a legitimate near-one fraction to 1.
        let alpha = (self.accumulator / self.step_seconds) as f32;
        Ok(FrameAdvance {
            fixed_steps,
            interpolation_alpha: alpha.min(f32::from_bits(1.0_f32.to_bits() - 1)),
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
            }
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
    fn exact_stall_does_not_leave_a_phantom_tick() {
        let mut clock = FixedStepClock::new(120, 0.25, 8).unwrap();
        for ticks in 9..=30 {
            let frame = clock.advance(f64::from(ticks) / 120.0).unwrap();
            assert_eq!(frame.fixed_steps, 8);
            assert!(frame.interpolation_alpha < 1e-6, "{ticks}: {frame:?}");
            assert!((frame.dropped_seconds - f64::from(ticks - 8) / 120.).abs() < 1e-12);
            assert_eq!(clock.advance(1. / 240.).unwrap().fixed_steps, 0);
            clock.reset();
        }
    }

    #[test]
    fn variable_frames_conserve_time_and_keep_alpha_below_one() {
        for rate in [30, 60, 90, 120, 144] {
            let mut clock = FixedStepClock::new(rate, 0.25, 8).unwrap();
            for i in 0..3000 {
                let delta = f64::from(i * 73 % 500) * 0.001;
                let total = delta + clock.accumulator;
                let f = clock.advance(delta).unwrap();
                assert!((0.0..1.0).contains(&f.interpolation_alpha));
                assert!(f.fixed_steps <= 8 && f.dropped_seconds >= 0.);
                let accounted = f64::from(f.fixed_steps) * clock.step_seconds()
                    + clock.accumulator
                    + f.dropped_seconds;
                assert!((accounted - total).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn invalid_limits_have_actionable_errors() {
        let bad_rate = FixedStepClock::new(0, 0.25, 8).unwrap_err();
        assert_eq!(bad_rate, ClockError::InvalidRate);
        assert!(bad_rate.to_string().contains("rate"));
        for (limit, steps) in [(0.0, 1), (f64::INFINITY, 1), (0.25, 0)] {
            let error = FixedStepClock::new(120, limit, steps).unwrap_err();
            assert_eq!(error, ClockError::InvalidLimits);
            assert!(error.to_string().contains("limits"));
        }
        assert!(ClockError::InvalidDelta.to_string().contains("delta"));
    }

    #[test]
    fn very_long_pause_and_almost_complete_tick_stay_bounded() {
        let mut clock = FixedStepClock::new(120, f64::MAX, 8).unwrap();
        let pause = clock.advance(f64::MAX).unwrap();
        assert_eq!(pause.fixed_steps, 8);
        assert!(pause.dropped_seconds.is_finite());
        assert!((0.0..1.0).contains(&pause.interpolation_alpha));
        clock.reset();
        let step = clock.step_seconds();
        let almost = clock.advance(step * (1. - 1e-10)).unwrap();
        assert_eq!(almost.fixed_steps, 0);
        assert!(almost.interpolation_alpha < 1.);
        assert_eq!(clock.advance(step * 2e-10).unwrap().fixed_steps, 1);
    }

    #[test]
    fn rejects_invalid_frame_deltas() {
        let mut clock = FixedStepClock::new(60, 0.25, 8).unwrap();
        assert_eq!(clock.advance(f64::NAN), Err(ClockError::InvalidDelta));
        assert_eq!(clock.advance(-0.1), Err(ClockError::InvalidDelta));
    }
}
