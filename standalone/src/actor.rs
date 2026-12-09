use crate::GridPos;

/// Stable identifier assigned by the game to an actor.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ActorId(u64);

impl ActorId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Broad relationship category used by the first combat rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Faction {
    Player,
    Hostile,
    Neutral,
}

/// Construction failures for an actor's health state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActorError {
    ZeroMaximumHealth,
    CurrentHealthExceedsMaximum,
}

/// A simulation actor. Its position is always expressed in logical grid cells.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Actor {
    id: ActorId,
    position: GridPos,
    faction: Faction,
    health: u32,
    maximum_health: u32,
    armor: u32,
}

impl Actor {
    pub fn new(
        id: ActorId,
        position: GridPos,
        faction: Faction,
        health: u32,
        maximum_health: u32,
        armor: u32,
    ) -> Result<Self, ActorError> {
        if maximum_health == 0 {
            return Err(ActorError::ZeroMaximumHealth);
        }
        if health > maximum_health {
            return Err(ActorError::CurrentHealthExceedsMaximum);
        }

        Ok(Self {
            id,
            position,
            faction,
            health,
            maximum_health,
            armor,
        })
    }

    pub const fn id(&self) -> ActorId {
        self.id
    }

    pub const fn position(&self) -> GridPos {
        self.position
    }

    pub fn set_position(&mut self, position: GridPos) {
        self.position = position;
    }

    pub const fn faction(&self) -> Faction {
        self.faction
    }

    pub const fn health(&self) -> u32 {
        self.health
    }

    pub const fn maximum_health(&self) -> u32 {
        self.maximum_health
    }

    pub const fn armor(&self) -> u32 {
        self.armor
    }

    pub const fn is_alive(&self) -> bool {
        self.health > 0
    }

    /// Neutral actors do not initiate combat; actors of the same faction are allies.
    pub fn can_attack(&self, target: &Self) -> bool {
        self.is_alive()
            && target.is_alive()
            && self.id != target.id
            && self.faction != Faction::Neutral
            && target.faction != Faction::Neutral
            && self.faction != target.faction
    }

    /// Apply deterministic damage after flat armor mitigation.
    ///
    /// Armor can fully absorb a hit. Damage is capped at remaining health,
    /// and defeated actors cannot receive further damage in this model.
    pub fn receive_damage(&mut self, raw_damage: u32) -> DamageReport {
        let hp_before = self.health;
        if hp_before == 0 || raw_damage == 0 {
            return DamageReport {
                raw_damage,
                applied_damage: 0,
                absorbed_damage: raw_damage,
                hp_before,
                hp_after: hp_before,
                killed: false,
                ignored: true,
            };
        }

        let after_armor = raw_damage.saturating_sub(self.armor);
        let applied_damage = after_armor.min(hp_before);
        self.health -= applied_damage;

        DamageReport {
            raw_damage,
            applied_damage,
            absorbed_damage: raw_damage - applied_damage,
            hp_before,
            hp_after: self.health,
            killed: hp_before > 0 && self.health == 0,
            ignored: false,
        }
    }

    /// Restore health up to the actor's maximum. This first model does not revive.
    pub fn heal(&mut self, requested: u32) -> HealingReport {
        let hp_before = self.health;
        if hp_before == 0 || requested == 0 {
            return HealingReport {
                requested,
                restored: 0,
                hp_before,
                hp_after: hp_before,
                ignored: true,
            };
        }

        let restored = requested.min(self.maximum_health - hp_before);
        self.health += restored;

        HealingReport {
            requested,
            restored,
            hp_before,
            hp_after: self.health,
            ignored: false,
        }
    }
}

/// Auditable result of one damage application.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DamageReport {
    pub raw_damage: u32,
    pub applied_damage: u32,
    pub absorbed_damage: u32,
    pub hp_before: u32,
    pub hp_after: u32,
    pub killed: bool,
    pub ignored: bool,
}

