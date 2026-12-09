// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic firearm state and tile-based shot resolution.
//!
//! Numeric values are fictional game-balance units. They are not intended to
//! describe or reproduce real-world firearm performance.

use crate::ballistics::{Ballistica, BallisticaError, BallisticaParams, ProjectileMap};
use crate::geometry::PointI;
use crate::grid::GridSize;

/// First game prototype profile, named after the project's reference asset.
pub const AK47_PROTOTYPE: FirearmSpec = FirearmSpec {
    magazine_capacity: 30,
    fire_interval_ticks: 2,
    reload_ticks: 24,
    base_damage: 18,
    range_tiles: 12,
    base_spread_milliradians: 12,
    recoil_per_shot_milliradians: 28,
    max_recoil_milliradians: 180,
    recoil_recovery_per_tick: 9,
};

/// Balance parameters for a firearm archetype.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirearmSpec {
    pub magazine_capacity: u16,
    pub fire_interval_ticks: u16,
    pub reload_ticks: u16,
    pub base_damage: u16,
    pub range_tiles: u16,
    pub base_spread_milliradians: u16,
    pub recoil_per_shot_milliradians: u16,
    pub max_recoil_milliradians: u16,
    pub recoil_recovery_per_tick: u16,
}

impl FirearmSpec {
    pub fn validate(self) -> Result<(), FirearmError> {
        if self.magazine_capacity == 0
            || self.fire_interval_ticks == 0
            || self.reload_ticks == 0
            || self.base_damage == 0
            || self.range_tiles == 0
        {
            return Err(FirearmError::InvalidSpecification);
        }
        Ok(())
    }

    /// Damage falls linearly to half at the weapon's maximum game range.
    pub fn damage_at_range(self, distance: u16) -> Result<u16, FirearmError> {
        self.validate()?;
        if distance > self.range_tiles {
            return Err(FirearmError::OutOfRange {
                distance,
                maximum: self.range_tiles,
            });
        }
        let loss =
            u32::from(self.base_damage) * u32::from(distance) / (2 * u32::from(self.range_tiles));
        Ok(self.base_damage - loss as u16)
    }
}

/// Mutable weapon state. The specification is stored to prevent callers from
/// changing magazine capacity or timing halfway through a reload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirearmState {
    spec: FirearmSpec,
    magazine: u16,
    reserve: u16,
    next_fire_tick: u64,
    reload_complete_tick: Option<u64>,
    recoil_milliradians: u16,
    last_update_tick: u64,
}

impl FirearmState {
    pub fn new(spec: FirearmSpec, magazine: u16, reserve: u16) -> Result<Self, FirearmError> {
        spec.validate()?;
        if magazine > spec.magazine_capacity {
            return Err(FirearmError::MagazineExceedsCapacity {
                loaded: magazine,
                capacity: spec.magazine_capacity,
            });
        }
        Ok(Self {
            spec,
            magazine,
            reserve,
            next_fire_tick: 0,
            reload_complete_tick: None,
            recoil_milliradians: 0,
            last_update_tick: 0,
        })
    }

    pub const fn magazine(&self) -> u16 {
        self.magazine
    }
    pub const fn reserve(&self) -> u16 {
        self.reserve
    }
    pub const fn recoil_milliradians(&self) -> u16 {
        self.recoil_milliradians
    }
    pub const fn is_reloading(&self) -> bool {
        self.reload_complete_tick.is_some()
    }

    /// Advance simulation time, recover recoil and complete an expired reload.
    pub fn advance_to(&mut self, now: u64) -> Result<FirearmUpdate, FirearmError> {
        if now < self.last_update_tick {
            return Err(FirearmError::TimeWentBackwards {
                previous: self.last_update_tick,
                requested: now,
            });
        }
        let elapsed = now - self.last_update_tick;
        let recovered = elapsed
            .saturating_mul(u64::from(self.spec.recoil_recovery_per_tick))
            .min(u64::from(u16::MAX)) as u16;
        self.recoil_milliradians = self.recoil_milliradians.saturating_sub(recovered);
        self.last_update_tick = now;

        let mut reloaded_rounds = 0;
        if self
            .reload_complete_tick
            .is_some_and(|deadline| now >= deadline)
        {
            let missing = self.spec.magazine_capacity - self.magazine;
            reloaded_rounds = missing.min(self.reserve);
            self.magazine += reloaded_rounds;
            self.reserve -= reloaded_rounds;
            self.reload_complete_tick = None;
        }
        Ok(FirearmUpdate {
            reloaded_rounds,
            recoil_milliradians: self.recoil_milliradians,
            reloading: self.is_reloading(),
        })
    }

