use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::{GridPos, TileMap};

/// Why a path query could not be evaluated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathError {
    StartIsNotWalkable(GridPos),
    GoalIsNotWalkable(GridPos),
}

/// Find a minimum-cost route using eight-way movement.
///
/// The returned route excludes `start` and includes `goal`. Orthogonal steps
/// cost 10, diagonal steps cost 14. A diagonal is legal only when both
/// adjacent orthogonal cells are walkable, preventing corner cutting.
///
/// When multiple routes have the same total cost, the fixed neighbor order and
/// the heap's coordinate tie-break produce repeatable output.
pub fn find_path(
    map: &TileMap,
    start: GridPos,
    goal: GridPos,
) -> Result<Option<Vec<GridPos>>, PathError> {
    if !map.can_enter(start) {
        return Err(PathError::StartIsNotWalkable(start));
    }
    if !map.can_enter(goal) {
        return Err(PathError::GoalIsNotWalkable(goal));
    }

    if start == goal {
        return Ok(Some(Vec::new()));
    }

    let width = map.width();
    let cell_count = width
        .checked_mul(map.height())
        .expect("TileMap dimensions were validated at construction");
    let start_index = index_of(start, width);
    let goal_index = index_of(goal, width);

    let mut costs = vec![u64::MAX; cell_count];
    let mut parents = vec![usize::MAX; cell_count];
    let mut open = BinaryHeap::new();

    costs[start_index] = 0;
    open.push(Reverse((heuristic(start, goal), 0_u64, start_index)));

    const NEIGHBORS: [(i32, i32); 8] = [
        (0, -1),
        (1, 0),
        (0, 1),
        (-1, 0),
        (1, -1),
        (1, 1),
        (-1, 1),
        (-1, -1),
    ];

    while let Some(Reverse((_estimated_total, current_cost, current_index))) = open.pop() {
        if current_cost != costs[current_index] {
            continue;
        }
        if current_index == goal_index {
            return Ok(Some(reconstruct_path(
                &parents,
                start_index,
                goal_index,
                width,
            )));
        }

        let current = position_of(current_index, width);
        for (dx, dy) in NEIGHBORS {
            let Some(next) = current.offset(dx, dy) else {
                continue;
            };
            if !map.can_enter(next) {
                continue;
            }

            let diagonal = dx != 0 && dy != 0;
            if diagonal {
                let Some(horizontal) = current.offset(dx, 0) else {
                    continue;
                };
                let Some(vertical) = current.offset(0, dy) else {
                    continue;
                };
                if !map.can_enter(horizontal) || !map.can_enter(vertical) {
                    continue;
                }
            }

            let next_index = index_of(next, width);
            let step_cost = if diagonal { 14 } else { 10 };
            let next_cost = current_cost + step_cost;
            if next_cost >= costs[next_index] {
                continue;
            }

            costs[next_index] = next_cost;
            parents[next_index] = current_index;
            let estimate = next_cost + heuristic(next, goal);
            open.push(Reverse((estimate, next_cost, next_index)));
        }
    }

    Ok(None)
}

fn index_of(position: GridPos, width: usize) -> usize {
    position.y as usize * width + position.x as usize
}

fn position_of(index: usize, width: usize) -> GridPos {
    GridPos::new(
        i32::try_from(index % width).expect("searchable x coordinate fits GridPos"),
        i32::try_from(index / width).expect("searchable y coordinate fits GridPos"),
    )
}

fn heuristic(from: GridPos, to: GridPos) -> u64 {
    let dx = u64::from(from.x.abs_diff(to.x));
    let dy = u64::from(from.y.abs_diff(to.y));
    let diagonal = dx.min(dy);
    let straight = dx.max(dy) - diagonal;
    diagonal * 14 + straight * 10
}

fn reconstruct_path(
    parents: &[usize],
    start_index: usize,
    goal_index: usize,
    width: usize,
) -> Vec<GridPos> {
    let mut route = Vec::new();
    let mut current = goal_index;

    while current != start_index {
        route.push(position_of(current, width));
        current = parents[current];
        assert_ne!(current, usize::MAX, "goal route must have a parent chain");
    }

    route.reverse();
    route
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tile;

    #[test]
    fn direct_diagonal_is_cheaper_than_two_straight_steps() {
        let map = TileMap::new(2, 2, Tile::Floor).unwrap();
        let path = find_path(&map, GridPos::new(0, 0), GridPos::new(1, 1))
            .unwrap()
            .unwrap();
        assert_eq!(path, vec![GridPos::new(1, 1)]);
    }

    #[test]
    fn diagonal_movement_cannot_cut_a_blocked_corner() {
        let mut map = TileMap::new(2, 2, Tile::Floor).unwrap();
        map.set(GridPos::new(1, 0), Tile::Wall).unwrap();
        map.set(GridPos::new(0, 1), Tile::Wall).unwrap();
        assert_eq!(
            find_path(&map, GridPos::new(0, 0), GridPos::new(1, 1)),
            Ok(None)
        );
    }

    #[test]
    fn route_uses_open_corridor_around_a_wall() {
        let mut map = TileMap::new(3, 3, Tile::Floor).unwrap();
        map.set(GridPos::new(1, 0), Tile::Wall).unwrap();
        let route = find_path(&map, GridPos::new(0, 0), GridPos::new(2, 0))
            .unwrap()
            .unwrap();
        assert_eq!(route.first(), Some(&GridPos::new(0, 1)));
        assert_eq!(route.last(), Some(&GridPos::new(2, 0)));
        assert!(route.iter().all(|position| map.can_enter(*position)));
    }

    #[test]
    fn start_and_goal_validation_is_explicit() {
        let map = TileMap::new(2, 1, Tile::Floor).unwrap();
        let outside = GridPos::new(-1, 0);
        assert_eq!(
            find_path(&map, outside, GridPos::new(1, 0)),
            Err(PathError::StartIsNotWalkable(outside))
        );
        let blocked_goal = GridPos::new(2, 0);
        assert_eq!(
            find_path(&map, GridPos::new(0, 0), blocked_goal),
            Err(PathError::GoalIsNotWalkable(blocked_goal))
        );
    }

    #[test]
    fn start_equal_to_goal_has_an_empty_route() {
        let map = TileMap::new(1, 1, Tile::Floor).unwrap();
        assert_eq!(
            find_path(&map, GridPos::new(0, 0), GridPos::new(0, 0)),
            Ok(Some(Vec::new()))
        );
    }
}
