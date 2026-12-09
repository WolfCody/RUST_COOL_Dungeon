use crate::{GridPos, Tile, TileMap};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerState {
    pub position: GridPos,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveResult {
    Moved {
        from: GridPos,
        to: GridPos,
        reached_exit: bool,
    },
    Blocked,
    OutsideMap,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameState {
    map: TileMap,
    player: PlayerState,
    turn: u64,
}

impl GameState {
    pub fn new(map: TileMap, player_start: GridPos) -> Option<Self> {
        if !map.can_enter(player_start) {
            return None;
        }
        Some(Self {
            map,
            player: PlayerState {
                position: player_start,
            },
            turn: 0,
        })
    }

    pub const fn player(&self) -> PlayerState {
        self.player
    }

    pub const fn turn(&self) -> u64 {
        self.turn
    }

    pub fn map(&self) -> &TileMap {
        &self.map
    }

    /// Apply one orthogonal or diagonal step.
    ///
    /// Failed moves do not consume a turn. Diagonal movement requires both
    /// adjacent orthogonal cells to be walkable, preventing corner cutting.
    pub fn move_player(&mut self, dx: i32, dy: i32) -> MoveResult {
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dy) || (dx == 0 && dy == 0) {
            return MoveResult::Blocked;
        }

        let current = self.player.position;
        let Some(next) = current.offset(dx, dy) else {
            return MoveResult::OutsideMap;
        };

        let tile = match self.map.get(next) {
            Ok(tile) => tile,
            Err(_) => return MoveResult::OutsideMap,
        };
        if !tile.is_walkable() {
            return MoveResult::Blocked;
        }

        if dx != 0 && dy != 0 {
            let Some(horizontal) = current.offset(dx, 0) else {
                return MoveResult::OutsideMap;
            };
            let Some(vertical) = current.offset(0, dy) else {
                return MoveResult::OutsideMap;
            };
            if !self.map.can_enter(horizontal) || !self.map.can_enter(vertical) {
                return MoveResult::Blocked;
            }
        }

        self.player.position = next;
        self.turn = self.turn.saturating_add(1);
        MoveResult::Moved {
            from: current,
            to: next,
            reached_exit: tile == Tile::Exit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successful_move_advances_position_and_turn() {
        let mut map = TileMap::new(3, 1, Tile::Floor).unwrap();
        map.set(GridPos::new(2, 0), Tile::Exit).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(
            game.move_player(1, 0),
            MoveResult::Moved {
                from: GridPos::new(0, 0),
                to: GridPos::new(1, 0),
                reached_exit: false,
            }
        );
        assert_eq!(game.turn(), 1);
    }

    #[test]
    fn entering_exit_is_reported() {
        let mut map = TileMap::new(2, 1, Tile::Floor).unwrap();
        map.set(GridPos::new(1, 0), Tile::Exit).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(
            game.move_player(1, 0),
            MoveResult::Moved {
                from: GridPos::new(0, 0),
                to: GridPos::new(1, 0),
                reached_exit: true,
            }
        );
    }

    #[test]
    fn blocked_move_does_not_consume_turn() {
        let map = TileMap::new(2, 1, Tile::Floor).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(
            game.move_player(1, 0),
            MoveResult::Moved {
                from: GridPos::new(0, 0),
                to: GridPos::new(1, 0),
                reached_exit: false,
            }
        );
        assert_eq!(game.move_player(1, 0), MoveResult::OutsideMap);
        assert_eq!(game.turn(), 1);
    }

    #[test]
    fn diagonal_movement_cannot_cut_through_a_wall_corner() {
        let mut map = TileMap::new(2, 2, Tile::Floor).unwrap();
        map.set(GridPos::new(1, 0), Tile::Wall).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(game.move_player(1, 1), MoveResult::Blocked);
        assert_eq!(game.player().position, GridPos::new(0, 0));
        assert_eq!(game.turn(), 0);
    }

    #[test]
    fn diagonal_movement_is_allowed_when_both_sides_are_open() {
        let map = TileMap::new(2, 2, Tile::Floor).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert!(matches!(
            game.move_player(1, 1),
            MoveResult::Moved {
                reached_exit: false,
                ..
            }
        ));
        assert_eq!(game.turn(), 1);
    }

    #[test]
    fn invalid_start_and_non_unit_moves_are_rejected() {
        let mut map = TileMap::new(2, 2, Tile::Wall).unwrap();
        map.set(GridPos::new(0, 0), Tile::Floor).unwrap();
        assert!(GameState::new(map.clone(), GridPos::new(1, 1)).is_none());
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(game.move_player(2, 0), MoveResult::Blocked);
        assert_eq!(game.turn(), 0);
    }

    #[test]
    fn extreme_integer_input_is_rejected_without_overflow() {
        let map = TileMap::new(1, 1, Tile::Floor).unwrap();
        let mut game = GameState::new(map, GridPos::new(0, 0)).unwrap();
        assert_eq!(game.move_player(i32::MIN, i32::MAX), MoveResult::Blocked);
        assert_eq!(game.turn(), 0);
    }
}
