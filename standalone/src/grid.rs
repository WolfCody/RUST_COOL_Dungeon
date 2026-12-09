use std::fmt;

/// Integer coordinate in the authoritative, two-dimensional game grid.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

impl GridPos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn offset(self, dx: i32, dy: i32) -> Option<Self> {
        Some(Self {
            x: self.x.checked_add(dx)?,
            y: self.y.checked_add(dy)?,
        })
    }

    pub fn chebyshev_distance(self, other: Self) -> u32 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tile {
    Void,
    Floor,
    Wall,
    Exit,
}

impl Tile {
    pub const fn is_walkable(self) -> bool {
        matches!(self, Self::Floor | Self::Exit)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GridError {
    EmptyDimensions,
    DimensionOverflow,
    OutOfBounds(GridPos),
    WrongCellCount { expected: usize, actual: usize },
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDimensions => write!(f, "grid dimensions must be non-zero"),
            Self::DimensionOverflow => write!(f, "grid dimensions exceed addressable memory"),
            Self::OutOfBounds(pos) => {
                write!(f, "grid coordinate out of bounds: ({}, {})", pos.x, pos.y)
            },
            Self::WrongCellCount { expected, actual } => {
                write!(f, "expected {expected} cells, received {actual}")
            }
        }
    }
}

impl std::error::Error for GridError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TileMap {
    width: usize,
    height: usize,
    cells: Vec<Tile>,
}

impl TileMap {
    pub fn new(width: usize, height: usize, fill: Tile) -> Result<Self, GridError> {
        if width == 0 || height == 0 {
            return Err(GridError::EmptyDimensions);
        }
        let len = width
            .checked_mul(height)
            .ok_or(GridError::DimensionOverflow)?;
        Ok(Self {
            width,
            height,
            cells: vec![fill; len],
        })
    }

    pub fn from_cells(width: usize, height: usize, cells: Vec<Tile>) -> Result<Self, GridError> {
        if width == 0 || height == 0 {
            return Err(GridError::EmptyDimensions);
        }
        let expected = width
            .checked_mul(height)
            .ok_or(GridError::DimensionOverflow)?;
        if cells.len() != expected {
            return Err(GridError::WrongCellCount {
                expected,
                actual: cells.len(),
            });
        }
        Ok(Self {
            width,
            height,
            cells,
        })
    }

    pub const fn width(&self) -> usize {
        self.width
    }
    pub const fn height(&self) -> usize {
        self.height
    }

    fn index(&self, pos: GridPos) -> Result<usize, GridError> {
        if pos.x < 0 || pos.y < 0 || pos.x as usize >= self.width || pos.y as usize >= self.height {
            return Err(GridError::OutOfBounds(pos));
        }
        Ok(pos.y as usize * self.width + pos.x as usize)
    }

    pub fn get(&self, pos: GridPos) -> Result<Tile, GridError> {
        Ok(self.cells[self.index(pos)?])
    }

    pub fn set(&mut self, pos: GridPos, tile: Tile) -> Result<(), GridError> {
        let index = self.index(pos)?;
        self.cells[index] = tile;
        Ok(())
    }

    pub fn can_enter(&self, pos: GridPos) -> bool {
        self.get(pos).is_ok_and(Tile::is_walkable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_uses_checked_row_major_coordinates() {
        let mut map = TileMap::new(3, 2, Tile::Wall).unwrap();
        map.set(GridPos::new(2, 1), Tile::Exit).unwrap();
        assert_eq!(map.get(GridPos::new(2, 1)), Ok(Tile::Exit));
        assert_eq!(
            map.get(GridPos::new(-1, 0)),
            Err(GridError::OutOfBounds(GridPos::new(-1, 0)))
        );
    }

    #[test]
    fn only_floor_and_exit_are_walkable() {
        assert!(Tile::Floor.is_walkable());
        assert!(Tile::Exit.is_walkable());
        assert!(!Tile::Wall.is_walkable());
        assert!(!Tile::Void.is_walkable());
    }

    #[test]
    fn dimensions_and_cell_count_are_validated() {
        assert_eq!(
            TileMap::new(0, 1, Tile::Floor),
            Err(GridError::EmptyDimensions)
        );
        assert_eq!(
            TileMap::from_cells(2, 2, vec![Tile::Floor]),
            Err(GridError::WrongCellCount {
                expected: 4,
                actual: 1
            })
        );
    }

    #[test]
    fn coordinate_distance_is_chebyshev() {
        assert_eq!(GridPos::new(1, 2).chebyshev_distance(GridPos::new(4, 6)), 4);
    }
}
