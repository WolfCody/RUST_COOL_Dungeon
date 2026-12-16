// SPDX-License-Identifier: GPL-3.0-or-later
//
// Port of Shattered Pixel Dungeon's ShadowCaster recursive-shadowcasting
// algorithm. Preserve upstream attribution in the repository license files.

//! Grid-based field-of-view using recursive shadowcasting.
//!
//! The algorithm follows the eight-octant scan order and rounding rules of
//! Shattered Pixel Dungeon's legacy ShadowCaster. Blocking tiles themselves
//! remain visible; they hide cells behind them. Cells outside the finite map
//! are treated as blocking, avoiding the array-boundary exception used by the
//! old Java implementation.

use crate::geometry::PointI;
use crate::grid::GridSize;

/// The legacy shadowcaster clamps all view distances to this limit.
pub const MAX_SHADOW_DISTANCE: usize = 20;

/// Errors returned by cast_shadow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowCastError {
    FieldOfViewLengthMismatch { expected: usize, actual: usize },
    BlockingLengthMismatch { expected: usize, actual: usize },
    OriginOutOfBounds { x: i32, y: i32 },
}

impl core::fmt::Display for ShadowCastError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::FieldOfViewLengthMismatch { expected, actual } => write!(
                f,
                "field-of-view buffer has {actual} cells; expected {expected}"
            ),
            Self::BlockingLengthMismatch { expected, actual } => {
                write!(f, "blocking map has {actual} cells; expected {expected}")
            }
            Self::OriginOutOfBounds { x, y } => {
                write!(f, "field-of-view origin ({x}, {y}) is outside the map")
            }
        }
    }
}

impl std::error::Error for ShadowCastError {}

/// Computes visible cells from origin into field_of_view.
///
/// This ports the recursive shadowcasting algorithm used by Shattered Pixel
/// Dungeon. The source cell is visible, blocking cells are visible, and cells
/// shadowed by blocking cells are hidden.
///
/// Distance is clamped to 0..=MAX_SHADOW_DISTANCE. A negative value therefore
/// reveals only the source cell. Both slices must have exactly grid.area()
/// entries.
///
/// Unlike the old Java implementation, coordinates outside the map are
/// treated as opaque rather than raising an exception and clearing the entire
/// field of view. Edge-origin calls are consequently deterministic and safe.
pub fn cast_shadow(
    grid: GridSize,
    origin: PointI,
    field_of_view: &mut [bool],
    blocking: &[bool],
    distance: i32,
) -> Result<(), ShadowCastError> {
    let area = grid.area();

    if field_of_view.len() != area {
        return Err(ShadowCastError::FieldOfViewLengthMismatch {
            expected: area,
            actual: field_of_view.len(),
        });
    }
    if blocking.len() != area {
        return Err(ShadowCastError::BlockingLengthMismatch {
            expected: area,
            actual: blocking.len(),
        });
    }

    let origin_x = usize::try_from(origin.x).ok();
    let origin_y = usize::try_from(origin.y).ok();
    let Some(origin_index) = origin_x
        .zip(origin_y)
        .and_then(|(x, y)| grid.index_of(x, y))
    else {
        return Err(ShadowCastError::OriginOutOfBounds {
            x: origin.x,
            y: origin.y,
        });
    };

    field_of_view.fill(false);
    field_of_view[origin_index] = true;

    let distance = distance.clamp(0, MAX_SHADOW_DISTANCE as i32) as usize;
    if distance == 0 {
        return Ok(());
    }

    // Preserve the same eight octants and scan order as the legacy Java code.
    let octants = [
        (1, -1, false),
        (-1, 1, true),
        (1, 1, true),
        (1, 1, false),
        (-1, 1, false),
        (1, -1, true),
        (-1, -1, true),
        (-1, -1, false),
    ];

    for (mirror_x, mirror_y, mirror_xy) in octants {
        scan_octant(
            grid,
            origin,
            field_of_view,
            blocking,
            distance,
            1,
            0.0,
            1.0,
            mirror_x,
            mirror_y,
            mirror_xy,
        );
    }

    Ok(())
}

