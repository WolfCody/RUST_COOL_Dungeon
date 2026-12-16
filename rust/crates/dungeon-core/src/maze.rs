// SPDX-License-Identifier: GPL-3.0-or-later
// Port of Maze.java (Oleg Dolya, 2012-2015, Evan Debenham, 2014-2026).
//! Wall growth in x-major order, including every rejected random draw.

use crate::{grid::Grid, rng::JavaRandom};

#[derive(Default)]
pub struct Maze {
    columns: Vec<u8>,
    height: usize,
}

impl Maze {
    pub fn reset(&mut self, grid: Grid) -> Option<()> {
        i32::try_from(grid.area()).ok()?;
        self.height = grid.height();
        self.columns.clear();
        self.columns.try_reserve(grid.area()).ok()?;
        self.columns.resize(grid.area(), 0);
        Some(())
    }

    pub fn column_mut(&mut self, x: usize) -> Option<&mut [u8]> {
        let start = x.checked_mul(self.height)?;
        self.columns.get_mut(start..start.checked_add(self.height)?)
    }

    pub fn room(&mut self, doors: &[i32]) -> Option<()> {
        let h = self.height;
        if h == 0 || doors.len() % 2 != 0 {
            return None;
        }
        let w = self.columns.len() / h;
        for (x, col) in self.columns.chunks_exact_mut(h).enumerate() {
            if x == 0 || x == w - 1 {
                col.fill(1);
            } else {
                col[0] = 1;
                col[h - 1] = 1;
            }
        }
        for door in doors.chunks_exact(2) {
            *self
                .column_mut(door[0] as usize)?
                .get_mut(door[1] as usize)? = 0;
        }
        Some(())
    }

    /// Source terrain is row-major, with its own stride and origin.
    pub fn terrain(
        &mut self,
        map: &[i32],
        left: usize,
        top: usize,
        stride: usize,
        wall: i32,
    ) -> Option<()> {
        let h = self.height;
        if h == 0 || left.checked_add(self.columns.len() / h)? > stride {
            return None;
        }
        for (x, col) in self.columns.chunks_exact_mut(h).enumerate() {
            for (y, tile) in col.iter_mut().enumerate() {
                let index = top
                    .checked_add(y)?
                    .checked_mul(stride)?
                    .checked_add(left + x)?;
                *tile = u8::from(*map.get(index)? == wall);
            }
        }
        Some(())
    }

    pub fn grow(&mut self, rng: &mut JavaRandom, diagonals: bool) {
        // The old empty-grid overload waited forever for a wall. No seed
        // means there is no wall to extend and no random draw to consume.
        if !self.columns.contains(&1) {
            return;
        }
        let h = self.height;
        let w = self.columns.len() / h;
        let mut fails = 0;
        while fails < 2500 {
            let mut pos = loop {
                let x = rng.next_i32_bound(w as i32) as usize;
                let y = rng.next_i32_bound(h as i32) as usize;
                let i = x * h + y;
                if self.columns[i] != 0 {
                    break i;
                }
            };
            let step = [(-1, 4), (h as isize, 3), (1, 2), (-(h as isize), 1)]
                .into_iter()
                .find(|&(step, bound)| {
                    (bound == 1 || rng.next_i32_bound(bound) == 0)
                        && self.clear(pos, step, diagonals)
                });
            let Some((step, _)) = step else {
                fails += 1;
                continue;
            };
            fails = 0;
            let mut moves = 0;
            loop {
                pos = pos.wrapping_add_signed(step);
                self.columns[pos] = 1;
                moves += 1;
                // Even nextInt(1) consumes a draw. Check the roll before geometry.
                if rng.next_i32_bound(moves) != 0 || !self.clear(pos, step, diagonals) {
                    break;
                }
            }
        }
    }

    fn clear(&self, mut pos: usize, step: isize, diagonals: bool) -> bool {
        let h = self.height;
        let side = if step.unsigned_abs() == 1 { h } else { 1 };
        for distance in 1..=2 {
            pos = pos.wrapping_add_signed(step);
            // Crossing a column boundary always lands on its first or last row.
            if pos < h
                || pos >= self.columns.len() - h
                || pos % h == 0
                || pos % h == h - 1
                || self.columns[pos] != 0
            {
                return false;
            }
            if (distance == 1 || !diagonals)
                && (self.columns[pos - side] != 0 || self.columns[pos + side] != 0)
            {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::scramble_seed;

    #[test]
    fn original_java_masks_and_following_generator_values() {
        // Captured before enabling JNI, with openings at (0,3) and (7,7).
        let fixtures = [
            (
                0,
                false,
                [2047, 1097, 1805, 1080, 1921, 1341, 1029, 1919],
                656815115,
                -7140692694079946746_i64,
            ),
            (
                0,
                true,
                [2047, 1193, 1837, 1258, 1883, 1445, 1061, 1919],
                -1265567554,
                2649242382553421516,
            ),
            (
                712,
                false,
                [2047, 1105, 1885, 1088, 1823, 1097, 1345, 1919],
                998931844,
                3838942876515814468,
            ),
            (
                i64::MIN,
                true,
                [2047, 1057, 1965, 1108, 2013, 1107, 1429, 1919],
                -2033849935,
                -6063115254895346351,
            ),
            (
                i64::MAX,
                false,
                [2047, 1057, 1981, 1060, 1925, 1045, 1361, 1919],
                -2043737823,
                2162530801319844349,
            ),
        ];
        let mut maze = Maze::default();
        for (seed, diag, expected, int, long) in fixtures {
            let mut random = JavaRandom::new(scramble_seed(seed));
            maze.reset(Grid::new(11, 8).unwrap()).unwrap();
            maze.room(&[0, 3, 7, 7]).unwrap();
            maze.grow(&mut random, diag);
            let mut rows = [0_i32; 8];
            for x in 0..11 {
                for (y, &cell) in maze.column_mut(x).unwrap().iter().enumerate() {
                    rows[y] |= i32::from(cell) << x;
                }
            }
            assert_eq!(rows, expected);
            assert_eq!(random.next_i32(), int);
            assert_eq!(random.next_i64(), long);
        }
    }

    #[test]
    fn empty_inputs_do_not_spin_or_advance_the_stream() {
        let mut m = Maze::default();
        let mut r = JavaRandom::new(1);
        m.reset(Grid::new(6, 9).unwrap()).unwrap();
        m.grow(&mut r, false);
        assert_eq!(r, JavaRandom::new(1));
        assert!(m.room(&[6, 0]).is_none());
        assert!(m.room(&[1]).is_none());
        assert!(m.terrain(&[0; 8], 0, 0, 6, 1).is_none());
    }

    #[test]
    fn terrain_crop_is_transposed_and_preserves_existing_walls() {
        let mut m = Maze::default();
        m.reset(Grid::new(4, 3).unwrap()).unwrap();
        let mut map = [0; 48];
        map[3 * 8 + 5] = 7;
        m.terrain(&map, 2, 1, 8, 7).unwrap();
        assert_eq!(m.column_mut(3).unwrap(), [0, 0, 1]);
        m.grow(&mut JavaRandom::new(2), true);
        assert_eq!(m.column_mut(3).unwrap()[2], 1);
    }
}
