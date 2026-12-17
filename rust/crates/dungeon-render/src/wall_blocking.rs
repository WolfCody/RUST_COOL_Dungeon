// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from WallBlockingTilemap.java (Oleg Dolya, Evan Debenham).
//! Mask unexplored overhangs and wall faces in the campaign tilemap.

const CLEARED: i32 = -2;
const NONE: i32 = -1;
const ALL: i32 = 2;
const BELOW: i32 = 3;
const SHELF: i32 = 27;

pub(crate) fn is_wall(tile: i32) -> bool {
    matches!(tile, -1 | 4 | 12 | 16 | 21 | 22 | SHELF)
}

pub struct Walls<'a> {
    pub width: usize,
    pub tiles: &'a [i32],
    pub visited: &'a [u8],
    pub mapped: &'a [u8],
    pub discoverable: &'a [u8],
    pub mining: bool,
    pub halls_boss: bool,
}

pub enum Update {
    Full,
    Cell(usize),
    // Legacy updateArea includes both endpoints and allows row wrapping.
    Area {
        x: usize,
        y: usize,
        dx: usize,
        dy: usize,
    },
}

impl Walls<'_> {
    fn wall(&self, i: usize) -> bool {
        is_wall(self.tiles[i])
    }
    fn known(&self, i: usize) -> bool {
        self.visited[i] != 0 || self.mapped[i] != 0
    }
    fn visible(&self, i: usize) -> bool {
        let b = i + self.width;
        self.known(i) && (!self.wall(i) || b >= self.tiles.len() || self.wall(b) || self.known(b))
    }
    fn open(&self, i: usize) -> bool {
        i < self.tiles.len() && !self.wall(i) && self.known(i)
    }

    fn classify(&self, i: usize) -> i32 {
        let w = self.width;
        if self.halls_boss || i <= w || i + w >= self.tiles.len() {
            return CLEARED;
        }
        let a = i - w;
        let b = i + w;
        if !self.wall(i) {
            if self.known(i) || !self.wall(b) {
                return CLEARED;
            }
            return if self.visible(b)
                && ![i - 1, i + 1, b - 1, b + 1]
                    .into_iter()
                    .any(|j| self.open(j))
            {
                BELOW
            } else {
                NONE
            };
        }
        let above = [a - 1, a, a + 1];
        if !self.wall(b) {
            if above.iter().all(|&j| self.wall(j)) {
                return if self.mining || above.iter().any(|&j| self.tiles[j] == SHELF) {
                    NONE
                } else {
                    CLEARED
                };
            }
            if !above.iter().any(|&j| self.open(j) && self.wall(j + w)) {
                return NONE;
            }
            return if [b, i - 1, b - 1, i + 1, b + 1]
                .iter()
                .any(|&j| self.open(j))
            {
                CLEARED
            } else {
                ALL
            };
        }
        if ![a - 1, a, a + 1, i, b].into_iter().any(|j| self.visible(j)) {
            return NONE;
        }
        let block = |j: usize| {
            (self.wall(j) || (!self.visible(j - w) && !self.known(j))) && !self.open(j + w)
        };
        let right = (i + 1) % w != 0 && block(i + 1);
        let left = i % w != 0 && block(i - 1);
        match (left, right) {
            (true, true) => ALL,
            (true, false) => 1,
            (false, true) => 0,
            (false, false) => CLEARED,
        }
    }

    /// Returns inclusive corners of the dirty rectangle, or no changes.
    pub fn update(
        &self,
        data: &mut [i32],
        mode: Update,
    ) -> Result<Option<(usize, usize)>, &'static str> {
        let n = self.tiles.len();
        let w = self.width;
        if w == 0
            || n == 0
            || n > i32::MAX as usize
            || n % w != 0
            || data.len() != n
            || [self.visited, self.mapped, self.discoverable]
                .iter()
                .any(|m| m.len() != n)
        {
            return Err("invalid wall buffers");
        }
        let mut left = w;
        let mut top = n / w;
        let mut right = 0;
        let mut bottom = 0;
        let mut write = |i: usize, old: &mut i32| {
            let value = self.classify(i);
            if value != *old || self.halls_boss {
                *old = value;
                left = left.min(i % w);
                right = right.max(i % w);
                top = top.min(i / w);
                bottom = bottom.max(i / w);
            }
        };
        match mode {
            Update::Full => {
                for (i, v) in data.iter_mut().enumerate() {
                    *v = if self.discoverable[i] == 0 {
                        CLEARED
                    } else {
                        self.classify(i)
                    };
                }
                return Ok(Some((0, n - 1)));
            }
            Update::Cell(i) => write(i, data.get_mut(i).ok_or("invalid wall cell")?),
            Update::Area { x, y, dx, dy } => {
                if x >= w || y >= n / w || dx >= w || dy >= n / w {
                    return Err("invalid wall area");
                }
                for row in y..=(y + dy).min(n / w - 1) {
                    let start = row * w + x;
                    for (offset, v) in data[start..(start + dx + 1).min(n)].iter_mut().enumerate() {
                        if *v != CLEARED {
                            write(start + offset, v);
                        }
                    }
                }
            }
        }
        Ok((left < w).then(|| (top * w + left, bottom * w + right)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_sides_and_mine_exception() {
        let mut tiles = [4; 25];
        tiles[17] = 1;
        let mut walls = Walls {
            width: 5,
            tiles: &tiles,
            visited: &[1; 25],
            mapped: &[0; 25],
            discoverable: &[1; 25],
            mining: false,
            halls_boss: false,
        };
        assert_eq!(walls.classify(12), CLEARED);
        walls.mining = true;
        assert_eq!(walls.classify(12), NONE);
        let mut data = [NONE; 25];
        data[12] = CLEARED;
        assert_eq!(
            walls.update(
                &mut data,
                Update::Area {
                    x: 2,
                    y: 2,
                    dx: 0,
                    dy: 0
                }
            ),
            Ok(None)
        );
        assert_eq!(
            walls.update(&mut data, Update::Cell(12)),
            Ok(Some((12, 12)))
        );
        assert_eq!(data[12], NONE);
    }

    #[test]
    fn rejects_bad_size_and_preserves_data() {
        let walls = Walls {
            width: 4,
            tiles: &[4; 16],
            visited: &[1; 16],
            mapped: &[0; 16],
            discoverable: &[1; 16],
            mining: false,
            halls_boss: false,
        };
        let mut short = [0; 15];
        assert!(walls.update(&mut short, Update::Full).is_err());
        assert_eq!(short, [0; 15]);
    }
}