/// Returns the legacy circular-FOV rounding value for one row.
///
#[inline]
fn rounded_row_limit(distance: usize, row: usize) -> i32 {
    if distance == 2 && row == 2 {
        // At range two the legacy algorithm deliberately fills the corners.
        return 2;
    }

    circular_row_limit(distance, row)
}

/// Unmodified circular extent used by the campaign's search and discovery
/// callers. Unlike the shadow scan, this table has no range-two corner fill.
pub fn circular_row_limit(distance: usize, row: usize) -> i32 {
    if distance == 0 || distance > MAX_SHADOW_DISTANCE || row > distance {
        return 0;
    }
    // Build the same immutable table as ShadowCaster once, outside the octant loop.
    const N: usize = MAX_SHADOW_DISTANCE + 1;
    static ROUNDING: std::sync::OnceLock<[[i32; N]; N]> = std::sync::OnceLock::new();
    ROUNDING.get_or_init(|| {
        let mut table = [[0; N]; N];
        for (distance, limits) in table.iter_mut().enumerate().skip(1) {
            let d = distance as f64;
            for (row, limit) in limits.iter_mut().enumerate().take(distance + 1) {
                let projected = d * (row as f64 / (d + 0.5)).asin().cos();
                *limit = row.min(projected.round() as usize) as i32;
            }
        }
        table
    })[distance][row]
}

