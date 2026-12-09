// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Shattered Pixel Dungeon Actor.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Deterministic actor timing and turn selection.
//! Threading, animation waits, and actor callbacks remain in the app adapter.

use std::collections::BTreeMap;

pub const TICK: f32 = 1.0;

pub mod priority {
    pub const VFX: i32 = 100;
    pub const HERO: i32 = 0;
    pub const BLOB: i32 = -10;
    pub const MOB: i32 = -20;
    pub const BUFF: i32 = -30;
    pub const DEFAULT: i32 = -100;
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ActorId(u32);

impl ActorId {
    pub const fn new(value: u32) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }
    pub const fn get(self) -> u32 { self.0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActorTimeError {
    NonFiniteDelta,
    NonFiniteTime,
    UnknownActor(ActorId),
}

impl core::fmt::Display for ActorTimeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonFiniteDelta => f.write_str("actor time delta must be finite"),
            Self::NonFiniteTime => f.write_str("actor time must be finite"),
            Self::UnknownActor(id) => write!(f, "actor {} is not registered", id.get()),
        }
    }
}
impl std::error::Error for ActorTimeError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorClock { time: f32 }

impl Default for ActorClock {
    fn default() -> Self { Self { time: 0.0 } }
}

impl ActorClock {
    pub fn new(time: f32) -> Result<Self, ActorTimeError> {
        if !time.is_finite() { return Err(ActorTimeError::NonFiniteTime); }
        Ok(Self { time })
    }
    pub const fn time(self) -> f32 { self.time }
    pub fn cooldown(self, now: f32) -> f32 { self.time - now }

    pub fn spend_constant(&mut self, amount: f32) -> Result<(), ActorTimeError> {
        if !amount.is_finite() { return Err(ActorTimeError::NonFiniteDelta); }
        self.time = normalize_near_integer(self.time + amount);
        Ok(())
    }
    pub fn spend_to_whole(&mut self) { self.time = self.time.ceil(); }

    pub fn postpone(&mut self, now: f32, amount: f32) -> Result<(), ActorTimeError> {
        if !now.is_finite() || !amount.is_finite() {
            return Err(ActorTimeError::NonFiniteDelta);
        }
        let deadline = now + amount;
        if self.time < deadline { self.time = normalize_near_integer(deadline); }
        Ok(())
    }
    pub fn time_to_now(&mut self, now: f32) { self.time = now; }
    pub fn clear_time(&mut self, now: f32) -> Result<(), ActorTimeError> {
        self.spend_constant(-now)
    }
    pub fn fix_time(&mut self, decrement: f32) -> Result<(), ActorTimeError> {
        self.spend_constant(-decrement)
    }
    pub fn deactivate(&mut self) { self.time = f32::MAX; }
}

