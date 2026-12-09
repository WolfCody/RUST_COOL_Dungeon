//! Recursive shadowcasting field-of-view port.
//!
//! Adapted from the legacy Shattered Pixel Dungeon ShadowCaster algorithm.
//! Copyright notices and GPL-3.0-or-later terms are retained by the source
//! repository. This implementation is platform-independent and does not
//! depend on LibGDX or Android.
//!
//! The octant order, slope rules, circular rounding table, and the special
//! two-cell visibility corner rule mirror the Java implementation.

/// Maximum visibility distance supported by the legacy algorithm.
pub const MAX_DISTANCE: usize = 20;

/// Errors raised while calculating a field of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowCastError {
    EmptyDimensions,
    DimensionOverflow,
    BufferLengthMismatch {
        expected: usize,
        field_of_view: usize,
        blocking: usize,
    },
    OriginOutOfBounds {
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    },
    ScanOutOfBounds {
        x: i128,
        y: i128,
        width: usize,
        height: usize,
    },
}

impl core::fmt::Display for ShadowCastError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyDimensions => f.write_str("map dimensions must be non-zero"),
            Self::DimensionOverflow => f.write_str("map area overflows usize"),
            Self::BufferLengthMismatch {
                expected,
                field_of_view,
                blocking,
            } => write!(
                f,
                "FOV/blocking buffers have lengths {field_of_view}/{blocking}; expected {expected}"
            ),
            Self::OriginOutOfBounds {
                x,
                y,
                width,
                height,
            } => write!(
                f,
                "FOV origin ({x}, {y}) is outside the map ({width} x {height})"
            ),
            Self::ScanOutOfBounds {
                x,
                y,
                width,
                height,
            } => write!(
                f,
                "shadowcasting reached ({x}, {y}) outside the map ({width} x {height})"
            ),
        }
    }
}

impl std::error::Error for ShadowCastError {}

/// Calculates the visible cells using recursive shadowcasting.
///
/// blocking[index] determines whether a tile blocks vision. Blocking tiles
/// themselves remain visible, but tiles behind them may be hidden.
///
/// The source cell is always visible. Distances above 20 are clamped to 20;
/// zero and negative distances show only the source cell.
///
/// The legacy Java implementation catches an out-of-bounds scan and clears
/// the entire FOV. This API preserves that failure policy safely: on a scan
/// boundary error, field_of_view is cleared and an error is returned.
pub fn cast_shadow(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    field_of_view: &mut [bool],
    blocking: &[bool],
    distance: i32,
) -> Result<(), ShadowCastError> {
    field_of_view.fill(false);

    if width == 0 || height == 0 {
        return Err(ShadowCastError::EmptyDimensions);
    }

    let area = width
        .checked_mul(height)
        .ok_or(ShadowCastError::DimensionOverflow)?;

    if field_of_view.len() != area || blocking.len() != area {
        return Err(ShadowCastError::BufferLengthMismatch {
            expected: area,
            field_of_view: field_of_view.len(),
            blocking: blocking.len(),
        });
    }

    if x >= width || y >= height {
        return Err(ShadowCastError::OriginOutOfBounds {
            x,
            y,
            width,
            height,
        });
    }

    field_of_view[y * width + x] = true;

    let distance = distance.min(MAX_DISTANCE as i32);
    if distance <= 0 {
        return Ok(());
    }

    let distance = distance as usize;
    let mut rounding = rounding_table(distance);
    if distance == 2 {
        // Preserve the legacy special case that fills the visibility corners
        // at distance two, avoiding a disproportionate diagonal-movement penalty.
        rounding[2] = 2;
    }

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
        if let Err(error) = scan_octant(
            distance,
            field_of_view,
            blocking,
            1,
            x,
            y,
            width,
            height,
            0.0,
            1.0,
            mirror_x,
            mirror_y,
            mirror_xy,
            &rounding,
        ) {
            field_of_view.fill(false);
            return Err(error);
        }
    }

    Ok(())
}

/// Returns the maximum visible column for each row at the requested radius.
///
/// This is the same table formula used by the legacy Java implementation:
/// the center of the tested cell is offset by 0.5 tile.
fn rounding_table(distance: usize) -> Vec<usize> {
    let mut rounding = vec![0; distance + 1];

    for row in 1..=distance {
        let ratio = row as f64 / (distance as f64 + 0.5);
        let rounded = (distance as f64 * ratio.asin().cos()).round() as usize;
        rounding[row] = row.min(rounded);
    }

    rounding
}

