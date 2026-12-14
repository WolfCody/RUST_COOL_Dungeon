// SPDX-License-Identifier: GPL-3.0-or-later

//! One real sound source at the grocer's facade. No global or game-RNG state.

use crate::surface_town::{
    HEIGHT, LARGE_COURT_HEIGHT, LEGACY_HEIGHT, LEGACY_INN_HEIGHT, SMALL_COURT_HEIGHT, WIDTH,
};

pub const TRACK_COUNT: u8 = 3;
const OFF: u8 = 4;

#[derive(Clone, Copy, Default)]
pub struct Playlist(u8);

impl Playlist {
    /// Zero is the original town track, playing, for older saves.
    pub fn from_saved(value: i32) -> Self {
        if matches!(value, 0..=2 | 4..=6) {
            Self(value as u8)
        } else {
            Self::default()
        }
    }

    pub fn saved(self) -> i32 {
        self.0.into()
    }

    pub fn playing(self) -> bool {
        self.0 & OFF == 0
    }

    pub fn track(self) -> usize {
        usize::from(self.0 & !OFF)
    }

    pub fn toggle(&mut self) {
        self.0 ^= OFF;
    }

    pub fn advance(&mut self) {
        let track = ((self.track() + 1) % usize::from(TRACK_COUNT)) as u8;
        self.0 = (self.0 & OFF) | track;
    }
}

#[derive(Clone, Copy)]
pub struct Speaker {
    pub cell: usize,
    /// North (-1) or south (+1) from the building.
    pub outward: i32,
}

impl Speaker {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        if width != WIDTH {
            return None;
        }
        match height {
            HEIGHT => Some(Self {
                cell: 14 + 67 * WIDTH,
                outward: -1,
            }),
            LEGACY_HEIGHT | SMALL_COURT_HEIGHT | LARGE_COURT_HEIGHT | LEGACY_INN_HEIGHT => {
                Some(Self {
                    cell: 7 + 8 * WIDTH,
                    outward: 1,
                })
            }
            _ => None,
        }
    }

    pub fn wall(self) -> usize {
        (self.cell as i32 - self.outward * WIDTH as i32) as usize
    }

    pub fn center(self) -> [f32; 2] {
        [
            (self.cell % WIDTH) as f32 + 0.5,
            (self.cell / WIDTH) as f32 + if self.outward < 0 { 0.84 } else { 0.16 },
        ]
    }

    pub fn reachable(self, selected: usize, hero: usize) -> bool {
        if selected != self.cell && selected != self.wall() {
            return false;
        }
        let dx = (hero % WIDTH).abs_diff(self.cell % WIDTH);
        let dy = (hero / WIDTH).abs_diff(self.cell / WIDTH);
        let approach = hero / WIDTH;
        dx <= 1
            && dy <= 1
            && if self.outward < 0 {
                approach <= self.cell / WIDTH
            } else {
                approach >= self.cell / WIDTH
            }
    }

    /// Camera yaw is radians from +Y. With no rotation (2D), screen-right is +X.
    pub fn mix(self, x: f32, y: f32, yaw: f32) -> (f32, f32) {
        if !x.is_finite() || !y.is_finite() || !yaw.is_finite() {
            return (0.0, 0.0);
        }
        let [sx, sy] = self.center();
        let dx = sx - x;
        let dy = sy - y;
        let d2 = dx * dx + dy * dy;
        if d2 >= 16.0 * 16.0 {
            return (0.0, 0.0);
        }
        let distance = d2.sqrt();
        let gain = (1.0 - (distance - 1.5).max(0.0) / 14.5).powi(2);
        let (sin, cos) = yaw.sin_cos();
        let pan = 0.85 * (dx * cos - dy * sin) / distance.max(1.5);
        (gain, pan.clamp(-0.85, 0.85))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_town::{new_town, TownTiles};

    #[test]
    fn saved_power_and_playlist_wrap_without_randomness() {
        for value in [-1, 3, 7, 8, i32::MAX] {
            assert_eq!(Playlist::from_saved(value).saved(), 0);
        }
        let mut playlist = Playlist::default();
        for track in [0, 1, 2, 0] {
            assert_eq!(playlist.track(), track);
            playlist.toggle();
            assert!(!Playlist::from_saved(playlist.saved()).playing());
            playlist.toggle();
            assert!(playlist.playing());
            playlist.advance();
        }
    }

    #[test]
    fn speaker_has_a_real_store_wall_and_does_not_block_the_doorway() {
        let tiles = TownTiles {
            wall: 4,
            ground: 1,
            grass: 2,
            paving: 20,
            indoors: 14,
            door: 5,
            statue: 25,
            shelf: 27,
            barricade: 13,
            water: 3,
            exit: 8,
        };
        let map = new_town(tiles);
        for size in [HEIGHT, LEGACY_HEIGHT, LARGE_COURT_HEIGHT] {
            let speaker = Speaker::new(WIDTH, size).unwrap();
            assert_eq!(map[speaker.cell], tiles.paving);
            assert_eq!(map[speaker.wall()], tiles.wall);
            assert!(speaker.reachable(speaker.wall(), speaker.cell));
            assert!(speaker.reachable(speaker.cell, speaker.cell - 1));
            assert!(!speaker.reachable(speaker.cell, speaker.cell - 2));
            assert!(!speaker.reachable(speaker.cell - 1, speaker.cell));
        }
        assert!(Speaker::new(23, HEIGHT).is_none());
    }

    #[test]
    fn gain_falls_to_silence_and_pan_reacts_to_turning() {
        let sp = Speaker::new(WIDTH, HEIGHT).unwrap();
        let [x, y] = sp.center();
        assert_eq!(sp.mix(x, y, 0.), (1., 0.));
        let (close, left) = sp.mix(x + 3., y, 0.);
        let (far, right) = sp.mix(x + 8., y, core::f32::consts::PI);
        assert!(1.0 > close && close > far && far > 0.);
        assert!(left < -0.8 && right > 0.8);
        assert_eq!(sp.mix(x, y + 17., 0.), (0., 0.));
        assert_eq!(sp.mix(f32::NAN, y, 0.), (0., 0.));
    }
}
