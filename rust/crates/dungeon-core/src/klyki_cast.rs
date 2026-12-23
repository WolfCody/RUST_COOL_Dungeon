// SPDX-License-Identifier: GPL-3.0-or-later
//! Fantasy combat timing shared by the Wolf's simulation and first-person rig.
//! Frames follow the existing 30 Hz animation clock, independent of FPS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastClip {
    pub key: usize,
    pub frames: f32,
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
    launch: 1.,
    apex: 5.,
    catch: 12.,
    reach: 3.0,
    travel: 1.28,
    damage: 25,
    arc: 0.46,
};
pub const FAR: CastClip = CastClip {
    key: 300,
    frames: 30.,
    launch: 2.,
    apex: 11.,
    catch: 27.,
    reach: 6.0,
    travel: 3.35,
    damage: 51,
    arc: 0.26,
};
pub const TWIN: CastClip = CastClip {
    key: 480,
    frames: 22.,
    launch: 2.,
    apex: 8.,
    catch: 19.,
    reach: 4.0,
    travel: 2.05,
    damage: 35,
    arc: 0.88,
};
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
