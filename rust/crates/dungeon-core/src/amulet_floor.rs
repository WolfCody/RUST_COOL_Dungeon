// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from LastLevel.java, Oleg Dolya (2012-2015) and Evan Debenham (2014-2026).
//! Deterministic terrain for the campaign's final Amulet floor.

use crate::rng::JavaRandom;

const WIDTH: usize = 16;
const HEIGHT: usize = 64;
pub const CELLS: usize = WIDTH * HEIGHT;
const MID: usize = WIDTH / 2;
const ENTRY: usize = HEIGHT - 10;
const CHASM: i32 = 0;
const EMPTY: i32 = 1;
const WALL: i32 = 4;
const ENTRANCE: i32 = 7;
const EMPTY_DECO: i32 = 20;

/// The lower hall overwrites the old flared bridge end and bottom wall
/// before any draws. Only the final pre-decoration spans need painting.
pub fn generate(map: &mut [i32; CELLS], rng: &mut JavaRandom) {
    map.fill(CHASM);
    for (y, row) in map.chunks_exact_mut(WIDTH).enumerate().skip(10) {
        if y < ENTRY {
            row[MID - 1..=MID + 1].fill(EMPTY);
        } else if y < ENTRY + 2 {
            row.fill(WALL);
            row[MID] = ENTRANCE;
        } else {
            row.fill(EMPTY);
            if y == ENTRY + 2 {
                row[MID - 1..=MID + 1].fill(ENTRANCE);
            }
        }
        for tile in row {
            if *tile == EMPTY && rng.next_i32_bound(5) == 0 {
                *tile = EMPTY_DECO;
            }
        }
    }
    // The altar covers eighteen rolled bridge cells. Their draws still
    // belong to the campaign stream even though the decoration disappears.
    for y in 9..=15 {
        let center = y * WIDTH + MID;
        let half = if y == 9 || y == 15 { 2 } else { 3 };
        map[center - half..=center + half].fill(EMPTY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_draws_under_altar_and_entry_footprint() {
        for seed in [i64::MIN, -1, 0, 1, i64::MAX] {
            let mut map = [-1; CELLS];
            let mut rng = JavaRandom::after_draws(seed, 37);
            let mut reference = rng.clone();
            generate(&mut map, &mut rng);
            for _ in 0..(44 * 3 + 8 * 16 - 3) {
                reference.next_i32_bound(5);
            }
            assert_eq!(rng, reference);
            assert_eq!(map.iter().filter(|&&t| t == ENTRANCE).count(), 5);
            assert_eq!(map.iter().filter(|&&t| t == WALL).count(), 30);
            assert_eq!(&map[56 * WIDTH + 7..56 * WIDTH + 10], &[ENTRANCE; 3]);
            assert_eq!(&map[12 * WIDTH + 5..12 * WIDTH + 12], &[EMPTY; 7]);
            assert!(map[..9 * WIDTH].iter().all(|&t| t == CHASM));
        }
    }
}
