use std::fmt;

use crate::{GameState, GridError, GridPos, Tile, TileMap};

const MAX_MAP_CELLS: usize = 1_048_576;
const MAX_ROOMS: usize = 64;

/// Configuration for deterministic room-and-corridor generation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerationConfig {
    pub width: usize,
    pub height: usize,
    pub min_room_width: usize,
    pub max_room_width: usize,
    pub min_room_height: usize,
    pub max_room_height: usize,
    pub room_count: usize,
    pub attempts_per_room: usize,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            width: 64,
            height: 44,
            min_room_width: 5,
            max_room_width: 10,
            min_room_height: 5,
            max_room_height: 9,
            room_count: 7,
            attempts_per_room: 120,
        }
    }
}

/// Axis-aligned room bounds in tile coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Room {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Room {
    pub fn center(self) -> GridPos {
        GridPos::new(
            (self.x + self.width / 2) as i32,
            (self.y + self.height / 2) as i32,
        )
    }

    fn overlaps_with_clearance(self, other: Self) -> bool {
        let self_right = self.x + self.width + 1;
        let self_bottom = self.y + self.height + 1;
        let other_right = other.x + other.width + 1;
        let other_bottom = other.y + other.height + 1;

        self.x < other_right
            && self_right > other.x
            && self.y < other_bottom
            && self_bottom > other.y
    }
}

/// A generated level plus its designated entrance and exit cells.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dungeon {
    map: TileMap,
    rooms: Vec<Room>,
    start: GridPos,
    exit: GridPos,
    seed: u64,
}

impl Dungeon {
    pub fn generate(config: GenerationConfig, seed: u64) -> Result<Self, GenerationError> {
        validate_config(config)?;

        let mut random = SeededRng::new(seed);
        let mut rooms = Vec::with_capacity(config.room_count);

        for _ in 0..config.room_count {
            let mut accepted = None;

            for _ in 0..config.attempts_per_room {
                let width = random.range_inclusive(config.min_room_width, config.max_room_width);
                let height = random.range_inclusive(config.min_room_height, config.max_room_height);
                let x = random.range_inclusive(1, config.width - width - 1);
                let y = random.range_inclusive(1, config.height - height - 1);
                let candidate = Room {
                    x,
                    y,
                    width,
                    height,
                };

                if rooms
                    .iter()
                    .all(|existing| !candidate.overlaps_with_clearance(*existing))
                {
                    accepted = Some(candidate);
                    break;
                }
            }

            let Some(room) = accepted else {
                return Err(GenerationError::PlacementFailed {
                    placed: rooms.len(),
                    requested: config.room_count,
                });
            };
            rooms.push(room);
        }

        let mut map = TileMap::new(config.width, config.height, Tile::Wall)?;
        for room in &rooms {
            carve_room(&mut map, *room)?;
        }

        for pair in rooms.windows(2) {
            let from = pair[0].center();
            let to = pair[1].center();
            if random.range_inclusive(0, 1) == 0 {
                let corner = GridPos::new(to.x, from.y);
                carve_corridor(&mut map, from, corner)?;
                carve_corridor(&mut map, corner, to)?;
            } else {
                let corner = GridPos::new(from.x, to.y);
                carve_corridor(&mut map, from, corner)?;
                carve_corridor(&mut map, corner, to)?;
            }
        }

        let start = rooms[0].center();
        let exit = rooms[rooms.len() - 1].center();
        map.set(exit, Tile::Exit)?;

        Ok(Self {
            map,
            rooms,
            start,
            exit,
            seed,
        })
    }

    pub fn map(&self) -> &TileMap {
        &self.map
    }

    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    pub const fn start(&self) -> GridPos {
        self.start
    }

    pub const fn exit(&self) -> GridPos {
        self.exit
    }

    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Consume this generated floor and create a playable turn-based state.
    ///
    /// Generation guarantees that the entrance is a walkable cell, so the
    /// resulting game state is valid.
    pub fn into_game(self) -> GameState {
        GameState::new(self.map, self.start)
            .expect("generated dungeon entrance must be walkable")
    }
}

/// Errors produced while validating or building a generated level.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GenerationError {
    InvalidMapDimensions,
    InvalidRoomBounds,
    InvalidRoomCount,
    InvalidAttemptCount,
    PlacementFailed { placed: usize, requested: usize },
    Grid(GridError),
}

impl fmt::Display for GenerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMapDimensions => write!(f, "map dimensions are outside supported limits"),
            Self::InvalidRoomBounds => write!(f, "room size range does not fit the map"),
            Self::InvalidRoomCount => write!(f, "room count must be between 1 and 64"),
            Self::InvalidAttemptCount => write!(f, "placement attempts per room must be positive"),
            Self::PlacementFailed { placed, requested } => {
                write!(f, "placed {placed} of {requested} requested rooms")
            }
            Self::Grid(error) => write!(f, "grid creation failed: {error}"),
        }
    }
}

impl std::error::Error for GenerationError {}

impl From<GridError> for GenerationError {
    fn from(error: GridError) -> Self {
        Self::Grid(error)
    }
}

