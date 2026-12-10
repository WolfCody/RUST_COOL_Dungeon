//! Port of `levels/Patch.java`: seeded cellular-automata terrain patches.

use std::convert::Infallible;

use crate::rng::RandomStack;

/// The two random draws patch generation needs.
pub trait PatchRandom {
    type Error;
    /// A float in `[0, 1)`.
    fn float(&mut self) -> Result<f32, Self::Error>;
    /// An integer in `[min, max)`.
    fn int_between(&mut self, min: i32, max: i32) -> Result<i32, Self::Error>;
}

impl PatchRandom for RandomStack {
    type Error = Infallible;

    fn float(&mut self) -> Result<f32, Infallible> {
        Ok(RandomStack::float(self, true))
    }

    fn int_between(&mut self, min: i32, max: i32) -> Result<i32, Infallible> {
        Ok(RandomStack::int_between(self, min, max, true))
    }
}

/// Generate a row-major `w * h` patch mask.
///
/// Consumes the active generator in exactly the same order as the Java code.
/// As in Java, `force_fill_rate` assumes an achievable `fill` in `[0, 1]`.
pub fn generate<R: PatchRandom>(
    w: usize,
    h: usize,
    mut fill: f32,
    clustering: u32,
    force_fill_rate: bool,
    random: &mut R,
) -> Result<Vec<bool>, R::Error> {
    let length = w * h;
    let mut cur = vec![false; length];
    let mut off = vec![false; length];
    // Java Math.round: floor(x + 0.5).
    let mut fill_diff = -((length as f32 * fill + 0.5).floor() as i64);

    if force_fill_rate && clustering > 0 {
        fill += (0.5 - fill) * 0.5;
    }

    for cell in &mut off {
        *cell = random.float()? < fill;
        fill_diff += i64::from(*cell);
    }

    for _ in 0..clustering {
        for y in 0..h {
            for x in 0..w {
                let mut count = 0;
                let mut neighbours = 0;
                for ny in y.saturating_sub(1)..(y + 2).min(h) {
                    for nx in x.saturating_sub(1)..(x + 2).min(w) {
                        count += u32::from(off[nx + ny * w]);
                        neighbours += 1;
                    }
                }
                let pos = x + y * w;
                cur[pos] = 2 * count >= neighbours;
                if cur[pos] != off[pos] {
                    fill_diff += if cur[pos] { 1 } else { -1 };
                }
            }
        }
        std::mem::swap(&mut cur, &mut off);
    }

    if force_fill_rate && w.min(h) > 2 {
        let growing = fill_diff < 0;
        while fill_diff != 0 {
            let mut tries = 0;
            let cell = loop {
                let x = random.int_between(1, w as i32 - 1)? as usize;
                let y = random.int_between(1, h as i32 - 1)? as usize;
                tries += 1;
                let cell = x + y * w;
                if off[cell] == growing || tries * 10 >= length {
                    break cell;
                }
            };
            // The chosen cell is never on the border, so all 3x3 cells exist.
            for row in [cell - w, cell, cell + w] {
                for value in &mut off[row - 1..=row + 1] {
                    if fill_diff != 0 && *value != growing {
                        *value = growing;
                        fill_diff += if growing { 1 } else { -1 };
                    }
                }
            }
        }
    }

    Ok(off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_fill_rate_reaches_requested_cell_count() {
        let out = generate(16, 16, 0.5, 4, true, &mut RandomStack::new(7))
            .unwrap_or_else(|never| match never {});
        assert_eq!(out.iter().filter(|&&c| c).count(), 128);
    }
}
