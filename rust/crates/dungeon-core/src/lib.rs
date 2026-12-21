//! Rust gameplay foundation for the RUST_COOL_Dungeon fork.
//!
//! This crate is platform-independent. It does not depend on Android, Gradle,
//! LibGDX, or JNI, so its algorithms can be tested on a host machine.

pub mod amulet_floor;
pub mod ballistics;
pub mod biome;
pub mod bleeding;
pub mod blob_effects;
pub mod blobs;
pub mod bool_array;
pub mod buffs;
pub mod burning;
pub mod cave_decoration;
pub mod caves_arena;
pub mod character_damage;
pub mod combat_math;
pub mod cone_aoe;
pub mod confusion_gas;
pub mod corrosion;
pub mod corrosive_gas;
pub mod destruction;
pub mod door_fracture;
pub mod drive_props;
pub mod drive_sim;
pub mod dungeon_seed;
pub mod electricity;
pub mod firearms;
pub mod fracture_motion;
pub mod fragments;
pub mod geometry;
pub mod grass_overlay;
pub mod grid;
pub mod halls_arena;
pub mod hero_combat;
pub mod hit_resolution;
pub mod holiday;
pub mod inventory;
pub mod math;
pub mod maze;
pub mod mob_ai;
pub mod mob_ai_behavior;
pub mod movement;
pub mod painter;
pub mod patch;
pub mod poison;
pub mod prison_boss;
pub mod red_moon_floor;
pub mod regular_builder;
pub mod regular_level;
pub mod rng;
pub mod room_layout;
pub mod room_placement;
pub mod rose_quest;
pub mod save_index;
pub mod scheduler;
pub mod settings;
pub mod shadow_casting;
pub mod stench_gas;
pub mod surface_town;
pub mod terrain_height;
pub mod terrain_masks;
pub mod town_arcade;
pub mod town_jukebox;
pub mod trap_placement;
pub mod vertical_corridor;
pub mod visibility;
pub mod water_overlay;
pub mod web;

pub mod heap_order;
pub mod lift_lab;
pub mod loot_deck;
pub mod mine_gold;
pub mod mob_rotation;

pub mod grocery_lab;
