//! Deterministic scroll ignition and ash simulation in normalized paper space.
//! No GPU, JNI, wall clock, allocation or gameplay damage belongs here.

use dungeon_core::fracture_motion::FreeFragment;

pub const PAPER_WIDTH: usize = 15;
pub const PAPER_HEIGHT: usize = 14;
pub const PAPER_CELLS: usize = PAPER_WIDTH * PAPER_HEIGHT;
pub const MAX_ASH: usize = 24;
const IGNITE: f64 = 0.10;
const CAST: f64 = 0.45;
const BURN_END: f64 = 0.85;
const BURN_START: f64 = 0.55;
const END: f64 = 1.30;

// Extracted from sprites/items.png (blob f30c6d13d718758cbdb9b09b8099eccf997a5434), ordinary
// and exotic scroll rows, in ItemSpriteSheet label order. Bits mark rune ink.
// The mask stays aligned to the sprite even when identities are randomized.
const ATLAS_RUNE_MASKS: [[u16; PAPER_HEIGHT]; 24] = [
    [0, 0, 0, 0, 288, 288, 160, 64, 64, 64, 0, 0, 0, 0],
    [0, 0, 0, 0, 288, 96, 672, 768, 576, 64, 0, 0, 0, 0],
    [0, 0, 0, 0, 192, 320, 64, 128, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 0, 496, 272, 528, 544, 992, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 272, 160, 192, 448, 992, 864, 0, 0, 0, 0],
    [0, 0, 0, 0, 160, 288, 160, 320, 832, 576, 0, 0, 0, 0],
    [0, 0, 0, 0, 64, 64, 64, 128, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 0, 336, 224, 64, 128, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 0, 80, 96, 64, 896, 896, 128, 0, 0, 0, 0],
    [0, 0, 0, 0, 416, 96, 800, 448, 64, 64, 0, 0, 0, 0],
    [0, 0, 0, 0, 160, 272, 160, 192, 992, 864, 0, 0, 0, 0],
    [0, 0, 0, 0, 224, 336, 64, 128, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 288, 288, 416, 224, 96, 64, 64, 0, 0, 0, 0],
    [0, 0, 0, 256, 288, 864, 672, 864, 576, 64, 0, 0, 0, 0],
    [0, 0, 0, 64, 192, 320, 192, 192, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 0, 496, 272, 816, 544, 992, 0, 0, 0, 0, 0],
    [0, 0, 0, 272, 272, 160, 192, 192, 320, 544, 0, 0, 0, 0],
    [0, 0, 0, 96, 160, 288, 224, 480, 576, 576, 0, 0, 0, 0],
    [0, 0, 0, 64, 64, 64, 192, 192, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 336, 336, 224, 192, 192, 128, 128, 0, 0, 0, 0],
    [0, 0, 0, 64, 80, 96, 192, 448, 640, 128, 0, 0, 0, 0],
    [0, 0, 0, 32, 416, 96, 864, 224, 64, 64, 0, 0, 0, 0],
    [0, 0, 0, 64, 160, 272, 416, 192, 320, 544, 0, 0, 0, 0],
    [0, 0, 0, 64, 224, 336, 192, 192, 128, 128, 0, 0, 0, 0],
];

// Rune distances depend only on the atlas, not the cast seed or frame.
// Compute once at compile time: 24 * 210 bytes, shared by paper and ash.
static BURN_DISTANCES: [[u8; PAPER_CELLS]; 24] = build_burn_distances();

