//! Platform-independent real-time FPS simulation primitives.
//!
//! This crate is independent of LibGDX, Android, JNI and any graphics API.
//! It owns fixed-step time, continuous player movement/look and weapon timers.
//! Rendering consumes its state; it must never become the source of hit or
//! collision decisions.

pub mod aim_stability;
mod amok;
mod arcane_armor;
mod barkskin;
pub mod boss_intro;
pub mod clock;
pub mod combat;
pub mod combat_adrenaline;
pub mod consumable;
pub mod controller;
mod corrosive;
pub mod dev_console;
pub mod drink_fx;
pub mod enemy;
pub mod enemy_alert;
pub mod field_tree;
pub mod hitscan;
pub mod hotbar;
pub mod hud_layout;
pub mod identification;
mod mirror;
pub mod navigation;
mod prism;
pub mod projectile;
pub mod ray;
pub mod red_moon_boss;
pub mod rune_fx;
pub mod runtime;
pub mod stamina;
pub mod status_effects;
pub mod stress;
pub mod suppression;
pub mod tactical_slot;
pub mod target_damage;
pub mod throwable;
pub mod trauma;
pub mod weapon;
pub mod wolf_health;

pub use aim_stability::AimStability;
pub use combat::{
    advance_combat, advance_combat_with_spread_multiplier, CombatError, CombatFrame, CombatProfile,
    ShotImpact,
};
pub use combat_adrenaline::CombatAdrenaline;
pub use controller::{ControlInput, ControllerConfig, GridCollision, PlayerController, Vec2};
pub use enemy::{
    EnemyAttackEvent, EnemyAttackStyle, EnemyBrain, EnemyConfig, EnemyError, EnemyFrame, EnemyMode,
    EnemyPerception, EnemyStatusEffect, NoiseStimulus,
};
pub use enemy_alert::EnemyAlertNetwork;
pub use navigation::{find_navigation_path, NavigationError};
pub use projectile::{
    DirectedProjectileShot, Projectile, ProjectileError, ProjectileImpact, ProjectileSystem,
};
pub use ray::{AimRay, Vec3};
pub use runtime::{
    FpsDamageFeedback, FpsEnemyFrame, FpsEnemySense, FpsEnemyUnit, FpsRuntime, FpsRuntimeError,
    FpsRuntimeFrame, FpsStepInput, ShotTracer,
};
pub use stamina::Stamina;
pub use status_effects::{StatusEffects, StatusError, StatusKind, StatusPulse};
pub use stress::StressResponse;
pub use target_damage::{FpsDamageEvent, FpsDamageKind, FpsTargetState, TargetDamageError};
pub use weapon::{WeaponFrame, WeaponInput, WeaponSpec, WeaponState, AK47_GAMEPLAY_PROFILE};

pub mod counter_lab;
