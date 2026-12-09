// SPDX-License-Identifier: GPL-3.0-or-later
//
// Scheduling semantics adapted from Shattered Pixel Dungeon Actor.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic, platform-independent turn scheduling.
//!
//! This module ports the timing and ordering foundation of the legacy Actor
//! system. It deliberately does not execute actor callbacks, wait for sprites,
//! access global game state, or own actor/buff objects. The application
//! adapter remains responsible for those concerns while it migrates callers.
//!
//! Equal-time actors are ordered by descending priority and then ascending
//! stable actor ID. The legacy Java HashSet did not define the final tie-break,
//! so the explicit ID ordering makes Rust replays deterministic.

use std::collections::BTreeMap;

/// Stable identity used by the turn scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId(u32);

impl ActorId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Default actor priorities matching the legacy Java scheduler.
pub mod priority {
    pub const VISUAL_EFFECT: i16 = 100;
    pub const HERO: i16 = 0;
    pub const BLOB: i16 = -10;
    pub const MOB: i16 = -20;
    pub const BUFF: i16 = -30;
    pub const DEFAULT: i16 = -100;
}

/// A snapshot of an actor's scheduled turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledActor {
    pub id: ActorId,
    pub time: f32,
    pub priority: i16,
}

/// Invalid scheduler input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulerError {
    NonFiniteTime,
    UnknownActor,
}

impl core::fmt::Display for SchedulerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteTime => f.write_str("actor time must be finite"),
            Self::UnknownActor => f.write_str("actor is not registered with the scheduler"),
        }
    }
}

impl std::error::Error for SchedulerError {}

/// Owns actor timing metadata and selects the next actor to act.
///
/// The scheduler stores no game objects. Actor IDs are supplied by the
/// application and remain stable across serialization boundaries.
#[derive(Debug, Clone, Default)]
pub struct TurnScheduler {
    actors: BTreeMap<ActorId, ScheduledActor>,
    now: f32,
    current: Option<ActorId>,
}

