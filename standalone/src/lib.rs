//! Independent, clean-room game primitives.
//!
//! This crate is a new implementation. It does not import the legacy game
//! runtime and does not expose legacy save or source-level APIs.

mod actor;
mod generation;
mod grid;
mod pathfinding;
mod projection;
mod render_order;
mod world;

pub use actor::{Actor, ActorError, ActorId, DamageReport, Faction, HealingReport};
pub use generation::{Dungeon, GenerationConfig, GenerationError, Room};
pub use grid::{GridError, GridPos, Tile, TileMap};
pub use pathfinding::{find_path, PathError};
pub use projection::{IsoProjection, ScreenPoint};
pub use render_order::{sort_back_to_front, RenderItem};
pub use world::{AttackResult, EnemyState, GameState, MoveResult, PlayerState, SpawnEnemyError};
pub use world::{
    AttackResult, EnemyAttackEvent, EnemyState, GameState, MoveResult, PlayerState, SpawnEnemyError,
};
