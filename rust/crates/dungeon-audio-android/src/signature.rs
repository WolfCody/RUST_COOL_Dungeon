// SPDX-License-Identifier: GPL-3.0-or-later
//! Close-miked transients under a synthesized air pass and inharmonic metal.
//! Bake at mixer startup, never in the callback. The family owns the mass,
//! gust pattern and resonances; the action controls the excitation.
use dungeon_audio::live::BladeSound::{self, *};
use kira::{sound::static_sound::StaticSoundData, Frame};
use std::f32::consts::TAU;
const RATE: u32 = 24000;

struct Voice {
    modes: [f32; 3],
    // Second gust, or a train of tiny displaced transients for ice / claws.
    repeat: f32,
    strokes: usize,
    mass: f32,
    duration: f32,
}
const fn voice(modes: [f32; 3], repeat: f32, strokes: usize, mass: f32, duration: f32) -> Voice {
    Voice {
        modes,
        repeat,
        strokes,
        mass,
        duration,
    }
}
const STEEL: [Voice; 7] = [
    voice([118., 349., 822.], 0.067, 2, 1., 1.23), // Bear, loose cross bolts
    voice([821., 1380., 2479.], 0.046, 2, 0.23, 0.87), // Fox, two upward whistles
    voice([521., 1829., 3371.], 0.017, 1, 0.1, 0.57), // Lynx, short dry cut
    voice([481., 965., 2590.], 0.032, 1, 0.34, 1.16), // Owl, suspended quill
    voice([783., 2053., 3612.], 0.013, 1, 0.45, 0.94), // Panther, sustained steel
    voice([235., 1657., 3063.], 0.026, 4, 0.83, 1.08), // Arctic, cracking ice
    voice([174., 396., 1177.], 0.039, 3, 0.73, 1.02), // Wolf, three serrations
];

pub(super) fn bake(source: &StaticSoundData, cue: BladeSound, index: usize) -> StaticSoundData {
    let v = &STEEL[index];
    let (length, air, ring, body, level) = match cue {
        Draw => (0.54, 0.21, 0.17, 0.05, 0.60),
        Raise => (0.27, 0.13, 0.07, 0.085, 0.68),
        Sweep => (0.315, 0.52, 0.13, 0.20, 0.94),
        Heavy => (0.45, 0.57, 0.15, 0.27, 0.99),
        Fast => (0.22, 0.52, 0.11, 0.12, 0.92),
        Clang => (0.64, 0.22, 0.40, 0.24, 0.88),
        Hit => (0.34, 0.34, 0.07, 0.38, 0.96),
        Slam => (0.55, 0.43, 0.23, 0.42, 0.94),
    };
    let swing = matches!(cue, Sweep | Heavy | Fast);
    let attack = if cue == Draw {
        0.047
    } else if swing {
        0.027
    } else {
        0.002
    };
    let duration = length * v.duration + v.repeat * (v.strokes - 1) as f32;
    let count = (duration * RATE as f32) as usize;
    let mut rng = (cue as u32).wrapping_mul(0x236c_631d) ^ ((index as u32 + 1) * 137);
    let mut air_low = 0.;
    let mut air_high = 0.;
    let mut peak = 0.001_f32;
    let mut frames = Vec::with_capacity(count);
    let mut resonance = [0.; 3];
    let mut whistle = 0.;
    let mut bass = 0.;
    let step = TAU / RATE as f32;
    let rate = (1.22 - 0.46 * v.mass) * source.sample_rate as f32 / RATE as f32;
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let x = t / duration;
        let rise = (t / attack).min(1.);
        let tail = ((1. - x) * 6.).min(1.);
        let mut envelope = 0.;
        for j in 0..v.strokes {
            let at = t - j as f32 * v.repeat;
            if at >= 0. {
                let age = at / (length * v.duration);
                let fade = if swing || cue == Draw {
                    let center = if cue == Draw { 0.21 } else { 0.26 };
                    (-((age - center) * 6.).powi(2)).exp()
                } else {
                    (-age * 9.).exp()
                };
                envelope += fade / (1. + j as f32 * 0.6);
            }
        }
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = (rng as i32) as f32 / i32::MAX as f32;
        air_low += (noise - air_low) * (0.61 - 0.39 * v.mass) * (1. - 0.63 * x);
        air_high += (air_low - air_high) * (0.105 - 0.08 * v.mass);
        let whoosh = air * (air_low - air_high) * envelope;
        let pitch = match index {
            1 => 0.54 + 1.4 * x,
            3 => 0.87 + 0.29 * (x * std::f32::consts::PI).sin(),
            6 => 1.05 - 0.58 * x + 0.037 * (t * 119.).sin(),
            _ => 1.32 - 0.82 * x,
        };
        whistle += step * v.modes[0] * pitch;
        let singing = whistle.sin() * envelope * if swing { 0.081 } else { 0.024 };
        bass += step * (127. - 65. * v.mass + 105. * (-t * 46.).exp());
        let thump =
            bass.sin() * body * (0.41 + v.mass) * if swing { envelope } else { (-t * 26.).exp() };
        let mut tone = 0.;
        for (mode, angle) in resonance.iter_mut().enumerate() {
            let ratio = if cue == Heavy {
                0.79
            } else if cue == Fast {
                1.24
            } else {
                1.
            };
            *angle += step * v.modes[mode] * ratio;
            let damp = if index == 4 || index == 3 { 3. } else { 6. };
            tone += angle.sin() * (-x * (damp + mode as f32 * 2.)).exp() / (1. + mode as f32 * 0.6);
        }
        let at = (i as f32 * rate) as usize;
        let raw = source.frames.get(at).copied().unwrap_or(Frame::ZERO);
        let dry = (raw.left + raw.right) * if swing { 0.19 } else { 0.34 };
        let value = (dry + whoosh + singing + thump + tone * ring) * rise * tail;
        peak = peak.max(value.abs());
        let pan = if swing { 0.22 * (x * 2. - 1.) } else { 0. };
        frames.push(Frame::new(value * (1. - pan), value * (1. + pan)));
    }
    let gain = 0.72 * level / peak.max(0.33);
    for f in &mut frames {
        *f *= gain;
    }
    StaticSoundData {
        sample_rate: RATE,
        frames: frames.into(),
        settings: Default::default(),
        slice: None,
    }
}

