// SPDX-License-Identifier: GPL-3.0-or-later
// Port of PatchRoom.java (Oleg Dolya, 2012-2015, Evan Debenham, 2014-2026).
//! Campaign room patches, from the first seeded roll through the final edge cleanup.

use crate::{build_distance_map_into, DistanceMapRequest};
use dungeon_core::{geometry::PointI, grid::Grid, patch::PatchBuffers, rng::JavaRandom};

/// Stable adapter IDs for the built-in PatchRoom subclasses. Custom subclasses
/// keep their Java hooks, including overrides called on each generation retry.
#[derive(Clone, Copy)]
pub enum Kind {
    Cave,
    Chasm,
    RegionDeco,
    Ritual,
    Ruins,
    Burned,
    CircleBasin,
}

impl Kind {
    pub fn from_id(id: i32) -> Option<Self> {
        Some(match id {
            1 => Self::Cave,
            2 => Self::Chasm,
            3 => Self::RegionDeco,
            4 => Self::Ritual,
            5 => Self::Ruins,
            6 => Self::Burned,
            7 => Self::CircleBasin,
            _ => return None,
        })
    }

    fn params(self, grid: Grid) -> (f32, u32, bool) {
        let w = grid.width() + 2;
        let h = grid.height() + 2;
        let area = w.saturating_mul(h);
        let fill = 0.30 + area.min(18 * 18) as f32 / 1024.0;
        match self {
            Self::Cave => (fill, 3, true),
            Self::Chasm => (fill, 1, true),
            Self::RegionDeco => (0.20 + area.min(100) as f32 / 1024.0, 1, true),
            Self::Ritual | Self::Ruins => (fill, 0, true),
            Self::Burned => ((1.48 - (w + h) as f32 * 0.03).min(1.0), 2, false),
            Self::CircleBasin => (0.5, 5, false),
        }
    }
}

#[derive(Default)]
pub struct RoomBuffers {
    patch: PatchBuffers,
    distances: Vec<i32>,
    queue: Vec<i32>,
    openings: Vec<[usize; 2]>,
}

/// Coordinates are relative to the room's outer top-left wall. The mask
/// excludes that wall and needs a two-tile entrance at each door.
fn opening(grid: Grid, x: i32, y: i32) -> Option<[usize; 2]> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    let (w, h) = (grid.width(), grid.height());
    if w >= 2 && (1..=h).contains(&y) {
        let row = (y - 1) * w;
        if x == 0 {
            return Some([row, row + 1]);
        }
        if x == w + 1 {
            return Some([row + w - 1, row + w - 2]);
        }
    }
    if h >= 2 && (1..=w).contains(&x) {
        if y == 0 {
            return Some([x - 1, x - 1 + w]);
        }
        if y == h + 1 {
            let last = (h - 1) * w + x - 1;
            return Some([last, last - w]);
        }
    }
    None
}

impl RoomBuffers {
    pub fn generate(
        &mut self,
        grid: Grid,
        kind: Kind,
        doors: &[i32],
        rng: &mut JavaRandom,
    ) -> Option<&[u8]> {
        let (w, h, size) = (grid.width(), grid.height(), grid.area());
        if size > i32::MAX as usize || doors.len() % 2 != 0 {
            return None;
        }
        let (mut fill, clustering, clean) = kind.params(grid);
        self.openings.clear();
        if clean && !doors.is_empty() {
            self.openings.try_reserve(doors.len() / 2).ok()?;
            for door in doors.chunks_exact(2) {
                self.openings.push(opening(grid, door[0], door[1])?);
            }
            for buffer in [&mut self.distances, &mut self.queue] {
                buffer.try_reserve(size.saturating_sub(buffer.len())).ok()?;
                buffer.resize(size, 0);
            }
        }
        self.patch.reserve(size).ok()?;
        let mut attempts = 0;
        loop {
            let mask = self
                .patch
                .generate(w, h, fill, clustering, true, rng)
                .ok()?;
            if let Some(&[start, _]) = self.openings.last() {
                // Room.center() was evaluated before the last door replaced
                // startPoint. Each even dimension still consumes one draw.
                if w % 2 == 0 {
                    rng.next_i32_bound(2);
                }
                if h % 2 == 0 {
                    rng.next_i32_bound(2);
                }
                for &[a, b] in &self.openings {
                    mask[a] = 0;
                    mask[b] = 0;
                }
                // Use the common eight-neighbour BFS. Flip back only on success,
                // as the next attempt overwrites the entire rejected mask.
                for v in mask.iter_mut() {
                    *v ^= 1;
                }
                build_distance_map_into(
                    DistanceMapRequest {
                        width: w,
                        height: h,
                        destination: PointI::new((start % w) as i32, (start / w) as i32),
                        limit: None,
                        stop_at: None,
                    },
                    mask,
                    &mut self.distances,
                    &mut self.queue,
                )
                .ok()?;
                if mask
                    .iter()
                    .zip(&self.distances)
                    .any(|(&open, &dist)| open != 0 && dist == i32::MAX)
                {
                    attempts += 1;
                    if attempts > 100 {
                        fill -= 0.01;
                        attempts = 0;
                    }
                    continue;
                }
                for v in mask.iter_mut() {
                    *v ^= 1;
                }
            }
            if clean {
                clean_diagonals(grid, mask)?;
            }
            break;
        }
        Some(self.patch.mask())
    }
}

