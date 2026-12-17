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
use crate::enemy::{EnemyAttackEvent, EnemyAttackStyle};
use crate::status_effects::StatusEffects;

/// Origin/type metadata retained with a resolved FPS damage event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpsDamageKind {
    PlayerFirearm,
    PlayerMelee,
    EnemyMelee,
    EnemyMagicBolt,
    EnemyProjectile,
    PlayerCounter,
    PlayerPulse,
    Burning,
    Poison,
    Corrosion,
}

/// A target-addressed damage event emitted by any real-time gameplay source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FpsDamageEvent {
    pub source_id: u64,
    pub target_id: u64,
    pub damage: u16,
    pub kind: FpsDamageKind,
}

impl From<EnemyAttackEvent> for FpsDamageEvent {
    fn from(event: EnemyAttackEvent) -> Self {
        Self {
            source_id: event.enemy_id,
            target_id: event.target_id,
            damage: event.damage,
            kind: match event.style {
                EnemyAttackStyle::Melee => FpsDamageKind::EnemyMelee,
                EnemyAttackStyle::MagicBolt => FpsDamageKind::EnemyMagicBolt,
                EnemyAttackStyle::Projectile => FpsDamageKind::EnemyProjectile,
            },
        }
    }
}

/// Mutable health and defensive state for one FPS target.
#[derive(Clone, Debug, PartialEq)]
pub struct FpsTargetState {
    target_id: u64,
    vitals: CharacterVitals,
    shields: Vec<ShieldBuff>,
    barrier: ShieldBuff,
    invulnerable: bool,
    status_effects: StatusEffects,
}

impl FpsTargetState {
    pub fn new(target_id: u64, vitals: CharacterVitals) -> Self {
        Self {
            target_id,
            vitals,
            shields: Vec::new(),
            barrier: ShieldBuff::default(),
            invulnerable: false,
            status_effects: StatusEffects::default(),
        }
    }

    pub const fn target_id(&self) -> u64 {
        self.target_id
    }

    pub const fn vitals(&self) -> CharacterVitals {
        self.vitals
    }

    pub(crate) fn ensure_campaign_max_health(&mut self, hp: i32) {
        if hp > self.vitals.max_hp() {
            self.vitals.set_max_hp(hp);
        }
    }

    pub(crate) fn set_campaign_max_hp(&mut self, hp: i32) {
        self.vitals.set_max_hp(hp);
    }

    pub fn status_effects(&self) -> &StatusEffects {
        &self.status_effects
    }

    pub fn status_effects_mut(&mut self) -> &mut StatusEffects {
        &mut self.status_effects
    }

    /// Synchronize HP and death state after an original campaign callback.
    pub fn sync_campaign_health(&mut self, hp: i32, alive: bool) {
        if !alive || !self.vitals.is_alive() {
            self.status_effects.clear_all();
        }
        let maximum = self.vitals.max_hp().max(0);
        self.vitals.set_hp(hp.clamp(0, maximum));
        self.vitals.set_death_marked(alive && hp <= 0);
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

    pub(crate) fn barrier(&self) -> i32 {
        self.barrier.shielding()
    }

    pub(crate) fn set_barrier(&mut self, points: i32) {
        self.barrier = ShieldBuff::new(points, 0, false);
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
        self.apply_target_damage(impact.hit.target_id, impact.damage, modifiers)
    }

    /// Apply a melee, projectile or other target-addressed event through the
    /// same ordered shield, immunity, resistance and health rules as a shot.
    pub fn apply_damage_event(
        &mut self,
        event: FpsDamageEvent,
        modifiers: DamageModifiers<'_>,
    ) -> Result<DamageResolution, TargetDamageError> {
        self.apply_target_damage(event.target_id, event.damage, modifiers)
    }

    fn apply_target_damage(
        &mut self,
        event_target: u64,
        damage: u16,
        modifiers: DamageModifiers<'_>,
    ) -> Result<DamageResolution, TargetDamageError> {
        if event_target != self.target_id {
            return Err(TargetDamageError::WrongTarget {
                expected: self.target_id,
                actual: event_target,
            });
        }

        // Normal player hits take the allocation-free single-shield path.
        // If more shields exist, retain the core's priority and tie ordering.
        let has_barrier = self.barrier() > 0;
        let mixed = has_barrier && !self.shields.is_empty();
        let shields = if mixed {
            self.shields.push(self.barrier);
            self.shields.as_mut_slice()
        } else if has_barrier {
            core::slice::from_mut(&mut self.barrier)
        } else {
            self.shields.as_mut_slice()
        };
        let result = apply_character_damage(
            &mut self.vitals,
            shields,
            i32::from(damage),
            self.invulnerable,
            false,
            modifiers,
        );
        if mixed {
            if let Some(barrier) = self.shields.pop() {
                self.barrier = barrier;
            }
        }
        Ok(result)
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
    fn enemy_attack_event_uses_the_same_health_and_shield_pipeline() {
        let mut player = target(40);
        player.add_shield(ShieldBuff::new(4, 0, true));
        let event = FpsDamageEvent::from(EnemyAttackEvent {
            enemy_id: 42,
            target_id: 7,
            damage: 12,
            style: EnemyAttackStyle::Melee,
            status_effect: None,
        });

        assert_eq!(event.source_id, 42);
        assert_eq!(event.kind, FpsDamageKind::EnemyMelee);
        let result = player
            .apply_damage_event(event, DamageModifiers::neutral())
            .unwrap();

        assert_eq!(result.damage_absorbed, 4);
        assert_eq!(result.damage_after_shields, 8);
        assert_eq!(player.vitals().hp(), 32);
        assert_eq!(player.shields()[0].shielding(), 0);
    }

    #[test]
    fn magic_bolt_event_keeps_its_distinct_damage_kind() {
        let event = FpsDamageEvent::from(EnemyAttackEvent {
            enemy_id: 42,
            target_id: 7,
            damage: 7,
            style: EnemyAttackStyle::MagicBolt,
            status_effect: None,
        });

        assert_eq!(event.kind, FpsDamageKind::EnemyMagicBolt);
        assert_eq!(event.source_id, 42);
        assert_eq!(event.target_id, 7);
        assert_eq!(event.damage, 7);
    }

    #[test]
    fn generic_damage_event_rejects_wrong_target_without_mutation() {
        let mut player = target(40);
        player.add_shield(ShieldBuff::new(10, 0, true));
        let before = player.clone();
        let event = FpsDamageEvent {
            source_id: 42,
            target_id: 8,
            damage: 12,
            kind: FpsDamageKind::EnemyMelee,
        };

        assert_eq!(
            player.apply_damage_event(event, DamageModifiers::neutral()),
            Err(TargetDamageError::WrongTarget {
                expected: 7,
                actual: 8,
            })
        );
        assert_eq!(player, before);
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
        assert_eq!(enemy.shields()[0].shielding(), 7);
        assert_eq!(enemy.shields()[1].shielding(), 0);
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
