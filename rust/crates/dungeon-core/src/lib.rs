//! Rust gameplay foundation for the RUST_COOL_Dungeon fork.
//!
//! This crate is intentionally platform-independent. It must not depend on
//! Android, Gradle, LibGDX, or JNI so its logic can be tested on a host machine.

pub mod bool_array;
pub mod geometry;
pub mod grid;
pub mod math;
