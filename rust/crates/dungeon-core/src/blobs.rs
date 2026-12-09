// SPDX-License-Identifier: GPL-3.0-or-later
//
// Blob field evolution adapted from Shattered Pixel Dungeon Blob.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic tile-field simulation used by gas, fire, and other blobs.
//!
//! This module ports the shared Blob storage, area tracking, evolution,
//! clearing, and compact save-payload rules. Concrete blob subclasses still
//! provide their own effects, terrain flags, visuals, and save adapters.
//! All coordinates are logical integer-grid cells; rendering is not involved.

use crate::geometry::{PointI, RectI};
use crate::grid::Grid;

/// Errors returned by checked blob-field operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlobError {
    /// The field buffers do not match the supplied grid.
    GridSizeMismatch,
    /// The blocking mask does not describe every grid cell.
    BlockingMaskLengthMismatch,
    /// A requested cell is outside the grid.
    CellOutOfBounds,
}

impl core::fmt::Display for BlobError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::GridSizeMismatch => f.write_str("blob buffers do not match grid size"),
            Self::BlockingMaskLengthMismatch => {
                f.write_str("blocking mask does not match grid size")
            }
            Self::CellOutOfBounds => f.write_str("blob cell is outside the grid"),
        }
    }
}

impl std::error::Error for BlobError {}

/// Compact representation matching Blob's start, length, and cur keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlobSnapshot {
    /// Original full-grid buffer length.
    pub length: usize,
    /// First cell represented by values.
    pub start: usize,
    /// Trimmed contiguous current-volume values.
    pub values: Vec<i32>,
}

/// Result of one actor tick of a blob field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlobTick {
    /// Total volume after the evolution step.
    pub volume: i32,
    /// Active half-open rectangle after evolution.
    pub area: RectI,
    /// Whether the empty-field cleanup branch ran.
    pub cleared: bool,
}

/// Shared simulation state for one concrete blob type.
///
/// current is the visible/current map and next is the evolution target.
/// Buffers swap after every active tick, matching the Java implementation.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BlobField {
    volume: i32,
    current: Vec<i32>,
    next: Vec<i32>,
    area: RectI,
}

/// A value in the terrain blocking mask consumed by blob evolution.
pub trait SolidMaskValue {
    /// Returns whether this cell blocks blob diffusion.
    fn is_solid(&self) -> bool;
}

impl SolidMaskValue for bool {
    fn is_solid(&self) -> bool {
        *self
    }
}

impl SolidMaskValue for u8 {
    fn is_solid(&self) -> bool {
        *self != 0
    }
}

/// Evolves the shared Blob diffusion rule directly over caller-owned buffers.
///
/// The function performs one complete field tick without allocating or
/// copying the current/next cell maps. It is intended for coarse-grained
/// platform adapters: pass the current map, next map, solid mask and active
/// rectangle once, then keep actor/terrain side effects in the game layer.
///
/// The active rectangle expands while scanning, matching Java's mutable
/// `Rect` loops. When the supplied rectangle is empty, it is rebuilt from
/// non-zero current cells just as `Blob.setupArea()` does before evolution.
pub fn evolve_blob_buffers<S: SolidMaskValue>(
    grid: Grid,
    current: &[i32],
    next: &mut [i32],
    solid: &[S],
    mut area: RectI,
) -> Result<BlobTick, BlobError> {
    if current.len() != grid.area() || next.len() != grid.area() {
        return Err(BlobError::GridSizeMismatch);
    }
    if solid.len() != grid.area() {
        return Err(BlobError::BlockingMaskLengthMismatch);
    }

    if area.is_empty() {
        for (cell, value) in current.iter().enumerate() {
            if *value != 0 {
                area.include_point(PointI::new(
                    (cell % grid.width()) as i32,
                    (cell / grid.width()) as i32,
                ));
            }
        }
    }

    let width = grid.width() as i32;
    let height = grid.height() as i32;
    let mut volume = 0_i32;
    let mut y = area.top.wrapping_sub(1);

    while y <= area.bottom {
        let mut x = area.left.wrapping_sub(1);
        while x <= area.right {
            if x >= 0 && y >= 0 && x < width && y < height {
                let cell = y as usize * grid.width() + x as usize;
                if BlobField::inside_map(grid, cell) {
                    if !solid[cell].is_solid() {
                        let mut count = 1_i32;
                        let mut sum = current[cell];

                        if x > area.left && !solid[cell - 1].is_solid() {
                            sum = sum.wrapping_add(current[cell - 1]);
                            count += 1;
                        }
                        if x < area.right && !solid[cell + 1].is_solid() {
                            sum = sum.wrapping_add(current[cell + 1]);
                            count += 1;
                        }
                        if y > area.top && !solid[cell - grid.width()].is_solid() {
                            sum = sum.wrapping_add(current[cell - grid.width()]);
                            count += 1;
                        }
                        if y < area.bottom && !solid[cell + grid.width()].is_solid() {
                            sum = sum.wrapping_add(current[cell + grid.width()]);
                            count += 1;
                        }

                        let value = if sum >= count { sum / count - 1 } else { 0 };
                        next[cell] = value;

                        if value > 0 {
                            if y < area.top {
                                area.top = y;
                            } else if y >= area.bottom {
                                area.bottom = y + 1;
                            }
                            if x < area.left {
                                area.left = x;
                            } else if x >= area.right {
                                area.right = x + 1;
                            }
                        }

                        volume = volume.wrapping_add(value);
                    } else {
                        next[cell] = 0;
                    }
                }
            }
            x = x.wrapping_add(1);
        }
        y = y.wrapping_add(1);
    }

    Ok(BlobTick {
        volume,
        area,
        cleared: false,
    })
}