    /// Start a timed reload; reserve ammunition is transferred only on finish.
    pub fn start_reload(&mut self, now: u64) -> Result<u64, FirearmError> {
        self.advance_to(now)?;
        if let Some(deadline) = self.reload_complete_tick {
            return Err(FirearmError::AlreadyReloading {
                complete_at: deadline,
            });
        }
        if self.magazine == self.spec.magazine_capacity {
            return Err(FirearmError::MagazineFull);
        }
        if self.reserve == 0 {
            return Err(FirearmError::NoReserveAmmo);
        }
        let deadline = now
            .checked_add(u64::from(self.spec.reload_ticks))
            .ok_or(FirearmError::TickOverflow)?;
        self.reload_complete_tick = Some(deadline);
        Ok(deadline)
    }

    /// Attempt one shot at the given fixed simulation tick and target range.
    pub fn try_fire(&mut self, now: u64, distance: u16) -> Result<FirearmShot, FirearmError> {
        self.advance_to(now)?;
        if let Some(deadline) = self.reload_complete_tick {
            return Err(FirearmError::Reloading {
                complete_at: deadline,
            });
        }
        if now < self.next_fire_tick {
            return Err(FirearmError::Cooldown {
                available_at: self.next_fire_tick,
            });
        }
        if self.magazine == 0 {
            return Err(FirearmError::EmptyMagazine);
        }

        // Validate range before consuming a round.
        let damage = self.spec.damage_at_range(distance)?;
        let next_fire = now
            .checked_add(u64::from(self.spec.fire_interval_ticks))
            .ok_or(FirearmError::TickOverflow)?;
        let spread = self
            .spec
            .base_spread_milliradians
            .saturating_add(self.recoil_milliradians);
        self.magazine -= 1;
        self.next_fire_tick = next_fire;
        self.recoil_milliradians = self
            .recoil_milliradians
            .saturating_add(self.spec.recoil_per_shot_milliradians)
            .min(self.spec.max_recoil_milliradians);

        Ok(FirearmShot {
            tick: now,
            distance_tiles: distance,
            damage,
            spread_milliradians: spread,
            recoil_after_shot_milliradians: self.recoil_milliradians,
            magazine_remaining: self.magazine,
        })
    }
}

/// Result of advancing a weapon's timers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirearmUpdate {
    pub reloaded_rounds: u16,
    pub recoil_milliradians: u16,
    pub reloading: bool,
}

/// Deterministic gameplay result of one accepted trigger event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirearmShot {
    pub tick: u64,
    pub distance_tiles: u16,
    pub damage: u16,
    pub spread_milliradians: u16,
    pub recoil_after_shot_milliradians: u16,
    pub magazine_remaining: u16,
}

/// Errors from firearm state and trajectory resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirearmError {
    InvalidSpecification,
    MagazineExceedsCapacity { loaded: u16, capacity: u16 },
    MagazineFull,
    EmptyMagazine,
    NoReserveAmmo,
    AlreadyReloading { complete_at: u64 },
    Reloading { complete_at: u64 },
    Cooldown { available_at: u64 },
    TimeWentBackwards { previous: u64, requested: u64 },
    TickOverflow,
    OutOfRange { distance: u16, maximum: u16 },
    Ballistics(BallisticaError),
}

impl core::fmt::Display for FirearmError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidSpecification => f.write_str("invalid firearm specification"),
            Self::MagazineExceedsCapacity { loaded, capacity } => {
                write!(f, "magazine has {loaded} rounds; capacity is {capacity}")
            }
            Self::MagazineFull => f.write_str("magazine is full"),
            Self::EmptyMagazine => f.write_str("magazine is empty"),
            Self::NoReserveAmmo => f.write_str("no reserve ammunition"),
            Self::AlreadyReloading { complete_at } => {
                write!(f, "reload already completes at tick {complete_at}")
            }
            Self::Reloading { complete_at } => {
                write!(f, "weapon is reloading until tick {complete_at}")
            }
            Self::Cooldown { available_at } => {
                write!(f, "weapon can fire again at tick {available_at}")
            }
            Self::TimeWentBackwards {
                previous,
                requested,
            } => write!(
                f,
                "simulation tick moved backwards from {previous} to {requested}"
            ),
            Self::TickOverflow => f.write_str("weapon timer overflow"),
            Self::OutOfRange { distance, maximum } => {
                write!(f, "target is {distance} tiles away; maximum is {maximum}")
            }
            Self::Ballistics(error) => write!(f, "shot trajectory failed: {error}"),
        }
    }
}
impl std::error::Error for FirearmError {}

