//! Row-major dungeon grid primitives shared by gameplay and future renderers.
//!
//! Logical coordinates remain integer tile coordinates. Visual projection,
//! elevation, and camera transforms belong in a separate rendering layer.

/// Integer tile coordinate in a row-major grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Coord {
    pub x: usize,
    pub y: usize,
}

impl Coord {
    pub const fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }
}

/// Connectivity used when enumerating adjacent cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connectivity {
    FourWay,
    EightWay,
}

/// Validated dimensions of a row-major grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    width: usize,
    height: usize,
    cell_count: usize,
}

/// Errors raised while validating grid dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    ZeroDimension,
    DimensionOverflow { width: usize, height: usize },
}

impl core::fmt::Display for GridError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ZeroDimension => f.write_str("grid dimensions must be non-zero"),
            Self::DimensionOverflow { width, height } => {
                write!(f, "grid dimensions overflow: {width} x {height}")
            }
        }
    }
}

impl std::error::Error for GridError {}

impl GridSize {
    /// Creates a grid after validating its dimensions and cell count.
    pub fn new(width: usize, height: usize) -> Result<Self, GridError> {
        if width == 0 || height == 0 {
            return Err(GridError::ZeroDimension);
        }

        let cell_count = width
            .checked_mul(height)
            .ok_or(GridError::DimensionOverflow { width, height })?;

        Ok(Self {
            width,
            height,
            cell_count,
        })
    }

    pub const fn width(self) -> usize {
        self.width
    }

    pub const fn height(self) -> usize {
        self.height
    }

    pub const fn cell_count(self) -> usize {
        self.cell_count
    }

    /// Converts a tile coordinate to a row-major index.
    pub fn index_of(self, coord: Coord) -> Option<usize> {
        if coord.x >= self.width || coord.y >= self.height {
            return None;
        }

        Some(coord.y * self.width + coord.x)
    }

    /// Converts a row-major index to a tile coordinate.
    pub fn coord_of(self, index: usize) -> Option<Coord> {
        if index >= self.cell_count {
            return None;
        }

        Some(Coord::new(index % self.width, index / self.width))
    }

    /// Returns in-bounds neighbors in a stable order.
    ///
    /// Four-way order is north, west, east, south. Eight-way mode appends
    /// diagonals in northwest, northeast, southwest, southeast order.
    /// This method never wraps from one row to another.
    pub fn neighbors(self, index: usize, connectivity: Connectivity) -> Option<Vec<usize>> {
        let coord = self.coord_of(index)?;
        const FOUR_WAY: [(isize, isize); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
        const EIGHT_WAY: [(isize, isize); 8] = [
            (0, -1),
            (-1, 0),
            (1, 0),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ];

        let offsets: &[(isize, isize)] = match connectivity {
            Connectivity::FourWay => &FOUR_WAY,
            Connectivity::EightWay => &EIGHT_WAY,
        };

        let mut neighbors = Vec::with_capacity(offsets.len());
        for &(dx, dy) in offsets {
            let Some(x) = coord.x.checked_add_signed(dx) else {
                continue;
            };
            let Some(y) = coord.y.checked_add_signed(dy) else {
                continue;
            };

            if x < self.width && y < self.height {
                neighbors.push(y * self.width + x);
            }
        }

        Some(neighbors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_rejects_zero_dimensions_and_overflow() {
        assert_eq!(GridSize::new(0, 2), Err(GridError::ZeroDimension));
        assert_eq!(
            GridSize::new(usize::MAX, 2),
            Err(GridError::DimensionOverflow {
                width: usize::MAX,
                height: 2
            })
        );
    }

    #[test]
    fn coordinate_and_index_conversions_round_trip() {
        let grid = GridSize::new(7, 5).unwrap();
        let coord = Coord::new(4, 3);
        let index = grid.index_of(coord).unwrap();

        assert_eq!(index, 25);
        assert_eq!(grid.coord_of(index), Some(coord));
        assert_eq!(grid.index_of(Coord::new(7, 0)), None);
        assert_eq!(grid.coord_of(grid.cell_count()), None);
    }

    #[test]
    fn neighbors_do_not_wrap_across_rows() {
        let grid = GridSize::new(3, 2).unwrap();

        assert_eq!(
            grid.neighbors(2, Connectivity::FourWay).unwrap(),
            vec![1, 5]
        );
        assert_eq!(
            grid.neighbors(0, Connectivity::FourWay).unwrap(),
            vec![1, 3]
        );
        assert_eq!(grid.neighbors(6, Connectivity::FourWay), None);
    }

    #[test]
    fn eight_way_neighbors_have_stable_order() {
        let grid = GridSize::new(3, 3).unwrap();

        assert_eq!(
            grid.neighbors(4, Connectivity::EightWay).unwrap(),
            vec![1, 3, 5, 7, 0, 2, 6, 8]
        );
    }
}
