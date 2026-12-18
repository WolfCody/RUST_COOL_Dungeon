// SPDX-License-Identifier: GPL-3.0-or-later
//! Shape the six original L/R takes once at mixer startup, before playback.
use kira::sound::static_sound::StaticSoundData;

pub fn fit(source: &StaticSoundData, id: i32) -> StaticSoundData {
    // Rate, weight, sole lowpass, dry high end, heel resonance, buckle delay.
    let (rate, gain, cutoff, bright, heel, delay) = match id {
        1 => (0.82, 1.20, 780., 0.29, 88., 0.071),
        2 => (1.12, 0.91, 1850., 0.86, 270., 0.044),
        3 => (1.04, 0.52, 590., 0.12, 143., 0.),
        4 => (0.93, 0.73, 1080., 0.34, 198., 0.),
        5 => (1.09, 0.76, 1390., 0.41, 162., 0.027),
        6 => (0.97, 0.93, 960., 0.48, 214., 0.089),
        7 => (0.89, 1.03, 1230., 0.56, 107., 0.052),
        _ => return source.clone(),
    };
    let hz = source.sample_rate.max(1) as f32;
    let k = 1. - (-std::f32::consts::TAU * cutoff / hz).exp();
    let mut low = [0.; 2];
    let start = source
        .frames
        .iter()
        .position(|f| f.left.abs() + f.right.abs() > 0.035)
        .unwrap_or(0);
    let frames = source
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let t = i.saturating_sub(start) as f32 / hz;
            let phase = std::f32::consts::TAU * t;
            let thud = 0.092 * (phase * heel).sin() * (-38. * t).exp();
            let latch = if delay > 0. && t > delay {
                let u = t - delay;
                0.025 * (u * heel * 45.).sin() * (-105. * u).exp()
            } else {
                0.
            };
            let mut mix = |n: usize, s: f32| {
                low[n] += (s - low[n]) * k;
                ((low[n] + bright * (s - low[n]) + thud + latch) * gain).clamp(-0.98, 0.98)
            };
            kira::Frame::new(mix(0, f.left), mix(1, f.right))
        })
        .collect();
    StaticSoundData {
        frames,
        ..source.clone()
    }
    .playback_rate(rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seven_distinct_gaits_preserve_duration_and_headroom() {
        let original = StaticSoundData {
            sample_rate: 44100,
            frames: vec![kira::Frame::new(0.4, -0.2); 8192].into(),
            settings: Default::default(),
            slice: None,
        };
        let mut signals = std::collections::BTreeSet::new();
        for id in 1..=7 {
            let take = fit(&original, id);
            assert_eq!(take.frames.len(), original.frames.len());
            assert!(take
                .frames
                .iter()
                .all(|f| f.left.abs() < 1. && f.right.abs() < 1.));
            assert!(signals.insert(take.frames[503].left.to_bits()));
        }
    }
}
