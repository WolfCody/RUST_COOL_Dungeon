//! DZW_SWORD recordings, decoded once. Every action advances its own take.
use dungeon_audio::live::{BladeSound, Cue, BLADE_COUNTER};
use kira::sound::static_sound::StaticSoundData;
use std::io::Cursor;

struct Takes {
    cue: BladeSound,
    samples: Vec<StaticSoundData>,
    next: usize,
    field: [StaticSoundData; 7],
    alternate: bool,
}

pub(super) struct BladeBank(Vec<Takes>, [StaticSoundData; 2]);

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
                let field=std::array::from_fn(|i|crate::signature::bake(&samples[0],BladeSound::$cue,i));
                groups.push(Takes { cue: BladeSound::$cue, samples, next: 0,field, alternate:false });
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
        Ok(Self(
            groups,
            std::array::from_fn(|i| crate::signature::bells(i == 1)),
        ))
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
        let profile = (extra >> dungeon_audio::live::BLADE_PROFILE_SHIFT) & 7;
        let boss = (extra >> dungeon_audio::live::BOSS_CUE_SHIFT) & 15;
        if matches!(boss, 9 | 10) {
            play(self.1[(boss - 9) as usize].clone());
        }
        for group in &mut self.0 {
            let local = extra & group.cue as u32 != 0;
            if local && profile != 0 {
                let rate = if group.alternate { 1.023 } else { 0.984 };
                group.alternate = !group.alternate;
                play(group.field[profile as usize - 1].playback_rate(rate));
            }
            if (local && profile == 0) || boss == (group.cue as u32).trailing_zeros() - 6 {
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
    fn distinct_voices_and_boss_can_share_a_frame() {
        use dungeon_audio::live::{boss_event, BLADE_PROFILE_SHIFT};
        let mut bank = BladeBank::decode().unwrap();
        for group in &bank.0 {
            for (i, take) in group.field.iter().enumerate() {
                let peak = take
                    .frames
                    .iter()
                    .map(|f| f.left.abs().max(f.right.abs()))
                    .fold(0f32, f32::max);
                assert!((0.09..0.96).contains(&peak));
                assert!(
                    take.frames[0].left == 0. && take.frames.last().unwrap().right.abs() < 0.01
                );
                for other in &group.field[..i] {
                    assert_ne!(take.frames[230].left, other.frames[230].left);
                }
            }
        }
        for third in [false, true] {
            let packet = dungeon_audio::live::bell_event(BladeSound::Raise as u32, third);
            let mut beats = Vec::new();
            bank.emit(u64::from(packet) << 24, |v| beats.push(v.num_frames()));
            assert_eq!(beats.len(), 2);
            assert_eq!(beats[0], if third { 68400 } else { 55200 });
            assert!(bank.1[usize::from(third)]
                .frames
                .iter()
                .all(|f| f.left.abs() < 1. && f.right.abs() < 1.));
        }
        for profile in 1..=7 {
            let flags = boss_event(
                (profile << BLADE_PROFILE_SHIFT) | BladeSound::Sweep as u32,
                BladeSound::Sweep as u32,
            );
            assert_eq!(flags as f32 as u32, flags);
            let mut rates = Vec::new();
            bank.emit(u64::from(flags) << 24, |v| rates.push(v.sample_rate));
            assert_eq!(rates, [24000, 48000]);
        }
    }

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
