// SPDX-License-Identifier: GPL-3.0-or-later
//! All slices share one buffer decoded at mixer creation. The local WF516
//! mix includes the room return and starts immediately, without AK preroll.
use dungeon_audio::live::WF516_RELOAD;
use kira::sound::{static_sound::StaticSoundData, PlaybackPosition::Samples};
use std::io::Cursor;

const RATE: usize = 48_000;
const TAKES: usize = 4;
const MECHANICS: usize = 2 * TAKES * RATE;
const CUE: usize = RATE / 2;

pub(super) struct Bank {
    sound: StaticSoundData,
    previous: usize,
    rng: u32,
}

impl Bank {
    pub(super) fn decode() -> Result<Self, String> {
        let bytes = include_bytes!("../assets/wf516.ogg");
        let sound = StaticSoundData::from_cursor(Cursor::new(&bytes[..]))
            .map_err(|e| format!("Cannot decode WF516 bank: {e}"))?;
        if sound.sample_rate != RATE as u32 || sound.num_frames() < MECHANICS + 3 * CUE {
            return Err("Invalid WF516 sample rate or duration".into());
        }
        Ok(Self {
            sound,
            previous: TAKES - 1,
            rng: 0x516d_2e1a,
        })
    }

    /// Consume only tagged slot-zero edges. Keep simultaneous environmental
    /// sounds and other weapons' fallback events on their original paths.
    pub(super) fn emit(
        &mut self,
        events: u64,
        mut flags: u32,
        indoors: bool,
        mut play: impl FnMut(StaticSoundData),
    ) -> u32 {
        if flags & crate::AK_GAME_REPORT_EVENT != 0 {
            flags &= !crate::AK_GAME_REPORT_EVENT;
            if flags & 1 != 0 {
                flags &= !1;
                self.previous = (self.previous
                    + 1
                    + crate::next_shot_variant(&mut self.rng, TAKES - 1).unwrap_or(0))
                    % TAKES;
                let start = (self.previous + usize::from(indoors) * TAKES) * RATE;
                play(
                    self.sound
                        .slice(Samples(start)..Samples(start + RATE))
                        .volume(-0.65),
                );
            }
        }
        if (events >> 24) as u32 & WF516_RELOAD != 0 {
            for (i, bit) in [2, 4, 8].into_iter().enumerate() {
                if flags & bit != 0 {
                    flags &= !bit;
                    let start = MECHANICS + CUE * i;
                    play(
                        self.sound
                            .slice(Samples(start)..Samples(start + CUE))
                            .volume(-2.5),
                    );
                }
            }
        }
        flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_cues_preserve_unrelated_edges_and_avoid_repeat() {
        let mut bank = Bank::decode().unwrap();
        let other = 0x800 | 0x100;
        let mut voices = vec![];
        for indoors in [true, false] {
            for _ in 0..12 {
                let before = bank.previous;
                let flags = crate::AK_GAME_REPORT_EVENT | 1 | other;
                assert_eq!(
                    bank.emit(flags.into(), flags, indoors, |v| voices.push(v)),
                    other
                );
                assert_ne!(bank.previous, before);
                let shot = voices.pop().unwrap();
                assert_eq!(shot.num_frames(), RATE);
                let start = (usize::from(indoors) * TAKES + bank.previous) * RATE;
                assert_eq!(shot.slice, Some((start, start + RATE)));
                let samples = &shot.frames[start..start + RATE];
                assert!(samples[..480].iter().any(|f| f.left.abs() > 0.1));
                assert!(samples
                    .iter()
                    .all(|f| f.left.abs() < 1. && f.right.abs() < 1.));
            }
        }
        for bit in [2, 4, 8] {
            let flags = bit | other;
            assert_eq!(bank.emit(0, flags, true, |_| panic!()), flags);
            assert_eq!(
                bank.emit(u64::from(WF516_RELOAD) << 24, flags, true, |v| voices
                    .push(v)),
                other
            );
        }
        assert_eq!(voices.len(), 3);
        for (i, v) in voices.iter().enumerate() {
            let start = MECHANICS + i * CUE;
            assert_eq!(v.slice, Some((start, start + CUE)));
            assert!(v.frames[start..start + CUE]
                .iter()
                .any(|f| f.left.abs() > 0.1));
        }
    }
}
