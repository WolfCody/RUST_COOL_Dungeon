//! Short original feedback cues for opt-in FPS interactions. One mixer
//! event can carry several edges and a one-based Surface shelf ID.
use std::f32::consts::TAU;

/// Bit six of the extra audio word distinguishes Jack's shot, pump and
/// insert events from the legacy recordings. Java packs this at bit 30.
pub const JACK_AUDIO: u32 = 1 << 6;

/// Top bit in the second exact f32 word, outside the boss and blade lanes.
pub const WF516_RELOAD: u32 = 1 << 23;

/// Independent bits in the second, exactly representable f32 event word.
/// The JNI audio adapter joins both words only after conversion to integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BladeSound {
    Draw = 1 << 7,
    Raise = 1 << 8,
    Sweep = 1 << 9,
    Heavy = 1 << 10,
    Fast = 1 << 11,
    Clang = 1 << 12,
    Hit = 1 << 13,
    Slam = 1 << 14,
}

/// Suppress only the procedural guard/counter cues for the animated sword.
pub const BLADE_COUNTER: u32 = 1 << 15;
// Bits 16..18 carry the player profile, 19..22 a separate boss cue.
// The full packet stays exactly representable in the existing f32 slot.
pub const BLADE_PROFILE_SHIFT: u32 = 16;
pub const BOSS_CUE_SHIFT: u32 = 19;
pub const BOSS_MASK: u32 = 15 << BOSS_CUE_SHIFT;
pub const STONE_STEP: u32 = 12;
pub const WOLF_GROWL: u32 = 13;
pub const WOLF_BREATH: u32 = 14;
pub const RUNE_DRONE: u32 = 15;

pub fn court_event(flags: u32, code: u32) -> u32 {
    (flags & !BOSS_MASK) | ((code & 15) << BOSS_CUE_SHIFT)
}

pub const PLAYER_CUES: u32 = 0x7f80;

pub fn boss_event(flags: u32, cue: u32) -> u32 {
    if cue & PLAYER_CUES == 0 {
        return flags;
    }
    // Boss slots 2 and 7 are reserved for the katana. Local player bits
    // are independent and keep all eight original recordings.
    let code = match cue.trailing_zeros() - 6 {
        2 => 1, // raise -> draw
        7 => 6, // impact -> clang
        other => other,
    };
    (flags & !(15 << BOSS_CUE_SHIFT)) | (code << BOSS_CUE_SHIFT)
}

/// Two and three strokes share the boss lane with the eight sword cues.
pub fn bell_event(flags: u32, third: bool) -> u32 {
    (flags & !(15 << BOSS_CUE_SHIFT)) | ((9 + u32::from(third)) << BOSS_CUE_SHIFT)
}

/// Boss-only clips in the four-bit lane alongside bells and court sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum KatanaCue {
    Draw = 11,
    Sweep = 2,
    Clang = 7,
}

impl KatanaCue {
    pub fn event(self, flags: u32) -> u32 {
        (flags & !(15 << BOSS_CUE_SHIFT)) | ((self as u32) << BOSS_CUE_SHIFT)
    }
}

pub const SAMPLE_RATE: u32 = 24_000;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum Cue {
    Parry = 1 << 20,
    Counter = 1 << 21,
    ShelfHit = 4096,
    ShelfBreak = 8192,
    LiftArrive = 16384,
}

impl Cue {
    pub const ALL: [Self; 5] = [
        Self::Parry,
        Self::Counter,
        Self::ShelfHit,
        Self::ShelfBreak,
        Self::LiftArrive,
    ];

    pub fn triggered(self, flags: u32) -> bool {
        // If two interactions share a catch-up frame, keep the bigger impact.
        flags & self as u32 != 0
            && !(self == Self::ShelfHit && flags & Self::ShelfBreak as u32 != 0)
    }

    /// Kira uses -Z for the town's +Y. The ID follows GROCERY_SHELVES in
    /// row-major order. The shelf stays audible after its collision is gone.
    pub fn position(self, flags: u32, hands: [f32; 3], listener: [f32; 3]) -> [f32; 3] {
        match self {
            Self::ShelfHit | Self::ShelfBreak => {
                let id = (flags >> 15) & 15;
                if !(1..=8).contains(&id) {
                    return hands;
                }
                let x = if id % 2 == 1 { 11.5 } else { 13.5 };
                let row = [71.5, 72.5, 74.5, 75.5][(id as usize - 1) / 2];
                [x, if self == Self::ShelfHit { 1.4 } else { 0.65 }, -row]
            }
            Self::LiftArrive => [listener[0], 0.4, listener[2]],
            _ => hands,
        }
    }

