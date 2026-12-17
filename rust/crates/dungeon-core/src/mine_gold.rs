// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from MiningLevelPainter.java. Copyright (C) 2012-2015 Oleg Dolya
// and (C) 2014-2026 Evan Debenham.
//! Deterministic ore placement, including the final room-list permutation.

use crate::rng::JavaRandom;

const WALL: i32 = 4;
const GOLD: i32 = 12;
const STRIDE: usize = 5;

#[derive(Default)]
pub struct GoldScratch {
    candidates: Vec<usize>,
}

fn inside(i: usize, w: usize, n: usize) -> bool {
    i >= w && i < n - w && i % w != 0 && i % w != w - 1
}

fn neighbors(i: usize, w: usize) -> [usize; 4] {
    [i - w, i - 1, i + 1, i + w]
}

fn extend(map: &mut [i32], w: usize, pos: usize, rng: &mut JavaRandom, left: &mut i32) {
    let next = neighbors(pos, w)[rng.next_i32_bound(4) as usize];
    if inside(next, w, map.len()) && map[next] == WALL {
        map[next] = GOLD;
        *left -= 1;
    }
}

impl GoldScratch {
    /// Rooms are [left, top, right, bottom, secret]. Output contains the
    /// final remaining budget followed by shuffled original room indices.
    pub fn place(
        &mut self,
        map: &mut [i32],
        w: usize,
        rooms: &[i32],
        budget: i32,
        rng: &mut JavaRandom,
        output: &mut [i32],
    ) -> Option<()> {
        let n = map.len();
        let (remaining, order) = output.split_first_mut()?;
        if w < 3
            || n / w < 3
            || n % w != 0
            || n > i32::MAX as usize
            || rooms.len() % STRIDE != 0
            || order.len() != rooms.len() / STRIDE
            || order.len() > i32::MAX as usize
        {
            return None;
        }
        let mut max_points = 0;
        for r in rooms.chunks_exact(STRIDE) {
            if r[4] == 1 {
                continue;
            }
            if r[4] != 0
                || r[0] < 0
                || r[1] < 0
                || r[2] < r[0]
                || r[3] < r[1]
                || r[2] as usize >= w
                || r[3] as usize >= n / w
            {
                return None;
            }
            max_points = max_points.max((r[2] - r[0] + 1) as usize * (r[3] - r[1] + 1) as usize);
        }
        let cells = &mut self.candidates;
        cells.clear();
        cells.try_reserve(max_points).ok()?;
        for (i, v) in order.iter_mut().enumerate() {
            *v = i as i32;
        }
        let mut left = budget.wrapping_sub(map.iter().filter(|&&t| t == GOLD).count() as i32);
        loop {
            // The original do/while always shuffles, even at zero budget.
            for end in (2..=order.len()).rev() {
                order.swap(end - 1, rng.next_i32_bound(end as i32) as usize);
            }
            let before = left;
            for &id in order.iter() {
                if left <= 0 {
                    break;
                }
                let start = id as usize * STRIDE;
                let r = &rooms[start..start + STRIDE];
                if r[4] != 0 {
                    continue;
                }
                let [x0, y0, x1, y1] = [r[0] as usize, r[1] as usize, r[2] as usize, r[3] as usize];
                cells.clear();
                // Rect.getPoints enumerates inclusive x-major bounds. Room.inside
                // excludes all four edges of the room.
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        let i = x + y * w;
                        if map[i] != WALL || !inside(i, w, n) {
                            continue;
                        }
                        if neighbors(i, w).into_iter().any(|j| {
                            let (a, b) = (j % w, j / w);
                            inside(j, w, n)
                                && map[j] != WALL
                                && a > x0
                                && a < x1
                                && b > y0
                                && b < y1
                        }) {
                            cells.push(i);
                        }
                    }
                }
                if cells.is_empty() {
                    continue;
                }
                let pos = cells[rng.next_i32_bound(cells.len() as i32) as usize];
                map[pos] = GOLD;
                left -= 1;
                if left > 0 {
                    extend(map, w, pos, rng, &mut left);
                    // The last optional vein can overshoot the target by one.
                    if rng.next_i32_bound(2) == 0 {
                        extend(map, w, pos, rng, &mut left);
                    }
                }
            }
            // A permutation cannot create candidates on a completely stalled
            // pass. Keep the outstanding count instead of spinning indefinitely.
            if left <= 0 || before == left {
                break;
            }
        }
        *remaining = left;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stall_and_preplaced_gold_still_shuffle_once() {
        let mut scratch = GoldScratch::default();
        for budget in [0, 1, 100] {
            let mut map = [WALL; 25];
            map[0] = GOLD;
            let mut rng = JavaRandom::new(18);
            let mut expected = rng.clone();
            let j = expected.next_i32_bound(2);
            let mut result = [0; 3];
            scratch
                .place(
                    &mut map,
                    5,
                    &[0, 0, 4, 4, 0, 0, 0, 4, 4, 1],
                    budget,
                    &mut rng,
                    &mut result,
                )
                .unwrap();
            assert_eq!(rng, expected);
            assert_eq!(result, [budget - 1, 1 - j, j]);
            assert_eq!(map.iter().filter(|&&t| t == GOLD).count(), 1);
        }
    }
    #[test]
    fn candidate_order_and_border_exclusion() {
        for seed in 0..128 {
            let mut map = [WALL; 25];
            map[12] = 1;
            let mut rng = JavaRandom::new(seed);
            let mut expected = rng.clone();
            let pos = [11, 7, 17, 13][expected.next_i32_bound(4) as usize];
            let mut output = [0; 2];
            GoldScratch::default()
                .place(&mut map, 5, &[1, 1, 3, 3, 0], 1, &mut rng, &mut output)
                .unwrap();
            assert_eq!(map[pos], GOLD);
            assert_eq!(rng, expected);
            assert_eq!(output, [0, 0]);
        }
    }
    #[test]
    fn invalid_geometry_declines_before_mutation() {
        let mut map = [WALL; 25];
        let mut rng = JavaRandom::new(91);
        let mut out = [-7; 2];
        assert!(GoldScratch::default()
            .place(&mut map, 5, &[0, 0, 5, 4, 0], 2, &mut rng, &mut out)
            .is_none());
        assert_eq!(map, [WALL; 25]);
        assert_eq!(rng, JavaRandom::new(91));
        assert_eq!(out, [-7; 2]);
    }
}
