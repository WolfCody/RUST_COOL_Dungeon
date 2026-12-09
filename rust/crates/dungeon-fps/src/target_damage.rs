//! FPS target health and shield updates using the canonical dungeon-core rules.
//!
//! This is the first-person adapter for the shared deterministic character
//! damage pipeline. Target IDs join hitscan impacts to live health state; the
//! inherited buff lookup and save/UI callbacks remain outside this module.

use dungeon_core::buffs::ShieldBuff;
use dungeon_core::character_damage::{
    apply_character_damage, CharacterVitals, DamageModifiers, DamageResolution,
};

use crate::combat::ShotImpact;

/// Mutable health and defensive state for one FPS target.
#[derive(Clone, Debug, PartialEq)]
pub struct FpsTargetState {
    target_id: u64,
    vitals: CharacterVitals,
    shields: Vec<ShieldBuff>,
    invulnerable: bool,
}

impl FpsTargetState {
    pub fn new(target_id: u64, vitals: CharacterVitals) -> Self {
        Self {
            target_id,
            vitals,
            shields: Vec::new(),
            invulnerable: false,
        }
    }

    pub const fn target_id(&self) -> u64 {
        self.target_id
    }

    pub const fn vitals(&self) -> CharacterVitals {
        self.vitals
    }

    pub fn shields(&self) -> &[ShieldBuff] {
        &self.shields
    }

    pub fn shields_mut(&mut self) -> &mut [ShieldBuff] {
        &mut self.shields
    }

    pub fn add_shield(&mut self, shield: ShieldBuff) {
        self.shields.push(shield);
    }

    pub const fn is_invulnerable(&self) -> bool {
        self.invulnerable
    }

    pub fn set_invulnerable(&mut self, invulnerable: bool) {
        self.invulnerable = invulnerable;
    }

    /// Apply a confirmed FPS impact through the shared character damage rules.
    ///
    /// The target ID is checked before any state is mutated. Damage modifiers
    /// are supplied by the caller in the canonical character-combat format so
    /// armor, immunity and class-specific values are not duplicated here.
    pub fn apply_impact(
        &mut self,
        impact: ShotImpact,
        modifiers: DamageModifiers<'_>,
    ) -> Result<DamageResolution, TargetDamageError> {
        let event_target = impact.hit.target_id;
        if event_target != self.target_id {
            return Err(TargetDamageError::WrongTarget {
                expected: self.target_id,
                actual: event_target,
            });
        }

        Ok(apply_character_damage(
            &mut self.vitals,
            &mut self.shields,
            i32::from(impact.damage),
            self.invulnerable,
            false,
            modifiers,
        ))
    }
}

/// A damage event was routed to a character other than its hit target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetDamageError {
    WrongTarget { expected: u64, actual: u64 },
}

impl core::fmt::Display for TargetDamageError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::WrongTarget { expected, actual } => write!(
                f,
                "shot targets character {actual}, but damage was routed to {expected}"
            ),
        }
    }
}

impl std::error::Error for TargetDamageError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hitscan::HitscanHit;
    use crate::ray::Vec3;
    use dungeon_core::character_damage::{DamageDisposition, DamageSkipReason};

    fn target(hp: i32) -> FpsTargetState {
        FpsTargetState::new(7, CharacterVitals::new(hp, 100))
    }

    fn impact(target_id: u64, damage: u16) -> ShotImpact {
        ShotImpact {
            hit: HitscanHit {
                target_id,
                distance: 2.5,
                point: Vec3::new(0.0, 2.5, 0.8),
            },
            damage,
        }
    }

    #[test]
    fn confirmed_shot_reduces_the_matching_targets_health() {
        let mut enemy = target(40);
        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(result.hp_before, 40);
        assert_eq!(result.hp_after, 22);
        assert_eq!(result.damage_after_shields, 18);
        assert!(!result.target_died);
        assert_eq!(enemy.vitals().hp(), 22);
    }

    #[test]
    fn shields_absorb_damage_in_priority_order_before_health() {
        let mut enemy = target(40);
        enemy.add_shield(ShieldBuff::new(15, 0, true));
        enemy.add_shield(ShieldBuff::new(10, 5, true));

        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(result.damage_absorbed, 18);
        assert_eq!(result.damage_after_shields, 0);
        assert_eq!(enemy.vitals().hp(), 40);
        assert_eq!(enemy.shields()[0].shielding(), 15);
        assert_eq!(enemy.shields()[1].shielding(), 7);
    }

    #[test]
    fn remaining_damage_passes_through_depleted_shields() {
        let mut enemy = target(40);
        enemy.add_shield(ShieldBuff::new(5, 0, true));

        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(result.damage_absorbed, 5);
        assert_eq!(result.damage_after_shields, 13);
        assert_eq!(enemy.vitals().hp(), 27);
        assert_eq!(enemy.shields()[0].shielding(), 0);
        assert!(enemy.shields()[0].state.is_detached());
    }

    #[test]
    fn invulnerability_preserves_health_and_shields() {
        let mut enemy = target(40);
        enemy.add_shield(ShieldBuff::new(10, 0, true));
        enemy.set_invulnerable(true);

        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(
            result.disposition,
            DamageDisposition::Ignored(DamageSkipReason::Invulnerable)
        );
        assert_eq!(enemy.vitals().hp(), 40);
        assert_eq!(enemy.shields()[0].shielding(), 10);
    }

    #[test]
    fn immunity_prevents_shield_consumption() {
        let mut enemy = target(40);
        enemy.add_shield(ShieldBuff::new(10, 0, true));
        let modifiers = DamageModifiers {
            immune: true,
            ..DamageModifiers::neutral()
        };

        let result = enemy.apply_impact(impact(7, 18), modifiers).unwrap();

        assert_eq!(result.damage_before_shields, 0);
        assert_eq!(result.damage_absorbed, 0);
        assert_eq!(enemy.vitals().hp(), 40);
        assert_eq!(enemy.shields()[0].shielding(), 10);
    }

    #[test]
    fn wrong_target_id_is_rejected_before_mutating_character_state() {
        let mut enemy = target(40);
        enemy.add_shield(ShieldBuff::new(10, 0, true));
        let before = enemy.clone();

        assert_eq!(
            enemy.apply_impact(impact(8, 18), DamageModifiers::neutral()),
            Err(TargetDamageError::WrongTarget {
                expected: 7,
                actual: 8,
            })
        );
        assert_eq!(enemy, before);
    }

    #[test]
    fn dead_target_does_not_consume_any_shield() {
        let mut enemy = target(0);
        enemy.add_shield(ShieldBuff::new(10, 0, true));

        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(
            result.disposition,
            DamageDisposition::Ignored(DamageSkipReason::TargetAlreadyDead)
        );
        assert_eq!(enemy.vitals().hp(), 0);
        assert_eq!(enemy.shields()[0].shielding(), 10);
    }

    #[test]
    fn death_mark_keeps_zero_health_target_alive() {
        let mut enemy = FpsTargetState::new(7, CharacterVitals::with_death_mark(4, 100, true));
        let result = enemy
            .apply_impact(impact(7, 18), DamageModifiers::neutral())
            .unwrap();

        assert_eq!(result.hp_after, 0);
        assert!(!result.target_died);
        assert!(enemy.vitals().is_alive());
    }
}
