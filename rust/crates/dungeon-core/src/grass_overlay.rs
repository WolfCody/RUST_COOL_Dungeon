// SPDX-License-Identifier: GPL-3.0-or-later
//! Grass overlay eligibility and height distribution for the shared campaign map.
use crate::{grid::Grid, rng::JavaRandom};

#[derive(Clone, Copy)]
pub enum Candidates<'a> {
    WholeMap,
    // Inclusive room rectangles, visited in legacy x-major order.
    Rooms(&'a [i32]),
    // Eligibility already evaluated by Java's overridable room hooks.
    Filtered(&'a [i32]),
}

pub struct GrassInput<'a> {
    pub grid: Grid,
    pub candidates: Candidates<'a>,
    pub patch: &'a [u8],
    pub occupied: &'a [u8],
    pub neighbours: &'a [i32],
    pub empty: i32,
    pub grass: i32,
    pub high_grass: i32,
}

#[derive(Default)]
pub struct GrassOverlay {
    cells: Vec<usize>,
}

impl GrassOverlay {
    pub fn paint(
        &mut self,
        input: GrassInput<'_>,
        map: &mut [i32],
        rng: &mut JavaRandom,
    ) -> Option<()> {
        let n = input.grid.area();
        if map.len() != n || input.patch.len() != n || input.occupied.len() != n {
            return None;
        }
        self.cells.clear();
        let mut push = |cell: usize, filter: bool| -> Option<()> {
            if cell >= n {
                return None;
            }
            if !filter || (input.patch[cell] != 0 && map[cell] == input.empty) {
                self.cells.try_reserve(1).ok()?;
                self.cells.push(cell);
            }
            Some(())
        };
        match input.candidates {
            Candidates::WholeMap => {
                for cell in 0..n {
                    push(cell, true)?;
                }
            }
            Candidates::Rooms(rects) => {
                if rects.len() % 4 != 0 {
                    return None;
                }
                for r in rects.chunks_exact(4) {
                    let (left, top, right, bottom) = (r[0], r[1], r[2], r[3]);
                    if left > right || top > bottom {
                        continue;
                    }
                    if left < 0
                        || top < 0
                        || right as usize >= input.grid.width()
                        || bottom as usize >= input.grid.height()
                    {
                        return None;
                    }
                    for x in left..=right {
                        for y in top..=bottom {
                            push(y as usize * input.grid.width() + x as usize, true)?;
                        }
                    }
                }
            }
            Candidates::Filtered(cells) => {
                for &cell in cells {
                    push(cell.try_into().ok()?, false)?;
                }
            }
        }

        // Eligibility uses the original map, so overlapping rooms retain their
        // duplicate cells and consume separate random draws. Validate every
        // neighbour read before modifying the map or RNG.
        for &cell in &self.cells {
            if input.occupied[cell] == 0 {
                for &offset in input.neighbours {
                    let other = cell.checked_add_signed(offset as isize)?;
                    if other >= n {
                        return None;
                    }
                }
            }
        }
        for &cell in &self.cells {
            if input.occupied[cell] != 0 {
                map[cell] = input.grass;
                continue;
            }
            let mut count = 1;
            for &offset in input.neighbours {
                let other = cell.checked_add_signed(offset as isize)?;
                count += i32::from(input.patch[other] != 0);
            }
            map[cell] = if rng.next_f32() < count as f32 / 12.0 {
                input.high_grass
            } else {
                input.grass
            };
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_draws_twice_and_occupied_cells_do_not_draw() {
        let grid = Grid::new(5, 5).unwrap();
        let patch = [1; 25];
        let mut occupied = [0; 25];
        occupied[12] = 1;
        let mut map = [0; 25];
        let mut rng = JavaRandom::new(871);
        let mut expected_rng = rng.clone();
        let _ = expected_rng.next_f32();
        let _ = expected_rng.next_f32();
        let _ = expected_rng.next_f32();
        GrassOverlay::default()
            .paint(
                GrassInput {
                    grid,
                    candidates: Candidates::Rooms(&[1, 1, 2, 2, 1, 1, 1, 1]),
                    patch: &patch,
                    occupied: &occupied,
                    neighbours: &[-6, -5, -4, -1, 1, 4, 5, 6],
                    empty: 0,
                    grass: 1,
                    high_grass: 2,
                },
                &mut map,
                &mut rng,
            )
            .unwrap();
        // four cells + one duplicate - one occupied = four draws.
        let _ = expected_rng.next_f32();
        assert_eq!(rng.resume_seed(), expected_rng.resume_seed());
        assert_eq!(map[12], 1);
    }

    #[test]
    fn malformed_neighbour_is_transactional_and_linear_wrapping_is_preserved() {
        let grid = Grid::new(5, 5).unwrap();
        let patch = [1; 25];
        let mut map = [7; 25];
        let mut rng = JavaRandom::new(5);
        let before = rng.resume_seed();
        let mut overlay = GrassOverlay::default();
        let input = |cells| GrassInput {
            grid,
            candidates: Candidates::Filtered(cells),
            patch: &patch,
            occupied: &[0; 25],
            neighbours: &[-1, 1],
            empty: 0,
            grass: 1,
            high_grass: 2,
        };
        assert!(overlay.paint(input(&[6, 0]), &mut map, &mut rng).is_none());
        assert_eq!(map, [7; 25]);
        assert_eq!(rng.resume_seed(), before);
        assert!(overlay.paint(input(&[5]), &mut map, &mut rng).is_some());
        assert_ne!(map[5], 7);
    }
}
