//! Platform-independent first-person pseudo-3D rendering mathematics.
//!
//! The crate provides camera/grid math and CPU-side visibility queries. It does
//! not own gameplay state, load models or issue GPU calls; Android rendering
//! consumes immutable world snapshots and these deterministic results.

pub mod billboard;
pub mod blade_atlas;
pub mod camera;
pub mod door_fracture_mesh;
pub mod door_fracture_world;
pub mod dungeon_lighting;
pub mod dzek_inspector;
pub mod fog;
pub mod fracture_debris;
pub mod insignia;
pub mod moon_avatar;
pub mod moon_cape;
pub mod moon_fx;
pub mod moon_slash;
mod moon_weapon_stage;
pub mod operator;
mod packed_mesh;
pub mod projection;
pub mod raycast;
pub mod surface_lighting;
pub mod tiles;
pub mod title_menu;
pub mod viewmodel;
pub mod wall_blocking;
pub mod window_skin;
pub mod wood_props;
pub mod world_mesh;
