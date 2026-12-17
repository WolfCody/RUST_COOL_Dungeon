// SPDX-License-Identifier: GPL-3.0-or-later
//! Ordered campaign trap placement. Object construction and RNG draws are
//! injected by the platform adapter, so Java callbacks keep their call order.
//! Rank selection and first-occurrence removal use an indexed live set, not
//! repeated boxing, copying, searching or shifting the remaining candidates.

#[derive(Default)]
struct Pool {
    cells: Vec<usize>,
    heads: Vec<usize>,
    next: Vec<usize>,
    tree: Vec<usize>,
    len: usize,
}

const NONE: usize = usize::MAX;

impl Pool {
    fn reset(&mut self, area: usize) {
        self.cells.clear();
        self.heads.resize(area, NONE);
        self.heads.fill(NONE);
        self.next.clear();
        self.tree.clear();
        self.len = 0;
    }
    fn finish(&mut self) {
        let n = self.cells.len();
        self.len = n;
        self.next.resize(n, NONE);
        for (i, &cell) in self.cells.iter().enumerate().rev() {
            self.next[i] = self.heads[cell];
            self.heads[cell] = i;
        }
        self.tree.resize(n + 1, 0);
        for (i, entry) in self.tree.iter_mut().enumerate().skip(1) {
            *entry = i & i.wrapping_neg();
        }
    }
    fn select(&self, mut rank: usize) -> Option<usize> {
        if rank >= self.len {
            return None;
        }
        let n = self.cells.len();
        let mut step = 1usize << (usize::BITS - n.leading_zeros() - 1);
        let mut at = 0;
        while step != 0 {
            let next = at + step;
            if next <= n && self.tree[next] <= rank {
                rank -= self.tree[next];
                at = next;
            }
            step >>= 1;
        }
        self.cells.get(at).copied()
    }
    fn remove_first(&mut self, cell: usize) {
        let Some(head) = self.heads.get_mut(cell) else {
            return;
        };
        if *head == NONE {
            return;
        }
        let mut i = *head + 1;
        *head = self.next[*head];
        self.len -= 1;
        while i < self.tree.len() {
            self.tree[i] -= 1;
            i += i & i.wrapping_neg();
        }
    }
}

/// The explicit list is already filtered by virtual room callbacks. Rectangles
/// are inclusive, x-major, and may overlap; repeated cells are intentional.
pub enum Candidates<'a> {
    All,
    Rectangles(&'a [i32]),
    Explicit(&'a [i32]),
}

pub struct Input<'a> {
    pub width: usize,
    pub height: usize,
    pub map: &'a [i32],
    pub flags: &'a [i32],
    pub circle: &'a [i32],
    pub empty: i32,
    pub passable_flag: i32,
    pub candidates: Candidates<'a>,
    pub requested: i32,
}

#[derive(Default)]
pub struct TrapPlacement {
    all: Pool,
    open: Pool,
    passable: Vec<u8>,
    circle: [i32; 4],
    base: i32,
    reveal_credit: f32,
}

