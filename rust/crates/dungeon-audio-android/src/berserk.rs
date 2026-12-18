//! DZW_SWORD recordings, decoded once. Every action advances its own take.
use dungeon_audio::live::{BladeSound, Cue, BLADE_COUNTER};
use kira::sound::static_sound::StaticSoundData;
use std::io::Cursor;

struct Takes {
    cue: BladeSound,
    samples: Vec<StaticSoundData>,
    next: usize,
}

pub(super) struct BladeBank(Vec<Takes>);

impl BladeBank {
    pub(super) fn decode() -> Result<Self, String> {
        let mut groups = Vec::new();
        macro_rules! takes {
            ($cue:ident, $gain:literal, $($file:literal),+) => {{
                let paths: &[&[u8]] = &[$(include_bytes!(concat!("../assets/berserk/", $file, ".ogg"))),+];
                let mut samples = Vec::with_capacity(paths.len());
                for &bytes in paths {
                    let voice = StaticSoundData::from_cursor(Cursor::new(bytes))
                        .map_err(|e| format!("Cannot decode Berserk {}: {e}", stringify!($cue)))?;
                    if voice.sample_rate != 48_000 || voice.num_frames() < 12_000 {
                        return Err("Invalid Berserk recording".into());
                    }
                    samples.push(voice.volume(20.0 * f32::log10($gain)));
                }
                groups.push(Takes { cue: BladeSound::$cue, samples, next: 0 });
            }};
        }
        takes!(Draw, 0.46, "draw");
        // Ease only the draw transient. Keep the timing of blade contacts intact.
        for take in &mut groups[0].samples {
            *take = take.fade_in_tween(kira::Tween {
                duration: std::time::Duration::from_millis(58),
                ..Default::default()
            });
        }
        takes!(Raise, 0.65, "guard_rustle");
        takes!(Sweep, 0.86, "swing_sweep_01", "swing_sweep_02");
        takes!(Heavy, 0.94, "swing_heavy_01", "swing_heavy_02");
        takes!(Fast, 0.86, "swing_fast_01", "swing_fast_02");
        takes!(
            Clang,
            0.82,
            "parry_clang_01",
            "parry_clang_02",
            "parry_clang_03"
        );
        takes!(Hit, 0.92, "hit_flesh_heavy_01", "hit_flesh_heavy_02");
        takes!(Slam, 0.91, "hit_ground_slam");
        Ok(Self(groups))
    }

    /// Return the legacy mixer word, retaining unrelated simultaneous events.
    pub(super) fn emit(&mut self, events: u64, mut play: impl FnMut(StaticSoundData)) -> u32 {
        let extra = (events >> 24) as u32;
        let mut flags = events as u32 & 0x7fff_ffff;
        if extra & BladeSound::Draw as u32 != 0 {
            flags &= !0x800; // Use the owner's draw instead of generic switch foley.
        }
        if extra & BLADE_COUNTER != 0 {
            flags &= !(Cue::Parry as u32 | Cue::Counter as u32);
        }
        for group in &mut self.0 {
            if extra & group.cue as u32 != 0 {
                play(group.samples[group.next].clone());
                group.next = (group.next + 1) % group.samples.len();
            }
        }
        flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fourteen_takes_decode_and_rotate_without_losing_other_events() {
        let mut bank = BladeBank::decode().unwrap();
        assert_eq!(bank.0.iter().map(|g| g.samples.len()).sum::<usize>(), 14);
        let all = bank
            .0
            .iter()
            .fold(BLADE_COUNTER, |flags, g| flags | g.cue as u32);
        assert_eq!(all as f32 as u32, all);
        let other = 0x4000_0100;
        let flags = other | 0x800 | Cue::Parry as u32 | Cue::Counter as u32;
        let mut played = 0;
        assert_eq!(bank.emit(u64::from(flags), |_| played += 1), flags);
        assert_eq!(played, 0);
        for i in 1..=6 {
            assert_eq!(
                bank.emit((u64::from(all) << 24) | u64::from(flags), |_| played += 1),
                other
            );
            assert_eq!(played, i * 8);
            for group in &bank.0 {
                assert_eq!(group.next, i % group.samples.len());
            }
        }
    }
}
