// SPDX-License-Identifier: GPL-3.0-or-later
//! Fantasy combat timing shared by the Wolf's simulation and first-person rig.
//! Frames follow the existing 30 Hz animation clock, independent of FPS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastClip {
    pub key: usize,
    pub frames: f32,
    /// Playback multiplier for the shared authored 30 Hz clock.
    pub rate: f64,
    pub launch: f32,
    pub apex: f32,
    pub catch: f32,
    pub reach: f32,
    pub travel: f32,
    pub damage: u16,
    pub arc: f32,
}
pub const QUICK: CastClip = CastClip {
    key: 460,
    frames: 14.,
    rate: 2.0,
    launch: 1.,
    apex: 5.,
    catch: 12.,
    reach: 3.8,
    // Extend the visible throw proportionally to the larger contact envelope.
    travel: 1.28 * ((3.8 - 0.9) / (3.0 - 0.9)),
    damage: 25,
    arc: 0.46,
};
pub const FAR: CastClip = CastClip {
    key: 300,
    frames: 30.,
    rate: 1.90,
    launch: 2.,
    apex: 11.,
    catch: 27.,
    reach: 7.5,
    travel: 3.35 * ((7.5 - 0.9) / (6.0 - 0.9)),
    damage: 51,
    arc: 0.26,
};
pub const TWIN: CastClip = CastClip {
    key: 480,
    frames: 22.,
    rate: 1.95,
    launch: 2.,
    apex: 8.,
    catch: 19.,
    reach: 5.0,
    travel: 2.05 * ((5.0 - 0.9) / (4.0 - 0.9)),
    damage: 35,
    arc: 0.88,
};
/// The owner-authored moon ritual keeps all 91 poses, played faster in-game.
pub const MOON_RATE: f64 = 1.55;
pub const GUARD_RECOVERY_RATE: f64 = 1.85;
pub const DEFLECT_RATE: f64 = 1.5;
pub const RIPOSTE_RATE: f64 = 1.65;

const _: () = assert!(QUICK.frames < FAR.frames && QUICK.reach < FAR.reach);
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl CastClip {
    pub fn clip(self) -> (usize, f64) {
        (self.key, self.frames as f64)
    }
    pub fn extension(self, frame: f32) -> f32 {
        smooth((frame - self.launch) / (self.apex - self.launch))
            * (1. - smooth((frame - self.apex) / (self.catch - self.apex)))
    }
    pub fn reach_at(self, frame: f32) -> f32 {
        // A close body may be caught early during the outgoing motion.
        0.9 + (self.reach - 0.9) * self.extension(frame)
    }
    pub fn outgoing(self, old: f64, now: f64) -> bool {
        now >= self.launch as f64 && old < self.apex as f64
    }
}
pub fn at_key(key: f32) -> Option<CastClip> {
    [QUICK, FAR, TWIN]
        .into_iter()
        .find(|clip| key >= clip.key as f32 && key <= clip.key as f32 + clip.frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accelerated_clips_keep_authored_keys_and_extended_envelopes() {
        for (clip, range, seconds, travel_per_cell) in [
            (QUICK, 3.8, 0.233333333, 1.28 / 2.1),
            (FAR, 7.5, 0.526315789, 3.35 / 5.1),
            (TWIN, 5., 0.376068376, 2.05 / 3.1),
        ] {
            assert_eq!(clip.reach, range);
            assert!((f64::from(clip.frames) / (30. * clip.rate) - seconds).abs() < 1e-6);
            assert!((clip.travel / (clip.reach - 0.9) - travel_per_cell).abs() < 1e-6);
        }
    }
    #[test]
    fn both_clips_release_peak_and_catch_without_overlap() {
        for c in [QUICK, FAR, TWIN] {
            assert_eq!(c.extension(0.), 0.);
            assert_eq!(c.extension(c.apex), 1.);
            assert_eq!(c.extension(c.catch), 0.);
            assert!((c.reach_at(c.apex) - c.reach).abs() < 1e-6);
            assert!(c.outgoing(c.launch as f64, c.apex as f64));
            assert!(!c.outgoing(c.apex as f64, (c.apex + 1.) as f64));
            assert_eq!(at_key(c.key as f32 + c.apex), Some(c));
        }

        assert!(at_key(360.).is_none());
    }
}