fn validate_config(config: GenerationConfig) -> Result<(), GenerationError> {
    let dimensions_valid = config.width >= 9
        && config.height >= 9
        && config.width <= i32::MAX as usize
        && config.height <= i32::MAX as usize
        && config
            .width
            .checked_mul(config.height)
            .is_some_and(|area| area <= MAX_MAP_CELLS);

    if !dimensions_valid {
        return Err(GenerationError::InvalidMapDimensions);
    }

    let room_bounds_valid = config.min_room_width >= 3
        && config.min_room_height >= 3
        && config.min_room_width <= config.max_room_width
        && config.min_room_height <= config.max_room_height
        && config.max_room_width <= config.width - 2
        && config.max_room_height <= config.height - 2;

    if !room_bounds_valid {
        return Err(GenerationError::InvalidRoomBounds);
    }
    if config.room_count == 0 || config.room_count > MAX_ROOMS {
        return Err(GenerationError::InvalidRoomCount);
    }
    if config.attempts_per_room == 0 {
        return Err(GenerationError::InvalidAttemptCount);
    }

    Ok(())
}

fn carve_room(map: &mut TileMap, room: Room) -> Result<(), GridError> {
    for y in room.y..room.y + room.height {
        for x in room.x..room.x + room.width {
            map.set(GridPos::new(x as i32, y as i32), Tile::Floor)?;
        }
    }
    Ok(())
}

fn carve_corridor(map: &mut TileMap, from: GridPos, to: GridPos) -> Result<(), GridError> {
    let mut current = from;
    map.set(current, Tile::Floor)?;

    while current.x != to.x {
        current.x += (to.x - current.x).signum();
        map.set(current, Tile::Floor)?;
    }
    while current.y != to.y {
        current.y += (to.y - current.y).signum();
        map.set(current, Tile::Floor)?;
    }

    Ok(())
}

struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    fn next_u64(&mut self) -> u64 {
        let mut value = self.state;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.state = value;
        value.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn range_inclusive(&mut self, minimum: usize, maximum: usize) -> usize {
        if minimum == maximum {
            return minimum;
        }

        let span = (maximum - minimum + 1) as u64;
        let rejection_threshold = span.wrapping_neg() % span;
        loop {
            let value = self.next_u64();
            if value >= rejection_threshold {
                return minimum + (value % span) as usize;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{find_path, MoveResult};

    fn config() -> GenerationConfig {
        GenerationConfig {
            width: 48,
            height: 36,
            min_room_width: 4,
            max_room_width: 8,
            min_room_height: 4,
            max_room_height: 8,
            room_count: 6,
            attempts_per_room: 160,
        }
    }

    #[test]
    fn same_seed_produces_identical_layouts() {
        let first = Dungeon::generate(config(), 0xD00D_F00D).unwrap();
        let second = Dungeon::generate(config(), 0xD00D_F00D).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn generated_rooms_are_carved_and_exit_is_marked() {
        let dungeon = Dungeon::generate(config(), 42).unwrap();

        assert_eq!(dungeon.rooms().len(), config().room_count);
        assert_eq!(dungeon.map().get(dungeon.start()), Ok(Tile::Floor));
        assert_eq!(dungeon.map().get(dungeon.exit()), Ok(Tile::Exit));

        for room in dungeon.rooms() {
            assert!(dungeon.map().can_enter(room.center()));
        }
    }

    #[test]
    fn generated_entrance_is_reachable_from_exit() {
        let dungeon = Dungeon::generate(config(), 7).unwrap();
        let path = find_path(dungeon.map(), dungeon.start(), dungeon.exit())
            .unwrap()
            .unwrap();

        assert!(!path.is_empty());
        assert_eq!(path.last(), Some(&dungeon.exit()));
    }

    #[test]
    fn generated_dungeon_can_be_played_through_to_the_exit() {
        let dungeon = Dungeon::generate(config(), 0xCAFE_BABE).unwrap();
        let start = dungeon.start();
        let exit = dungeon.exit();
        let route = find_path(dungeon.map(), start, exit).unwrap().unwrap();
        assert!(!route.is_empty());
        let mut game = dungeon.into_game();
        let mut current = start;

        for next in route {
            let movement = game.move_player(next.x - current.x, next.y - current.y);
            assert!(matches!(
                movement,
                MoveResult::Moved { to, .. } if to == next
            ));

            if next == exit {
                assert!(matches!(
                    movement,
                    MoveResult::Moved {
                        reached_exit: true,
                        ..
                    }
                ));
            }
            current = next;
        }

        assert_eq!(game.player().position, exit);
    }

    #[test]
    fn generated_map_keeps_a_solid_outer_border() {
        let dungeon = Dungeon::generate(config(), 99).unwrap();
        let map = dungeon.map();

        for x in 0..map.width() {
            assert_eq!(map.get(GridPos::new(x as i32, 0)), Ok(Tile::Wall));
            assert_eq!(
                map.get(GridPos::new(x as i32, map.height() as i32 - 1)),
                Ok(Tile::Wall)
            );
        }
        for y in 0..map.height() {
            assert_eq!(map.get(GridPos::new(0, y as i32)), Ok(Tile::Wall));
            assert_eq!(
                map.get(GridPos::new(map.width() as i32 - 1, y as i32)),
                Ok(Tile::Wall)
            );
        }
    }

    #[test]
    fn invalid_configurations_are_rejected() {
        let invalid = GenerationConfig {
            width: 8,
            ..config()
        };
        assert_eq!(
            Dungeon::generate(invalid, 1),
            Err(GenerationError::InvalidMapDimensions)
        );

        let no_attempts = GenerationConfig {
            attempts_per_room: 0,
            ..config()
        };
        assert_eq!(
            Dungeon::generate(no_attempts, 1),
            Err(GenerationError::InvalidAttemptCount)
        );
    }
}
