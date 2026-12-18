// SPDX-License-Identifier: GPL-3.0-or-later

//! One real sound source on the tavern’s west facade. No global or game-RNG state.

use crate::surface_town::{
    HEIGHT, LARGE_COURT_HEIGHT, LEGACY_HEIGHT, LEGACY_INN_HEIGHT, PREVIOUS_HEIGHT,
    SMALL_COURT_HEIGHT, WIDTH,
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
}

impl Speaker {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        if width != WIDTH
            || !matches!(
                height,
                LEGACY_HEIGHT
                    | SMALL_COURT_HEIGHT
                    | LARGE_COURT_HEIGHT
                    | LEGACY_INN_HEIGHT
                    | PREVIOUS_HEIGHT
                    | HEIGHT
            )
        {
            return None;
        }
        // The original tavern's west wall is unchanged by every town layout
        // extension. Keep the prop and target outside the public doorway.
        Some(Self {
            cell: 15 + 14 * WIDTH,
        })
    }

    pub fn wall(self) -> usize {
        self.cell + 1
    }

    /// West face of the tavern wall. The settlement spawn is on this side.
    pub fn mount_point(self) -> [f32; 2] {
        [
            (self.wall() % WIDTH) as f32,
            (self.wall() / WIDTH) as f32 + 0.5,
        ]
    }

    pub fn center(self) -> [f32; 2] {
        let [x, y] = self.mount_point();
        [x - 0.18, y]
    }

    pub fn reachable(self, selected: usize, hero: usize) -> bool {
        if selected != self.cell && selected != self.wall() {
            return false;
        }
        let x = hero % WIDTH;
        let speaker_x = self.cell % WIDTH;
        let dy = (hero / WIDTH).abs_diff(self.cell / WIDTH);
        // Front and neighboring tiles only; no operating it through the bar wall.
        x <= speaker_x && speaker_x - x <= 1 && dy <= 1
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
        // The source is mounted outside the western wall. Keep the same
        // outdoor curve, but soften level and stereo separation in the bar.
        // Both tavern footprints share this rectangle (the old south row
        // was a wall). Blend over the threshold so the doorway never pops.
        let inset = (x - 17.0).min(22.0 - x).min(y - 12.0).min(17.0 - y);
        let blend = (inset / 0.4).clamp(0.0, 1.0);
        let wall = blend * blend * (3.0 - 2.0 * blend);
        (
            gain * (1.0 - 0.45 * wall),
            pan.clamp(-0.85, 0.85) * (1.0 - 0.4 * wall),
        )
    }
}

/// Device mix policy shared by both town scenes. Preserve the outdoor range,
/// independent car budget and doorway attenuation supplied by `Speaker`.
#[derive(Clone, Copy, Default)]
pub struct DeviceMix {
    pub gain: f32,
    pub pan: f32,
    pub audible: bool,
}

