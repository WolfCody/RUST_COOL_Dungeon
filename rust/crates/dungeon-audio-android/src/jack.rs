//! Predecoded slices of the Dzek mix. Layout matches tools/pack_dzek_audio.py.
//! Kira shares the underlying PCM across all voices, including the room tail.

use dungeon_audio::acoustics::RoomKind;
use kira::sound::{static_sound::StaticSoundData, PlaybackPosition::Samples};
use std::io::Cursor;

pub(super) const FIRE: u32 = 1;
const INSERT: u32 = 4;
const PUMP: u32 = 8;
const TAKES: usize = 3;
const REPORT_LEN: usize = 49_920;
const PUMP_LEN: usize = 34_560;
const INSERT_LEN: usize = 13_440;
const PUMPS: usize = TAKES * REPORT_LEN;
const INSERT_AT: usize = PUMPS + TAKES * PUMP_LEN;
const ROOMS: usize = INSERT_AT + INSERT_LEN;
const END: usize = ROOMS + 3 * REPORT_LEN;

pub(super) struct JackBank {
    bank: StaticSoundData,
    rng: u32,
    shot: usize,
    pump: usize,
}

impl JackBank {
    pub(super) fn decode() -> Result<Self, String> {
        let data = include_bytes!("../assets/jack_the_ripper.ogg");
        let bank = StaticSoundData::from_cursor(Cursor::new(&data[..]))
            .map_err(|err| format!("Cannot decode jack_the_ripper.ogg: {err}"))?;
        if bank.sample_rate != 48_000 || bank.num_frames() < END {
            return Err("Invalid sample rate or truncated jack_the_ripper.ogg".into());
        }
        Ok(Self {
            bank,
            rng: 0x445A_454B,
            shot: TAKES - 1,
            pump: TAKES - 1,
        })
    }

    fn voice(&self, start: usize, len: usize, gain: f32) -> StaticSoundData {
        self.bank
            .slice(Samples(start)..Samples(start + len))
            .volume(20.0 * gain.log10())
    }

    // Advance one or two takes so consecutive clips never repeat.
    fn next_take(&mut self, previous: usize) -> usize {
        (previous + 1 + crate::next_shot_variant(&mut self.rng, TAKES - 1).unwrap_or(0)) % TAKES
    }

    /// Separate animation events prevent a queued pump from playing after a switch.
    pub(super) fn emit(
        &mut self,
        events: u32,
        room: RoomKind,
        mut play: impl FnMut(StaticSoundData),
    ) {
        if events & FIRE != 0 {
            self.shot = self.next_take(self.shot);
            play(self.voice(self.shot * REPORT_LEN, REPORT_LEN, 0.96));
            // The return includes its initial silence. Never echo the pump.
            let tail = match room {
                RoomKind::Outdoor => None,
                RoomKind::Corridor => Some(0),
                RoomKind::SmallRoom => Some(1),
                RoomKind::Hall => Some(2),
            };
            if let Some(i) = tail {
                play(self.voice(ROOMS + i * REPORT_LEN, REPORT_LEN, 1.0));
            }
        }
        if events & PUMP != 0 {
            self.pump = self.next_take(self.pump);
            play(self.voice(PUMPS + self.pump * PUMP_LEN, PUMP_LEN, 0.87));
        }
        if events & INSERT != 0 {
            play(self.voice(INSERT_AT, INSERT_LEN, 0.65));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dzek_bank_decodes_and_animation_events_do_not_replay() {
        let mut bank = JackBank::decode().expect("Dzek audio");
        let mut previous = (None, None);
        let mut seen = [[false; TAKES]; 2];
        for _ in 0..24 {
            let mut voices = Vec::new();
            for event in [FIRE, 0, PUMP, 0, INSERT, 0] {
                bank.emit(event, RoomKind::Outdoor, |s| voices.push(s));
            }
            assert_eq!(voices.len(), 3);
            assert_eq!(voices[0].num_frames(), REPORT_LEN);
            assert_eq!(voices[1].num_frames(), PUMP_LEN);
            assert_eq!(voices[2].num_frames(), INSERT_LEN);
            assert_ne!(voices[0].slice, previous.0);
            assert_ne!(voices[1].slice, previous.1);
            previous = (voices[0].slice, voices[1].slice);
            seen[0][bank.shot] = true;
            seen[1][bank.pump] = true;
        }
        assert_eq!(seen, [[true; TAKES]; 2]);
        for (i, room) in [RoomKind::Corridor, RoomKind::SmallRoom, RoomKind::Hall]
            .into_iter()
            .enumerate()
        {
            let mut voices = Vec::new();
            bank.emit(FIRE | PUMP | INSERT, room, |s| voices.push(s));
            assert_eq!(voices.len(), 4);
            let start = ROOMS + i * REPORT_LEN;
            assert_eq!(voices[1].slice, Some((start, start + REPORT_LEN)));
        }
    }

    #[test]
    fn dzek_clips_have_headroom_and_both_animated_stops_are_audible() {
        let bank = JackBank::decode().expect("Dzek audio");
        let frames = &bank.bank.frames;
        let peak = |start, end| {
            frames[start..end]
                .iter()
                .map(|v| v.left.abs().max(v.right.abs()))
                .fold(0.0, f32::max)
        };
        assert!(frames
            .iter()
            .all(|v| v.left.is_finite() && v.right.is_finite()));
        assert!(peak(0, END) < 0.98);
        for i in 0..TAKES {
            let shot = i * REPORT_LEN;
            assert!(peak(shot, shot + 960) > 0.50);
            let pump = PUMPS + i * PUMP_LEN;
            // 24 ms on either side of the two stops at 225 and 495 ms.
            for ms in [225, 495] {
                assert!(peak(pump + (ms - 24) * 48, pump + (ms + 24) * 48) > 0.35);
            }
            let tail = ROOMS + i * REPORT_LEN;
            assert!(peak(tail, tail + 960) < 0.01);
            assert!(peak(tail, tail + REPORT_LEN) > 0.05);
            assert!(peak(tail + REPORT_LEN - 480, tail + REPORT_LEN) < 0.01);
        }
        assert!(peak(INSERT_AT, ROOMS) > 0.25);
    }
}