/// Detuned bronze doublets. Strike on the lift and the salute / chain break.
/// The release ends inside the shot so it won't mask the next attack tell.
pub(super) fn bells(third: bool) -> StaticSoundData {
    let strikes: &[f32] = if third {
        &[0., 0.62, 1.22]
    } else {
        &[0., 0.99]
    };
    let count = if third { 68400 } else { 55200 };
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let mut l = 0.;
        let mut r = 0.;
        for &start in strikes {
            let age = t - start;
            if age < 0. {
                continue;
            }
            let rise = (age * 160.).min(1.);
            for (freq, gain, loss) in [
                (81., 0.13, 1.9),
                (163., 0.15, 2.2),
                (195., 0.08, 3.),
                (335., 0.09, 3.7),
                (441., 0.08, 5.1),
                (1041., 0.07, 13.),
                (2152., 0.15, 53.),
            ] {
                let phase = TAU * freq * age * if third { 0.84 } else { 1. };
                let amp = rise * gain * (-loss * age).exp();
                l += amp * phase.sin();
                r += amp * (phase * 1.003).sin();
            }
        }
        frames.push(Frame::new(l, r) * (((count - i - 1) as f32 / 5000.).min(1.) * 0.9));
    }
    StaticSoundData {
        sample_rate: RATE,
        frames: frames.into(),
        settings: Default::default(),
        slice: None,
    }
}

/// Short mono sources for Kira's spatial tracks, synthesized once on load.
/// The rasp follows a falling fundamental with noisy, uneven glottal pulses.
pub(super) fn court(index: usize) -> StaticSoundData {
    let count = [6200, 18600, 14600, 25200][index];
    let mut frames = Vec::with_capacity(count);
    let mut seed = 0x3a57b19u32;
    let (mut low, mut mid) = (0., 0.);
    for i in 0..count {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = seed as i32 as f32 / i32::MAX as f32;
        low += 0.055 * (noise - low);
        mid += 0.42 * (noise - mid);
        let t = i as f32 / RATE as f32;
        let x = i as f32 / count as f32;
        let p = TAU * t;
        let env = (x * std::f32::consts::PI).sin();
        let sample = match index {
            0 => {
                ((p * 94.).sin() * 0.46 + mid * 0.62) * (-29. * t).exp()
                    + (noise - mid) * 0.19 * (-49. * (t - 0.055).abs()).exp()
            }
            1 => {
                let a = p * (81. - 15. * x) + 0.65 * (p * 17.).sin() + low * 0.6;
                let throat = (a.sin() + 0.55 * (a * 2.).sin() + 0.34 * (a * 4.).sin()) * 0.23;
                (throat + low * 0.77 + mid * 0.09) * (0.78 + 0.22 * (p * 26.).sin()) * env
            }
            2 => (low * 0.63 + (mid - low) * 0.11) * env * (1. - 0.56 * x),
            _ => {
                ((p * 52.).sin() * 0.18
                    + (p * 55.).sin() * 0.13
                    + (p * 107.).sin() * 0.12
                    + low * 0.22)
                    * env
            }
        };
        let v = sample.clamp(-0.86, 0.86) * (t * 700.).min(1.) * ((1. - x) * 13.).min(1.);
        frames.push(Frame::new(v, v));
    }
    StaticSoundData {
        sample_rate: RATE,
        frames: frames.into(),
        settings: Default::default(),
        slice: None,
    }
}
