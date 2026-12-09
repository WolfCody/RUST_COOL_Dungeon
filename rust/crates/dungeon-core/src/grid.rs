//! Grid primitives and path-distance maps.
//!
//! The distance-map traversal follows the eight-neighbour topology used by
//! the legacy PathFinder. Logical coordinates remain integer tile coordinates;
//! rendering projections must live in a separate crate and must never change
//! this topology.

use std::collections::VecDeque;

/// Errors produced by checked grid operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    /// Width and height must both be greater than zero.
    EmptyDimensions,
    /// The requested width multiplied by height does not fit in usize.
    AreaOverflow,
    /// A passability slice does not describe every cell in this grid.
    PassabilityLengthMismatch,
    /// A requested cell index is outside this grid.
    IndexOutOfBounds,
}

impl core::fmt::Display for GridError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyDimensions => f.write_str("grid dimensions must be non-zero"),
            Self::AreaOverflow => f.write_str("grid area overflows usize"),
            Self::PassabilityLengthMismatch => {
                f.write_str("passability length does not match grid area")
            }
            Self::IndexOutOfBounds => f.write_str("cell index is outside the grid"),
        }
    }
}

impl std::error::Error for GridError {}

/// Connectivity mode for movement and pathfinding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connectivity {
    /// Only north, west, east and south neighbours are considered.
    FourWay,
    /// All eight surrounding cells are considered.
    EightWay,
}

/// A checked, row-major, rectangular tile grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    height: usize,
    area: usize,
}

/// Backwards-compatible name used by pathfinding and simulation APIs.
pub type GridSize = Grid;

impl Grid {
    /// Creates a grid whose cells are indexed as y * width + x.
    pub fn new(width: usize, height: usize) -> Result<Self, GridError> {
        if width == 0 || height == 0 {
            return Err(GridError::EmptyDimensions);
        }

        let area = width.checked_mul(height).ok_or(GridError::AreaOverflow)?;
        Ok(Self {
            width,
            height,
            area,
        })
    }

