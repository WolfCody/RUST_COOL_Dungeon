//! Deterministic scroll ignition and ash simulation in normalized paper space.
//! No GPU, JNI, wall clock, allocation or gameplay damage belongs here.

pub const PAPER_WIDTH: usize = 15;
pub const PAPER_HEIGHT: usize = 9;
pub const PAPER_CELLS: usize = PAPER_WIDTH * PAPER_HEIGHT;
pub const MAX_ASH: usize = 24;
const IGNITE: f64 = 0.10;
const CAST: f64 = 0.25;
const BURN_END: f64 = 0.45;
const END: f64 = 1.10;

// Original abstract glyphs. Three are selected per scroll by its seed.
const GLYPHS: [[u8; 7]; 6] = [
    [4, 10, 17, 31, 17, 10, 4],
    [17, 10, 4, 14, 4, 10, 17],
    [4, 4, 14, 21, 14, 4, 4],
    [31, 4, 4, 14, 4, 4, 31],
    [17, 25, 21, 19, 21, 25, 17],
    [14, 17, 4, 10, 4, 17, 14],
];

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRuneDelta;

impl RuneFx {
    pub const fn new(seed: u64, tint: RuneTint) -> Self {
        Self {
            seed,
            tint,
            elapsed: 0.0,
        }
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
        if y == 0 || y >= PAPER_HEIGHT - 1 {
            return false;
        }
        let glyph_index = (mix(self.seed ^ (x / 5) as u64) % GLYPHS.len() as u64) as usize;
        GLYPHS[glyph_index][y - 1] & (1 << (4 - x % 5)) != 0
    }

    /// A bounded paper-grid snapshot. Burn fronts begin at rune strokes and
    /// spread outward with seeded variation; alpha never increases during burn.
    pub fn paper(self, out: &mut [RuneCell; PAPER_CELLS]) {
        let ignition = ((self.elapsed - IGNITE) / (CAST - IGNITE)).clamp(0.0, 1.0) as f32;
        let burn = ((self.elapsed - CAST) / (BURN_END - CAST)).clamp(0.0, 1.0) as f32;
        let mut glyphs = [false; PAPER_CELLS];
        for (index, glyph) in glyphs.iter_mut().enumerate() {
            *glyph = self.glyph(index % PAPER_WIDTH, index / PAPER_WIDTH);
        }
        // Two-pass Manhattan distance transform: O(paper cells), not a
        // nearest-glyph search per pixel. The grid fits in the stack.
        let mut distances = [u8::MAX; PAPER_CELLS];
        for (index, glyph) in glyphs.iter().enumerate() {
            if *glyph {
                distances[index] = 0;
            }
            if index % PAPER_WIDTH > 0 {
                distances[index] = distances[index].min(distances[index - 1].saturating_add(1));
            }
            if index >= PAPER_WIDTH {
                distances[index] =
                    distances[index].min(distances[index - PAPER_WIDTH].saturating_add(1));
            }
        }
        for index in (0..PAPER_CELLS).rev() {
            if index % PAPER_WIDTH + 1 < PAPER_WIDTH {
                distances[index] = distances[index].min(distances[index + 1].saturating_add(1));
            }
            if index + PAPER_WIDTH < PAPER_CELLS {
                distances[index] =
                    distances[index].min(distances[index + PAPER_WIDTH].saturating_add(1));
            }
        }
        for (index, cell) in out.iter_mut().enumerate() {
            let x = index % PAPER_WIDTH;
            let distance = f32::from(distances[index]);
            let jitter = unit(self.seed ^ index as u64);
            let threshold = 0.04 + 0.70 * (distance / 5.0).min(1.0) + 0.12 * jitter;
            let alpha = 1.0 - ((burn - threshold) / 0.12).clamp(0.0, 1.0);
            let scan = (x as f32 + jitter) / PAPER_WIDTH as f32;
            let glow = if glyphs[index] {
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

    /// Analytic ash trajectories are independent of render frequency. Slots
    /// are stable for a seed; zero alpha denotes inactive or expired particles.
    pub fn ash(self, out: &mut [AshParticle; MAX_ASH]) {
        for (index, particle) in out.iter_mut().enumerate() {
            let seed = mix(self.seed ^ (index as u64).wrapping_mul(0x9e3779b97f4a7c15));
            let birth = CAST + f64::from(unit(seed)) * (BURN_END - CAST);
            let age = (self.elapsed - birth) as f32;
            let lifetime = (END - birth) as f32;
            if age < 0.0 || age >= lifetime {
                *particle = AshParticle::default();
                continue;
            }
            let x = unit(seed ^ 1) - 0.5;
            let y = unit(seed ^ 2) - 0.5;
            let vx = (unit(seed ^ 3) - 0.5) * 0.8;
            let vy = 0.2 + unit(seed ^ 4) * 0.5;
            *particle = AshParticle {
                position: [x + vx * age, y + vy * age - 0.35 * age * age, age * 0.2],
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
        assert!(!fx.advance(0.125).unwrap());
        assert_eq!(fx.phase(), RunePhase::Ignite);
        assert!(fx.advance(0.125).unwrap());
        assert_eq!(fx.phase(), RunePhase::Burn);
        assert!(!fx.advance(10.0).unwrap());
        assert_eq!(fx.phase(), RunePhase::Finished);
        assert!(!fx.advance(1.0).unwrap());
    }

    #[test]
    fn paper_only_disappears_and_ash_expires() {
        let mut fx = RuneFx::new(99, RuneTint::Ember);
        let mut cells = [RuneCell::default(); PAPER_CELLS];
        let mut last = [1.0; PAPER_CELLS];
        let mut ash = [AshParticle::default(); MAX_ASH];
        for _ in 0..150 {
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
    fn deterministic_snapshot_and_invalid_delta_are_safe() {
        let mut a = RuneFx::new(8, RuneTint::Azure);
        let mut b = a;
        a.advance(0.375).unwrap();
        for _ in 0..3 {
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
