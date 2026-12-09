//! Deterministic grid navigation for continuous first-person agents.
//!
//! Paths contain world-space cell centres. The caller follows waypoints using
//! continuous movement and collision rather than treating cells as turns.
//! Every edge is sampled against the same capsule collision query used by the
//! movement controller, so diagonal routes cannot cut through wall corners.

use crate::controller::{GridCollision, Vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const NEIGHBOURS: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

const UNVISITED: usize = usize::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavigationError {
    DimensionsTooLarge,
    NonFinitePosition,
    InvalidRadius,
    StartOutOfBounds,
    GoalOutOfBounds,
    StartNotOccupable,
}

impl core::fmt::Display for NavigationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::DimensionsTooLarge => f.write_str("navigation grid dimensions exceed i32"),
            Self::NonFinitePosition => f.write_str("navigation position is not finite"),
            Self::InvalidRadius => {
                f.write_str("navigation collision radius must be finite and positive")
            }
            Self::StartOutOfBounds => f.write_str("navigation start is outside the grid"),
            Self::GoalOutOfBounds => f.write_str("navigation goal is outside the grid"),
            Self::StartNotOccupable => f.write_str("navigation start position is not occupable"),
        }
    }
}

impl std::error::Error for NavigationError {}

/// Finds a deterministic shortest eight-neighbour path through a collision grid.
///
/// The returned waypoint list excludes the start cell and includes the goal
/// cell. Each point is the centre of its cell. Ok(None) means that the goal
/// cannot be occupied or no collision-free route exists; start and goal inside
/// the same cell return Ok(Some(Vec::new())).
///
/// Unlike the legacy turn-based pathfinder, diagonal edges are accepted only
/// when the moving capsule can traverse the whole segment without touching a
/// wall. The caller remains responsible for continuous movement between
/// waypoints and for requesting a new route after a target-cell change.
pub fn find_navigation_path(
    collision: GridCollision<'_>,
    start: Vec2,
    goal: Vec2,
    radius: f32,
) -> Result<Option<Vec<Vec2>>, NavigationError> {
    if !radius.is_finite() || radius <= 0.0 {
        return Err(NavigationError::InvalidRadius);
    }
    if !finite_position(start) || !finite_position(goal) {
        return Err(NavigationError::NonFinitePosition);
    }

    let width = collision.width();
    let height = collision.height();
    if width > i32::MAX as usize || height > i32::MAX as usize {
        return Err(NavigationError::DimensionsTooLarge);
    }

    let start_index = cell_index(start, width, height).ok_or(NavigationError::StartOutOfBounds)?;
    let goal_index = cell_index(goal, width, height).ok_or(NavigationError::GoalOutOfBounds)?;

    if !collision.can_occupy(start, radius) {
        return Err(NavigationError::StartNotOccupable);
    }
    if !collision.can_occupy(goal, radius) {
        return Ok(None);
    }
    if start_index == goal_index {
        return Ok(Some(Vec::new()));
    }

    let area = width * height;
    let mut previous = vec![UNVISITED; area];
    let mut costs = vec![u32::MAX; area];
    let mut queue = BinaryHeap::with_capacity(area);
    previous[start_index] = start_index;
    costs[start_index] = 0;
    queue.push(Reverse((0_u32, start_index)));

    while let Some(Reverse((current_cost, current))) = queue.pop() {
        if current_cost != costs[current] {
            continue;
        }
        if current == goal_index {
            break;
        }

        let current_position = if current == start_index {
            start
        } else {
            cell_center(current, width)
        };
        let x = (current % width) as i32;
        let y = (current / width) as i32;

        for (dx, dy) in NEIGHBOURS {
            let next_x = x + dx;
            let next_y = y + dy;
            if next_x < 0 || next_y < 0 || next_x >= width as i32 || next_y >= height as i32 {
                continue;
            }

            let next = next_y as usize * width + next_x as usize;
            if previous[next] != UNVISITED {
                continue;
            }

            let next_position = cell_center(next, width);
            if !segment_is_clear(collision, current_position, next_position, radius) {
                continue;
            }

            // Cardinal travel is one cell; diagonal travel is sqrt(2) cells.
            // Integer milli-costs keep the priority queue deterministic.
            let edge_cost = if dx != 0 && dy != 0 { 1_414 } else { 1_000 };
            let next_cost = current_cost.saturating_add(edge_cost);
            if next_cost >= costs[next] {
                continue;
            }

            previous[next] = current;
            costs[next] = next_cost;
            queue.push(Reverse((next_cost, next)));
        }
    }

    if previous[goal_index] == UNVISITED {
        return Ok(None);
    }

    let mut reversed = Vec::new();
    let mut current = goal_index;
    while current != start_index {
        reversed.push(cell_center(current, width));
        current = previous[current];
    }
    reversed.reverse();
    Ok(Some(reversed))
}

fn finite_position(position: Vec2) -> bool {
    position.x.is_finite() && position.y.is_finite()
}

fn cell_index(position: Vec2, width: usize, height: usize) -> Option<usize> {
    if position.x < 0.0
        || position.y < 0.0
        || position.x >= width as f32
        || position.y >= height as f32
    {
        return None;
    }
    let x = position.x.floor() as usize;
    let y = position.y.floor() as usize;
    Some(y * width + x)
}