pub fn clean_diagonals(grid: Grid, mask: &mut [u8]) -> Option<()> {
    if mask.len() != grid.area() {
        return None;
    }
    let w = grid.width();
    for i in 0..mask.len() - w {
        if mask[i] == 0 || mask[i + w] != 0 {
            continue;
        }
        if i % w != 0 && mask[i - 1] == 0 {
            mask[i + w - 1] = 0;
        }
        if (i + 1) % w != 0 && mask[i + 1] == 0 {
            mask[i + w + 1] = 0;
        }
    }
    Some(())
}

/// Paint a strided window starting at the first interior cell, leaving all
/// unselected cells and the portions between consecutive rows unchanged.
pub fn paint(
    grid: Grid,
    mask: &[u8],
    window: &mut [i32],
    stride: usize,
    terrain: i32,
) -> Option<()> {
    let w = grid.width();
    let span = (grid.height() - 1).checked_mul(stride)?.checked_add(w)?;
    if stride < w || window.len() < span || mask.len() != grid.area() {
        return None;
    }
    for (row, flags) in window.chunks_mut(stride).zip(mask.chunks_exact(w)) {
        for (tile, &flag) in row.iter_mut().zip(flags) {
            if flag != 0 {
                *tile = terrain;
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeon_core::rng::scramble_seed;

    #[test]
    fn java_room_fixtures_include_door_retries_and_following_random_draw() {
        let fixtures = [
            (Kind::Cave, -1109617883, 7586252510205379305),
            (Kind::Chasm, -1845411181, -683912414121917629),
            (Kind::RegionDeco, -234111597, -174169043448997322),
            (Kind::Ritual, -624799919, 5577108777360048435),
            (Kind::Ruins, -624799919, 5577108777360048435),
            (Kind::Burned, -796302271, 1572387146715275875),
            (Kind::CircleBasin, -1754642199, -6056263467826624172),
        ];
        let mut buffers = RoomBuffers::default();
        let grid = Grid::new(12, 11).unwrap();
        for (kind, hash, tail) in fixtures {
            let mut rng = JavaRandom::new(scramble_seed(823));
            let mask = buffers
                .generate(grid, kind, &[0, 2, 13, 5, 8, 0, 11, 12], &mut rng)
                .unwrap();
            let actual = mask.iter().fold(1i32, |v, &cell| {
                v.wrapping_mul(31)
                    .wrapping_add(if cell != 0 { 1231 } else { 1237 })
            });
            assert_eq!(actual, hash);
            assert_eq!(rng.next_i64(), tail);
        }
    }

    #[test]
    fn reject_bad_doors_before_drawing() {
        let mut buffers = RoomBuffers::default();
        let mut rng = JavaRandom::new(19);
        let grid = Grid::new(5, 4).unwrap();
        for doors in [&[0, 0][..], &[1, 1], &[0, 5], &[1], &[-1, 1]] {
            assert!(buffers
                .generate(grid, Kind::Cave, doors, &mut rng)
                .is_none());
        }
        assert_eq!(rng, JavaRandom::new(19));
    }

    #[test]
    fn cleanup_is_ordered_and_painting_preserves_inter_row_gaps() {
        let grid = Grid::new(3, 3).unwrap();
        let mut mask = [0, 1, 0, 1, 0, 1, 0, 1, 0];
        clean_diagonals(grid, &mut mask).unwrap();
        assert_eq!(mask, [0, 1, 0, 0, 0, 0, 0, 1, 0]);
        let mut tiles = [8; 13];
        assert!(paint(grid, &mask, &mut tiles[..12], 5, 3).is_none());
        assert_eq!(tiles, [8; 13]);
        paint(grid, &mask, &mut tiles, 5, 3).unwrap();
        assert_eq!(tiles, [8, 3, 8, 8, 8, 8, 8, 8, 8, 8, 8, 3, 8]);
    }
}
