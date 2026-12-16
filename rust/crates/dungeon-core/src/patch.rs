//! Port of `levels/Patch.java`: seeded cellular-automata terrain patches.

use std::convert::Infallible;

use crate::rng::{JavaRandom, RandomStack};

/// The two random draws patch generation needs.
pub trait PatchRandom {
    type Error;
    /// A float in `[0, 1)`.
    fn float(&mut self) -> Result<f32, Self::Error>;
    /// An integer in `[min, max)`.
    fn int_between(&mut self, min: i32, max: i32) -> Result<i32, Self::Error>;
}

impl PatchRandom for JavaRandom {
    type Error = Infallible;

    fn float(&mut self) -> Result<f32, Infallible> {
        Ok(self.next_f32())
    }

    fn int_between(&mut self, min: i32, max: i32) -> Result<i32, Infallible> {
        Ok(min.wrapping_add(self.next_i32_bound(max.wrapping_sub(min))))
    }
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
    fill: f32,
    clustering: u32,
    force_fill_rate: bool,
    random: &mut R,
) -> Result<Vec<bool>, R::Error> {
    let mut buffers = PatchBuffers::default();
    let cells = buffers.generate(w, h, fill, clustering, force_fill_rate, random)?;
    Ok(cells.iter().map(|&v| v != 0).collect())
}

/// Two alternating byte masks. Both buffers survive retries and the result
/// can be copied straight into a JNI boolean array.
#[derive(Default)]
pub struct PatchBuffers {
    off: Vec<u8>,
    cur: Vec<u8>,
}

impl PatchBuffers {
    /// Last generated mask, including any in-place doorway or edge edits.
    pub fn mask(&self) -> &[u8] {
        &self.off
    }

    /// Reserve both masks before advancing the caller's stream.
    pub fn reserve(&mut self, length: usize) -> Result<(), std::collections::TryReserveError> {
        for buffer in [&mut self.off, &mut self.cur] {
            buffer.try_reserve(length.saturating_sub(buffer.len()))?;
        }
        Ok(())
    }

    pub fn generate<R: PatchRandom>(
        &mut self,
        w: usize,
        h: usize,
        mut fill: f32,
        clustering: u32,
        force_fill_rate: bool,
        random: &mut R,
    ) -> Result<&mut [u8], R::Error> {
        let length = w * h;
        self.off.resize(length, 0);
        self.cur.resize(length, 0);
        if length == 0 {
            return Ok(&mut self.off);
        }
        let Self { cur, off } = self;
        // Preserve the original rounding and random draws. A retry below
        // zero or a large f32 rounded past the end cannot request more
        // cells than exist, otherwise the correction loop never terminates.
        let target = (length as f32 * fill + 0.5).floor() as i64;
        let mut fill_diff = -target.clamp(0, length as i64);

        if force_fill_rate && clustering > 0 {
            fill += (0.5 - fill) * 0.5;
        }

        for cell in off.iter_mut() {
            *cell = u8::from(random.float()? < fill);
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
                    cur[pos] = u8::from(2 * count >= neighbours);
                    if cur[pos] != off[pos] {
                        fill_diff += if cur[pos] != 0 { 1 } else { -1 };
                    }
                }
            }
            std::mem::swap(cur, off);
        }

        if force_fill_rate && w.min(h) > 2 {
            let growing = u8::from(fill_diff < 0);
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
                            fill_diff += if growing != 0 { 1 } else { -1 };
                        }
                    }
                }
            }
        }

        Ok(off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_batch_jni_masks_and_tail_draws_survive_buffer_reuse() {
        let fixtures = [
            (0, -217285330, -1247588596887106137),
            (i64::MIN, -1127832402, 1009261178716427782),
            (i64::MAX, -1367708550, 282609875294476519),
            (-4706633455421192354, 1414014970, -5901554259302495644),
            (-716563824868943716, -873698130, -4757612980035248000),
        ];
        let mut buffers = PatchBuffers::default();
        buffers.reserve(1024).unwrap();
        let caps = [buffers.cur.capacity(), buffers.off.capacity()];
        for (seed, hash, tail) in fixtures {
            let mut rng = JavaRandom::new(crate::rng::scramble_seed(seed));
            let cells = buffers.generate(11, 7, 0.32, 3, true, &mut rng).unwrap();
            let actual = cells.iter().fold(1i32, |hash, &v| {
                hash.wrapping_mul(31)
                    .wrapping_add(if v != 0 { 1231 } else { 1237 })
            });
            assert_eq!(actual, hash);
            assert_eq!(rng.next_i64(), tail);
            assert_eq!([buffers.cur.capacity(), buffers.off.capacity()], caps);
        }
    }

    #[test]
    fn empty_masks_consume_nothing_and_retry_targets_are_reachable() {
        let mut buffers = PatchBuffers::default();
        let mut rng = JavaRandom::new(-5);
        assert!(buffers
            .generate(0, 5, 0.2, 3, true, &mut rng)
            .unwrap()
            .is_empty());
        assert_eq!(rng, JavaRandom::new(-5));
        for (fill, cell) in [(-0.1, 0), (1.2, 1)] {
            assert_eq!(
                buffers.generate(7, 6, fill, 4, true, &mut rng).unwrap(),
                [cell; 42]
            );
        }
    }

    #[test]
    fn forced_fill_rate_reaches_requested_cell_count() {
        let out = generate(16, 16, 0.5, 4, true, &mut RandomStack::new(7))
            .unwrap_or_else(|never| match never {});
        assert_eq!(out.iter().filter(|&&c| c).count(), 128);
    }
}
