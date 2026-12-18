// SPDX-License-Identifier: GPL-3.0-or-later
//! Temporary destructible obstacles in the isolated Wolf Haven drive.
//! The driving grid belongs to the vehicle. Never write the campaign Level.
use crate::destruction::{Breakable, Change, Contact, Material};
use crate::fragments::{Debris, DEBRIS_CAPACITY, DEBRIS_STRIDE};
use crate::surface_town::{modern_height, WIDTH};

// First crate is straight ahead of the parked car, one is beside the grocery.
// These positions are not part of older towns or the on-foot collision grid.
const SITES: [(usize, usize); 4] = [(18, 22), (21, 37), (17, 73), (18, 104)];
const STRIDE: usize = 3;
const DEBRIS: usize = 1 + STRIDE * SITES.len();
pub const PROP_HEADER: usize = DEBRIS + 1;
pub const PROP_FLOATS: usize = PROP_HEADER + DEBRIS_CAPACITY * DEBRIS_STRIDE;

pub struct DriveProps {
    crates: [Option<Breakable>; SITES.len()],
    debris: Debris,
}

impl DriveProps {
    /// Only empty cells in the private collision grid can become props.
    pub fn place(grid: &mut [u8], width: usize, height: usize) -> Option<Self> {
        if width != WIDTH || !modern_height(height) || grid.len() != WIDTH * height {
            return None;
        }
        let crates = SITES.map(|(x, y)| {
            let cell = x + WIDTH * y;
            if grid[cell] != 0 {
                return None;
            }
            grid[cell] = 1;
            Some(Breakable::new(cell, Material::WoodenCrate))
        });
        Some(Self {
            crates,
            debris: Debris::default(),
        })
    }

    /// Consume only the first blocking contact. A caller must recheck the
    /// complete footprint before allowing movement through the opened cell.
    pub fn impact(
        &mut self,
        grid: &mut [u8],
        cell: usize,
        closing: f32,
        direction: [f32; 2],
    ) -> Change {
        if grid.get(cell) != Some(&1) {
            return Change::Unchanged;
        }
        let Some(prop) = self.crates.iter_mut().flatten().find(|p| p.cell == cell) else {
            return Change::Unchanged;
        };
        let change = prop.apply(Contact::Vehicle(closing));
        if change == Change::Cleared {
            grid[cell] = 0;
            self.debris
                .burst_crate(cell % WIDTH, cell / WIDTH, direction);
        }
        change
    }

    pub fn tick(&mut self, grid: &[u8]) {
        if !self.debris.is_empty() {
            let wall =
                |x, y| x >= WIDTH || y >= grid.len() / WIDTH || grid.get(x + y * WIDTH) != Some(&0);
            self.debris.tick(wall);
        }
    }

    /// Append complete poses to the existing car frame. Counts bound all
    /// reads, so a frame without debris never transfers the inactive tail.
    pub fn write(&self, out: &mut [f32], alpha: f32) -> usize {
        if out.len() < PROP_FLOATS {
            return 0;
        }
        let mut count = 0;
        for prop in self.crates.iter().flatten().filter(|p| p.visible()) {
            let offset = 1 + count * STRIDE;
            out[offset] = (prop.cell % WIDTH) as f32 + 0.5;
            out[offset + 1] = (prop.cell / WIDTH) as f32 + 0.5;
            out[offset + 2] = prop.stage() as u8 as f32;
            count += 1;
        }
        out[0] = count as f32;
        let chips = self.debris.write(&mut out[DEBRIS + 1..], alpha);
        out[DEBRIS] = chips as f32;
        DEBRIS + 1 + chips * DEBRIS_STRIDE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_town::HEIGHT;

    #[test]
    fn occupied_sites_legacy_maps_and_non_props_remain_unchanged() {
        let mut old = vec![0; WIDTH * 19];
        assert!(DriveProps::place(&mut old, WIDTH, 19).is_none());
        assert!(old.iter().all(|&v| v == 0));
        let mut grid = vec![0; WIDTH * HEIGHT];
        let cell = 18 + 22 * WIDTH;
        grid[cell] = 1;
        let mut course = DriveProps::place(&mut grid, WIDTH, HEIGHT).unwrap();
        for i in [cell, usize::MAX] {
            let result = course.impact(&mut grid, i, 30., [1., 0.]);
            assert_eq!(result, Change::Unchanged);
        }
        let mut frame = [-1.; PROP_FLOATS];
        assert_eq!(course.write(&mut frame, 0.), DEBRIS + 1);
        assert_eq!(frame[0], 3.);
        assert_eq!(frame[DEBRIS], 0.);
        assert_eq!(frame[DEBRIS + 1], -1.);
        assert_eq!(grid[cell], 1);
    }

    #[test]
    fn dents_block_and_collapse_opens_one_cell_even_when_the_pool_wraps() {
        let mut grid = vec![0; WIDTH * HEIGHT];
        let mut course = DriveProps::place(&mut grid, WIDTH, HEIGHT).unwrap();
        let mut frame = [0.; PROP_FLOATS];
        for (x, y) in SITES {
            let cell = x + WIDTH * y;
            let hit = |p: &mut DriveProps, g: &mut [u8]| p.impact(g, cell, 2., [1., 0.]);
            assert_eq!(hit(&mut course, &mut grid), Change::Dented);
            assert_eq!(grid[cell], 1);
            course.write(&mut frame, 1.);
            assert_eq!(frame[3], 1.);
            assert_eq!(hit(&mut course, &mut grid), Change::Cleared);
            assert_eq!(hit(&mut course, &mut grid), Change::Unchanged);
            assert_eq!(grid[cell], 0);
        }
        assert_eq!(course.write(&mut frame, 1.), PROP_FLOATS);
        assert_eq!(frame[0], 0.);
        assert_eq!(frame[DEBRIS], 24.);
        for _ in 0..240 {
            course.tick(&grid);
        }
        assert_eq!(course.write(&mut frame, 1.), DEBRIS + 1);
        assert_eq!(frame[DEBRIS], 0.);
        assert!(grid.iter().all(|&v| v == 0));
    }
}