impl TrapPlacement {
    /// Build all state before any Java writes or RNG draws. Invalid geometry
    /// declines so the original Java body can handle it without double effects.
    pub fn prepare(&mut self, input: Input<'_>) -> Option<()> {
        let area = input.width.checked_mul(input.height)?;
        if area == 0 || area != input.map.len() || input.circle.len() != 4 {
            return None;
        }
        self.circle.copy_from_slice(input.circle);
        self.passable.clear();
        self.passable.try_reserve(area).ok()?;
        for &tile in input.map {
            let flags = *input.flags.get(usize::try_from(tile).ok()?)?;
            self.passable
                .push(u8::from(flags & input.passable_flag != 0));
        }
        self.all.reset(area);
        self.open.reset(area);
        let mut append = |cell: usize, filter: bool| -> Option<()> {
            if cell >= area {
                return None;
            }
            if !filter || input.map[cell] == input.empty {
                self.all.cells.push(cell);
            }
            Some(())
        };
        match input.candidates {
            Candidates::All => {
                for cell in 0..area {
                    append(cell, true)?;
                }
            }
            Candidates::Rectangles(rects) => {
                if rects.len() % 4 != 0 {
                    return None;
                }
                for r in rects.chunks_exact(4) {
                    if r[0] > r[2] || r[1] > r[3] {
                        continue;
                    }
                    if r[0] < 0
                        || r[1] < 0
                        || r[2] as usize >= input.width
                        || r[3] as usize >= input.height
                    {
                        return None;
                    }
                    for x in r[0]..=r[2] {
                        for y in r[1]..=r[3] {
                            append(y as usize * input.width + x as usize, true)?;
                        }
                    }
                }
            }
            Candidates::Explicit(cells) => {
                for &cell in cells {
                    append(cell.try_into().ok()?, false)?;
                }
            }
        }
        for &cell in &self.all.cells {
            let pass = |offset: i32| -> Option<bool> {
                Some(
                    *self
                        .passable
                        .get(cell.checked_add_signed(offset as isize)?)?
                        != 0,
                )
            };
            if (pass(self.circle[0])? || pass(self.circle[2])?)
                && (pass(self.circle[1])? || pass(self.circle[3])?)
            {
                self.open.cells.push(cell);
            }
        }
        if self.all.cells.len() > i32::MAX as usize {
            return None;
        }
        self.base = input
            .requested
            .min(i32::try_from(self.all.cells.len() / 5).ok()?);
        self.reveal_credit = 0.0;
        self.all.finish();
        self.open.finish();
        Some(())
    }
    pub fn passable(&self) -> &[u8] {
        &self.passable
    }
    pub fn base(&self) -> i32 {
        self.base
    }
    pub fn count(&self, extra: bool) -> i32 {
        if extra {
            self.base.wrapping_mul(5)
        } else {
            self.base
        }
    }
    pub fn lengths(&self) -> (usize, usize) {
        (self.all.len, self.open.len)
    }
    pub fn take(&mut self, prefer_open: bool, rank: usize) -> Option<usize> {
        let pool = if prefer_open && self.open.len != 0 {
            &self.open
        } else {
            &self.all
        };
        let cell = pool.select(rank)?;
        // ArrayList.remove(Integer) removes the FIRST occurrence even if a
        // different occurrence was chosen by rank.
        self.all.remove_first(cell);
        self.open.remove_first(cell);
        for offset in self.circle {
            if let Some(neighbor) = cell.checked_add_signed(offset as isize) {
                self.open.remove_first(neighbor);
            }
        }
        Some(cell)
    }
    pub fn reveal(&mut self, iteration: i32, chance: f32) -> bool {
        self.reveal_credit += chance;
        let visible = iteration >= self.base || self.reveal_credit >= 1.0;
        if visible {
            self.reveal_credit -= 1.0;
        }
        visible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_pool_matches_first_occurrence_removal_and_rank() {
        let mut pool = Pool::default();
        pool.reset(13);
        pool.cells.extend([2, 7, 2, 2, 0, 7, 8, 1, 0]);
        pool.finish();
        let mut expected = pool.cells.clone();
        for cell in [2, 7, 0, 9, 2, 8, 7, 0, 1, 2] {
            assert_eq!(pool.len, expected.len());
            for (rank, &value) in expected.iter().enumerate() {
                assert_eq!(pool.select(rank), Some(value));
            }
            assert_eq!(pool.select(expected.len()), None);
            pool.remove_first(cell);
            if let Some(i) = expected.iter().position(|&v| v == cell) {
                expected.remove(i);
            }
        }
        assert_eq!(pool.len, 0);
    }

    #[test]
    fn duplicate_rectangles_and_open_exclusion_match_java() {
        let mut p = TrapPlacement::default();
        let mut map = [0; 49];
        for y in 1..6 {
            for x in 1..6 {
                map[x + y * 7] = 1;
            }
        }
        p.prepare(Input {
            width: 7,
            height: 7,
            map: &map,
            flags: &[0, 1],
            circle: &[-7, 1, 7, -1],
            empty: 1,
            passable_flag: 1,
            candidates: Candidates::Rectangles(&[1, 1, 5, 5, 2, 2, 4, 4]),
            requested: 99,
        })
        .unwrap();
        assert_eq!(p.base(), 6);
        assert_eq!(p.count(true), 30);
        let mut all = p.all.cells.clone();
        let mut open = p.open.cells.clone();
        for i in 0..30 {
            let prefer = i % 2 == 0;
            let list = if prefer && !open.is_empty() {
                &open
            } else {
                &all
            };
            let rank = (i * 17 + 5) as usize % list.len();
            let cell = list[rank];
            assert_eq!(p.take(prefer, rank), Some(cell));
            let remove = |v: &mut Vec<usize>, c| {
                if let Some(i) = v.iter().position(|&x| x == c) {
                    v.remove(i);
                }
            };
            remove(&mut all, cell);
            remove(&mut open, cell);
            for off in [-7, 1, 7, -1] {
                if let Some(c) = cell.checked_add_signed(off) {
                    remove(&mut open, c);
                }
            }
            assert_eq!(p.lengths(), (all.len(), open.len()));
            assert_eq!(p.reveal(i, 0.0), i >= 6);
        }
    }
}