#[allow(clippy::too_many_arguments)]
fn scan_octant(
    distance: usize,
    fov: &mut [bool],
    blocking: &[bool],
    first_row: usize,
    origin_x: usize,
    origin_y: usize,
    width: usize,
    height: usize,
    mut left_slope: f64,
    mut right_slope: f64,
    mirror_x: i32,
    mirror_y: i32,
    mirror_xy: bool,
    rounding: &[usize],
) -> Result<(), ShadowCastError> {
    let mut in_blocking = false;

    for row in first_row..=distance {
        if right_slope < left_slope {
            return Ok(());
        }

        let start = if left_slope == 0.0 {
            0
        } else {
            (((row as f64 - 0.5) * left_slope + 0.499).floor()) as i32
        };

        let end = if right_slope == 1.0 {
            rounding[row] as i32
        } else {
            let calculated = ((row as f64 + 0.5) * right_slope - 0.499).ceil() as i32;
            (rounding[row] as i32).min(calculated)
        };

        for col in start..=end {
            if col == end
                && in_blocking
                && ((row as f64 - 0.5) * right_slope - 0.499).ceil() as i32 != end
            {
                break;
            }

            let (cell_x, cell_y) = if mirror_xy {
                (
                    origin_x as i128 + i128::from(mirror_y) * row as i128,
                    origin_y as i128 + i128::from(mirror_x) * col as i128,
                )
            } else {
                (
                    origin_x as i128 + i128::from(mirror_x) * col as i128,
                    origin_y as i128 + i128::from(mirror_y) * row as i128,
                )
            };

            let Some(index) = map_index(cell_x, cell_y, width, height) else {
                return Err(ShadowCastError::ScanOutOfBounds {
                    x: cell_x,
                    y: cell_y,
                    width,
                    height,
                });
            };

            // The wall itself is visible; it only blocks cells behind it.
            fov[index] = true;

            if blocking[index] {
                if !in_blocking {
                    in_blocking = true;

                    if col != start {
                        scan_octant(
                            distance,
                            fov,
                            blocking,
                            row + 1,
                            origin_x,
                            origin_y,
                            width,
                            height,
                            left_slope,
                            (col as f64 - 0.5) / (row as f64 + 0.5),
                            mirror_x,
                            mirror_y,
                            mirror_xy,
                            rounding,
                        )?;
                    }
                }
            } else if in_blocking {
                in_blocking = false;
                left_slope = (col as f64 - 0.5) / (row as f64 - 0.5);
            }
        }

        if in_blocking {
            return Ok(());
        }
    }

    Ok(())
}

fn map_index(x: i128, y: i128, width: usize, height: usize) -> Option<usize> {
    if x < 0 || y < 0 || x >= width as i128 || y >= height as i128 {
        return None;
    }

    Some(y as usize * width + x as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast(
        width: usize,
        height: usize,
        x: usize,
        y: usize,
        blocking: &[bool],
        distance: i32,
    ) -> Result<Vec<bool>, ShadowCastError> {
        let mut fov = vec![false; width.saturating_mul(height)];
        cast_shadow(
            x,
            y,
            width,
            height,
            &mut fov,
            blocking,
            distance,
        )?;
        Ok(fov)
    }

    fn index(x: usize, y: usize, width: usize) -> usize {
        y * width + x
    }

    #[test]
    fn source_is_visible_and_open_map_is_symmetric() {
        let (width, height) = (31, 31);
        let blocking = vec![false; width * height];
        let fov = cast(width, height, 15, 15, &blocking, 6).unwrap();

        assert!(fov[index(15, 15, width)]);
        assert!(fov.iter().any(|visible| *visible));

        for y in 0..height {
            for x in 0..width {
                assert_eq!(
                    fov[index(x, y, width)],
                    fov[index(width - 1 - x, y, width)]
                );
                assert_eq!(
                    fov[index(x, y, width)],
                    fov[index(x, height - 1 - y, width)]
                );
            }
        }
    }

    #[test]
    fn blocking_tile_is_visible_but_hides_cells_behind_it() {
        let (width, height) = (15, 15);
        let mut blocking = vec![false; width * height];
        blocking[index(7, 6, width)] = true;

        let fov = cast(width, height, 7, 7, &blocking, 5).unwrap();

        assert!(fov[index(7, 6, width)]);
        assert!(!fov[index(7, 5, width)]);
    }

    #[test]
    fn distance_two_keeps_the_legacy_diagonal_corner_cells() {
        let (width, height) = (11, 11);
        let blocking = vec![false; width * height];
        let fov = cast(width, height, 5, 5, &blocking, 2).unwrap();

        assert!(fov[index(7, 7, width)]);
        assert!(fov[index(3, 3, width)]);
    }

    #[test]
    fn distance_is_clamped_to_the_legacy_maximum() {
        let (width, height) = (51, 51);
        let blocking = vec![false; width * height];
        let fov = cast(width, height, 25, 25, &blocking, 100).unwrap();

        assert!(fov[index(45, 25, width)]);
        assert!(!fov[index(46, 25, width)]);
    }

    #[test]
    fn zero_or_negative_distance_only_shows_the_source() {
        let (width, height) = (9, 9);
        let blocking = vec![false; width * height];

        for distance in [0, -1, -20] {
            let fov = cast(width, height, 4, 4, &blocking, distance).unwrap();
            assert_eq!(fov.iter().filter(|visible| **visible).count(), 1);
            assert!(fov[index(4, 4, width)]);
        }
    }

    #[test]
    fn map_edge_scan_clears_partial_visibility_and_returns_an_error() {
        let (width, height) = (7, 7);
        let blocking = vec![false; width * height];
        let mut fov = vec![true; width * height];

        let result = cast_shadow(1, 1, width, height, &mut fov, &blocking, 5);

        assert!(matches!(
            result,
            Err(ShadowCastError::ScanOutOfBounds { .. })
        ));
        assert!(fov.iter().all(|visible| !visible));
    }

    #[test]
    fn invalid_buffers_and_origins_are_rejected_safely() {
        let mut fov = vec![true; 4];

        assert_eq!(
            cast_shadow(0, 0, 2, 2, &mut fov, &[false; 3], 3),
            Err(ShadowCastError::BufferLengthMismatch {
                expected: 4,
                field_of_view: 4,
                blocking: 3
            })
        );
        assert!(fov.iter().all(|visible| !visible));

        assert_eq!(
            cast_shadow(2, 0, 2, 2, &mut fov, &[false; 4], 3),
            Err(ShadowCastError::OriginOutOfBounds {
                x: 2,
                y: 0,
                width: 2,
                height: 2
            })
        );
        assert!(fov.iter().all(|visible| !visible));
    }
}