/// Auditable result of one healing application.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealingReport {
    pub requested: u32,
    pub restored: u32,
    pub hp_before: u32,
    pub hp_after: u32,
    pub ignored: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(faction: Faction, health: u32, armor: u32) -> Actor {
        Actor::new(
            ActorId::new(1),
            GridPos::new(3, 4),
            faction,
            health,
            20,
            armor,
        )
        .unwrap()
    }

    #[test]
    fn rejects_zero_maximum_health() {
        assert_eq!(
            Actor::new(
                ActorId::new(1),
                GridPos::new(0, 0),
                Faction::Player,
                0,
                0,
                0,
            ),
            Err(ActorError::ZeroMaximumHealth)
        );
    }

    #[test]
    fn rejects_current_health_above_maximum() {
        assert_eq!(
            Actor::new(
                ActorId::new(1),
                GridPos::new(0, 0),
                Faction::Player,
                21,
                20,
                0,
            ),
            Err(ActorError::CurrentHealthExceedsMaximum)
        );
    }

    #[test]
    fn damage_is_reduced_by_armor() {
        let mut target = actor(Faction::Hostile, 20, 3);
        let report = target.receive_damage(8);
        assert_eq!(report.applied_damage, 5);
        assert_eq!(report.absorbed_damage, 3);
        assert_eq!(target.health(), 15);
    }

    #[test]
    fn armor_can_absorb_a_hit_completely() {
        let mut target = actor(Faction::Hostile, 20, 9);
        let report = target.receive_damage(4);
        assert_eq!(report.applied_damage, 0);
        assert_eq!(report.absorbed_damage, 4);
        assert_eq!(target.health(), 20);
    }

    #[test]
    fn lethal_damage_is_capped_at_remaining_health() {
        let mut target = actor(Faction::Hostile, 6, 2);
        let report = target.receive_damage(50);
        assert_eq!(report.applied_damage, 6);
        assert_eq!(report.hp_after, 0);
        assert!(report.killed);
        assert!(!target.is_alive());
    }

    #[test]
    fn defeated_actor_ignores_additional_damage() {
        let mut target = actor(Faction::Hostile, 0, 0);
        let report = target.receive_damage(10);
        assert!(report.ignored);
        assert_eq!(report.applied_damage, 0);
        assert_eq!(target.health(), 0);
    }

    #[test]
    fn zero_damage_is_a_no_op() {
        let mut target = actor(Faction::Hostile, 10, 0);
        let report = target.receive_damage(0);
        assert!(report.ignored);
        assert_eq!(target.health(), 10);
    }

    #[test]
    fn healing_is_capped_at_maximum_health() {
        let mut target = actor(Faction::Hostile, 12, 0);
        let report = target.heal(50);
        assert_eq!(report.restored, 8);
        assert_eq!(target.health(), target.maximum_health());
    }

    #[test]
    fn defeated_actor_cannot_be_healed() {
        let mut target = actor(Faction::Hostile, 0, 0);
        let report = target.heal(10);
        assert!(report.ignored);
        assert_eq!(report.restored, 0);
        assert_eq!(target.health(), 0);
    }

    #[test]
    fn only_living_non_neutral_opposing_factions_can_fight() {
        let player = actor(Faction::Player, 20, 0);
        let hostile = Actor::new(
            ActorId::new(2),
            GridPos::new(4, 4),
            Faction::Hostile,
            10,
            10,
            0,
        )
        .unwrap();
        let ally = Actor::new(
            ActorId::new(3),
            GridPos::new(4, 4),
            Faction::Player,
            10,
            10,
            0,
        )
        .unwrap();
        let neutral = Actor::new(
            ActorId::new(4),
            GridPos::new(4, 4),
            Faction::Neutral,
            10,
            10,
            0,
        )
        .unwrap();

        assert!(player.can_attack(&hostile));
        assert!(!player.can_attack(&ally));
        assert!(!player.can_attack(&neutral));
        assert!(!player.can_attack(&player));
    }

    #[test]
    fn position_updates_use_logical_grid_coordinates() {
        let mut player = actor(Faction::Player, 20, 0);
        player.set_position(GridPos::new(8, 9));
        assert_eq!(player.position(), GridPos::new(8, 9));
    }
}