/// Trace a gameplay shot through the authoritative tile grid.
pub fn trace_shot(
    spec: FirearmSpec,
    grid: GridSize,
    from: PointI,
    to: PointI,
    map: ProjectileMap<'_>,
) -> Result<Ballistica, FirearmError> {
    spec.validate()?;
    let distance = from.x.abs_diff(to.x).max(from.y.abs_diff(to.y));
    if distance > u32::from(spec.range_tiles) {
        return Err(FirearmError::OutOfRange {
            distance: distance.min(u32::from(u16::MAX)) as u16,
            maximum: spec.range_tiles,
        });
    }
    Ballistica::build(grid, from, to, map, BallisticaParams::PROJECTILE)
        .map_err(FirearmError::Ballistics)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapon() -> FirearmState {
        FirearmState::new(AK47_PROTOTYPE, AK47_PROTOTYPE.magazine_capacity, 60).unwrap()
    }

    #[test]
    fn shots_consume_ammo_and_obey_fire_rate() {
        let mut gun = weapon();
        assert_eq!(gun.try_fire(0, 2).unwrap().magazine_remaining, 29);
        assert_eq!(
            gun.try_fire(1, 2),
            Err(FirearmError::Cooldown { available_at: 2 })
        );
        assert_eq!(gun.try_fire(2, 2).unwrap().magazine_remaining, 28);
    }

    #[test]
    fn empty_magazine_cannot_fire() {
        let mut gun = FirearmState::new(AK47_PROTOTYPE, 0, 10).unwrap();
        assert_eq!(gun.try_fire(0, 1), Err(FirearmError::EmptyMagazine));
    }

    #[test]
    fn reload_transfers_only_available_reserve_after_timer() {
        let mut gun = FirearmState::new(AK47_PROTOTYPE, 28, 3).unwrap();
        let deadline = gun.start_reload(5).unwrap();
        assert_eq!(deadline, 29);
        assert_eq!(
            gun.try_fire(6, 1),
            Err(FirearmError::Reloading {
                complete_at: deadline
            })
        );
        assert_eq!(gun.advance_to(deadline).unwrap().reloaded_rounds, 2);
        assert_eq!((gun.magazine(), gun.reserve()), (30, 1));
    }

    #[test]
    fn recoil_accumulates_during_fast_fire_and_recovers_over_time() {
        let mut gun = weapon();
        gun.try_fire(0, 1).unwrap();
        gun.try_fire(2, 1).unwrap();
        gun.try_fire(4, 1).unwrap();
        assert_eq!(gun.recoil_milliradians(), 48);
        assert_eq!(gun.advance_to(10).unwrap().recoil_milliradians, 0);
    }

    #[test]
    fn damage_falls_off_with_distance_and_checks_range() {
        assert_eq!(AK47_PROTOTYPE.damage_at_range(0), Ok(18));
        assert_eq!(AK47_PROTOTYPE.damage_at_range(12), Ok(9));
        assert_eq!(
            AK47_PROTOTYPE.damage_at_range(13),
            Err(FirearmError::OutOfRange {
                distance: 13,
                maximum: 12
            })
        );
    }

    #[test]
    fn invalid_ticks_and_magazine_sizes_are_rejected() {
        let mut gun = weapon();
        gun.advance_to(5).unwrap();
        assert!(matches!(
            gun.advance_to(4),
            Err(FirearmError::TimeWentBackwards { .. })
        ));
        assert!(matches!(
            FirearmState::new(AK47_PROTOTYPE, 31, 0),
            Err(FirearmError::MagazineExceedsCapacity { .. })
        ));
    }

    #[test]
    fn invalid_range_does_not_consume_ammunition() {
        let mut gun = weapon();
        assert!(gun.try_fire(0, 13).is_err());
        assert_eq!(gun.magazine(), 30);
    }
}
