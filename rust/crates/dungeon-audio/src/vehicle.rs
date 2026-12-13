//! Original procedural cabin/exhaust foley for the drivable surface car.
//! These sounds are not weapon recordings or part of the town soundtrack.

use core::f32::consts::TAU;

pub const VEHICLE_SAMPLE_RATE: u32 = 24_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineMix {
    pub gain: f32,
    pub rate: f64,
}

/// The low idle remains audible at zero speed. Throttle adds load independent
/// of road speed; reverse and forward use the same engine voice.
pub fn engine_mix(speed: f32, max_speed: f32, throttle: f32) -> EngineMix {
    let speed_fraction = if speed.is_finite() && max_speed.is_finite() && max_speed > 0.0 {
        (speed.abs() / max_speed).min(1.0)
    } else {
        0.0
    };
    let load = if throttle.is_finite() {
        throttle.abs().min(1.0)
    } else {
        0.0
    };
    EngineMix {
        gain: 0.19 + 0.15 * speed_fraction + 0.12 * load,
        rate: f64::from(1.0 + 2.05 * speed_fraction + 0.37 * load),
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct VehicleEdges {
    driving: bool,
    impact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VehicleEvents {
    pub entered: bool,
    pub exited: bool,
    pub impact: bool,
}

impl VehicleEdges {
    /// Collision may stay true during contact. Only the rising edge is audible.
    /// Always observe state, even muted, so old cues cannot play when unmuting.
    pub fn observe(&mut self, driving: bool, impact: bool) -> VehicleEvents {
        let impact = driving && impact;
        let events = VehicleEvents {
            entered: driving && !self.driving,
            exited: !driving && self.driving,
            impact: impact && !self.impact,
        };
        self.driving = driving;
        self.impact = impact;
        events
    }
}

#[derive(Debug, Clone, Copy)]
pub enum VehicleCue {
    Enter,
    Exit,
    Impact,
}

/// A phase-continuous, one-second motor loop. A four-cylinder four-stroke
/// at 840 RPM has 28 exhaust pulses/s; cabin resonances make its upper
/// harmonics audible on phone speakers without a harsh synthetic top end.
pub fn engine_loop() -> Vec<f32> {
    (0..VEHICLE_SAMPLE_RATE)
        .map(|frame| engine_sample(frame as f32 / VEHICLE_SAMPLE_RATE as f32))
        .collect()
}

fn engine_sample(t: f32) -> f32 {
    let phase = TAU * (28.0 * t + 0.017 * (TAU * 3.0 * t).sin());
    let pulses = 0.14 * (phase - 0.42).sin()
        + 0.18 * (2.0 * phase).sin()
        + 0.21 * (3.0 * phase + 0.27).sin()
        + 0.15 * (4.0 * phase - 0.57).sin()
        + 0.09 * (5.0 * phase + 0.11).sin()
        + 0.07 * (7.0 * phase).sin();
    // Integer-Hz structure over the loop keeps the waveform joined at its seam.
    let cylinder = 0.88 + 0.12 * (TAU * 7.0 * t).cos();
    let vibration = 0.028 * (TAU * 173.0 * t + 0.4).sin()
        + 0.022 * (TAU * 221.0 * t + 0.91).sin()
        + 0.017 * (TAU * 317.0 * t).sin();
    (pulses * cylinder + vibration).atan() * 0.90
}

/// Short, soft-edged latch/body sounds. Distinct rustle and body timings make
/// entering, dismounting and a bumper contact recognizable without loud bells.
pub fn cue_sample(cue: VehicleCue) -> Vec<f32> {
    let (milliseconds, second_pulse, body_hz, strength, seed) = match cue {
        VehicleCue::Enter => (235, 0.067, 112.0, 0.63, 0x6101_A219_u32),
        VehicleCue::Exit => (188, 0.039, 153.0, 0.52, 0x6102_E817_u32),
        VehicleCue::Impact => (210, 0.019, 85.0, 0.75, 0x6103_B552_u32),
    };
    let frames = VEHICLE_SAMPLE_RATE * milliseconds / 1_000;
    let duration = frames as f32 / VEHICLE_SAMPLE_RATE as f32;
    let envelope = |t: f32, decay: f32| {
        if t < 0.0 {
            0.0
        } else {
            (t / 0.004).min(1.0) * (-t * decay).exp()
        }
    };
    let mut rng = seed;
    let mut low_noise = 0.0;
    (0..frames)
        .map(|frame| {
            let t = frame as f32 / VEHICLE_SAMPLE_RATE as f32;
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let noise = (rng >> 16) as f32 / 32_767.5 - 1.0;
            low_noise += 0.10 * (noise - low_noise);
            let body = 0.76 * (TAU * body_hz * t).sin()
                + 0.18 * (TAU * body_hz * 1.83 * t).sin()
                + 0.31 * low_noise;
            let latch = 0.37 * low_noise + 0.11 * (TAU * 447.0 * t).sin();
            let fade = ((duration - t) / 0.025).clamp(0.0, 1.0);
            strength * fade * (body * envelope(t, 25.0) + latch * envelope(t - second_pulse, 47.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motor_loop_has_headroom_and_no_discontinuous_join() {
        let samples = engine_loop();
        assert_eq!(samples.len(), VEHICLE_SAMPLE_RATE as usize);
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() < 0.8));
        assert!(samples.iter().any(|v| v.abs() > 0.2));
        assert!((engine_sample(0.0) - engine_sample(1.0)).abs() < 0.001);
        assert!((samples[0] - samples[samples.len() - 1]).abs() < 0.06);
    }

    #[test]
    fn speed_and_throttle_increase_the_mix_without_invalid_audio_values() {
        let idle = engine_mix(0.0, 10.0, 0.0);
        let coasting = engine_mix(5.0, 10.0, 0.0);
        let accelerating = engine_mix(5.0, 10.0, 1.0);
        assert!(idle.gain > 0.0 && idle.rate < coasting.rate);
        assert!(coasting.gain < accelerating.gain && coasting.rate < accelerating.rate);
        assert_eq!(accelerating, engine_mix(-5.0, 10.0, -1.0));
        assert_eq!(idle, engine_mix(f32::NAN, 0.0, f32::INFINITY));
        assert_eq!(
            engine_mix(f32::MAX, 10.0, f32::MAX),
            engine_mix(10.0, 10.0, 1.0)
        );
    }

    #[test]
    fn held_collision_and_repeated_frames_do_not_repeat_one_shots() {
        let mut state = VehicleEdges::default();
        assert!(!state.observe(false, true).impact);
        assert!(state.observe(true, false).entered);
        assert!(!state.observe(true, false).entered);
        assert!(state.observe(true, true).impact);
        assert!(!state.observe(true, true).impact);
        assert!(!state.observe(true, false).impact);
        assert!(state.observe(true, true).impact);
        assert!(state.observe(false, true).exited);
        assert!(!state.observe(false, true).exited);
    }

    #[test]
    fn cues_are_distinct_finite_and_short() {
        let enter = cue_sample(VehicleCue::Enter);
        let exit = cue_sample(VehicleCue::Exit);
        let hit = cue_sample(VehicleCue::Impact);
        assert_ne!(enter, exit);
        assert_ne!(exit, hit);
        for cue in [enter, exit, hit] {
            assert_eq!(cue[0], 0.0);
            assert!(cue.len() < VEHICLE_SAMPLE_RATE as usize / 4);
            assert!(cue.iter().all(|v| v.is_finite() && v.abs() < 0.9));
            assert!(cue.iter().any(|v| v.abs() > 0.15));
            assert!(cue[cue.len() - 1].abs() < 0.01);
        }
    }
}