    /// Returns the number of columns.
    #[inline]
    pub const fn width(self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[inline]
    pub const fn height(self) -> usize {
        self.height
    }

    /// Returns the total number of cells.
    #[inline]
    pub const fn area(self) -> usize {
        self.area
    }

    /// Returns the total number of cells, as expected by pathfinding APIs.
    #[inline]
    pub const fn cell_count(self) -> usize {
        self.area
    }

    /// Returns valid neighbouring cell indices in stable legacy traversal order.
    ///
    /// Four-way order is north, west, east, south. Eight-way order follows
    /// northwest, north, northeast, west, east, southwest, south, southeast.
    /// Invalid source indices return None; edge neighbours are omitted.
    pub fn neighbors(self, index: usize, connectivity: Connectivity) -> Option<Vec<usize>> {
        let neighbors = self.neighbors8(index)?;
        let valid = match connectivity {
            Connectivity::FourWay => {
                [neighbors[1], neighbors[3], neighbors[4], neighbors[6]]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            Connectivity::EightWay => neighbors.into_iter().flatten().collect(),
        };
        Some(valid)
    }

    /// Converts tile coordinates to a row-major cell index.
    #[inline]
    pub fn index_of(self, x: usize, y: usize) -> Option<usize> {
        if x < self.width && y < self.height {
            Some(y * self.width + x)
        } else {
            None
        }
    }

    /// Converts a row-major cell index to (x, y) tile coordinates.
    #[inline]
    pub fn coordinates_of(self, index: usize) -> Option<(usize, usize)> {
        (index < self.area).then_some((index % self.width, index / self.width))
    }

    /// Returns eight neighbours in legacy PathFinder traversal order:
    /// northwest, north, northeast, west, east, southwest, south, southeast.
    ///
    /// Missing edge neighbours are represented by None, so a cell at the
    /// end of one row can never wrap around to the next row.
    pub fn neighbors8(self, index: usize) -> Option<[Option<usize>; 8]> {
        let (x, y) = self.coordinates_of(index)?;
        let west = x.checked_sub(1);
        let east = (x + 1 < self.width).then_some(x + 1);
        let north = y.checked_sub(1);
        let south = (y + 1 < self.height).then_some(y + 1);

        let cell = |x: Option<usize>, y: Option<usize>| match (x, y) {
            (Some(x), Some(y)) => Some(y * self.width + x),
            _ => None,
        };

        Some([
            cell(west, north),
            cell(Some(x), north),
            cell(east, north),
            cell(west, Some(y)),
            cell(east, Some(y)),
            cell(west, south),
            cell(Some(x), south),
            cell(east, south),
        ])
    }

    /// Builds an eight-neighbour breadth-first distance map from target.
    ///
    /// The returned vector has one entry per cell. Some(0) marks the target,
    /// Some(n) is the shortest number of tile steps, and None means the cell
    /// is unreachable.
    ///
    /// For compatibility with the legacy PathFinder, the target is seeded
    /// even when passable[target] is false; passability is checked only for
    /// cells entered during traversal.
    pub fn distance_map_from(
        self,
        target: usize,
        passable: &[bool],
    ) -> Result<Vec<Option<usize>>, GridError> {
        if target >= self.area {
            return Err(GridError::IndexOutOfBounds);
        }
        if passable.len() != self.area {
            return Err(GridError::PassabilityLengthMismatch);
        }

        let mut distances = vec![None; self.area];
        let mut queue = VecDeque::with_capacity(self.area);

        distances[target] = Some(0);
        queue.push_back(target);

        while let Some(current) = queue.pop_front() {
            // Every queued cell is assigned a distance before it is enqueued.
            let next_distance = distances[current].expect("queued cells have distances") + 1;

            for neighbor in self.neighbors8(current).expect("queued index is in bounds") {
                let Some(neighbor) = neighbor else {
                    continue;
                };

                if passable[neighbor] && distances[neighbor].is_none() {
                    distances[neighbor] = Some(next_distance);
                    queue.push_back(neighbor);
                }
            }
        }

        Ok(distances)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_and_coordinate_conversion_are_checked() {
        let grid = Grid::new(4, 3).unwrap();
        assert_eq!(grid.area(), 12);
        assert_eq!(grid.index_of(2, 1), Some(6));
        assert_eq!(grid.coordinates_of(6), Some((2, 1)));
        assert_eq!(grid.index_of(4, 1), None);
        assert_eq!(grid.coordinates_of(12), None);
    }

    #[test]
    fn eight_neighbour_distance_map_reaches_diagonal_cells_in_one_step() {
        let grid = Grid::new(3, 3).unwrap();
        let passable = [true; 9];
        let distances = grid.distance_map_from(4, &passable).unwrap();

        assert_eq!(
            distances,
            [
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                Some(0),
                Some(1),
                Some(1),
                Some(1),
                Some(1),
            ]
        );
    }

    #[test]
    fn blocked_cells_are_not_traversed() {
        let grid = Grid::new(3, 1).unwrap();
        let passable = [true, false, true];
        let distances = grid.distance_map_from(0, &passable).unwrap();

        assert_eq!(distances, [Some(0), None, None]);
    }

    #[test]
    fn neighbours_never_wrap_between_rows() {
        let grid = Grid::new(3, 2).unwrap();
        let passable = [true; 6];
        let distances = grid.distance_map_from(2, &passable).unwrap();

        // (2, 0) and (0, 1) are not adjacent across the row boundary.
        assert_eq!(distances[3], Some(2));
    }

    #[test]
    fn pathfinding_grid_api_supports_four_and_eight_way_connectivity() {
        let grid = GridSize::new(3, 3).unwrap();
        assert_eq!(grid.cell_count(), 9);
        assert_eq!(
            grid.neighbors(4, Connectivity::FourWay),
            Some(vec![1, 3, 5, 7])
        );
        assert_eq!(
            grid.neighbors(4, Connectivity::EightWay),
            Some(vec![0, 1, 2, 3, 5, 6, 7, 8])
        );
        assert_eq!(grid.neighbors(9, Connectivity::EightWay), None);
    }

    #[test]
    fn blocked_target_is_still_a_valid_distance_map_origin() {
        let grid = Grid::new(3, 1).unwrap();
        let passable = [true, false, true];
        let distances = grid.distance_map_from(1, &passable).unwrap();

        assert_eq!(distances, [Some(1), Some(0), Some(1)]);
    }

    #[test]
    fn invalid_grid_inputs_return_errors() {
        assert_eq!(Grid::new(0, 2), Err(GridError::EmptyDimensions));
        assert_eq!(Grid::new(usize::MAX, 2), Err(GridError::AreaOverflow));

        let grid = Grid::new(2, 2).unwrap();
        assert_eq!(
            grid.distance_map_from(4, &[true; 4]),
            Err(GridError::IndexOutOfBounds)
        );
        assert_eq!(
            grid.distance_map_from(0, &[true; 3]),
            Err(GridError::PassabilityLengthMismatch)
        );
    }
}
