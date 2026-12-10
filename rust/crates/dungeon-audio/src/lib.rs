//! Deterministic PCM sample generation shared by Android audio backends.
//!
//! The Kira backend decodes these WAV buffers once during scene initialization.
//! The legacy LibGDX fallback plays the exact same buffers on devices where
//! native AAudio is unavailable. No platform or third-party audio dependency
//! is required.

const SAMPLE_RATE: u32 = 44_100;
const SHOT_DURATION_SECONDS: f32 = 0.72;

#[inline]
fn early_reflection(time: f32, delay: f32, frequency: f32, gain: f32, decay: f32) -> f32 {
    let local_time = time - delay;
    if local_time <= 0.0 {
        return 0.0;
    }
    let envelope = (-local_time / decay.max(0.001)).exp();
    (core::f32::consts::TAU * frequency * local_time).sin() * gain * envelope
}

#[inline]
fn noise(random: &mut u32) -> f32 {
    *random ^= *random << 13;
    *random ^= *random >> 17;
    *random ^= *random << 5;
    (*random & 0xffff) as f32 / 32_767.5 - 1.0
}

#[inline]
fn to_pcm(sample: f32) -> i16 {
    let clipped = (sample * 1.35).tanh() / 1.35_f32.tanh();
    (clipped.clamp(-1.0, 1.0) * 30_500.0).round() as i16
}