const fn build_burn_distances() -> [[u8; PAPER_CELLS]; 24] {
    let mut fields = [[u8::MAX; PAPER_CELLS]; 24];
    let mut appearance = 0;
    while appearance < fields.len() {
        let mut index = 0;
        while index < PAPER_CELLS {
            if ATLAS_RUNE_MASKS[appearance][index / PAPER_WIDTH] & (1 << (index % PAPER_WIDTH)) != 0
            {
                fields[appearance][index] = 0;
            }
            if index % PAPER_WIDTH > 0 {
                let left = fields[appearance][index - 1].saturating_add(1);
                if left < fields[appearance][index] {
                    fields[appearance][index] = left;
                }
            }
            if index >= PAPER_WIDTH {
                let up = fields[appearance][index - PAPER_WIDTH].saturating_add(1);
                if up < fields[appearance][index] {
                    fields[appearance][index] = up;
                }
            }
            index += 1;
        }
        while index > 0 {
            index -= 1;
            if index % PAPER_WIDTH + 1 < PAPER_WIDTH {
                let right = fields[appearance][index + 1].saturating_add(1);
                if right < fields[appearance][index] {
                    fields[appearance][index] = right;
                }
            }
            if index + PAPER_WIDTH < PAPER_CELLS {
                let down = fields[appearance][index + PAPER_WIDTH].saturating_add(1);
                if down < fields[appearance][index] {
                    fields[appearance][index] = down;
                }
            }
        }
        appearance += 1;
    }
    fields
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuneTint {
    Ember,
    Violet,
    Azure,
    Gold,
    Emerald,
}

impl RuneTint {
    pub const fn rgb(self) -> [f32; 3] {
        match self {
            Self::Ember => [1.0, 0.35, 0.08],
            Self::Violet => [0.68, 0.25, 1.0],
            Self::Azure => [0.20, 0.65, 1.0],
            Self::Gold => [1.0, 0.75, 0.18],
            Self::Emerald => [0.18, 1.0, 0.52],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunePhase {
    Unfold,
    Ignite,
    Burn,
    Ash,
    Finished,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RuneCell {
    pub paper_alpha: f32,
    pub rune_glow: f32,
    pub edge_heat: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AshParticle {
    pub position: [f32; 3],
    pub alpha: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuneFx {
    seed: u64,
    tint: RuneTint,
    elapsed: f64,
    appearance: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRuneDelta;

impl RuneFx {
    pub const fn new(seed: u64, tint: RuneTint) -> Self {
        Self {
            seed,
            tint,
            elapsed: 0.0,
            appearance: (seed % 12) as u8,
        }
    }

    /// Actual appearance, never secret identity: 0–11 ordinary, 12–23 exotic.
    pub const fn with_appearance(mut self, label: u8) -> Self {
        self.appearance = label % 24;
        self
    }

    pub const fn appearance(self) -> u8 {
        self.appearance
    }

    pub const fn tint(self) -> RuneTint {
        self.tint
    }

    pub fn phase(self) -> RunePhase {
        if self.elapsed < IGNITE {
            RunePhase::Unfold
        } else if self.elapsed < CAST {
            RunePhase::Ignite
        } else if self.elapsed < BURN_END {
            RunePhase::Burn
        } else if self.elapsed < END {
            RunePhase::Ash
        } else {
            RunePhase::Finished
        }
    }

    /// True once, on the transition through the authoritative cast marker.
    /// The caller may resolve a reserved spell here; rendering never casts.
    pub fn advance(&mut self, delta_seconds: f32) -> Result<bool, InvalidRuneDelta> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(InvalidRuneDelta);
        }
        let previous = self.elapsed;
        self.elapsed = (previous + f64::from(delta_seconds)).min(END);
        Ok(previous < CAST && self.elapsed >= CAST)
    }

    pub fn unfold(self) -> f32 {
        (self.elapsed / IGNITE).clamp(0.0, 1.0) as f32
    }

    /// The support paw returns during the first 200 ms of the ash phase.
    pub fn hand_reach(self) -> f32 {
        let release = ((self.elapsed - BURN_END) / 0.20).clamp(0.0, 1.0) as f32;
        self.unfold() * (1.0 - release)
    }

    fn glyph(self, x: usize, y: usize) -> bool {
        ATLAS_RUNE_MASKS[self.appearance as usize][y] & (1 << x) != 0
    }

    /// A bounded paper-grid snapshot. Burn fronts begin at rune strokes and
    /// spread outward with seeded variation; alpha never increases during burn.
    pub fn paper(self, out: &mut [RuneCell; PAPER_CELLS]) {
        if self.elapsed >= BURN_END {
            out.fill(RuneCell::default());
            return;
        }
        let ignition = ((self.elapsed - IGNITE) / (CAST - IGNITE)).clamp(0.0, 1.0) as f32;
        let burn = ((self.elapsed - BURN_START) / (BURN_END - BURN_START)).clamp(0.0, 1.0) as f32;
        let distances = &BURN_DISTANCES[self.appearance as usize];
        for (index, cell) in out.iter_mut().enumerate() {
            let x = index % PAPER_WIDTH;
            let jitter = unit(self.seed ^ index as u64);
            let threshold = self.burn_threshold(index, distances[index]);
            let alpha = 1.0 - ((burn - threshold) / 0.12).clamp(0.0, 1.0);
            // Finish the scan before combustion so even the last stroke glows.
            let scan = 0.72 * (x as f32 + jitter) / PAPER_WIDTH as f32;
            let glow = if self.glyph(x, index / PAPER_WIDTH) {
                ((ignition - scan) * 5.0).clamp(0.0, 1.0) * alpha
            } else {
                0.0
            };
            let heat = if burn > 0.0 && burn < 1.0 {
                (1.0 - ((burn - threshold) / 0.15).abs()).max(0.0) * alpha
            } else {
                0.0
            };
            *cell = RuneCell {
                paper_alpha: alpha,
                rune_glow: glow,
                edge_heat: heat,
            };
        }
    }

    fn burn_threshold(self, index: usize, distance: u8) -> f32 {
        let jitter = unit(self.seed ^ index as u64);
        0.04 + 0.70 * (f32::from(distance) / 5.0).min(1.0) + 0.12 * jitter
    }

    /// Analytic ash trajectories are independent of render frequency. Slots
    /// are stable for a seed; zero alpha denotes inactive or expired particles.
    pub fn ash(self, out: &mut [AshParticle; MAX_ASH]) {
        if self.elapsed < BURN_START || self.elapsed >= END {
            out.fill(AshParticle::default());
            return;
        }
        let distances = &BURN_DISTANCES[self.appearance as usize];
        for (index, particle) in out.iter_mut().enumerate() {
            let seed = mix(self.seed ^ (index as u64).wrapping_mul(0x9e3779b97f4a7c15));
            // Unique samples in the opaque interior of every ordinary sprite.
            // 17 is coprime to 56, so all 24 samples use different cells.
            let sample = (index * 17 + (self.seed % 56) as usize) % 56;
            let col = 4 + sample % 7;
            let row = 3 + sample / 7;
            let cell = row * PAPER_WIDTH + col;
            let threshold = self.burn_threshold(cell, distances[cell]);
            // Mesh removes a cell at alpha < 0.5. Emit at that same front.
            let birth = BURN_START + f64::from(threshold + 0.06) * (BURN_END - BURN_START);
            let age = (self.elapsed - birth) as f32;
            let lifetime = (END - birth) as f32;
            if age < 0.0 || age >= lifetime {
                *particle = AshParticle::default();
                continue;
            }
            let x = (col as f32 + 0.5) / PAPER_WIDTH as f32 - 0.5;
            let y = 0.5 - (row as f32 + 0.5) / PAPER_HEIGHT as f32;
            let vx = (unit(seed ^ 3) - 0.5) * 0.8;
            let vy = 0.2 + unit(seed ^ 4) * 0.5;
            let flight = FreeFragment {
                origin: [x, y, 0.0],
                velocity: [vx, vy, 0.2],
                acceleration: [0.0, -0.7, 0.0],
            };
            *particle = AshParticle {
                position: flight.position(age),
                alpha: (1.0 - age / lifetime).clamp(0.0, 1.0),
                size: 0.008 + 0.014 * unit(seed ^ 5),
            };
        }
    }
}

fn mix(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

fn unit(seed: u64) -> f32 {
    (mix(seed) >> 40) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_marker_fires_once_even_across_large_steps() {
        let mut fx = RuneFx::new(7, RuneTint::Violet);
        assert_eq!(fx.phase(), RunePhase::Unfold);
        assert!(!fx.advance(0.25).unwrap());
        assert_eq!(fx.phase(), RunePhase::Ignite);
        assert!(fx.advance(0.25).unwrap());
        assert_eq!(fx.phase(), RunePhase::Burn);
        assert!(!fx.advance(10.0).unwrap());
        assert_eq!(fx.phase(), RunePhase::Finished);
        assert!(!fx.advance(1.0).unwrap());
    }

    #[test]
    fn cast_marker_occurs_at_tick_54_on_the_120_hz_clock() {
        let mut fx = RuneFx::new(7, RuneTint::Gold);
        for _ in 0..53 {
            assert!(!fx.advance(1.0 / 120.0).unwrap());
        }
        assert_eq!(fx.phase(), RunePhase::Ignite);
        assert!(fx.advance(1.0 / 120.0).unwrap());
        assert_eq!(fx.phase(), RunePhase::Burn);
        assert!(!fx.advance(1.0 / 120.0).unwrap());
    }

    #[test]
    fn all_original_scrolls_have_distinct_nonempty_ink_masks() {
        for (index, mask) in ATLAS_RUNE_MASKS.iter().enumerate() {
            assert!(mask.iter().any(|row| *row != 0));
            assert!(mask.iter().all(|row| *row < (1 << PAPER_WIDTH)));
            assert!(!ATLAS_RUNE_MASKS[..index].contains(mask));
        }
    }

    #[test]
    fn cached_fields_match_nearest_ink_for_all_appearances() {
        for (appearance, distances) in BURN_DISTANCES.iter().enumerate() {
            let fx = RuneFx::new(0, RuneTint::Gold).with_appearance(appearance as u8);
            for (index, &distance) in distances.iter().enumerate() {
                let expected = (0..PAPER_CELLS)
                    .filter(|&ink| fx.glyph(ink % PAPER_WIDTH, ink / PAPER_WIDTH))
                    .map(|ink| {
                        (index % PAPER_WIDTH).abs_diff(ink % PAPER_WIDTH)
                            + (index / PAPER_WIDTH).abs_diff(ink / PAPER_WIDTH)
                    })
                    .min()
                    .unwrap();
                assert_eq!(usize::from(distance), expected);
            }
        }
    }

    #[test]
    fn inactive_phases_clear_reused_output_buffers() {
        let mut fx = RuneFx::new(0, RuneTint::Gold);
        let mut ash = [AshParticle {
            alpha: 1.0,
            ..AshParticle::default()
        }; MAX_ASH];
        fx.ash(&mut ash);
        assert_eq!(ash, [AshParticle::default(); MAX_ASH]);

        let mut paper = [RuneCell {
            paper_alpha: 1.0,
            ..RuneCell::default()
        }; PAPER_CELLS];
        fx.advance(0.9).unwrap();
        fx.paper(&mut paper);
        assert_eq!(paper, [RuneCell::default(); PAPER_CELLS]);

        fx.advance(1.0).unwrap();
        ash[0].alpha = 1.0;
        fx.ash(&mut ash);
        assert_eq!(ash, [AshParticle::default(); MAX_ASH]);
    }

    #[test]
    fn full_ignition_precedes_any_paper_loss() {
        let mut fx = RuneFx::new(8, RuneTint::Gold).with_appearance(11);
        assert_eq!(fx.appearance(), 11);
        let mut cells = [RuneCell::default(); PAPER_CELLS];
        fx.paper(&mut cells);
        assert!(cells.iter().all(|cell| cell.rune_glow == 0.0));
        assert!(fx.advance(0.5).unwrap());
        fx.paper(&mut cells);
        assert!(cells.iter().all(|cell| cell.paper_alpha == 1.0));
        assert!(!fx.advance(0.04).unwrap());
        fx.paper(&mut cells);
        assert!(cells.iter().all(|cell| cell.paper_alpha == 1.0));
        for (index, cell) in cells.iter().enumerate() {
            if fx.glyph(index % PAPER_WIDTH, index / PAPER_WIDTH) {
                assert_eq!(cell.rune_glow, 1.0);
            } else {
                assert_eq!(cell.rune_glow, 0.0);
            }
        }
    }

    #[test]
    fn paper_only_disappears_and_ash_expires() {
        let mut fx = RuneFx::new(99, RuneTint::Ember);
        let mut cells = [RuneCell::default(); PAPER_CELLS];
        let mut last = [1.0; PAPER_CELLS];
        let mut ash = [AshParticle::default(); MAX_ASH];
        for _ in 0..180 {
            fx.advance(1.0 / 120.0).unwrap();
            fx.paper(&mut cells);
            for (i, cell) in cells.iter().enumerate() {
                assert!((0.0..=1.0).contains(&cell.paper_alpha));
                assert!(cell.paper_alpha <= last[i]);
                last[i] = cell.paper_alpha;
            }
        }
        assert!(cells.iter().all(|cell| cell.paper_alpha == 0.0));
        fx.ash(&mut ash);
        assert!(ash.iter().all(|p| p.alpha == 0.0));
    }

    #[test]
    fn ash_cannot_spawn_before_its_paper_cell_is_burned() {
        let mut fx = RuneFx::new(19, RuneTint::Gold);
        let mut cells = [RuneCell::default(); PAPER_CELLS];
        let mut ash = [AshParticle::default(); MAX_ASH];
        for _ in 0..160 {
            fx.advance(1.0 / 120.0).unwrap();
            fx.paper(&mut cells);
            fx.ash(&mut ash);
            for (index, particle) in ash.iter().enumerate() {
                if particle.alpha > 0.0 {
                    let sample = (index * 17 + 19) % 56;
                    let cell = (3 + sample / 7) * PAPER_WIDTH + 4 + sample % 7;
                    assert!(cells[cell].paper_alpha <= 0.500_01);
                }
            }
        }
    }

    #[test]
    fn deterministic_snapshot_and_invalid_delta_are_safe() {
        let mut a = RuneFx::new(8, RuneTint::Azure);
        let mut b = a;
        a.advance(0.75).unwrap();
        for _ in 0..6 {
            b.advance(0.125).unwrap();
        }
        assert_eq!(a, b);
        let mut cells_a = [RuneCell::default(); PAPER_CELLS];
        let mut cells_b = cells_a;
        a.paper(&mut cells_a);
        b.paper(&mut cells_b);
        assert_eq!(cells_a, cells_b);
        assert!(cells_a.iter().any(|cell| cell.paper_alpha < 1.0));
        assert!(cells_a.iter().any(|cell| cell.paper_alpha > 0.0));
        let mut ash_a = [AshParticle::default(); MAX_ASH];
        let mut ash_b = ash_a;
        a.ash(&mut ash_a);
        b.ash(&mut ash_b);
        assert_eq!(ash_a, ash_b);
        assert!(ash_a.iter().any(|p| p.alpha > 0.0));
        let before = a;
        assert_eq!(a.advance(f32::NAN), Err(InvalidRuneDelta));
        assert_eq!(a, before);
    }
}
