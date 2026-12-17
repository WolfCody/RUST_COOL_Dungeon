// SPDX-License-Identifier: GPL-3.0-or-later
// Conductive field adapted from Shattered Pixel Dungeon Electricity.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Electricity propagation over the canonical level's water and charge maps.
//! No actor, inventory, renderer or RNG state is owned here.

use crate::geometry::{PointI, RectI};

/// Reused on the actor thread. Each wet cell can be enqueued at most once:
/// after the highest reachable source wins, lower sources cannot change it.
#[derive(Default)]
pub struct ConductionScratch {
    seeds: Vec<(i32, usize)>,
    pending: Vec<usize>,
}

impl ConductionScratch {
    /// Propagate the maximum reachable positive charge along four-connected
    /// water, including water adjacent to a charged dry tile. Preserve the
    /// legacy active rectangle, only expanding it for formerly zero cells.
    ///
    /// The fast path requires the normal playable-map invariants: nonnegative
    /// charges, all initial positive cells inside the recorded rectangle, and
    /// an uncharged, dry outer ring. Custom states outside these invariants
    /// are rejected without modifying the field.
    pub fn spread(
        &mut self,
        width: usize,
        current: &mut [i32],
        water: &[u8],
        mut area: RectI,
    ) -> Option<RectI> {
        let len = current.len();
        if width < 3 || len != water.len() || len % width != 0 || len > i32::MAX as usize {
            return None;
        }
        let height = len / width;
        if height < 3
            || area.is_empty()
            || area.left < 1
            || area.top < 1
            || area.right >= width as i32
            || area.bottom >= height as i32
        {
            return None;
        }

        self.seeds.clear();
        self.pending.clear();
        self.seeds.try_reserve(len).ok()?;
        self.pending.try_reserve(len).ok()?;
        // Validate the dry outer ring separately. Row slices avoid an
        // integer division for every cell in the mostly empty floor.
        if water[..width].iter().any(|&v| v != 0) || water[len - width..].iter().any(|&v| v != 0) {
            return None;
        }
        let left = area.left as usize;
        let right = area.right as usize;
        let top = area.top as usize;
        let bottom = area.bottom as usize;
        for (y, row) in current.chunks_exact(width).enumerate() {
            let start = y * width;
            if water[start] != 0 || water[start + width - 1] != 0 {
                return None;
            }
            if y < top || y >= bottom {
                if row.iter().any(|&v| v != 0) {
                    return None;
                }
                continue;
            }
            if row[..left].iter().chain(&row[right..]).any(|&v| v != 0) {
                return None;
            }
            for (x, &power) in row[left..right].iter().enumerate() {
                if power < 0 {
                    return None;
                }
                if power > 0 {
                    self.seeds.push((power, start + left + x));
                }
            }
        }

        // Process greatest powers first. Sorting only initial sources avoids
        // recursion and repeated floods caused by successively higher seeds.
        self.seeds.sort_unstable();
        while let Some((power, cell)) = self.seeds.pop() {
            if current[cell] != power {
                continue; // a stronger source has already reached this cell
            }
            self.pending.push(cell);
            while let Some(source) = self.pending.pop() {
                for neighbor in [source - width, source - 1, source + 1, source + width] {
                    if water[neighbor] == 0 || current[neighbor] >= power {
                        continue;
                    }
                    if current[neighbor] == 0 {
                        area.include_point(PointI::new(
                            (neighbor % width) as i32,
                            (neighbor / width) as i32,
                        ));
                    }
                    current[neighbor] = power;
                    self.pending.push(neighbor);
                }
            }
        }
        Some(area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent, small-map version of the legacy mutable rectangle and
    // recursive visitation order.
    fn legacy(width: usize, cur: &mut [i32], water: &[u8], mut area: RectI) -> RectI {
        fn flood(
            width: usize,
            cur: &mut [i32],
            water: &[u8],
            area: &mut RectI,
            cell: usize,
            power: i32,
        ) {
            if cur[cell] == 0 {
                area.include_point(PointI::new((cell % width) as i32, (cell / width) as i32));
            }
            cur[cell] = cur[cell].max(power);
            for next in [cell - width, cell - 1, cell + 1, cell + width] {
                if water[next] != 0 && cur[next] < power {
                    flood(width, cur, water, area, next, power);
                }
            }
        }
        let mut x = area.left - 1;
        while x <= area.right {
            let mut y = area.top - 1;
            while y <= area.bottom {
                let cell = x as usize + y as usize * width;
                if cur[cell] > 0 {
                    flood(width, cur, water, &mut area, cell, cur[cell]);
                }
                y += 1;
            }
            x += 1;
        }
        area
    }

    #[test]
    fn matches_original_mutating_scan() {
        let mut scratch = ConductionScratch::default();
        let mut seed = 73_u64;
        let mut roll = |bound: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) % bound
        };
        for _ in 0..1600 {
            let w = 5 + roll(18) as usize;
            let h = 5 + roll(18) as usize;
            let mut cur = vec![0; w * h];
            let mut water = vec![0; w * h];
            let mut area = RectI::default();
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let cell = x + y * w;
                    water[cell] = (roll(5) > 1) as u8;
                    if roll(10) == 0 {
                        cur[cell] = 1 + roll(30) as i32;
                        area.include_point(PointI::new(x as i32, y as i32));
                    }
                }
            }
            if area.is_empty() {
                continue;
            }
            let mut expected = cur.clone();
            let expected_area = legacy(w, &mut expected, &water, area);
            assert_eq!(
                scratch.spread(w, &mut cur, &water, area),
                Some(expected_area)
            );
            assert_eq!(cur, expected);
        }
    }

    #[test]
    fn large_connected_pool_uses_no_call_stack() {
        let w = 384;
        let mut water = vec![0; w * w];
        let mut cur = vec![0; w * w];
        for y in 1..w - 1 {
            water[y * w + 1..y * w + w - 1].fill(1);
        }
        cur[w + 1] = 5;
        cur[(w - 2) * w + w - 2] = i32::MAX;
        let mut scratch = ConductionScratch::default();
        let area = RectI::new(1, 1, w as i32 - 1, w as i32 - 1);
        assert_eq!(scratch.spread(w, &mut cur, &water, area), Some(area));
        assert_eq!(cur[w + 1], i32::MAX);
        assert_eq!(
            cur.iter().filter(|&&v| v == i32::MAX).count(),
            (w - 2) * (w - 2)
        );
    }

    #[test]
    fn rejects_inconsistent_input_before_mutation() {
        let w = 7;
        let mut cur = vec![0; w * w];
        cur[16] = 7;
        let area = RectI::new(2, 2, 3, 3);
        let mut water = vec![0; w * w];
        water[2] = 1;
        let mut scratch = ConductionScratch::default();
        assert_eq!(scratch.spread(w, &mut cur, &water, area), None);
        assert_eq!(cur[16], 7);
        water[2] = 0;
        cur[32] = 5;
        let before = cur.clone();
        assert_eq!(scratch.spread(w, &mut cur, &water, area), None);
        assert_eq!(cur, before);
    }
}