impl DeviceMix {
    pub fn step(self, spatial: (f32, f32), volume: i32, driving: bool, elapsed: f32) -> Self {
        let master = volume.clamp(0, 10) as f32 * 0.1;
        let target = spatial.0 * master * master * if driving { 0.22 } else { 0.52 };
        if !self.audible && target < 0.007 {
            return Self::default();
        }
        let dt = if elapsed.is_finite() {
            elapsed.clamp(0.0, 0.1)
        } else {
            0.0
        };
        let weight = -(-dt / 0.070).exp_m1();
        let gain = self.gain + (target - self.gain) * weight;
        let pan = self.pan + (spatial.1 - self.pan) * weight;
        if target <= 0.002 && gain <= 0.002 {
            Self::default()
        } else {
            Self {
                gain,
                pan,
                audible: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_town::{new_town, TownTiles, GATE, GROCERY_DOOR};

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
    fn speaker_faces_spawn_from_the_tavern_without_changing_the_saved_map() {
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
        let tavern_door = 19 + 11 * WIDTH;
        let spawn = GATE - WIDTH;
        for size in [
            HEIGHT,
            LEGACY_INN_HEIGHT,
            LARGE_COURT_HEIGHT,
            SMALL_COURT_HEIGHT,
            LEGACY_HEIGHT,
        ] {
            let speaker = Speaker::new(WIDTH, size).unwrap();
            let saved_map = &map[..size * WIDTH];
            assert_eq!(speaker.cell, 15 + 14 * WIDTH);
            assert_eq!(saved_map[speaker.cell], tiles.ground);
            assert_eq!(saved_map[speaker.wall()], tiles.wall);
            assert_eq!(saved_map[tavern_door], tiles.door);
            assert_eq!(speaker.mount_point(), [16.0, 14.5]);
            assert!(!speaker.reachable(tavern_door, speaker.cell));
            assert!(!speaker.reachable(GROCERY_DOOR, speaker.cell));
            assert!(speaker.reachable(speaker.wall(), speaker.cell));
            assert!(speaker.reachable(speaker.cell, speaker.cell - 1));
            assert!(speaker.reachable(speaker.cell, speaker.cell + WIDTH - 1));
            assert!(!speaker.reachable(speaker.cell, speaker.cell - 2));
            assert!(!speaker.reachable(speaker.cell, speaker.wall() + 1));
            assert!(!speaker.reachable(speaker.cell - 1, speaker.cell));

            let [sx, sy] = [(spawn % WIDTH) as f32 + 0.5, (spawn / WIDTH) as f32 + 0.5];
            let [x, y] = speaker.center();
            assert!(sx < x && speaker.mix(sx, sy, 0.0).0 > 0.0);
            // The spawn can see the speaker's face with no wall, water or
            // furniture obstructing the sightline. No saved map edits needed.
            for i in 0..=32 {
                let t = i as f32 / 32.0;
                let ux = (sx + (x - sx) * t) as usize;
                let uy = (sy + (y - sy) * t) as usize;
                assert!([tiles.ground, tiles.paving].contains(&saved_map[uy * WIDTH + ux]));
            }
        }
        assert!(Speaker::new(23, HEIGHT).is_none());
        assert!(Speaker::new(WIDTH, 18).is_none());
    }

    #[test]
    fn tavern_is_quieter_with_a_continuous_threshold_on_saved_layouts() {
        for height in [
            HEIGHT,
            LEGACY_INN_HEIGHT,
            LARGE_COURT_HEIGHT,
            SMALL_COURT_HEIGHT,
            LEGACY_HEIGHT,
        ] {
            let sp = Speaker::new(WIDTH, height).unwrap();
            let [sx, sy] = sp.center();
            let (outside, _) = sp.mix(sx - 2.5, sy, 0.0);
            let (inside, pan) = sp.mix(sx + 2.5, sy, 0.0);
            assert!((inside / outside - 0.55).abs() < 1e-5);
            assert!(pan.abs() < 0.52);
            assert!((sp.mix(19.5, 12.001, 0.0).0 - sp.mix(19.5, 11.999, 0.0).0).abs() < 0.002);
            assert_eq!(sp.mix(sx - 16.0, sy, 0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn device_mix_preserves_headroom_and_hysteresis() {
        let dt = 1.0 / 60.0;
        let mut mix = DeviceMix::default().step((0.001, 0.7), 10, true, dt);
        assert!(!mix.audible);
        for _ in 0..70 {
            mix = mix.step((1.0, 0.85), 10, true, dt);
        }
        assert!(mix.audible && (0.21..=0.22).contains(&mix.gain));
        let old_pan = mix.pan;
        mix = mix.step((1.0, -0.85), 10, true, dt);
        assert!(mix.pan > 0.0 && mix.pan < old_pan);
        for _ in 0..70 {
            mix = mix.step((0.020, 0.0), 10, true, dt);
        }
        assert!(mix.audible && mix.gain < 0.007);
        for _ in 0..25 {
            mix = mix.step((0.0, 0.0), 10, true, dt);
        }
        assert!(!mix.audible && mix.gain == 0.0);
        assert!(!mix.step((0.020, 0.0), 10, true, dt).audible);
        for _ in 0..70 {
            mix = mix.step((1.0, 0.0), 5, false, dt);
        }
        assert!((mix.gain - 0.52 * 0.25).abs() < 0.001);
        assert_eq!(mix.step((1.0, 0.0), 5, false, f32::NAN).gain, mix.gain);
    }

    #[test]
    fn gain_falls_to_silence_and_pan_reacts_to_turning() {
        let sp = Speaker::new(WIDTH, HEIGHT).unwrap();
        let [x, y] = sp.center();
        assert_eq!(sp.mix(x, y, 0.), (1., 0.));
        let (close, left) = sp.mix(x + 3., y - 4.0, 0.);
        let (far, right) = sp.mix(x + 8., y - 4.0, core::f32::consts::PI);
        assert!(1.0 > close && close > far && far > 0.);
        assert!(left < -0.5 && right > 0.7);
        assert_eq!(sp.mix(x, y + 17., 0.), (0., 0.));
        assert_eq!(sp.mix(f32::NAN, y, 0.), (0., 0.));
    }
}
