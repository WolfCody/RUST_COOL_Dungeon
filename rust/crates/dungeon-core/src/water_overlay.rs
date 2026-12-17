// SPDX-License-Identifier: GPL-3.0-or-later
//! Conditional water painting over the actual generated campaign map.
use crate::grid::Grid;

pub enum WaterCells<'a> {
    All,
    Rectangles(&'a [i32]),
    Points(&'a [i32]),
}

/// Validate the request and compute the smallest contiguous transfer window.
/// Mixed room batches do not have to copy the entire dungeon on each JNI call.
pub struct WaterPlan<'a> {
    grid: Grid,
    cells: WaterCells<'a>,
    span: std::ops::Range<usize>,
}

impl<'a> WaterPlan<'a> {
    pub fn new(grid: Grid, cells: WaterCells<'a>) -> Option<Self> {
        let n = grid.area();
        let mut first = n;
        let mut end = 0;
        let mut include = |lo: usize, hi: usize| {
            first = first.min(lo);
            end = end.max(hi + 1);
        };
        match &cells {
            WaterCells::All => include(0, n - 1),
            WaterCells::Rectangles(rects) => {
                if rects.len() % 4 != 0 {
                    return None;
                }
                for r in rects.chunks_exact(4) {
                    if r[0] > r[2] || r[1] > r[3] {
                        continue;
                    }
                    if r[0] < 0
                        || r[1] < 0
                        || r[2] as usize >= grid.width()
                        || r[3] as usize >= grid.height()
                    {
                        return None;
                    }
                    include(
                        r[1] as usize * grid.width() + r[0] as usize,
                        r[3] as usize * grid.width() + r[2] as usize,
                    );
                }
            }
            WaterCells::Points(points) => {
                for &p in *points {
                    if p < 0 || p as usize >= n {
                        return None;
                    }
                    include(p as usize, p as usize);
                }
            }
        }
        let span = if end == 0 { 0..0 } else { first..end };
        Some(Self { grid, cells, span })
    }

    pub fn span(&self) -> std::ops::Range<usize> {
        self.span.clone()
    }

    pub fn paint(&self, lake: &[u8], map: &mut [i32], empty: i32, water: i32) -> Option<()> {
        if lake.len() != self.span.len() || map.len() != self.span.len() {
            return None;
        }
        let mut apply = |cell: usize| {
            let index = cell - self.span.start;
            if lake[index] != 0 && map[index] == empty {
                map[index] = water;
            }
        };
        match self.cells {
            WaterCells::All => {
                for cell in self.span.clone() {
                    apply(cell);
                }
            }
            WaterCells::Rectangles(rects) => {
                for r in rects.chunks_exact(4) {
                    if r[0] > r[2] || r[1] > r[3] {
                        continue;
                    }
                    for x in r[0]..=r[2] {
                        for y in r[1]..=r[3] {
                            apply(y as usize * self.grid.width() + x as usize);
                        }
                    }
                }
            }
            WaterCells::Points(points) => {
                for &p in points {
                    apply(p as usize);
                }
            }
        }
        Some(())
    }
}

pub fn paint_water(
    grid: Grid,
    cells: WaterCells<'_>,
    lake: &[u8],
    map: &mut [i32],
    empty: i32,
    water: i32,
) -> Option<()> {
    if lake.len() != grid.area() || map.len() != grid.area() {
        return None;
    }
    let plan = WaterPlan::new(grid, cells)?;
    let span = plan.span();
    plan.paint(&lake[span.clone()], &mut map[span], empty, water)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_eligibility_mask_preserves_walls_and_existing_water() {
        let grid = Grid::new(3, 3).unwrap();
        for mask in 0u32..512 {
            let lake: Vec<_> = (0..9).map(|i| u8::from(mask & (1 << i) != 0)).collect();
            let initial = [0, 7, 7, 0, 3, 0, 0, 0, 0];
            let mut expected = initial;
            for i in 0..9 {
                if lake[i] != 0 && expected[i] == 0 {
                    expected[i] = 3;
                }
            }
            for cells in [
                WaterCells::All,
                WaterCells::Rectangles(&[0, 0, 1, 2, 1, 0, 2, 2]),
                WaterCells::Points(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 3, 4]),
            ] {
                let mut map = initial;
                paint_water(grid, cells, &lake, &mut map, 0, 3).unwrap();
                assert_eq!(map, expected);
            }
        }
    }

    #[test]
    fn compact_window_preserves_gaps_and_order() {
        let grid = Grid::new(10, 10).unwrap();
        let plan = WaterPlan::new(grid, WaterCells::Rectangles(&[2, 3, 3, 4])).unwrap();
        assert_eq!(plan.span(), 32..44);
        let mut map = [0; 12];
        plan.paint(&[1; 12], &mut map, 0, 3).unwrap();
        assert_eq!(map, [3, 3, 0, 0, 0, 0, 0, 0, 0, 0, 3, 3]);
    }

    #[test]
    fn invalid_inputs_do_not_partially_paint() {
        let grid = Grid::new(3, 3).unwrap();
        let mut map = [0; 9];
        for cells in [
            WaterCells::Points(&[0, 9]),
            WaterCells::Rectangles(&[0, 0, 1, 1, -1, 0, 1, 2]),
            WaterCells::Rectangles(&[0, 0, 3, 2]),
        ] {
            assert!(paint_water(grid, cells, &[1; 9], &mut map, 0, 3).is_none());
            assert_eq!(map, [0; 9]);
        }
        paint_water(
            grid,
            WaterCells::Rectangles(&[2, 2, 1, 1]),
            &[1; 9],
            &mut map,
            0,
            3,
        )
        .unwrap();
        assert_eq!(map, [0; 9]);
    }
}
