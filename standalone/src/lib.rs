//! Independent, clean-room game primitives.
//!
//! This crate is a new implementation. It does not import the legacy game
//! runtime and does not expose legacy save or source-level APIs.

mod grid;
mod projection;
mod world;

pub use grid::{GridError, GridPos, Tile, TileMap};
pub use projection::{IsoProjection, ScreenPoint};
pub use world::{GameState, MoveResult, PlayerState};