    /// Render once on first use. Each resonant mode is an exponentially
    /// damped oscillator with independent onset, frequency and decay.
    pub fn samples(self) -> Vec<f32> {
        let mut data = vec![
            0.;
            match self {
                Self::Parry => 270,
                Self::Counter => 170,
                Self::ShelfHit => 240,
                Self::ShelfBreak => 470,
                Self::LiftArrive => 510,
            } * (SAMPLE_RATE / 1000) as usize
        ];
        let mut ring = |offset_ms: usize, hz: f32, decay_ms: f32, gain: f32| {
            let offset = offset_ms * (SAMPLE_RATE / 1000) as usize;
            let step = TAU * hz / SAMPLE_RATE as f32;
            let decay = (-1000. / (SAMPLE_RATE as f32 * decay_ms)).exp();
            let coeff = 2. * step.cos() * decay;
            let (mut a, mut b) = (0., step.sin() * gain);
            for out in &mut data[offset..] {
                *out += a;
                (a, b) = (b, coeff * b - decay * decay * a);
            }
        };
        match self {
            Self::Parry => {
                ring(0, 901., 42., 0.39);
                ring(0, 1967., 32., 0.28);
                ring(1, 3280., 10., 0.19);
                ring(6, 1361., 24., 0.14);
            }
            Self::Counter => {
                ring(0, 162., 28., 0.48);
                ring(0, 302., 14., 0.30);
                ring(0, 977., 6., 0.23);
                ring(6, 113., 23., 0.24);
            }
            Self::ShelfHit | Self::ShelfBreak => {
                ring(0, 253., 21., 0.38);
                ring(0, 711., 13., 0.27);
                ring(2, 1491., 9., 0.19);
                ring(47, 426., 18., 0.21);
                ring(88, 950., 18., 0.16);
                if self == Self::ShelfBreak {
                    ring(7, 122., 36., 0.36);
                    for (offset, hz, gain) in [
                        (28, 355., 0.28),
                        (69, 846., 0.24),
                        (143, 240., 0.27),
                        (194, 582., 0.22),
                        (237, 1098., 0.15),
                        (308, 378., 0.11),
                        (344, 862., 0.08),
                    ] {
                        ring(offset, hz, 18., gain);
                        ring(offset, hz * 2.19, 11., gain * 0.62);
                    }
                }
            }
            Self::LiftArrive => {
                ring(0, 97., 34., 0.34);
                ring(2, 224., 25., 0.20);
                ring(36, 784., 73., 0.29);
                ring(36, 1591., 43., 0.10);
                ring(176, 523.25, 61., 0.22);
            }
        }
        for (i, v) in data.iter_mut().rev().take(96).enumerate() {
            *v *= i as f32 / 96.;
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_ignore_legacy_events_and_metadata() {
        for cue in Cue::ALL {
            assert!(!cue.triggered(4095 | (31 << 15)));
            assert!(cue.triggered(cue as u32));
        }
        assert!(!Cue::ShelfHit.triggered(4096 | 8192));
        assert!(Cue::ShelfBreak.triggered(4096 | 8192));
    }

    #[test]
    fn positions_survive_other_event_bits() {
        for (i, row) in [71.5, 72.5, 74.5, 75.5].into_iter().enumerate() {
            for (side, x) in [11.5, 13.5].into_iter().enumerate() {
                let flags = 8192 | (1 << 19) | (((i * 2 + side + 1) as u32) << 15);
                assert_eq!(
                    Cue::ShelfBreak.position(flags, [0.; 3], [0.; 3]),
                    [x, 0.65, -row]
                );
            }
        }
        assert_eq!(Cue::ShelfHit.position(u32::MAX, [1.; 3], [0.; 3]), [1.; 3]);
    }

    #[test]
    fn cues_are_short_repeatable_and_do_not_clip() {
        for cue in Cue::ALL {
            let wave = cue.samples();
            assert_eq!(wave, cue.samples());
            assert!(wave.len() < SAMPLE_RATE as usize);
            assert_eq!(wave.first(), Some(&0.));
            assert_eq!(wave.last(), Some(&0.));
            assert!(wave.iter().all(|x| x.abs() < 1.));
            assert!(wave.iter().any(|x| x.abs() > 0.2));
        }
    }
}
