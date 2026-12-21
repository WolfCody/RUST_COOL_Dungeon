// SPDX-License-Identifier: GPL-3.0-or-later
//! Short mono cues rendered by the host at build time. No synthesis or file
//! writes on the Android render thread. Weapons retain their recorded banks.
use std::f32::consts::TAU;
const RATE: u32 = 12_000;

#[derive(Clone, Copy)]
pub enum Signal {
    Click,
    Scan,
    Alert,
    Warn,
    Critical,
    Descend,
}

pub const BANK: [(&str, Signal); 6] = [
    ("click", Signal::Click),
    ("scan", Signal::Scan),
    ("alert", Signal::Alert),
    ("health_warn", Signal::Warn),
    ("health_critical", Signal::Critical),
    ("descend", Signal::Descend),
];

// Linear frequency sweep with a soft attack and an exponential release.
fn voice(t: f32, freq: f32, slope: f32, decay: f32) -> f32 {
    if t < 0. {
        return 0.;
    }
    (TAU * t * (freq + 0.5 * slope * t)).sin() * (t * 600.).min(1.) * (-decay * t).exp()
}

impl Signal {
    fn sample(self, t: f32) -> f32 {
        match self {
            Self::Click => 0.34 * voice(t, 1190., -6500., 115.) + 0.22 * voice(t, 2840., 0., 160.),
            Self::Scan => {
                0.29 * voice(t, 370., 4600., 9.) + 0.14 * voice(t - 0.055, 740., 4600., 16.)
            }
            Self::Alert => {
                0.43 * voice(t, 739., -410., 15.) + 0.38 * voice(t - 0.108, 988., -270., 16.)
            }
            Self::Warn => 0.47 * voice(t, 190., -390., 17.) + 0.23 * voice(t, 380., -780., 23.),
            Self::Critical => {
                0.53 * voice(t, 148., -170., 19.)
                    + 0.45 * voice(t - 0.12, 220., -490., 20.)
                    + 0.19 * voice(t - 0.12, 440., -980., 26.)
            }
            Self::Descend => {
                0.33 * voice(t, 146.83, -112., 4.)
                    + 0.16 * voice(t, 220., -168., 5.)
                    + 0.21 * voice(t - 0.093, 110., -76., 6.)
                    + 0.1 * voice(t - 0.18, 293.66, -224., 9.)
            }
        }
    }

    pub fn wave(self) -> Vec<u8> {
        let ms = match self {
            Self::Click => 44,
            Self::Scan => 250,
            Self::Alert => 280,
            Self::Warn => 210,
            Self::Critical => 320,
            Self::Descend => 700,
        };
        let frames = RATE * ms / 1000;
        let size = 2 * frames;
        let mut data = Vec::with_capacity(44 + size as usize);
        data.extend(b"RIFF");
        data.extend((36 + size).to_le_bytes());
        data.extend(b"WAVEfmt ");
        data.extend(16u32.to_le_bytes());
        data.extend([1, 0, 1, 0]);
        data.extend(RATE.to_le_bytes());
        data.extend((RATE * 2).to_le_bytes());
        data.extend([2, 0, 16, 0]);
        data.extend(b"data");
        data.extend(size.to_le_bytes());
        for i in 0..frames {
            let fade = ((frames - 1 - i) as f32 / (frames as f32 * 0.14)).min(1.);
            let value = self.sample(i as f32 / RATE as f32) * fade;
            data.extend(((value * i16::MAX as f32).round() as i16).to_le_bytes());
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues_are_short_audible_and_end_cleanly() {
        let mut total = 0;
        for (_, cue) in BANK {
            let data = cue.wave();
            total += data.len();
            assert_eq!(data, cue.wave());
            assert_eq!(&data[0..4], b"RIFF");
            assert_eq!(
                data.len(),
                44 + u32::from_le_bytes(data[40..44].try_into().unwrap()) as usize
            );
            let peak = data[44..]
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs())
                .max()
                .unwrap();
            assert!((5000..26000).contains(&peak));
            assert_eq!(&data[44..46], &[0, 0]);
            assert_eq!(&data[data.len() - 2..], &[0, 0]);
        }
        assert!(total < 45000);
    }
}