fn to_wave(samples: &[i16]) -> Vec<u8> {
    let data_length = samples.len() * 2;
    let mut wave = vec![0_u8; 44 + data_length];
    wave[0..4].copy_from_slice(b"RIFF");
    wave[4..8].copy_from_slice(&(36_u32 + data_length as u32).to_le_bytes());
    wave[8..12].copy_from_slice(b"WAVE");
    wave[12..16].copy_from_slice(b"fmt ");
    wave[16..20].copy_from_slice(&16_u32.to_le_bytes());
    wave[20..22].copy_from_slice(&1_u16.to_le_bytes()); // PCM
    wave[22..24].copy_from_slice(&1_u16.to_le_bytes()); // Mono
    wave[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    wave[28..32].copy_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wave[32..34].copy_from_slice(&2_u16.to_le_bytes());
    wave[34..36].copy_from_slice(&16_u16.to_le_bytes());
    wave[36..40].copy_from_slice(b"data");
    wave[40..44].copy_from_slice(&(data_length as u32).to_le_bytes());

    for (index, sample) in samples.iter().enumerate() {
        let offset = 44 + index * 2;
        wave[offset..offset + 2].copy_from_slice(&sample.to_le_bytes());
    }
    wave
}

/// Generate the layered synthetic fallback for an AK-profile rifle report.
pub fn synthesize_weapon_shot() -> Vec<u8> {
    let count = (SAMPLE_RATE as f32 * SHOT_DURATION_SECONDS) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut random = 0x41C6_4E6D_u32;

    for index in 0..count {
        let time = index as f32 / SAMPLE_RATE as f32;
        let broadband = noise(&mut random);

        // A short broadband muzzle crack, a compact low-frequency pressure
        // body and a restrained receiver/bolt ring form the direct report.
        let muzzle_crack = broadband * 0.58 * (-time * 155.0).exp();
        let pressure_body = (core::f32::consts::TAU * 58.0 * time).sin()
            * 0.34
            * (-time * 5.8).exp();
        let body_harmonic = (core::f32::consts::TAU * 94.0 * time).sin()
            * 0.19
            * (-time * 8.2).exp();
        let pressure_edge = (core::f32::consts::TAU * 318.0 * time).sin()
            * 0.075
            * (-time * 32.0).exp();
        let receiver_ring = (core::f32::consts::TAU * 1_180.0 * time).sin()
            * 0.085
            * (-time * 27.0).exp();
        let mechanism_tick = click(time, 0.010, 0.028, 0.105, 1_860.0);

        // Fixed early-reflection taps suggest nearby stone surfaces. The
        // decreasing, differently tuned taps avoid a single obvious delay.
        let early = early_reflection(time, 0.052, 118.0, 0.14, 0.105)
            + early_reflection(time, 0.108, 86.0, 0.105, 0.135)
            + early_reflection(time, 0.184, 64.0, 0.075, 0.175)
            + early_reflection(time, 0.286, 52.0, 0.048, 0.205);

        // A colored late tail and small casing-like metallic ticks keep the
        // fallback alive after the initial transient without hard clipping.
        let late_envelope = if time > 0.19 {
            (-(time - 0.19) * 4.2).exp()
        } else {
            0.0
        };
        let late_room = broadband * 0.045 * late_envelope;
        let casing_tick = click(time, 0.245, 0.024, 0.065, 2_360.0)
            + click(time, 0.273, 0.031, 0.042, 1_720.0);

        let sample = muzzle_crack
            + pressure_body
            + body_harmonic
            + pressure_edge
            + receiver_ring
            + mechanism_tick
            + early
            + late_room
            + casing_tick;
        samples.push(to_pcm(sample));
    }

    to_wave(&samples)
}

#[inline]
fn click(time: f32, start: f32, decay: f32, amplitude: f32, frequency: f32) -> f32 {
    let local = time - start;
    if local < 0.0 {
        return 0.0;
    }
    let envelope = (-local / decay.max(0.001)).exp();
    let phase = core::f32::consts::TAU * frequency * local;
    let fundamental = phase.sin();
    let overtone = (phase * 2.37).sin();
    amplitude * envelope * (0.72 * fundamental + 0.28 * overtone)
}

/// Generate magazine release (0), magazine insertion (1), or bolt release (2).
pub fn synthesize_weapon_mechanic(kind: u8) -> Option<Vec<u8>> {
    if kind > 2 {
        return None;
    }

    let duration = if kind == 1 { 0.29 } else { 0.24 };
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut random = 0x6D2B_79F5_u32 ^ u32::from(kind).wrapping_mul(0x9E37_79B9);

    for index in 0..count {
        let time = index as f32 / SAMPLE_RATE as f32;
        let noise = noise(&mut random);
        let value = match kind {
            0 => {
                // Springy latch click followed by a short metallic scrape.
                let mut value = click(time, 0.012, 0.070, 0.22, 1_650.0)
                    + click(time, 0.105, 0.045, 0.16, 920.0);
                if (0.025..0.115).contains(&time) {
                    let phase = (time - 0.025) / 0.09;
                    let envelope = (core::f32::consts::PI * phase).sin();
                    value += noise * 0.12 * envelope;
                    value += (core::f32::consts::TAU * (1_050.0 - 480.0 * phase) * time).sin()
                        * 0.075
                        * envelope;
                }
                value
            }
            1 => {
                // Fresh magazine seating with a polymer thud and retaining clicks.
                let mut value = click(time, 0.018, 0.075, 0.22, 138.0)
                    + click(time, 0.105, 0.050, 0.20, 1_320.0)
                    + click(time, 0.168, 0.035, 0.10, 2_050.0);
                value += noise * 0.075 * (-(time - 0.12).abs() * 45.0).exp();
                value
            }
            2 => {
                // Charging-handle travel followed by a hard mechanical release.
                let mut value = 0.0;
                if (0.015..0.135).contains(&time) {
                    let phase = (time - 0.015) / 0.12;
                    let envelope = (core::f32::consts::PI * phase).sin();
                    let sweep = 470.0 + phase * 1_050.0;
                    value += noise * 0.15 * envelope;
                    value += (core::f32::consts::TAU * sweep * time).sin() * 0.09 * envelope;
                }
                value += click(time, 0.148, 0.060, 0.24, 1_480.0);
                value += click(time, 0.194, 0.035, 0.08, 2_100.0);
                value
            }
            _ => unreachable!("mechanic kind was validated above"),
        };
        samples.push(to_pcm(value));
    }

    Some(to_wave(&samples))
}

#[cfg(test)]
mod tests {
    use super::{
        synthesize_weapon_mechanic, synthesize_weapon_shot, SAMPLE_RATE, SHOT_DURATION_SECONDS,
    };

    fn assert_pcm_wave(wave: &[u8], expected_frames: usize) {
        assert_eq!(&wave[0..4], b"RIFF");
        assert_eq!(&wave[8..12], b"WAVE");
        assert_eq!(&wave[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([wave[20], wave[21]]), 1);
        assert_eq!(u16::from_le_bytes([wave[22], wave[23]]), 1);
        assert_eq!(
            u32::from_le_bytes(wave[24..28].try_into().unwrap()),
            SAMPLE_RATE
        );
        assert_eq!(u16::from_le_bytes([wave[34], wave[35]]), 16);
        assert_eq!(&wave[36..40], b"data");
        assert_eq!(wave.len(), 44 + expected_frames * 2);
        assert_eq!(
            u32::from_le_bytes(wave[40..44].try_into().unwrap()) as usize,
            expected_frames * 2
        );
    }

    #[test]
    fn rifle_report_is_deterministic_mono_pcm_with_room_tail_and_expected_duration() {
        let first = synthesize_weapon_shot();
        let second = synthesize_weapon_shot();
        let frames = (SAMPLE_RATE as f32 * SHOT_DURATION_SECONDS) as usize;
        assert_pcm_wave(&first, frames);
        assert_eq!(first, second);
    }

    #[test]
    fn all_mechanical_fallbacks_have_valid_headers_and_distinct_content() {
        let release = synthesize_weapon_mechanic(0).unwrap();
        let insert = synthesize_weapon_mechanic(1).unwrap();
        let bolt = synthesize_weapon_mechanic(2).unwrap();
        assert_pcm_wave(&release, (SAMPLE_RATE as f32 * 0.24) as usize);
        assert_pcm_wave(&insert, (SAMPLE_RATE as f32 * 0.29) as usize);
        assert_pcm_wave(&bolt, (SAMPLE_RATE as f32 * 0.24) as usize);
        assert_ne!(release, insert);
        assert_ne!(release, bolt);
        assert_ne!(insert, bolt);
        assert!(synthesize_weapon_mechanic(3).is_none());
    }

    #[test]
    fn generated_pcm_never_contains_an_invalid_header_or_empty_data() {
        let samples = [
            synthesize_weapon_shot(),
            synthesize_weapon_mechanic(0).unwrap(),
            synthesize_weapon_mechanic(1).unwrap(),
            synthesize_weapon_mechanic(2).unwrap(),
        ];
        for sample in samples {
            assert!(sample.len() > 44);
            assert_eq!(&sample[0..4], b"RIFF");
            assert_eq!(&sample[8..12], b"WAVE");
        }
    }
}