impl BlobField {
    /// Creates an empty field with buffers sized for grid.
    pub fn new(grid: Grid) -> Self {
        Self {
            volume: 0,
            current: vec![0; grid.area()],
            next: vec![0; grid.area()],
            area: RectI::default(),
        }
    }

    /// Returns the aggregate field volume.
    pub const fn volume(&self) -> i32 {
        self.volume
    }

    /// Returns the current tile values.
    pub fn current(&self) -> &[i32] {
        &self.current
    }

    /// Returns the active half-open rectangle.
    pub const fn area(&self) -> RectI {
        self.area
    }

    /// Adds amount to one cell, creating the buffers on first use.
    pub fn seed(&mut self, grid: Grid, cell: usize, amount: i32) -> Result<(), BlobError> {
        if cell >= grid.area() {
            return Err(BlobError::CellOutOfBounds);
        }
        if self.current.is_empty() && self.next.is_empty() {
            self.current.resize(grid.area(), 0);
            self.next.resize(grid.area(), 0);
        }
        self.ensure_grid(grid)?;
        self.current[cell] = self.current[cell].wrapping_add(amount);
        self.volume = self.volume.wrapping_add(amount);
        let x = (cell % grid.width()) as i32;
        let y = (cell / grid.width()) as i32;
        self.area.include_point(PointI::new(x, y));
        Ok(())
    }

    /// Removes the current value at a cell and adjusts aggregate volume.
    ///
    /// Like the legacy method, clearing an empty field is a no-op.
    pub fn clear(&mut self, cell: usize) -> Result<(), BlobError> {
        if self.volume == 0 {
            return Ok(());
        }
        if cell >= self.current.len() {
            return Err(BlobError::CellOutOfBounds);
        }
        self.volume = self.volume.wrapping_sub(self.current[cell]);
        self.current[cell] = 0;
        Ok(())
    }

    /// Resets both buffers and the active rectangle for a new grid.
    pub fn fully_clear(&mut self, grid: Grid) {
        self.volume = 0;
        self.area.clear();
        self.current = vec![0; grid.area()];
        self.next = vec![0; grid.area()];
    }

    /// Rebuilds the active rectangle from every non-zero current cell.
    pub fn setup_area(&mut self, grid: Grid) -> Result<(), BlobError> {
        self.ensure_grid(grid)?;
        self.area.clear();
        for (cell, value) in self.current.iter().enumerate() {
            if *value != 0 {
                self.area.include_point(PointI::new(
                    (cell % grid.width()) as i32,
                    (cell / grid.width()) as i32,
                ));
            }
        }
        Ok(())
    }