impl TurnScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn now(&self) -> f32 {
        self.now
    }

    pub const fn current_actor(&self) -> Option<ActorId> {
        self.current
    }

    pub fn is_processing(&self) -> bool {
        self.current.is_some()
    }

    pub fn current_priority(&self) -> i16 {
        self.current
            .and_then(|id| self.actors.get(&id).map(|actor| actor.priority))
            .unwrap_or(priority::HERO)
    }

    pub fn len(&self) -> usize {
        self.actors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
    }

    pub fn get(&self, id: ActorId) -> Option<ScheduledActor> {
        self.actors.get(&id).copied()
    }

    /// Register an actor at an absolute simulation time.
    ///
    /// Returns false when the actor is already registered, matching the
    /// legacy add operation's no-op behavior for duplicate actors.
    pub fn add_at(
        &mut self,
        id: ActorId,
        time: f32,
        actor_priority: i16,
    ) -> Result<bool, SchedulerError> {
        if !time.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        if self.actors.contains_key(&id) {
            return Ok(false);
        }
        self.actors.insert(
            id,
            ScheduledActor {
                id,
                time,
                priority: actor_priority,
            },
        );
        Ok(true)
    }

    /// Register an actor after the current time, clamping negative delays to 0.
    pub fn add_delayed(
        &mut self,
        id: ActorId,
        delay: f32,
        actor_priority: i16,
    ) -> Result<bool, SchedulerError> {
        if !delay.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        self.add_at(id, self.now + delay.max(0.0), actor_priority)
    }

    pub fn remove(&mut self, id: ActorId) -> Option<ScheduledActor> {
        if self.current == Some(id) {
            self.current = None;
        }
        self.actors.remove(&id)
    }

    /// Select and mark the next actor, advancing the scheduler's current time.
    ///
    /// Ordering is earliest time, highest priority, then lowest stable ID.
    pub fn next_actor(&mut self) -> Option<ScheduledActor> {
        let next = self.actors.values().copied().min_by(|left, right| {
            left.time
                .total_cmp(&right.time)
                .then_with(|| right.priority.cmp(&left.priority))
                .then_with(|| left.id.cmp(&right.id))
        });
        self.current = next.map(|actor| actor.id);
        if let Some(actor) = next {
            self.now = actor.time;
        }
        next
    }

    /// Clear the current actor after its callback has completed.
    pub fn finish_turn(&mut self, id: ActorId) -> bool {
        if self.current == Some(id) {
            self.current = None;
            true
        } else {
            false
        }
    }

    /// Prevent actor processing from advancing until this actor is finished.
    pub fn cancel_next(&mut self, id: ActorId) -> Result<(), SchedulerError> {
        if !self.actors.contains_key(&id) {
            return Err(SchedulerError::UnknownActor);
        }
        if self.current.is_none() {
            self.current = Some(id);
        }
        Ok(())
    }

    /// Add a fixed amount of time to an actor, preserving legacy near-integer rounding.
    pub fn spend_constant(&mut self, id: ActorId, amount: f32) -> Result<(), SchedulerError> {
        if !amount.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        let actor = self
            .actors
            .get_mut(&id)
            .ok_or(SchedulerError::UnknownActor)?;
        let time = actor.time + amount;
        if !time.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        let fractional = (time % 1.0).abs();
        actor.time = if fractional < 0.001 {
            time.round()
        } else {
            time
        };
        Ok(())
    }

    pub fn spend_to_whole(&mut self, id: ActorId) -> Result<(), SchedulerError> {
        let actor = self
            .actors
            .get_mut(&id)
            .ok_or(SchedulerError::UnknownActor)?;
        actor.time = actor.time.ceil();
        Ok(())
    }

    /// Postpone an actor until at least now + amount.
    pub fn postpone(&mut self, id: ActorId, amount: f32) -> Result<(), SchedulerError> {
        if !amount.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        let minimum = self.now + amount;
        if !minimum.is_finite() {
            return Err(SchedulerError::NonFiniteTime);
        }
        let actor = self
            .actors
            .get_mut(&id)
            .ok_or(SchedulerError::UnknownActor)?;
        if actor.time < minimum {
            let fractional = (minimum % 1.0).abs();
            actor.time = if fractional < 0.001 {
                minimum.round()
            } else {
                minimum
            };
        }
        Ok(())
    }

    pub fn time_to_now(&mut self, id: ActorId) -> Result<(), SchedulerError> {
        let actor = self
            .actors
            .get_mut(&id)
            .ok_or(SchedulerError::UnknownActor)?;
        actor.time = self.now;
        Ok(())
    }

    pub fn deactivate(&mut self, id: ActorId) -> Result<(), SchedulerError> {
        let actor = self
            .actors
            .get_mut(&id)
            .ok_or(SchedulerError::UnknownActor)?;
        actor.time = f32::MAX;
        Ok(())
    }

    pub fn cooldown(&self, id: ActorId) -> Result<f32, SchedulerError> {
        self.actors
            .get(&id)
            .map(|actor| actor.time - self.now)
            .ok_or(SchedulerError::UnknownActor)
    }

    /// Shift every scheduled actor and the current clock by the truncated
    /// earliest time. This keeps values bounded while preserving turn order.
    ///
    /// Java casts the earliest float to a signed 32-bit integer; Rust mirrors
    /// that saturating cast before converting the result back to f32.
    pub fn fix_time(&mut self) -> Option<f32> {
        let earliest = self
            .actors
            .values()
            .map(|actor| actor.time)
            .min_by(f32::total_cmp)?;
        let decrement = (earliest as i32) as f32;
        for actor in self.actors.values_mut() {
            actor.time -= decrement;
        }
        self.now -= decrement;
        Some(decrement)
    }

    pub fn clear(&mut self) {
        self.actors.clear();
        self.now = 0.0;
        self.current = None;
    }

    /// Apply a time shift to one actor, useful for status-effect adapters that
    /// intentionally freeze an actor without changing the global clock.
    pub fn delay_actor(&mut self, id: ActorId, amount: f32) -> Result<(), SchedulerError> {
        self.spend_constant(id, amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u32) -> ActorId {
        ActorId::new(value)
    }

    #[test]
    fn selects_earliest_time_then_priority_then_stable_id() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(9), 3.0, priority::HERO).unwrap();
        scheduler.add_at(id(7), 2.0, priority::MOB).unwrap();
        scheduler.add_at(id(5), 2.0, priority::HERO).unwrap();
        scheduler.add_at(id(2), 2.0, priority::HERO).unwrap();

        assert_eq!(scheduler.next_actor().unwrap().id, id(2));
        assert_eq!(scheduler.now(), 2.0);
        assert_eq!(scheduler.current_priority(), priority::HERO);
    }

    #[test]
    fn duplicate_add_is_a_noop_and_negative_delay_is_clamped() {
        let mut scheduler = TurnScheduler::new();
        assert!(scheduler
            .add_delayed(id(1), -4.0, priority::DEFAULT)
            .unwrap());
        assert!(!scheduler.add_delayed(id(1), 8.0, priority::HERO).unwrap());
        assert_eq!(scheduler.get(id(1)).unwrap().time, 0.0);
        assert_eq!(scheduler.len(), 1);
    }

    #[test]
    fn spend_rounds_near_integer_values_like_legacy_actor() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(1), 2.0005, priority::HERO).unwrap();
        scheduler.spend_constant(id(1), 0.0).unwrap();
        assert_eq!(scheduler.get(id(1)).unwrap().time, 2.0);
    }

    #[test]
    fn postpone_only_moves_an_actor_forward() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(1), 2.0, priority::HERO).unwrap();
        scheduler.add_at(id(2), 4.0, priority::MOB).unwrap();
        scheduler.next_actor();
        scheduler.postpone(id(1), 3.0).unwrap();
        scheduler.postpone(id(2), 1.0).unwrap();
        assert_eq!(scheduler.get(id(1)).unwrap().time, 5.0);
        assert_eq!(scheduler.get(id(2)).unwrap().time, 4.0);
    }

    #[test]
    fn finish_cancel_and_remove_keep_current_state_consistent() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(1), 0.0, priority::HERO).unwrap();
        scheduler.add_at(id(2), 0.0, priority::MOB).unwrap();
        assert_eq!(scheduler.next_actor().unwrap().id, id(1));
        assert!(scheduler.finish_turn(id(1)));
        scheduler.cancel_next(id(2)).unwrap();
        assert!(scheduler.is_processing());
        scheduler.remove(id(2));
        assert!(!scheduler.is_processing());
    }

    #[test]
    fn time_compaction_preserves_relative_times() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(1), 104.0, priority::HERO).unwrap();
        scheduler.add_at(id(2), 108.5, priority::MOB).unwrap();
        scheduler.next_actor();
        assert_eq!(scheduler.fix_time(), Some(104.0));
        assert_eq!(scheduler.now(), 0.0);
        assert_eq!(scheduler.get(id(1)).unwrap().time, 0.0);
        assert_eq!(scheduler.get(id(2)).unwrap().time, 4.5);
    }

    #[test]
    fn cooldown_and_clear_follow_clock_semantics() {
        let mut scheduler = TurnScheduler::new();
        scheduler.add_at(id(1), 5.0, priority::HERO).unwrap();
        scheduler.next_actor();
        scheduler.add_at(id(2), 9.0, priority::MOB).unwrap();
        assert_eq!(scheduler.cooldown(id(2)).unwrap(), 4.0);
        scheduler.clear();
        assert!(scheduler.is_empty());
        assert_eq!(scheduler.now(), 0.0);
        assert!(!scheduler.is_processing());
    }

    #[test]
    fn rejects_non_finite_times_and_unknown_actors() {
        let mut scheduler = TurnScheduler::new();
        assert_eq!(
            scheduler.add_at(id(1), f32::NAN, priority::HERO),
            Err(SchedulerError::NonFiniteTime)
        );
        assert_eq!(
            scheduler.spend_constant(id(1), 1.0),
            Err(SchedulerError::UnknownActor)
        );
    }
}