#[allow(clippy::too_many_arguments)]
fn scan_octant(
    grid: GridSize,
    origin: PointI,
    field_of_view: &mut [bool],
    blocking: &[bool],
    distance: usize,
    mut row: i32,
    mut left_slope: f64,
    right_slope: f64,
    mirror_x: i32,
    mirror_y: i32,
    mirror_xy: bool,
) {
    let mut in_blocking = false;

    while row <= distance as i32 {
        if right_slope < left_slope {
            return;
        }

        // Half-cell offsets deliberately match the original implementation.
        let start = if left_slope == 0.0 {
            0
        } else {
            (((row as f64 - 0.5) * left_slope + 0.499).floor()) as i32
        };

        let row_limit = rounded_row_limit(distance, row as usize);
        let end = if right_slope == 1.0 {
            row_limit
        } else {
            row_limit.min((((row as f64 + 0.5) * right_slope - 0.499).ceil()) as i32)
        };

        for column in start..=end {
            // Preserve the legacy slope check at the right edge of a blocker.
            if column == end
                && in_blocking
                && (((row as f64 - 0.5) * right_slope - 0.499).ceil() as i32) != end
            {
                break;
            }

            let (cell_x, cell_y) = if mirror_xy {
                (
                    origin.x as i64 + i64::from(mirror_y) * i64::from(row),
                    origin.y as i64 + i64::from(mirror_x) * i64::from(column),
                )
            } else {
                (
                    origin.x as i64 + i64::from(mirror_x) * i64::from(column),
                    origin.y as i64 + i64::from(mirror_y) * i64::from(row),
                )
            };

            // The Java caller relies on solid map borders to avoid out-of-range
            // accesses. Here, off-map cells are explicitly treated as opaque.
            let cell_index = usize::try_from(cell_x)
                .ok()
                .zip(usize::try_from(cell_y).ok())
                .and_then(|(x, y)| grid.index_of(x, y));

            let cell_is_blocking = if let Some(index) = cell_index {
                field_of_view[index] = true;
                blocking[index]
            } else {
                true
            };

            if cell_is_blocking {
                if !in_blocking {
                    in_blocking = true;

                    // Start a deeper scan ending at this cell's left edge.
                    if column != start {
                        scan_octant(
                            grid,
                            origin,
                            field_of_view,
                            blocking,
                            distance,
                            row + 1,
                            left_slope,
                            (column as f64 - 0.5) / (row as f64 + 0.5),
                            mirror_x,
                            mirror_y,
                            mirror_xy,
                        );
                    }
                }
            } else if in_blocking {
                in_blocking = false;

                // Restrict future rows to the left edge of the visible cell.
                left_slope = (column as f64 - 0.5) / (row as f64 - 0.5);
            }
        }

        if in_blocking {
            return;
        }

        row += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(grid: GridSize, x: usize, y: usize) -> usize {
        grid.index_of(x, y).unwrap()
    }

    #[test]
    fn open_map_fov_is_symmetric_and_uses_rounded_circular_extent() {
        let grid = GridSize::new(11, 11).unwrap();
        let mut fov = vec![false; grid.area()];
        let blocking = vec![false; grid.area()];

        cast_shadow(grid, PointI::new(5, 5), &mut fov, &blocking, 3).unwrap();

        assert!(fov[index(grid, 5, 5)]);
        assert!(fov[index(grid, 8, 7)]);
        assert!(!fov[index(grid, 8, 8)]);

        for y in 0..grid.height() {
            for x in 0..grid.width() {
                assert_eq!(
                    fov[index(grid, x, y)],
                    fov[index(grid, 10 - x, y)],
                    "horizontal asymmetry at ({x}, {y})"
                );
                assert_eq!(
                    fov[index(grid, x, y)],
                    fov[index(grid, x, 10 - y)],
                    "vertical asymmetry at ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn blocking_cell_is_visible_but_hides_cells_behind_it() {
        let grid = GridSize::new(11, 11).unwrap();
        let mut fov = vec![false; grid.area()];
        let mut blocking = vec![false; grid.area()];
        blocking[index(grid, 6, 5)] = true;

        cast_shadow(grid, PointI::new(5, 5), &mut fov, &blocking, 4).unwrap();

        assert!(fov[index(grid, 6, 5)], "the wall itself remains visible");
        assert!(
            !fov[index(grid, 7, 5)],
            "the wall occludes the tile behind it"
        );
    }

    #[test]
    fn distance_two_keeps_the_legacy_corner_fill_exception() {
        let grid = GridSize::new(7, 7).unwrap();
        let mut fov = vec![false; grid.area()];
        let blocking = vec![false; grid.area()];

        cast_shadow(grid, PointI::new(3, 3), &mut fov, &blocking, 2).unwrap();

        assert!(fov[index(grid, 5, 5)]);
    }

    #[test]
    fn distance_is_clamped_to_the_legacy_maximum() {
        let grid = GridSize::new(45, 45).unwrap();
        let mut fov = vec![false; grid.area()];
        let blocking = vec![false; grid.area()];

        cast_shadow(grid, PointI::new(22, 22), &mut fov, &blocking, 100).unwrap();

        assert!(fov[index(grid, 42, 22)]);
        assert!(!fov[index(grid, 43, 22)]);
    }

    #[test]
    fn edge_origins_are_safe_and_reveal_the_in_bounds_region() {
        let grid = GridSize::new(5, 5).unwrap();
        let mut fov = vec![false; grid.area()];
        let blocking = vec![false; grid.area()];

        cast_shadow(
            grid,
            PointI::new(0, 0),
            &mut fov,
            &blocking,
            MAX_SHADOW_DISTANCE as i32,
        )
        .unwrap();

        assert!(fov[index(grid, 0, 0)]);
        assert!(fov[index(grid, 1, 0)]);
        assert!(fov[index(grid, 0, 1)]);
        assert_eq!(fov.len(), 25);
    }

    #[test]
    fn invalid_buffers_and_origin_return_errors() {
        let grid = GridSize::new(2, 2).unwrap();
        let mut fov = [false; 4];

        assert_eq!(
            cast_shadow(grid, PointI::new(0, 0), &mut fov[..3], &[false; 4], 1),
            Err(ShadowCastError::FieldOfViewLengthMismatch {
                expected: 4,
                actual: 3
            })
        );
        assert_eq!(
            cast_shadow(grid, PointI::new(0, 0), &mut fov, &[false; 3], 1),
            Err(ShadowCastError::BlockingLengthMismatch {
                expected: 4,
                actual: 3
            })
        );
        assert_eq!(
            cast_shadow(grid, PointI::new(-1, 0), &mut fov, &[false; 4], 1),
            Err(ShadowCastError::OriginOutOfBounds { x: -1, y: 0 })
        );
    }

    #[test]
    fn negative_distance_reveals_only_the_source_cell() {
        let grid = GridSize::new(3, 3).unwrap();
        let mut fov = vec![true; grid.area()];
        let blocking = vec![false; grid.area()];

        cast_shadow(grid, PointI::new(1, 1), &mut fov, &blocking, -5).unwrap();

        assert_eq!(
            fov,
            vec![false, false, false, false, true, false, false, false, false]
        );
    }
}
