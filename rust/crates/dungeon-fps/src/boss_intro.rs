//! A one-shot HUD cue for the original, main-route arenas only.
pub const DURATION_NS: i64 = 600_000_000;
pub const FLOATS: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BossIntro {
    #[default]
    Unobserved,
    Armed,
    Visible {
        started: i64,
    },
    Spent,
}

impl BossIntro {
    pub fn supported(depth: i32, branch: i32, boss: i32) -> bool {
        branch == 0
            && matches!(
                (depth, boss),
                (5, 1) | (10, 2) | (15, 3) | (20, 4) | (25, 5)
            )
    }

    /// A button outside the visible interval cannot consume a future cue.
    pub fn dismiss(&mut self) {
        if matches!(self, Self::Visible { .. }) {
            *self = Self::Spent;
        }
    }

    /// -1: exhausted (or ineligible), 0: waiting, 1: visible.
    pub fn sample(&mut self, engaged: bool, now_ns: i64) -> i32 {
        match *self {
            Self::Unobserved => {
                *self = if engaged { Self::Spent } else { Self::Armed };
                if engaged {
                    -1
                } else {
                    0
                }
            }
            Self::Armed if engaged => {
                *self = Self::Visible { started: now_ns };
                1
            }
            Self::Armed => 0,
            Self::Visible { started }
                if (0..DURATION_NS).contains(&now_ns.wrapping_sub(started)) =>
            {
                1
            }
            Self::Visible { .. } => {
                *self = Self::Spent;
                -1
            }
            Self::Spent => -1,
        }
    }
}

// Normalized x/y/w/h in HUD coordinates (y down): panel, red accent,
// divider, wrapped title and silhouette. No full-screen mask or alpha sweep.
pub const LAYOUT: [f32; FLOATS] = [
    0.168, 0.381, 0.664, 0.238, // panel
    0.168, 0.381, 0.006, 0.238, // accent
    0.322, 0.404, 0.002, 0.192, // divider
    0.344, 0.400, 0.465, 0.200, // title
    0.180, 0.396, 0.131, 0.208, // silhouette
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_locked_snapshot_does_not_replay() {
        let mut restored = BossIntro::default();
        assert_eq!(restored.sample(true, 0), -1);
        assert_eq!(restored.sample(false, 300_000_000), -1);
        assert_eq!(restored.sample(true, 310_000_000), -1);
    }

    #[test]
    fn ordinary_arena_edge_gets_one_exact_wall_clock_pulse() {
        let mut fresh = BossIntro::default();
        assert_eq!(fresh.sample(false, 100), 0);
        let start = i64::MAX - 5;
        assert_eq!(fresh.sample(true, start), 1);
        assert_eq!(fresh.sample(false, start.wrapping_add(DURATION_NS - 1)), 1);
        assert_eq!(fresh.sample(true, start.wrapping_add(DURATION_NS)), -1);
        assert_eq!(fresh.sample(false, start.wrapping_add(DURATION_NS + 1)), -1);
        assert_eq!(fresh.sample(true, start.wrapping_add(DURATION_NS + 2)), -1);
    }

    #[test]
    fn button_spends_visible_cue_only() {
        let mut intro = BossIntro::default();
        intro.dismiss();
        assert_eq!(intro.sample(false, 0), 0);
        intro.dismiss();
        assert_eq!(intro.sample(true, 10), 1);
        intro.dismiss();
        assert_eq!(intro.sample(true, 11), -1);
        assert_eq!(intro.sample(false, DURATION_NS), -1);
        assert_eq!(intro.sample(true, DURATION_NS + 10), -1);
    }

    #[test]
    fn rejects_other_branches_depths_and_boss_kinds() {
        for depth in 0..40 {
            for id in -1..=8 {
                assert_eq!(
                    BossIntro::supported(depth, 0, id),
                    id > 0 && id <= 5 && depth == id * 5
                );
                assert!(!BossIntro::supported(depth, 1, id));
            }
        }
        for rect in LAYOUT.chunks_exact(4) {
            assert!(rect[0] >= 0. && rect[1] >= 0. && rect[2] > 0. && rect[3] > 0.);
            assert!(rect[0] + rect[2] < 1. && rect[1] + rect[3] < 1.);
        }
    }
}
