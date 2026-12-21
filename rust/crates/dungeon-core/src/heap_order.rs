// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign pickup presentation. A malformed mod heap may have a position
//! different from its map key. Distance uses the former, scan order the latter.
#[derive(Default)]
pub struct HeapOrder {
    keys: Vec<(bool, i64, i32, i32)>,
}

impl HeapOrder {
    /// Input triples: position, sparse map key, exposed quest petal flag.
    /// Replace the prefix with row indices for the nearest drawable heaps.
    pub fn select(
        &mut self,
        width: i32,
        origin: i32,
        limit: usize,
        rows: &mut [i32],
    ) -> Option<usize> {
        if width <= 0 || rows.len() % 3 != 0 {
            return None;
        }
        self.keys.clear();
        let (x, y) = (origin % width, origin / width);
        for (index, row) in rows.chunks_exact(3).enumerate() {
            let dx = i64::from((row[0] % width).wrapping_sub(x));
            let dy = i64::from((row[0] / width).wrapping_sub(y));
            self.keys.push((
                row[2] == 0,
                (dx * dx).wrapping_add(dy * dy),
                row[1],
                i32::try_from(index).ok()?,
            ));
        }
        if self.keys.len() > limit {
            self.keys.select_nth_unstable(limit);
            self.keys.truncate(limit);
        }
        self.keys.sort_unstable();
        for (out, key) in rows.iter_mut().zip(&self.keys) {
            *out = key.3;
        }
        Some(self.keys.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn petal_precedes_nearby_loot_and_cell_breaks_ties() {
        let mut batch = HeapOrder::default();
        let mut rows = [11, 15, 0, 9, 7, 0, 54, 54, 1, 10, 10, 0];
        assert_eq!(batch.select(8, 10, 3, &mut rows), Some(3));
        assert_eq!(&rows[..3], &[2, 3, 1]);
        assert_eq!(batch.select(8, 10, 1, &mut []), Some(0));
        assert_eq!(batch.select(0, 0, 1, &mut rows), None);
        assert_eq!(batch.select(8, 0, 1, &mut rows[..2]), None);
    }
}
