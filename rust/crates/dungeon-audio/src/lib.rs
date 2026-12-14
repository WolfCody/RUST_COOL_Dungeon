//! Pure-Rust audio DSP and grid acoustics.
//!
//! Weapon reports must originate from approved recordings. The compatibility
//! JNI sample helpers below now return digital silence rather than procedural
//! imitation sounds; active FPS playback supplies licensed/attributed recordings.

pub mod acoustics;
pub mod dsp;
pub mod live;
pub mod vehicle;

const SAMPLE_RATE: u32 = 44_100;

/// A short, valid PCM silence buffer retained for legacy JNI binary compatibility.
/// Silence is preferable to fabricating a weapon, casing, or footstep recording.
fn compatibility_silence() -> Vec<u8> {
    let frames = SAMPLE_RATE as usize / 10;
    let data_length = frames * 2;
    let mut wave = vec![0_u8; 44 + data_length];
    wave[0..4].copy_from_slice(b"RIFF");
    wave[4..8].copy_from_slice(&(36_u32 + data_length as u32).to_le_bytes());
    wave[8..12].copy_from_slice(b"WAVE");
    wave[12..16].copy_from_slice(b"fmt ");
    wave[16..20].copy_from_slice(&16_u32.to_le_bytes());
    wave[20..22].copy_from_slice(&1_u16.to_le_bytes());
    wave[22..24].copy_from_slice(&1_u16.to_le_bytes());
    wave[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    wave[28..32].copy_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wave[32..34].copy_from_slice(&2_u16.to_le_bytes());
    wave[34..36].copy_from_slice(&16_u16.to_le_bytes());
    wave[36..40].copy_from_slice(b"data");
    wave[40..44].copy_from_slice(&(data_length as u32).to_le_bytes());
    wave
}

/// Deprecated compatibility entry point. Use a real recorded Saiga-12 report.
#[deprecated(note = "use an approved recorded Saiga-12 sample; this returns silence")]
pub fn synthesize_saiga12_shot() -> Vec<u8> {
    compatibility_silence()
}

/// Deprecated compatibility entry point. Metallic casing playback is disabled
/// until a verified, material-matched field recording is available.
#[deprecated(note = "casing playback is intentionally silent until recorded foley is approved")]
pub fn synthesize_shell_casing(kind: u8) -> Option<Vec<u8>> {
    (kind <= 1).then(compatibility_silence)
}

/// Deprecated compatibility entry point. Use the bundled recorded footstep takes.
#[deprecated(note = "use approved recorded footstep takes; this returns silence")]
pub fn synthesize_footstep(variation: u8) -> Vec<u8> {
    let _ = variation;
    compatibility_silence()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_pcm_silence(wave: &[u8]) {
        assert_eq!(&wave[0..4], b"RIFF");
        assert_eq!(&wave[8..12], b"WAVE");
        assert_eq!(&wave[36..40], b"data");
        assert!(wave.len() > 44);
        assert!(wave[44..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn legacy_synthetic_weapon_and_foley_helpers_are_silent() {
        #[allow(deprecated)]
        {
            assert_pcm_silence(&synthesize_saiga12_shot());
            assert_pcm_silence(&synthesize_shell_casing(0).unwrap());
            assert_pcm_silence(&synthesize_shell_casing(1).unwrap());
            assert_pcm_silence(&synthesize_footstep(0));
            assert!(synthesize_shell_casing(2).is_none());
        }
    }
}