    /// Advances one Blob actor tick using the Level solid-cell mask.
    ///
    /// The playable map excludes the outer tile ring, matching Level.insideMap.
    /// The update rectangle is intentionally expanded while iterating, as in
    /// Java's mutable Rect implementation.
    pub fn tick(&mut self, grid: Grid, solid: &[bool]) -> Result<BlobTick, BlobError> {
        self.ensure_grid(grid)?;
        if solid.len() != grid.area() {
            return Err(BlobError::BlockingMaskLengthMismatch);
        }

        if self.volume > 0 {
            let report =
                evolve_blob_buffers(grid, &self.current, &mut self.next, solid, self.area)?;
            self.volume = report.volume;
            self.area = report.area;
            core::mem::swap(&mut self.current, &mut self.next);
            Ok(report)
        } else {
            let cleared = !self.area.is_empty();
            if cleared {
                self.area.clear();
                self.next.copy_from_slice(&self.current);
            }
            Ok(BlobTick {
                volume: self.volume,
                area: self.area,
                cleared,
            })
        }
    }

    /// Builds the compact payload written by Java Blob.storeInBundle.
    ///
    /// The payload is omitted when volume is zero.
    pub fn snapshot(&self) -> Option<BlobSnapshot> {
        if self.volume <= 0 || self.current.is_empty() {
            return None;
        }
        let start = self.current.iter().position(|value| *value > 0)?;
        let end = self.current.iter().rposition(|value| *value > 0)?;
        Some(BlobSnapshot {
            length: self.current.len(),
            start,
            values: self.current[start..=end].to_vec(),
        })
    }

    /// Restores a compact Java-compatible payload into a grid-sized field.
    pub fn restore(grid: Grid, snapshot: &BlobSnapshot) -> Result<Self, BlobError> {
        let Some(end) = snapshot.start.checked_add(snapshot.values.len()) else {
            return Err(BlobError::GridSizeMismatch);
        };
        if snapshot.length != grid.area()
            || snapshot.start > snapshot.length
            || end > snapshot.length
        {
            return Err(BlobError::GridSizeMismatch);
        }

        let mut field = Self::new(grid);
        for (offset, value) in snapshot.values.iter().copied().enumerate() {
            let cell = snapshot.start + offset;
            field.current[cell] = value;
            field.volume = field.volume.wrapping_add(value);
        }
        Ok(field)
    }

    fn ensure_grid(&self, grid: Grid) -> Result<(), BlobError> {
        if self.current.len() == grid.area() && self.next.len() == grid.area() {
            Ok(())
        } else {
            Err(BlobError::GridSizeMismatch)
        }
    }

    fn inside_map(grid: Grid, cell: usize) -> bool {
        let Some((x, y)) = grid.coordinates_of(cell) else {
            return false;
        };
        x > 0 && x + 1 < grid.width() && y > 0 && y + 1 < grid.height()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::new(7, 7).expect("valid test grid")
    }

