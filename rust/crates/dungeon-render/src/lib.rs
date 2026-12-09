//! Platform-independent rendering mathematics for RUST_COOL_Dungeon.
//!
//! This crate does not own world state or issue graphics API calls. It turns
//! logical tile coordinates into deterministic 2.5D presentation coordinates.

pub mod projection;