fn normalize_near_integer(time: f32) -> f32 {
    if (time % 1.0).abs() < 0.001 { time.round() } else { time }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTurn {
    pub actor: ActorId,
    pub scheduled_time: f32,
    pub priority: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScheduledActor {
    pub clock: ActorClock,
    pub priority: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorScheduler {
    now: f32,
    current: Option<ActorId>,
    actors: BTreeMap<ActorId, ScheduledActor>,
}

impl Default for ActorScheduler {
    fn default() -> Self { Self::new() }
}

impl ActorScheduler {
    pub fn new() -> Self {
        Self { now: 0.0, current: None, actors: BTreeMap::new() }
    }
    pub const fn now(&self) -> f32 { self.now }
    pub fn len(&self) -> usize { self.actors.len() }
    pub fn is_empty(&self) -> bool { self.actors.is_empty() }
    pub const fn current(&self) -> Option<ActorId> { self.current }

    pub fn add(
        &mut self,
        id: ActorId,
        clock: ActorClock,
        actor_priority: i32,
    ) -> Result<bool, ActorTimeError> {
        self.add_delayed(id, clock, actor_priority, 0.0)
    }

    pub fn add_delayed(
        &mut self,
        id: ActorId,
        mut clock: ActorClock,
        actor_priority: i32,
        delay: f32,
    ) -> Result<bool, ActorTimeError> {
        if !delay.is_finite() { return Err(ActorTimeError::NonFiniteDelta); }
        if self.actors.contains_key(&id) { return Ok(false); }
        clock.spend_constant(self.now + delay.max(0.0))?;
        self.actors.insert(id, ScheduledActor { clock, priority: actor_priority });
        Ok(true)
    }

    pub fn remove(&mut self, id: ActorId) -> bool {
        let removed = self.actors.remove(&id).is_some();
        if self.current == Some(id) { self.current = None; }
        removed
    }
    pub fn actor(&self, id: ActorId) -> Option<&ScheduledActor> { self.actors.get(&id) }
    pub fn actor_mut(&mut self, id: ActorId) -> Result<&mut ScheduledActor, ActorTimeError> {
        self.actors.get_mut(&id).ok_or(ActorTimeError::UnknownActor(id))
    }

    /// Earliest time wins; higher priority wins ties. Actor ID gives a stable
    /// final tie-break, unlike Java's unspecified HashSet iteration order.
    pub fn next_turn(&mut self) -> Option<ActorTurn> {
        self.current = None;
        let (id, actor) = self.actors.iter().min_by(|(left_id, left), (right_id, right)| {
            left.clock.time().total_cmp(&right.clock.time())
                .then_with(|| right.priority.cmp(&left.priority))
                .then_with(|| left_id.cmp(right_id))
        })?;
        self.now = actor.clock.time();
        self.current = Some(*id);
        Some(ActorTurn { actor: *id, scheduled_time: self.now, priority: actor.priority })
    }

    pub fn next(&mut self, id: ActorId) {
        if self.current == Some(id) { self.current = None; }
    }
    pub fn cancel_next(&mut self, id: ActorId) {
        if self.current.is_none() { self.current = Some(id); }
    }
    pub const fn processing(&self) -> bool { self.current.is_some() }
    pub fn current_priority(&self) -> i32 {
        self.current.and_then(|id| self.actors.get(&id).map(|a| a.priority))
            .unwrap_or(priority::HERO)
    }

    /// Rebase all actors by the truncated minimum time, preserving turn alignment.
    pub fn fix_time(&mut self) -> Result<Option<f32>, ActorTimeError> {
        let minimum = self.actors.values().map(|actor| actor.clock.time())
            .min_by(f32::total_cmp);
        let Some(minimum) = minimum else { return Ok(None); };
        let decrement = minimum.trunc();
        for actor in self.actors.values_mut() { actor.clock.fix_time(decrement)?; }
        self.now -= decrement;
        Ok(Some(decrement))
    }

    pub fn clear(&mut self) {
        self.now = 0.0;
        self.current = None;
        self.actors.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(value: u32) -> ActorId { ActorId::new(value).unwrap() }

    #[test]
    fn spend_constant_normalizes_small_float_error() {
        let mut clock = ActorClock::default();
        clock.spend_constant(0.9995).unwrap();
        assert_eq!(clock.time(), 1.0);
        clock.spend_constant(0.25).unwrap();
        assert_eq!(clock.time(), 1.25);
    }

    #[test]
    fn spend_to_whole_and_postpone_match_legacy_rules() {
        let mut clock = ActorClock::new(1.25).unwrap();
        clock.spend_to_whole();
        assert_eq!(clock.time(), 2.0);
        clock.postpone(3.0, 2.0).unwrap();
        assert_eq!(clock.time(), 5.0);
        clock.postpone(3.0, -1.0).unwrap();
        assert_eq!(clock.time(), 5.0);
    }

    #[test]
    fn delayed_add_is_relative_to_now_and_clamps_negative_delay() {
        let mut scheduler = ActorScheduler::new();
        scheduler.add(id(1), ActorClock::new(2.0).unwrap(), 0).unwrap();
        assert_eq!(scheduler.next_turn().unwrap().scheduled_time, 2.0);
        scheduler.now = 10.0;
        scheduler.add_delayed(id(2), ActorClock::default(), 0, 3.0).unwrap();
        scheduler.add_delayed(id(3), ActorClock::default(), 0, -5.0).unwrap();
        assert_eq!(scheduler.actor(id(2)).unwrap().clock.time(), 13.0);
        assert_eq!(scheduler.actor(id(3)).unwrap().clock.time(), 10.0);
    }

    #[test]
    fn earliest_time_and_priority_select_the_next_actor() {
        let mut scheduler = ActorScheduler::new();
        scheduler.add(id(1), ActorClock::new(2.0).unwrap(), priority::HERO).unwrap();
        scheduler.add(id(2), ActorClock::new(2.0).unwrap(), priority::BUFF).unwrap();
        scheduler.add(id(3), ActorClock::new(1.0).unwrap(), priority::MOB).unwrap();
        assert_eq!(scheduler.next_turn().unwrap().actor, id(3));
        scheduler.next(id(3));
        assert_eq!(scheduler.next_turn().unwrap().actor, id(1));
        assert_eq!(scheduler.current_priority(), priority::HERO);
    }

    #[test]
    fn equal_time_and_priority_uses_stable_actor_id_order() {
        let mut scheduler = ActorScheduler::new();
        scheduler.add(id(9), ActorClock::default(), 0).unwrap();
        scheduler.add(id(3), ActorClock::default(), 0).unwrap();
        assert_eq!(scheduler.next_turn().unwrap().actor, id(3));
    }

    #[test]
    fn fix_time_compacts_all_actor_clocks_by_whole_turns() {
        let mut scheduler = ActorScheduler::new();
        scheduler.add(id(1), ActorClock::new(7.5).unwrap(), 0).unwrap();
        scheduler.add(id(2), ActorClock::new(9.0).unwrap(), 0).unwrap();
        assert_eq!(scheduler.fix_time().unwrap(), Some(7.0));
        assert_eq!(scheduler.now(), -7.0);
        assert_eq!(scheduler.actor(id(1)).unwrap().clock.time(), 0.5);
        assert_eq!(scheduler.actor(id(2)).unwrap().clock.time(), 2.0);
    }

    #[test]
    fn current_actor_can_pause_and_resume_processing() {
        let mut scheduler = ActorScheduler::new();
        scheduler.add(id(1), ActorClock::default(), 0).unwrap();
        scheduler.next_turn();
        assert!(scheduler.processing());
        scheduler.cancel_next(id(1));
        assert_eq!(scheduler.current(), Some(id(1)));
        scheduler.next(id(1));
        assert!(!scheduler.processing());
    }

    #[test]
    fn duplicate_addition_and_missing_actor_are_safe() {
        let mut scheduler = ActorScheduler::new();
        assert!(scheduler.add(id(1), ActorClock::default(), 0).unwrap());
        assert!(!scheduler.add(id(1), ActorClock::default(), 0).unwrap());
        assert!(matches!(scheduler.actor_mut(id(2)), Err(ActorTimeError::UnknownActor(_))));
        assert!(scheduler.remove(id(1)));
        assert!(!scheduler.remove(id(1)));
    }
}
