//! Sample-based firearm DSP. Every transient/body layer is derived from an approved
//! recording; this module never invents a weapon report from oscillators or noise.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirearmDspSettings {
    /// Gain of the high-frequency transient extracted from the recording.
    pub transient_gain: f32,
    /// Gain of the 80–180 Hz pressure/body band extracted from the recording.
    pub body_gain: f32,
    /// Soft-clipping drive applied only to the extracted body band.
    pub body_drive: f32,
    pub body_low_hz: f32,
    pub body_high_hz: f32,
    pub transient_low_hz: f32,
    pub transient_high_hz: f32,
}

impl Default for FirearmDspSettings {
    fn default() -> Self {
        Self {
            transient_gain: 0.18,
            body_gain: 0.28,
            body_drive: 1.35,
            body_low_hz: 80.0,
            body_high_hz: 180.0,
            transient_low_hz: 1_800.0,
            transient_high_hz: 10_500.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspError {
    InvalidSampleRate,
    InvalidFilterRange,
    InvalidDrive,
}

#[derive(Debug, Clone, Copy)]
struct OnePole {
    state: f32,
    alpha: f32,
}

impl OnePole {
    fn low_pass(sample_rate: u32, cutoff_hz: f32) -> Self {
        let cutoff = cutoff_hz.clamp(1.0, sample_rate as f32 * 0.45);
        let alpha = 1.0 - (-core::f32::consts::TAU * cutoff / sample_rate as f32).exp();
        Self { state: 0.0, alpha }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        self.state += self.alpha * (input - self.state);
        self.state
    }
}

/// Split an existing recording into transient and low-frequency body paths.
///
/// This is intentionally sample-derived: no white-noise burst, oscillator,
/// synthetic muzzle crack, or tonal "weapon" sound is added.
pub fn process_firearm_report(
    input: &[f32],
    sample_rate: u32,
    settings: FirearmDspSettings,
) -> Result<Vec<f32>, DspError> {
    if sample_rate < 8_000 {
        return Err(DspError::InvalidSampleRate);
    }
    if !settings.body_low_hz.is_finite()
        || !settings.body_high_hz.is_finite()
        || !settings.transient_low_hz.is_finite()
        || !settings.transient_high_hz.is_finite()
        || settings.body_low_hz <= 0.0
        || settings.body_high_hz <= settings.body_low_hz
        || settings.transient_low_hz <= 0.0
        || settings.transient_high_hz <= settings.transient_low_hz
        || settings.transient_high_hz >= sample_rate as f32 * 0.5
    {
        return Err(DspError::InvalidFilterRange);
    }
    if !settings.body_drive.is_finite() || settings.body_drive < 1.0 {
        return Err(DspError::InvalidDrive);
    }

    let mut body_low = OnePole::low_pass(sample_rate, settings.body_low_hz);
    let mut body_high = OnePole::low_pass(sample_rate, settings.body_high_hz);
    let mut transient_low = OnePole::low_pass(sample_rate, settings.transient_low_hz);
    let mut transient_high = OnePole::low_pass(sample_rate, settings.transient_high_hz);

    let mut output = Vec::with_capacity(input.len());
    for &raw in input {
        let sample = if raw.is_finite() { raw } else { 0.0 };
        let body_below_high = body_high.process(sample);
        let body = body_below_high - body_low.process(sample);
        let transient_above_low = sample - transient_low.process(sample);
        let transient = transient_high.process(transient_above_low);

        let drive = settings.body_drive;
        let saturated_body = (body * drive).tanh() / drive.tanh().max(f32::EPSILON);
        let mixed =
            sample + transient * settings.transient_gain + saturated_body * settings.body_gain;
        output.push(mixed.clamp(-1.0, 1.0));
    }
    Ok(output)
}

/// A gentle source-derived stereo EQ for the optional AK game-audio preset.
/// Filter state is independent per channel. No added voices, oscillators,
/// synthetic transients, delays or hard clipping.
#[derive(Clone, Copy)]
struct PeakingEq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl PeakingEq {
    fn new(sample_rate: u32, frequency: f32, q: f32, db: f32) -> Self {
        let w = core::f32::consts::TAU * frequency / sample_rate as f32;
        let (sin, cos) = w.sin_cos();
        let a = 10.0_f32.powf(db / 40.0);
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * cos / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Prepare the game's AK sound bank once at scene initialization. This is a
/// provisional artistic EQ, not a measurement of any specific real firearm.
/// The common peak attenuation preserves stereo balance and never boosts
/// quieter takes to the ceiling. It is not a limiter for the summed mixer.
pub fn prepare_ak_game_report(frames: &mut [[f32; 2]], sample_rate: u32) -> Result<(), DspError> {
    if sample_rate < 8_000 {
        return Err(DspError::InvalidSampleRate);
    }
    let channel = [
        PeakingEq::new(sample_rate, 540.0, 0.85, -2.5),
        PeakingEq::new(sample_rate, 2100.0, 0.9, 1.5),
    ];
    let mut eq = [channel; 2];
    let mut peak = 0.0_f32;
    for frame in frames.iter_mut() {
        for (x, filters) in frame.iter_mut().zip(eq.iter_mut()) {
            let mut y = if x.is_finite() { *x } else { 0.0 };
            for filter in filters {
                y = filter.process(y);
            }
            *x = y;
            peak = peak.max(y.abs());
        }
    }
    if peak > 0.84 {
        let gain = 0.84 / peak;
        for frame in frames {
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
    Ok(())
}

/// Apply a first-order low-pass to an already-rendered source for wall occlusion.
pub fn apply_low_pass(
    input: &[f32],
    sample_rate: u32,
    cutoff_hz: f32,
) -> Result<Vec<f32>, DspError> {
    if sample_rate < 8_000 {
        return Err(DspError::InvalidSampleRate);
    }
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= sample_rate as f32 * 0.5 {
        return Err(DspError::InvalidFilterRange);
    }
    let mut filter = OnePole::low_pass(sample_rate, cutoff_hz);
    Ok(input
        .iter()
        .map(|sample| filter.process(if sample.is_finite() { *sample } else { 0.0 }))
        .collect())
}

/// A sparse, geometry-derived early-reflection response. Delays are seconds,
/// gains are linear amplitudes; values are intentionally bounded and diffuse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflection {
    pub delay_seconds: f32,
    pub gain: f32,
    pub low_pass_hz: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomImpulse {
    pub reflections: [EarlyReflection; 4],
    pub count: usize,
    pub late_gain: f32,
    pub rt60_seconds: f32,
}

impl RoomImpulse {
    pub const DRY: Self = Self {
        reflections: [EarlyReflection {
            delay_seconds: 0.0,
            gain: 0.0,
            low_pass_hz: 20_000.0,
        }; 4],
        count: 0,
        late_gain: 0.0,
        rt60_seconds: 0.0,
    };
}

/// Add delayed, filtered copies of the source. No oscillator or independent
/// noise bed is used, so the room response cannot create bell-like tones.
pub fn apply_early_reflections(
    input: &[f32],
    sample_rate: u32,
    impulse: RoomImpulse,
) -> Result<Vec<f32>, DspError> {
    if sample_rate < 8_000 {
        return Err(DspError::InvalidSampleRate);
    }
    if impulse.count > impulse.reflections.len() {
        return Err(DspError::InvalidFilterRange);
    }
    let mut output = input
        .iter()
        .map(|s| if s.is_finite() { *s } else { 0.0 })
        .collect::<Vec<_>>();
    for reflection in impulse.reflections.iter().take(impulse.count) {
        if !reflection.delay_seconds.is_finite()
            || reflection.delay_seconds < 0.0
            || !reflection.gain.is_finite()
            || reflection.gain < 0.0
            || reflection.gain > 0.75
            || !reflection.low_pass_hz.is_finite()
            || reflection.low_pass_hz <= 0.0
            || reflection.low_pass_hz >= sample_rate as f32 * 0.5
        {
            return Err(DspError::InvalidFilterRange);
        }
        let delay = (reflection.delay_seconds * sample_rate as f32).round() as usize;
        if delay >= input.len() || delay == 0 {
            continue;
        }
        let filtered = apply_low_pass(input, sample_rate, reflection.low_pass_hz)?;
        for (index, sample) in filtered.iter().enumerate().take(input.len() - delay) {
            output[index + delay] += sample * reflection.gain;
        }
    }
    for sample in &mut output {
        *sample = sample.clamp(-1.0, 1.0);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ak_game_eq_preserves_stereo_silence_and_peak_headroom() {
        for rate in [22_050, 48_000] {
            let mut frames = vec![[0.0; 2]; rate as usize / 10];
            frames[128] = [1.0, -0.5];
            prepare_ak_game_report(&mut frames, rate).unwrap();
            assert!(frames[..128].iter().all(|f| *f == [0.0; 2]));
            assert!(frames
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 0.840001));
            for frame in &frames {
                assert!((frame[0] * 0.5 + frame[1]).abs() < 0.000001);
            }
        }
    }

    #[test]
    fn ak_game_eq_reduces_boxy_band_without_normalizing_quiet_sources() {
        let rate = 48_000;
        let mut frames: Vec<_> = (0..rate)
            .map(|i| {
                let x = 0.1 * (core::f32::consts::TAU * 540.0 * i as f32 / rate as f32).sin();
                [x, 0.0]
            })
            .collect();
        let before: f32 = frames[4800..].iter().map(|f| f[0] * f[0]).sum();
        prepare_ak_game_report(&mut frames, rate).unwrap();
        let after: f32 = frames[4800..].iter().map(|f| f[0] * f[0]).sum();
        assert!(after / before > 0.5 && after / before < 0.65);
        assert!(frames.iter().all(|f| f[1] == 0.0));
    }

    #[test]
    fn firearm_layers_are_derived_from_input_and_preserve_duration() {
        let input = (0..4_410)
            .map(|i| if i == 0 { 0.9 } else { 0.0 })
            .collect::<Vec<_>>();
        let output = process_firearm_report(&input, 44_100, FirearmDspSettings::default()).unwrap();
        assert_eq!(output.len(), input.len());
        assert!(output.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(output[0].abs() > 0.0);
    }

    #[test]
    fn non_finite_samples_are_safely_silenced() {
        let output = process_firearm_report(
            &[f32::NAN, f32::INFINITY, 0.25],
            44_100,
            FirearmDspSettings::default(),
        )
        .unwrap();
        assert!(output.iter().all(|s| s.is_finite()));
        assert_eq!(output[0], 0.0);
        assert_eq!(output[1], 0.0);
    }

    #[test]
    fn wall_filter_reduces_high_frequency_energy() {
        let input = (0..4_410)
            .map(|i| (core::f32::consts::TAU * 5_000.0 * i as f32 / 44_100.0).sin())
            .collect::<Vec<_>>();
        let output = apply_low_pass(&input, 44_100, 500.0).unwrap();
        let input_energy: f32 = input.iter().map(|s| s * s).sum();
        let output_energy: f32 = output.iter().map(|s| s * s).sum();
        assert!(output_energy < input_energy * 0.05);
    }

    #[test]
    fn reflections_are_delayed_copies_not_tonal_generators() {
        let mut impulse = RoomImpulse::DRY;
        impulse.count = 1;
        impulse.reflections[0] = EarlyReflection {
            delay_seconds: 0.01,
            gain: 0.25,
            low_pass_hz: 8_000.0,
        };
        let mut input = vec![0.0; 2_000];
        input[0] = 0.8;
        let output = apply_early_reflections(&input, 44_100, impulse).unwrap();
        assert!(output[441] > 0.0 && output[441] < 0.2);
        assert!(output[442] > 0.0 && output[442] < output[441]);
    }

    #[test]
    fn invalid_sample_rates_and_filter_parameters_are_rejected() {
        assert_eq!(
            apply_low_pass(&[1.0], 1_000, 500.0),
            Err(DspError::InvalidSampleRate)
        );
        assert_eq!(
            apply_low_pass(&[1.0], 44_100, 30_000.0),
            Err(DspError::InvalidFilterRange)
        );
    }
}
