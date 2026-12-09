//! Deterministic breadth-first pathfinding on the authoritative tile grid.
//!
//! Diagonal movement is allowed whenever the destination tile is passable.
//! In particular, this matches the legacy pathfinder's behavior of not
//! requiring both adjacent cardinal tiles to be open.

use std::collections::VecDeque;

use crate::grid::{Connectivity, GridSize};

/// Errors raised when grid data and pathfinding inputs do not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    PassabilityLengthMismatch { expected: usize, actual: usize },
    InvalidIndex { index: usize, cell_count: usize },
}

impl core::fmt::Display for PathError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PassabilityLengthMismatch { expected, actual } => {
                write!(f, "passability map has {actual} cells; expected {expected}")
            }
            Self::InvalidIndex { index, cell_count } => {
                write!(
                    f,
                    "cell index {index} is outside a grid of {cell_count} cells"
                )
            }
        }
    }
}

impl std::error::Error for PathError {}

/// Builds a multi-source distance map.
///
/// Each goal starts at distance zero, even if its own passability flag is
/// false. Expansion proceeds only into passable neighboring cells. Unreachable
/// cells are represented by None.
pub fn distance_map(
    grid: GridSize,
    passable: &[bool],
    goals: &[usize],
    connectivity: Connectivity,
) -> Result<Vec<Option<usize>>, PathError> {
    validate_passability(grid, passable)?;
    for &goal in goals {
        validate_index(grid, goal)?;
    }

    let mut distances: Vec<Option<usize>> = vec![None; grid.cell_count()];
    let mut queue = VecDeque::with_capacity(grid.cell_count());

    for &goal in goals {
        if distances[goal].is_none() {
            distances[goal] = Some(0);
            queue.push_back(goal);
        }
    }

    while let Some(current) = queue.pop_front() {
        let next_distance = distances[current]
            .expect("queued cells always have a distance")
            .saturating_add(1);
        let neighbors = grid
            .neighbors(current, connectivity)
            .ok_or(PathError::InvalidIndex {
                index: current,
                cell_count: grid.cell_count(),
            })?;

        for neighbor in neighbors {
            if passable[neighbor] && distances[neighbor].is_none() {
                distances[neighbor] = Some(next_distance);
                queue.push_back(neighbor);
            }
        }
    }

    Ok(distances)
}

/// Finds a shortest path from start to goal.
///
/// The returned vector excludes start and includes goal. Ok(None) means no
/// path exists. An already-reached goal returns an empty path. Start may be
/// occupied/blocked, but all subsequent cells must be passable.
pub fn shortest_path(
    grid: GridSize,
    passable: &[bool],
    start: usize,
    goal: usize,
    connectivity: Connectivity,
) -> Result<Option<Vec<usize>>, PathError> {
    validate_passability(grid, passable)?;
    validate_index(grid, start)?;
    validate_index(grid, goal)?;

    if start == goal {
        return Ok(Some(Vec::new()));
    }

    // The active actor may stand on a tile that is not generally passable.
    let mut traversable = passable.to_vec();
    traversable[start] = true;

    let distances = distance_map(grid, &traversable, &[goal], connectivity)?;
    let Some(mut current_distance) = distances[start] else {
        return Ok(None);
    };

    let mut current = start;
    let mut path = Vec::with_capacity(current_distance);

    while current != goal {
        let neighbors = grid
            .neighbors(current, connectivity)
            .ok_or(PathError::InvalidIndex {
                index: current,
                cell_count: grid.cell_count(),
            })?;

        let mut next_step = None;
        let mut next_distance = current_distance;

        // Keep the first neighbor at a given distance. The grid's neighbor
        // order therefore provides a stable tie-break between equal paths.
        for neighbor in neighbors {
            if let Some(distance) = distances[neighbor] {
                if distance < next_distance {
                    next_step = Some(neighbor);
                    next_distance = distance;
                }
            }
        }

        let Some(next) = next_step else {
            return Ok(None);
        };

        path.push(next);
        current = next;
        current_distance = next_distance;
    }

    Ok(Some(path))
}

fn validate_passability(grid: GridSize, passable: &[bool]) -> Result<(), PathError> {
    if passable.len() != grid.cell_count() {
        return Err(PathError::PassabilityLengthMismatch {
            expected: grid.cell_count(),
            actual: passable.len(),
        });
    }

    Ok(())
}

fn validate_index(grid: GridSize, index: usize) -> Result<(), PathError> {
    if index >= grid.cell_count() {
        return Err(PathError::InvalidIndex {
            index,
            cell_count: grid.cell_count(),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_map_supports_multiple_goals_and_obstacles() {
        let grid = GridSize::new(3, 1).unwrap();
        let passable = [true, false, true];

        let distances = distance_map(grid, &passable, &[0, 2], Connectivity::FourWay).unwrap();

        assert_eq!(distances, vec![Some(0), None, Some(0)]);
    }

    #[test]
    fn shortest_path_routes_around_a_blocked_cell() {
        let grid = GridSize::new(3, 3).unwrap();
        let mut passable = [true; 9];
        passable[4] = false;

        let path = shortest_path(grid, &passable, 0, 8, Connectivity::FourWay).unwrap();

        let path = path.unwrap();
        assert_eq!(path.first(), Some(&1));
        assert_eq!(path.last(), Some(&8));
        assert_eq!(path.len(), 4);
        assert!(!path.contains(&4));
    }

    #[test]
    fn eight_way_paths_can_cross_a_diagonal_corner() {
        let grid = GridSize::new(2, 2).unwrap();
        let passable = [false, false, false, true];

        let diagonal = shortest_path(grid, &passable, 0, 3, Connectivity::EightWay).unwrap();
        let cardinal = shortest_path(grid, &passable, 0, 3, Connectivity::FourWay).unwrap();

        assert_eq!(diagonal, Some(vec![3]));
        assert_eq!(cardinal, None);
    }

    #[test]
    fn blocked_start_is_allowed_but_other_cells_must_be_passable() {
        let grid = GridSize::new(3, 1).unwrap();
        let passable = [false, true, true];

        let path = shortest_path(grid, &passable, 0, 2, Connectivity::FourWay).unwrap();

        assert_eq!(path, Some(vec![1, 2]));
    }

    #[test]
    fn identical_start_and_goal_returns_an_empty_path() {
        let grid = GridSize::new(1, 1).unwrap();
        let passable = [true];

        assert_eq!(
            shortest_path(grid, &passable, 0, 0, Connectivity::FourWay).unwrap(),
            Some(Vec::new())
        );
    }

    #[test]
    fn invalid_inputs_are_reported_instead_of_indexing_out_of_bounds() {
        let grid = GridSize::new(2, 2).unwrap();

        assert_eq!(
            distance_map(grid, &[true], &[0], Connectivity::FourWay),
            Err(PathError::PassabilityLengthMismatch {
                expected: 4,
                actual: 1
            })
        );
        assert_eq!(
            shortest_path(grid, &[true; 4], 0, 4, Connectivity::FourWay),
            Err(PathError::InvalidIndex {
                index: 4,
                cell_count: 4
            })
        );
    }
}