fn cell_center(index: usize, width: usize) -> Vec2 {
    Vec2::new((index % width) as f32 + 0.5, (index / width) as f32 + 0.5)
}

fn segment_is_clear(collision: GridCollision<'_>, start: Vec2, end: Vec2, radius: f32) -> bool {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let distance = (dx * dx + dy * dy).sqrt();
    let sample_spacing = radius.clamp(0.025, 0.1) * 0.5;
    let steps = (distance / sample_spacing).ceil().max(1.0) as usize;

    (1..=steps).all(|step| {
        let fraction = step as f32 / steps as f32;
        let point = Vec2::new(start.x + dx * fraction, start.y + dy * fraction);
        collision.can_occupy(point, radius)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collision(width: usize, height: usize, solid: &[bool]) -> GridCollision<'_> {
        GridCollision::new(width, height, solid).unwrap()
    }

    #[test]
    fn open_corridor_returns_ordered_cell_centres() {
        let map = [false; 36];
        let path = find_navigation_path(
            collision(6, 6, &map),
            Vec2::new(1.5, 2.5),
            Vec2::new(4.5, 2.5),
            0.2,
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            path,
            vec![
                Vec2::new(2.5, 2.5),
                Vec2::new(3.5, 2.5),
                Vec2::new(4.5, 2.5),
            ]
        );
    }

    #[test]
    fn open_diagonal_route_uses_geometric_shortest_path() {
        let map = [false; 36];
        let path = find_navigation_path(
            collision(6, 6, &map),
            Vec2::new(1.5, 1.5),
            Vec2::new(4.5, 4.5),
            0.2,
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            path,
            vec![
                Vec2::new(2.5, 2.5),
                Vec2::new(3.5, 3.5),
                Vec2::new(4.5, 4.5),
            ]
        );
    }

    #[test]
    fn route_goes_around_a_wall_and_uses_its_open_gap() {
        let mut map = [false; 12 * 12];
        for y in 0..10 {
            map[y * 12 + 5] = true;
        }

        let path = find_navigation_path(
            collision(12, 12, &map),
            Vec2::new(2.5, 2.5),
            Vec2::new(8.5, 2.5),
            0.2,
        )
        .unwrap()
        .unwrap();

        assert!(path.iter().any(|point| point.y > 9.0));
        assert!(path
            .iter()
            .all(|point| collision(12, 12, &map).can_occupy(*point, 0.2)));
        assert_eq!(path.last(), Some(&Vec2::new(8.5, 2.5)));
    }

    #[test]
    fn sealed_wall_reports_no_route() {
        let mut map = [false; 8 * 8];
        for y in 0..8 {
            map[y * 8 + 4] = true;
        }

        assert_eq!(
            find_navigation_path(
                collision(8, 8, &map),
                Vec2::new(2.5, 2.5),
                Vec2::new(6.5, 2.5),
                0.2,
            )
            .unwrap(),
            None
        );
    }

    #[test]
    fn diagonal_path_does_not_cut_between_two_blocked_cells() {
        let map = [false, true, true, false];
        assert_eq!(
            find_navigation_path(
                collision(2, 2, &map),
                Vec2::new(0.5, 0.5),
                Vec2::new(1.5, 1.5),
                0.2,
            )
            .unwrap(),
            None
        );
    }

    #[test]
    fn same_cell_needs_no_intermediate_waypoints() {
        let map = [false; 25];
        assert_eq!(
            find_navigation_path(
                collision(5, 5, &map),
                Vec2::new(1.2, 1.3),
                Vec2::new(1.8, 1.7),
                0.2,
            )
            .unwrap(),
            Some(Vec::new())
        );
    }

    #[test]
    fn invalid_positions_and_radii_are_rejected() {
        let map = [false; 25];
        let grid = collision(5, 5, &map);

        assert_eq!(
            find_navigation_path(grid, Vec2::new(1.0, 1.0), Vec2::new(2.0, 2.0), 0.0),
            Err(NavigationError::InvalidRadius)
        );
        assert_eq!(
            find_navigation_path(grid, Vec2::new(f32::NAN, 1.0), Vec2::new(2.0, 2.0), 0.2),
            Err(NavigationError::NonFinitePosition)
        );
        assert_eq!(
            find_navigation_path(grid, Vec2::new(-0.1, 1.0), Vec2::new(2.0, 2.0), 0.2),
            Err(NavigationError::StartOutOfBounds)
        );
        assert_eq!(
            find_navigation_path(grid, Vec2::new(1.0, 1.0), Vec2::new(5.0, 2.0), 0.2),
            Err(NavigationError::GoalOutOfBounds)
        );
    }

    #[test]
    fn rejects_an_unoccupiable_start_without_panicking() {
        let mut map = [false; 25];
        map[2 * 5 + 2] = true;
        assert_eq!(
            find_navigation_path(
                collision(5, 5, &map),
                Vec2::new(2.5, 2.5),
                Vec2::new(3.5, 3.5),
                0.2,
            ),
            Err(NavigationError::StartNotOccupable)
        );
    }
}