    #[test]
    fn seed_tracks_volume_and_half_open_area() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 4, 12).unwrap();

        assert_eq!(field.volume(), 12);
        assert_eq!(field.current()[25], 12);
        assert_eq!(field.area(), RectI::new(4, 3, 5, 4));
    }

    #[test]
    fn evolution_spreads_inside_playable_map_and_swaps_buffers() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 3, 9).unwrap();
        let solid = [false; 49];

        let report = field.tick(grid, &solid).unwrap();
        assert_eq!(report.volume, 5);
        assert_eq!(field.current().iter().sum::<i32>(), report.volume);
        assert_eq!(field.current()[24], 0);
        assert!(field.current().iter().any(|value| *value > 0));
    }

    #[test]
    fn solid_cells_block_evolution_and_are_cleared_in_next_buffer() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 3, 9).unwrap();
        let mut solid = [false; 49];
        solid[3 * 7 + 4] = true;

        field.tick(grid, &solid).unwrap();
        assert_eq!(field.current()[25], 0);
    }

    #[test]
    fn outer_border_is_never_evolved() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 1, 20).unwrap();
        let solid = [false; 49];

        field.tick(grid, &solid).unwrap();
        assert_eq!(field.current()[1], 0);
        assert_eq!(field.current()[8], 5);
        assert_eq!(field.volume(), 5);
    }

    #[test]
    fn caller_owned_buffers_match_blob_field_tick_without_full_map_copy() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 3, 9).unwrap();
        field.next.fill(37);

        let mut expected = field.clone();
        let expected_report = expected.tick(grid, &[false; 49]).unwrap();

        let mut next = vec![37; grid.area()];
        let report =
            evolve_blob_buffers(grid, field.current(), &mut next, &[false; 49], field.area())
                .unwrap();

        assert_eq!(report, expected_report);
        assert_eq!(next, expected.current());
    }

    #[test]
    fn caller_owned_buffers_rebuild_an_empty_active_area_before_evolution() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 3, 9).unwrap();
        field.area.clear();

        let mut expected = field.clone();
        let expected_report = expected.tick(grid, &[false; 49]).unwrap();

        let mut next = vec![0; grid.area()];
        let report = evolve_blob_buffers(
            grid,
            field.current(),
            &mut next,
            &[false; 49],
            RectI::default(),
        )
        .unwrap();

        assert_eq!(report, expected_report);
        assert_eq!(next, expected.current());
    }

    #[test]
    fn jni_byte_blocking_mask_matches_rust_boolean_mask() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 3 * 7 + 3, 24).unwrap();

        let mut bool_mask = [false; 49];
        bool_mask[3 * 7 + 4] = true;
        let mut jni_mask = [0_u8; 49];
        jni_mask[3 * 7 + 4] = 1;

        let mut bool_next = vec![0; grid.area()];
        let mut jni_next = vec![0; grid.area()];
        let bool_tick = evolve_blob_buffers(
            grid,
            field.current(),
            &mut bool_next,
            &bool_mask,
            field.area(),
        )
        .unwrap();
        let jni_tick = evolve_blob_buffers(
            grid,
            field.current(),
            &mut jni_next,
            &jni_mask,
            field.area(),
        )
        .unwrap();

        assert_eq!(jni_tick, bool_tick);
        assert_eq!(jni_next, bool_next);
    }

    #[test]
    fn caller_owned_buffers_reject_mismatched_storage() {
        let grid = grid();
        let mut next = vec![0; grid.area()];
        assert_eq!(
            evolve_blob_buffers(grid, &[0; 48], &mut next, &[false; 49], RectI::default()),
            Err(BlobError::GridSizeMismatch)
        );
        assert_eq!(
            evolve_blob_buffers(grid, &[0; 49], &mut next, &[false; 48], RectI::default()),
            Err(BlobError::BlockingMaskLengthMismatch)
        );
    }

    #[test]
    fn compact_snapshot_round_trips_values_and_volume() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 10, 4).unwrap();
        field.seed(grid, 30, 7).unwrap();

        let snapshot = field.snapshot().unwrap();
        assert_eq!(snapshot.start, 10);
        assert_eq!(snapshot.length, 49);
        assert_eq!(snapshot.values.len(), 21);
        assert_eq!(snapshot.values.first(), Some(&4));
        assert_eq!(snapshot.values.last(), Some(&7));

        let restored = BlobField::restore(grid, &snapshot).unwrap();
        assert_eq!(restored.volume(), 11);
        assert_eq!(restored.current(), field.current());
    }

    #[test]
    fn clearing_last_volume_resets_area_on_next_tick() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        field.seed(grid, 24, 5).unwrap();
        field.clear(24).unwrap();

        let report = field.tick(grid, &[false; 49]).unwrap();
        assert!(report.cleared);
        assert_eq!(report.area, RectI::default());
        assert_eq!(field.volume(), 0);
    }

    #[test]
    fn invalid_inputs_are_reported_without_indexing_panics() {
        let grid = grid();
        let mut field = BlobField::new(grid);
        assert_eq!(field.seed(grid, 49, 1), Err(BlobError::CellOutOfBounds));
        assert_eq!(
            field.tick(grid, &[false; 48]),
            Err(BlobError::BlockingMaskLengthMismatch)
        );
        field.seed(grid, 0, 1).unwrap();
        assert_eq!(field.clear(49), Err(BlobError::CellOutOfBounds));
    }
}
