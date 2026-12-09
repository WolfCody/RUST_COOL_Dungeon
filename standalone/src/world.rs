use crate::{GridPos, Tile, TileMap};

const DEFAULT_PLAYER_HIT_POINTS: u32 = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerState {
    pub position: GridPos,
}

/// A simple deterministic enemy record owned by the game simulation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnemyState {
    id: u64,
    position: GridPos,
    hit_points: u32,
    attack_power: u32,
}

impl EnemyState {
    pub const fn id(&self) -> u64 {
        self.id
    }

    pub const fn position(&self) -> GridPos {
        self.position
    }

    pub const fn hit_points(&self) -> u32 {
        self.hit_points
    }

    pub const fn attack_power(&self) -> u32 {
        self.attack_power
    }

    pub const fn is_alive(&self) -> bool {
        self.hit_points > 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnemyAttackEvent {
    pub enemy_id: u64,
    pub damage_dealt: u32,
    pub remaining_player_hit_points: u32,
    pub player_defeated: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpawnEnemyError {
    InvalidHitPoints,
    InvalidAttackPower,
    NotWalkable,
    Occupied,
    DuplicateId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttackResult {
    Hit {
        enemy_id: u64,
        damage_dealt: u32,
        remaining_hit_points: u32,
        defeated: bool,
    },
    NoTarget,
    OutOfRange,
    InvalidDamage,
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
    player_hit_points: u32,
    enemies: Vec<EnemyState>,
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
            player_hit_points: DEFAULT_PLAYER_HIT_POINTS,
            enemies: Vec::new(),
            turn: 0,
        })
    }

    pub const fn player(&self) -> PlayerState {
        self.player
    }

    pub const fn player_hit_points(&self) -> u32 {
        self.player_hit_points
    }

    pub const fn player_is_alive(&self) -> bool {
        self.player_hit_points > 0
    }

    pub const fn turn(&self) -> u64 {
        self.turn
    }

    pub fn map(&self) -> &TileMap {
        &self.map
    }

    pub fn enemies(&self) -> &[EnemyState] {
        &self.enemies
    }

    /// Add an enemy to a walkable, unoccupied tile.
    ///
    /// Entity IDs remain unique for the lifetime of this game state, including
    /// after an enemy has been defeated.
    pub fn spawn_enemy(
        &mut self,
        id: u64,
        position: GridPos,
        hit_points: u32,
        attack_power: u32,
    ) -> Result<(), SpawnEnemyError> {
        if hit_points == 0 {
            return Err(SpawnEnemyError::InvalidHitPoints);
        }
        if attack_power == 0 {
            return Err(SpawnEnemyError::InvalidAttackPower);
        }
        if !self.map.can_enter(position) {
            return Err(SpawnEnemyError::NotWalkable);
        }
        if position == self.player.position
            || self
                .enemies
                .iter()
                .any(|enemy| enemy.is_alive() && enemy.position == position)
        {
            return Err(SpawnEnemyError::Occupied);
        }
        if self.enemies.iter().any(|enemy| enemy.id == id) {
            return Err(SpawnEnemyError::DuplicateId);
        }

        self.enemies.push(EnemyState {
            id,
            position,
            hit_points,
            attack_power,
        });
        Ok(())
    }

    /// Resolve a deterministic adjacent melee attack.
    ///
    /// Only a successful attack consumes a turn. Damage is capped at the
    /// target's remaining health, so the reported amount is the actual damage.
    pub fn attack(&mut self, target: GridPos, damage: u32) -> AttackResult {
        if damage == 0 {
            return AttackResult::InvalidDamage;
        }
        if self.player.position.chebyshev_distance(target) > 1 {
            return AttackResult::OutOfRange;
        }

        let Some(enemy) = self
            .enemies
            .iter_mut()
            .find(|enemy| enemy.position == target && enemy.is_alive())
        else {
            return AttackResult::NoTarget;
        };

        let damage_dealt = damage.min(enemy.hit_points);
        enemy.hit_points -= damage_dealt;
        let remaining_hit_points = enemy.hit_points;
        let defeated = remaining_hit_points == 0;
        let enemy_id = enemy.id;
        self.turn = self.turn.saturating_add(1);

        AttackResult::Hit {
            enemy_id,
            damage_dealt,
            remaining_hit_points,
            defeated,
        }
    }

    /// Resolve one enemy response phase in stable spawn order.
    ///
    /// Only living enemies at an adjacent tile can strike. Diagonal attacks
    /// require both side cells to be open, so enemies cannot hit through a
    /// blocked corner. The phase is a consequence of the player's action and
    /// therefore does not increment the player's turn counter a second time.
    pub fn resolve_enemy_phase(&mut self) -> Vec<EnemyAttackEvent> {
        let mut events = Vec::new();

        for index in 0..self.enemies.len() {
            if !self.player_is_alive() {
                break;
            }

            let enemy = self.enemies[index];
            if !enemy.is_alive() || !self.enemy_can_attack_from(enemy.position) {
                continue;
            }

            let damage_dealt = enemy.attack_power.min(self.player_hit_points);
            self.player_hit_points -= damage_dealt;
            events.push(EnemyAttackEvent {
                enemy_id: enemy.id,
                damage_dealt,
                remaining_player_hit_points: self.player_hit_points,
                player_defeated: self.player_hit_points == 0,
            });
        }

        events
    }

    fn enemy_can_attack_from(&self, enemy_position: GridPos) -> bool {
        let player_position = self.player.position;
        if player_position.chebyshev_distance(enemy_position) != 1 {
            return false;
        }

        let dx = enemy_position.x - player_position.x;
        let dy = enemy_position.y - player_position.y;
        if dx == 0 || dy == 0 {
            return true;
        }

        let Some(horizontal) = player_position.offset(dx, 0) else {
            return false;
        };
        let Some(vertical) = player_position.offset(0, dy) else {
            return false;
        };

        self.map.can_enter(horizontal) && self.map.can_enter(vertical)
    }

    /// Apply one orthogonal or diagonal step.
    ///
    /// Failed moves do not consume a turn. Diagonal movement requires both
    /// adjacent orthogonal cells to be walkable, preventing corner cutting.
    /// Living enemies also block movement until they are defeated.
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
        if self
            .enemies
            .iter()
            .any(|enemy| enemy.is_alive() && enemy.position == next)
        {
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

    fn open_game() -> GameState {
        let map = TileMap::new(5, 5, Tile::Floor).unwrap();
        GameState::new(map, GridPos::new(2, 2)).unwrap()
    }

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

    #[test]
    fn spawning_enemies_validates_position_and_unique_identity() {
        let mut game = open_game();
        let enemy_position = GridPos::new(3, 2);

        assert_eq!(game.spawn_enemy(7, enemy_position, 5, 2), Ok(()));
        assert_eq!(
            game.spawn_enemy(7, GridPos::new(4, 2), 5, 2),
            Err(SpawnEnemyError::DuplicateId)
        );
        assert_eq!(
            game.spawn_enemy(8, enemy_position, 5, 2),
            Err(SpawnEnemyError::Occupied)
        );
        assert_eq!(
            game.spawn_enemy(9, GridPos::new(2, 2), 5, 2),
            Err(SpawnEnemyError::Occupied)
        );
        assert_eq!(
            game.spawn_enemy(10, GridPos::new(9, 9), 5, 2),
            Err(SpawnEnemyError::NotWalkable)
        );
        assert_eq!(
            game.spawn_enemy(11, GridPos::new(4, 2), 0, 2),
            Err(SpawnEnemyError::InvalidHitPoints)
        );
        assert_eq!(
            game.spawn_enemy(12, GridPos::new(4, 2), 5, 0),
            Err(SpawnEnemyError::InvalidAttackPower)
        );
        assert_eq!(game.turn(), 0);
    }

    #[test]
    fn adjacent_attacks_apply_capped_damage_and_defeat_the_enemy() {
        let mut game = open_game();
        let enemy_position = GridPos::new(3, 2);
        game.spawn_enemy(42, enemy_position, 5, 3).unwrap();

        assert_eq!(
            game.attack(enemy_position, 3),
            AttackResult::Hit {
                enemy_id: 42,
                damage_dealt: 3,
                remaining_hit_points: 2,
                defeated: false,
            }
        );
        assert_eq!(
            game.attack(enemy_position, 9),
            AttackResult::Hit {
                enemy_id: 42,
                damage_dealt: 2,
                remaining_hit_points: 0,
                defeated: true,
            }
        );
        assert!(!game.enemies()[0].is_alive());
        assert_eq!(game.turn(), 2);
    }

    #[test]
    fn attacks_out_of_range_or_without_a_target_do_not_consume_turn() {
        let mut game = open_game();
        let distant = GridPos::new(4, 2);

        assert_eq!(game.attack(distant, 2), AttackResult::OutOfRange);
        assert_eq!(game.attack(GridPos::new(3, 2), 2), AttackResult::NoTarget);
        assert_eq!(
            game.attack(GridPos::new(3, 2), 0),
            AttackResult::InvalidDamage
        );
        assert_eq!(game.turn(), 0);
    }

    #[test]
    fn living_enemy_blocks_movement_and_defeated_enemy_does_not() {
        let mut game = open_game();
        let enemy_position = GridPos::new(3, 2);
        game.spawn_enemy(5, enemy_position, 2, 1).unwrap();

        assert_eq!(game.move_player(1, 0), MoveResult::Blocked);
        assert_eq!(game.turn(), 0);

        assert!(matches!(
            game.attack(enemy_position, 2),
            AttackResult::Hit { defeated: true, .. }
        ));
        assert!(matches!(
            game.move_player(1, 0),
            MoveResult::Moved { to, .. } if to == enemy_position
        ));
        assert_eq!(game.turn(), 2);
    }

    #[test]
    fn adjacent_enemy_phase_applies_damage_without_double_counting_the_turn() {
        let mut game = open_game();
        game.spawn_enemy(9, GridPos::new(3, 2), 4, 3).unwrap();

        let events = game.resolve_enemy_phase();

        assert_eq!(
            events,
            vec![EnemyAttackEvent {
                enemy_id: 9,
                damage_dealt: 3,
                remaining_player_hit_points: 17,
                player_defeated: false,
            }]
        );
        assert_eq!(game.player_hit_points(), 17);
        assert!(game.player_is_alive());
        assert_eq!(game.turn(), 0);
    }

    #[test]
    fn enemies_cannot_attack_diagonally_through_a_blocked_corner() {
        let mut map = TileMap::new(5, 5, Tile::Floor).unwrap();
        map.set(GridPos::new(3, 2), Tile::Wall).unwrap();
        let mut game = GameState::new(map, GridPos::new(2, 2)).unwrap();
        game.spawn_enemy(10, GridPos::new(3, 3), 4, 3).unwrap();

        assert!(game.resolve_enemy_phase().is_empty());
        assert_eq!(game.player_hit_points(), DEFAULT_PLAYER_HIT_POINTS);
    }

    #[test]
    fn defeated_enemies_do_not_attack_and_multiple_enemies_stop_at_player_defeat() {
        let mut game = open_game();
        let first = GridPos::new(3, 2);
        let second = GridPos::new(2, 3);
        let third = GridPos::new(1, 2);
        game.spawn_enemy(1, first, 1, 30).unwrap();
        game.spawn_enemy(2, second, 1, 30).unwrap();
        game.spawn_enemy(3, third, 1, 5).unwrap();
        assert!(matches!(
            game.attack(first, 1),
            AttackResult::Hit { defeated: true, .. }
        ));

        let events = game.resolve_enemy_phase();

        assert_eq!(
            events,
            vec![EnemyAttackEvent {
                enemy_id: 2,
                damage_dealt: DEFAULT_PLAYER_HIT_POINTS,
                remaining_player_hit_points: 0,
                player_defeated: true,
            }]
        );
        assert_eq!(game.player_hit_points(), 0);
        assert!(!game.player_is_alive());
    }
}
