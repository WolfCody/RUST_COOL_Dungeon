// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from the campaign region painters. Copyright (C) 2012-2015 Oleg
// Dolya and (C) 2014-2026 Evan Debenham.
//! Ordered decoration passes on the campaign's flattened terrain map.
//! Do not clip by x coordinate: the original linear scans include row seams.
use crate::rng::JavaRandom;

const CHASM: i32 = 0;
const EMPTY: i32 = 1;
const WALL: i32 = 4;
const WALL_DECO: i32 = 12;
const EMPTY_SP: i32 = 14;
const EMPTY_DECO: i32 = 20;
const WATER: i32 = 29;
const REGION: i32 = 33;
const ALT: i32 = 34;

pub enum Region<'a> {
    Sewer,
    /// Inclusive bounds and room kind, five integers per eligible room.
    Prison(&'a [i32]),
    City(i32),
    Halls(&'a [i32]),
}

fn wall_pass(map: &mut [i32], w: usize, rng: &mut JavaRandom, prison: bool) {
    for i in 0..map.len() - w {
        if map[i] != WALL || (i >= w && map[i - w] != WALL) {
            continue;
        }
        let below = map[i + w];
        let eligible = if prison {
            matches!(below, EMPTY | EMPTY_SP)
        } else {
            below == WATER
        };
        let bound = if prison { 3 } else { 2 };
        if eligible && rng.next_i32_bound(if i < w { 2 * bound } else { bound }) == 0 {
            map[i] = WALL_DECO;
        }
    }
}

fn walls(map: &[i32], i: usize, w: usize) -> i32 {
    [i + 1, i - 1, i + w, i - w]
        .into_iter()
        .map(|j| i32::from(map[j] == WALL))
        .sum()
}

/// Reject malformed snapshots before any RNG consumption or terrain writes.
pub fn decorate(map: &mut [i32], w: usize, region: Region<'_>, rng: &mut JavaRandom) -> Option<()> {
    let n = map.len();
    if w < 2 || n / w < 2 || n % w != 0 {
        return None;
    }
    match region {
        Region::Sewer => {
            wall_pass(map, w, rng, false);
            for i in w + 1..n - w - 1 {
                if map[i] == EMPTY {
                    let count = walls(map, i, w);
                    if rng.next_i32_bound(16) < count * count {
                        map[i] = EMPTY_DECO;
                    }
                }
            }
        }
        Region::Prison(rooms) => {
            if rooms.len() % 5 != 0
                || rooms.chunks_exact(5).any(|r| {
                    r[0] < 0
                        || r[1] < 0
                        || r[2] < r[0]
                        || r[3] < r[1]
                        || r[2] as usize >= w
                        || r[3] as usize >= n / w
                        || !(0..=2).contains(&r[4])
                })
            {
                return None;
            }
            for i in w + 1..n - w - 1 {
                if map[i] != EMPTY {
                    continue;
                }
                let mut chance = 0.05_f32;
                for y in [i + w, i - w] {
                    for x in [i + 1, i - 1] {
                        if map[x] == WALL && map[y] == WALL {
                            chance += 0.2;
                        }
                    }
                }
                if rng.next_f32() < chance {
                    map[i] = EMPTY_DECO;
                }
            }
            for r in rooms.chunks_exact(5) {
                let bound = match r[4] {
                    1 => 3,
                    2 => 5,
                    _ => 15,
                };
                for y in (r[1] as usize + 1..r[3] as usize).rev() {
                    for x in r[0] as usize + 1..r[2] as usize {
                        let i = y * w + x;
                        if map[i] == CHASM && map[i - w] == CHASM && rng.next_i32_bound(bound) == 0
                        {
                            map[i] = ALT;
                        }
                    }
                }
            }
            wall_pass(map, w, rng, true);
        }
        Region::City(depth) => {
            for i in 0..n - w {
                match map[i] {
                    EMPTY if rng.next_i32_bound(10) == 0 => map[i] = EMPTY_DECO,
                    WALL if !matches!(map[i + w], WALL | WALL_DECO | 16 | 21 | 22 | 27 | -1)
                        && rng.next_i32_bound(21_i32.wrapping_sub(depth)) == 0 =>
                    {
                        map[i] = WALL_DECO
                    }
                    _ => {}
                }
            }
        }
        Region::Halls(flags) => {
            if flags.len() <= ALT as usize || map.iter().any(|&v| v as usize >= flags.len()) {
                return None;
            }
            for i in w + 1..n - w - 1 {
                match map[i] {
                    EMPTY => {
                        let mut count = 0;
                        for j in [
                            i - w - 1,
                            i - w,
                            i - w + 1,
                            i - 1,
                            i + 1,
                            i + w - 1,
                            i + w,
                            i + w + 1,
                        ] {
                            count += flags[map[j] as usize] & 1;
                        }
                        if rng.next_i32_bound(80) < count {
                            map[i] = EMPTY_DECO;
                        }
                    }
                    WALL if map[i - 1] != WALL_DECO
                        && map[i - w] != WALL_DECO
                        && rng.next_i32_bound(20) == 0 =>
                    {
                        map[i] = WALL_DECO
                    }
                    REGION if rng.next_i32_bound(2) == 0 => map[i] = ALT,
                    _ => {}
                }
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_room_and_halls_inputs_leave_both_states_untouched() {
        let mut rng = JavaRandom::new(15);
        let initial = rng.clone();
        let mut map = [EMPTY; 25];
        for region in [
            Region::Prison(&[1, 1, 5, 4, 0]),
            Region::Prison(&[1]),
            Region::Halls(&[0; 12]),
        ] {
            assert_eq!(decorate(&mut map, 5, region, &mut rng), None);
            assert_eq!(rng, initial);
            assert_eq!(map, [EMPTY; 25]);
        }
    }
    #[test]
    fn city_zero_bound_skips_rng_and_preserves_bottom_row() {
        let mut rng = JavaRandom::new(87);
        let initial = rng.clone();
        let mut map = [WALL, WALL, WALL, EMPTY, 16, -1];
        decorate(&mut map, 3, Region::City(21), &mut rng).unwrap();
        assert_eq!(map, [WALL_DECO, WALL, WALL, EMPTY, 16, -1]);
        assert_eq!(rng, initial);
    }
    #[test]
    fn sewer_wall_count_and_prison_corners_use_different_draws() {
        for seed in 0..256 {
            for prison in [true, false] {
                let mut map = [WALL; 9];
                map[4] = EMPTY;
                let mut rng = JavaRandom::new(seed);
                let mut expected = rng.clone();
                let mut chance = 0.05_f32;
                for _ in 0..4 {
                    chance += 0.2;
                }
                let painted = if prison {
                    expected.next_f32() < chance
                } else {
                    expected.next_i32_bound(16) < 16
                };
                if prison && !painted {
                    expected.next_i32_bound(6);
                }
                decorate(
                    &mut map,
                    3,
                    if prison {
                        Region::Prison(&[])
                    } else {
                        Region::Sewer
                    },
                    &mut rng,
                )
                .unwrap();
                assert_eq!(map[4] == EMPTY_DECO, painted);
                assert_eq!(rng, expected);
            }
        }
    }
}
