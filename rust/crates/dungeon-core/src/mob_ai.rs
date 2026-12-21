// SPDX-License-Identifier: GPL-3.0-or-later
//
// Enemy selection adapted from Shattered Pixel Dungeon Mob.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent enemy selection for the legacy Mob AI.
//!
//! This module ports the deterministic target-selection rules from
//! `Mob.chooseEnemy`: forced Dread/Terror sources, aggression targeting,
//! retarget conditions, Amok/Ally/Enemy candidate tiers, Charm exclusion,
//! reachability preference, hero tie preference, and AfterImage substitution.
//!
//! The application adapter still owns Actor/Level registries, buff lookup,
//! visibility snapshots, ChampionEnemy reach calculation and pathfinding.
//! In particular, it supplies each candidate's minimum PathFinder distance
//! from an adjacent attack cell and whether the mob can currently attack it.
//!
//! The original implementation accumulates enemies in a Java HashSet and then
//! iterates that set. To preserve that iteration's tie behavior, adapters may
//! provide `enemy_tie_break_order` containing IDs in the exact legacy set
//! iteration order. An empty slice uses the order of `level_mobs` instead.
//!
//! No tile projection or renderer state is used; every target is an actor ID.

/// Stable actor identity. The adapter maps Java Actor IDs without changing
/// their stored values.
pub type ActorId = u32;

/// Character alignment relative to the hero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobAlignment {
    Enemy,
    Neutral,
    Ally,
}

/// The AI states consulted by Mob.chooseEnemy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobAiState {
    Sleeping,
    Hunting,
    Investigating,
    Wandering,
    Fleeing,
    Passive,
}

/// Resolved facts about one character in the current level snapshot.
///
/// `in_field_of_view` reflects the viewer's logical FOV before invisibility is
/// considered. Some legacy branches (aggression targeting) intentionally do
/// not filter invisible actors, while ordinary enemy lists do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MobAiCandidate {
    pub id: ActorId,
    pub alignment: MobAlignment,
    pub alive: bool,
    pub in_field_of_view: bool,
    pub invisible: bool,
    pub has_aggression: bool,
    pub invulnerable: bool,
    pub state: MobAiState,
    pub is_hero: bool,
    pub is_after_image: bool,
    /// Result of Mob.canAttack, including adjacent cells and ChampionEnemy
    /// extra reach. This is resolved against the selecting mob.
    pub can_attack: bool,
    /// Minimum PathFinder.distance among the target's eight neighbouring
    /// cells, as used by Mob.chooseEnemy. Use u32::MAX when none is reachable.
    pub approach_distance: u32,
}

/// Immutable facts resolved by the application adapter before selection.
///
/// `actors_in_registry_order` mirrors Actor.chars() and is used only by the
/// aggression-targeting pass. `level_mobs` mirrors Dungeon.level.mobs and is
/// used to assemble ordinary candidate tiers. The optional tie-break order
/// records the iteration order of the legacy HashSet after it is populated.
pub struct MobAiContext<'a> {
    pub self_id: ActorId,
    pub alignment: MobAlignment,
    pub state: MobAiState,
    pub current_enemy: Option<MobAiCandidate>,
    /// Whether Actor.chars() still contains the current enemy.
    pub current_enemy_registered: bool,
    pub amok: bool,
    pub intelligent_ally: bool,
    pub charm_source_id: Option<ActorId>,
    pub dread_source_id: Option<ActorId>,
    pub terror_source_id: Option<ActorId>,
    pub hero_id: Option<ActorId>,
    pub actors_in_registry_order: &'a [MobAiCandidate],
    pub level_mobs: &'a [MobAiCandidate],
    /// IDs in the exact iteration order of Java's temporary HashSet. It may be
    /// empty when a host-side caller has no legacy collection to snapshot.
    pub enemy_tie_break_order: &'a [ActorId],
}

/// Why a target was selected. This is diagnostic metadata; it does not affect
/// the game rules or serialization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobSelectionReason {
    ForcedDread,
    ForcedTerror,
    Aggression,
    ExistingTarget,
    NewTarget,
    NoTarget,
}

/// Result of Mob.chooseEnemy, including its one state transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MobEnemySelection {
    pub enemy_id: Option<ActorId>,
    pub state: MobAiState,
    pub reason: MobSelectionReason,
}

impl MobEnemySelection {
    fn selected(enemy_id: ActorId, state: MobAiState, reason: MobSelectionReason) -> Self {
        Self {
            enemy_id: Some(enemy_id),
            state,
            reason,
        }
    }

    fn no_target(state: MobAiState) -> Self {
        Self {
            enemy_id: None,
            state,
            reason: MobSelectionReason::NoTarget,
        }
    }
}

fn source_exists(actors: &[MobAiCandidate], source_id: Option<ActorId>) -> Option<ActorId> {
    let id = source_id?;
    actors.iter().any(|actor| actor.id == id).then_some(id)
}

fn apply_legacy_tie_order(candidates: &mut [MobAiCandidate], tie_order: &[ActorId]) {
    if tie_order.is_empty() {
        return;
    }

    // Stable sorting keeps source order for any IDs absent from the supplied
    // legacy set-order snapshot.
    candidates.sort_by_key(|candidate| {
        tie_order
            .iter()
            .position(|id| *id == candidate.id)
            .unwrap_or(usize::MAX)
    });
}

fn visible_candidate(candidate: &MobAiCandidate) -> bool {
    candidate.in_field_of_view && !candidate.invisible
}

/// Priority classes are evaluated before charm removal and pathfinding.
/// The hero is a separate fallback tier during Amok, even if aligned as an ally.
#[derive(Clone, Copy)]
pub struct TargetPolicy {
    pub alignment: MobAlignment,
    pub amok: bool,
    pub intelligent: bool,
}

impl TargetPolicy {
    fn tier(
        self,
        alignment: MobAlignment,
        hero: bool,
        invulnerable: bool,
        state: MobAiState,
    ) -> u8 {
        if self.amok {
            return match (hero, alignment) {
                (true, _) => 3,
                (_, MobAlignment::Enemy) => 1,
                (_, MobAlignment::Ally) => 2,
                _ => 0,
            };
        }
        match self.alignment {
            MobAlignment::Enemy if hero || alignment == MobAlignment::Ally => 1,
            MobAlignment::Ally
                if !hero
                    && alignment == MobAlignment::Enemy
                    && !invulnerable
                    && state != MobAiState::Passive
                    && !(self.intelligent
                        && matches!(state, MobAiState::Sleeping | MobAiState::Wandering)) =>
            {
                1
            }
            _ => 0,
        }
    }

    /// One byte per visible actor, in level iteration order. Output 2 tells
    /// the adapter to insert then remove the charmer, preserving HashSet ties.
    pub fn shortlist(self, rows: &mut [i8]) {
        let mut best = u8::MAX;
        let mut count = 0;
        for row in rows.iter_mut() {
            let alignment = match *row & 3 {
                1 => MobAlignment::Enemy,
                2 => MobAlignment::Ally,
                _ => MobAlignment::Neutral,
            };
            let state = if *row & 8 != 0 {
                MobAiState::Passive
            } else if *row & 16 != 0 {
                MobAiState::Sleeping
            } else {
                MobAiState::Hunting
            };
            let tier = self.tier(alignment, *row & 3 == 3, *row & 4 != 0, state);
            *row = (*row & 32) | tier as i8;
            if tier > 0 && tier <= best {
                if tier < best {
                    best = tier;
                    count = 0;
                }
                count += 1;
            }
        }
        for row in rows {
            *row = if (*row & 3) as u8 != best {
                0
            } else if count > 1 && *row & 32 != 0 {
                2
            } else {
                1
            };
        }
    }
}

/// Choose a target using the deterministic portion of legacy
/// `Mob.chooseEnemy`.
///
/// Candidate reach and distance values are snapshots: the adapter must
/// calculate them from the current Level/PathFinder state before this call.
/// This keeps the algorithm testable without changing global pathfinder state
/// or consuming random numbers.
pub fn choose_enemy(context: &MobAiContext<'_>) -> MobEnemySelection {
    // Dread takes precedence over Terror, but only while its actor reference
    // still resolves through Actor.findById.
    if let Some(id) = source_exists(context.actors_in_registry_order, context.dread_source_id) {
        return MobEnemySelection::selected(id, context.state, MobSelectionReason::ForcedDread);
    }
    if let Some(id) = source_exists(context.actors_in_registry_order, context.terror_source_id) {
        return MobEnemySelection::selected(id, context.state, MobSelectionReason::ForcedTerror);
    }

    // Alert enemies and Amok characters first honor an already aggressive
    // current target, then the first aggressive actor in Actor.chars() order.
    if (context.alignment == MobAlignment::Enemy || context.amok)
        && !matches!(context.state, MobAiState::Passive | MobAiState::Sleeping)
    {
        if let Some(current) = context.current_enemy {
            if current.has_aggression {
                return MobEnemySelection::selected(
                    current.id,
                    MobAiState::Hunting,
                    MobSelectionReason::Aggression,
                );
            }
        }

        if let Some(target) = context.actors_in_registry_order.iter().find(|actor| {
            actor.id != context.self_id && actor.in_field_of_view && actor.has_aggression
        }) {
            return MobEnemySelection::selected(
                target.id,
                MobAiState::Hunting,
                MobSelectionReason::Aggression,
            );
        }
    }

    let current = context.current_enemy;
    let mut new_enemy = match current {
        None => true,
        Some(enemy) => {
            !enemy.alive
                || !context.current_enemy_registered
                || context.state == MobAiState::Wandering
        }
    };

    if !new_enemy {
        if let Some(enemy) = current {
            if (context.amok && Some(enemy.id) == context.hero_id)
                || context.charm_source_id == Some(enemy.id)
            {
                new_enemy = true;
            }
        }
    }

    // Allies will not keep another ally or an invulnerable target.
    if !new_enemy && context.alignment == MobAlignment::Ally {
        if let Some(enemy) = current {
            if enemy.alignment == MobAlignment::Ally || enemy.invulnerable {
                new_enemy = true;
            }
        }
    }

    if !new_enemy {
        return MobEnemySelection::selected(
            current.expect("a non-new enemy must exist").id,
            context.state,
            MobSelectionReason::ExistingTarget,
        );
    }

    let policy = TargetPolicy {
        alignment: context.alignment,
        amok: context.amok,
        intelligent: context.intelligent_ally,
    };
    let mut enemies = Vec::new();
    let mut best = u8::MAX;
    let hero = context
        .actors_in_registry_order
        .iter()
        .find(|actor| Some(actor.id) == context.hero_id);
    for (actor, is_hero) in context
        .level_mobs
        .iter()
        .map(|m| (m, false))
        .chain(hero.map(|h| (h, true)))
    {
        if actor.id == context.self_id || !visible_candidate(actor) {
            continue;
        }
        let tier = policy.tier(actor.alignment, is_hero, actor.invulnerable, actor.state);
        if tier == 0 || tier > best {
            continue;
        }
        if tier < best {
            enemies.clear();
            best = tier;
        }
        enemies.push(*actor);
    }

    // Do not select the character charming this mob unless it is the only
    // available target.
    if enemies.len() > 1 {
        if let Some(charm_source) = context.charm_source_id {
            enemies.retain(|candidate| candidate.id != charm_source);
        }
    }

    if enemies.is_empty() {
        return MobEnemySelection::no_target(context.state);
    }

    apply_legacy_tie_order(&mut enemies, context.enemy_tie_break_order);

    // Preserve the exact comparison order in Mob.chooseEnemy. Note that the
    // legacy code does not update closestDist when canAttack or hero preference
    // replaces the current candidate; that observable detail is intentional.
    let mut closest = enemies[0];
    let closest_distance = closest.approach_distance;

    for candidate in enemies.iter().copied().skip(1) {
        if closest.can_attack && !candidate.can_attack {
            continue;
        }

        // After the check above, an attackable candidate always replaces
        // `closest` (both Java `canAttack` branches reduce to this).
        if candidate.can_attack
            || candidate.approach_distance < closest_distance
            || (candidate.is_hero && candidate.approach_distance == closest_distance)
        {
            closest = candidate;
        }
    }

    // If the hero would be selected but a Feint AfterImage is present, target
    // the first such image in the same candidate iteration order instead.
    if closest.is_hero {
        if let Some(after_image) = enemies.iter().find(|candidate| candidate.is_after_image) {
            closest = *after_image;
        }
    }

    MobEnemySelection::selected(closest.id, context.state, MobSelectionReason::NewTarget)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: ActorId, alignment: MobAlignment) -> MobAiCandidate {
        MobAiCandidate {
            id,
            alignment,
            alive: true,
            in_field_of_view: true,
            invisible: false,
            has_aggression: false,
            invulnerable: false,
            state: MobAiState::Hunting,
            is_hero: false,
            is_after_image: false,
            can_attack: false,
            approach_distance: 8,
        }
    }

    fn context<'a>(actors: &'a [MobAiCandidate], mobs: &'a [MobAiCandidate]) -> MobAiContext<'a> {
        MobAiContext {
            self_id: 1,
            alignment: MobAlignment::Enemy,
            state: MobAiState::Hunting,
            current_enemy: None,
            current_enemy_registered: false,
            amok: false,
            intelligent_ally: false,
            charm_source_id: None,
            dread_source_id: None,
            terror_source_id: None,
            hero_id: Some(2),
            actors_in_registry_order: actors,
            level_mobs: mobs,
            enemy_tie_break_order: &[],
        }
    }

    fn selected(result: MobEnemySelection, expected: ActorId) {
        assert_eq!(result.enemy_id, Some(expected));
    }

    #[test]
    fn dread_source_precedes_terror_and_regular_enemy_selection() {
        let actors = [
            candidate(9, MobAlignment::Neutral),
            candidate(10, MobAlignment::Neutral),
            candidate(2, MobAlignment::Ally),
        ];
        let mobs = [candidate(20, MobAlignment::Ally)];
        let mut input = context(&actors, &mobs);
        input.dread_source_id = Some(9);
        input.terror_source_id = Some(10);

        let result = choose_enemy(&input);

        selected(result, 9);
        assert_eq!(result.reason, MobSelectionReason::ForcedDread);
    }

    #[test]
    fn unresolved_dread_falls_through_to_terror() {
        let actors = [candidate(10, MobAlignment::Neutral)];
        let mut input = context(&actors, &[]);
        input.dread_source_id = Some(99);
        input.terror_source_id = Some(10);

        let result = choose_enemy(&input);

        selected(result, 10);
        assert_eq!(result.reason, MobSelectionReason::ForcedTerror);
    }

    #[test]
    fn current_aggression_target_is_kept_before_retarget_checks() {
        let mut current = candidate(7, MobAlignment::Ally);
        current.has_aggression = true;
        current.alive = false;
        let mut input = context(&[], &[]);
        input.current_enemy = Some(current);
        input.current_enemy_registered = false;
        input.state = MobAiState::Wandering;

        let result = choose_enemy(&input);

        selected(result, 7);
        assert_eq!(result.state, MobAiState::Hunting);
        assert_eq!(result.reason, MobSelectionReason::Aggression);
    }

    #[test]
    fn registry_aggression_pass_preserves_actor_order_and_ignores_invisibility() {
        let mut first = candidate(8, MobAlignment::Neutral);
        first.has_aggression = true;
        first.invisible = true;
        let mut second = candidate(9, MobAlignment::Neutral);
        second.has_aggression = true;
        let actors = [candidate(1, MobAlignment::Enemy), first, second];
        let mut input = context(&actors, &[]);
        input.state = MobAiState::Investigating;

        let result = choose_enemy(&input);

        selected(result, 8);
        assert_eq!(result.reason, MobSelectionReason::Aggression);
    }

    #[test]
    fn amok_prefers_enemy_mobs_then_allies_then_hero() {
        let hero = {
            let mut c = candidate(2, MobAlignment::Ally);
            c.is_hero = true;
            c
        };
        let enemy = candidate(20, MobAlignment::Enemy);
        let ally = candidate(21, MobAlignment::Ally);
        let actors = [hero];
        let mobs = [ally, enemy];
        let mut input = context(&actors, &mobs);
        input.amok = true;

        let result = choose_enemy(&input);
        selected(result, 20);
        assert_eq!(result.reason, MobSelectionReason::NewTarget);

        let ally_mobs = [ally];
        let input = context(&actors, &ally_mobs);
        let mut amok = MobAiContext {
            amok: true,
            ..input
        };
        let result = choose_enemy(&amok);
        selected(result, 21);

        amok.level_mobs = &[];
        let result = choose_enemy(&amok);
        selected(result, 2);
    }

    #[test]
    fn ally_selection_skips_invulnerable_passive_and_sleeping_targets() {
        let mut input = context(&[], &[]);
        input.alignment = MobAlignment::Ally;
        input.intelligent_ally = true;
        let mut passive = candidate(20, MobAlignment::Enemy);
        passive.state = MobAiState::Passive;
        let mut sleeping = candidate(21, MobAlignment::Enemy);
        sleeping.state = MobAiState::Sleeping;
        let mut wandering = candidate(22, MobAlignment::Enemy);
        wandering.state = MobAiState::Wandering;
        let mut invulnerable = candidate(23, MobAlignment::Enemy);
        invulnerable.invulnerable = true;
        let target = candidate(24, MobAlignment::Enemy);
        let targets = [passive, sleeping, wandering, invulnerable, target];
        input.level_mobs = &targets;

        let result = choose_enemy(&input);
        selected(result, 24);
    }

    #[test]
    fn ally_selection_includes_wandering_targets_when_not_intelligent() {
        let mut input = context(&[], &[]);
        input.alignment = MobAlignment::Ally;
        let mut target = candidate(20, MobAlignment::Enemy);
        target.state = MobAiState::Wandering;
        let targets = [target];
        input.level_mobs = &targets;

        let result = choose_enemy(&input);
        selected(result, 20);
    }

    #[test]
    fn enemy_selection_considers_allies_and_hero() {
        let mut hero = candidate(2, MobAlignment::Ally);
        hero.is_hero = true;
        hero.approach_distance = 4;
        let mut ally = candidate(20, MobAlignment::Ally);
        ally.approach_distance = 4;
        let actors = [hero];
        let mobs = [ally];
        let input = context(&actors, &mobs);

        let result = choose_enemy(&input);
        selected(result, 2); // hero wins equal-distance tie
    }

    #[test]
    fn charm_source_is_excluded_only_when_an_alternative_exists() {
        let mut input = context(&[], &[]);
        input.charm_source_id = Some(20);
        let charmer = candidate(20, MobAlignment::Ally);
        let other = candidate(21, MobAlignment::Ally);
        let targets = [charmer, other];
        input.level_mobs = &targets;

        let result = choose_enemy(&input);
        selected(result, 21);

        let charmer_only = [charmer];
        input.level_mobs = &charmer_only;
        let result = choose_enemy(&input);
        selected(result, 20);
    }

    #[test]
    fn ally_retargets_friendly_or_invulnerable_current_targets() {
        let mut current = candidate(20, MobAlignment::Ally);
        let hostile = candidate(21, MobAlignment::Enemy);
        let hostile_mobs = [hostile];
        let mut input = context(&[], &hostile_mobs);
        input.alignment = MobAlignment::Ally;
        input.current_enemy = Some(current);
        input.current_enemy_registered = true;

        let result = choose_enemy(&input);
        selected(result, 21);

        current.alignment = MobAlignment::Enemy;
        current.invulnerable = true;
        input.current_enemy = Some(current);
        let result = choose_enemy(&input);
        selected(result, 21);
    }

    #[test]
    fn existing_target_is_retained_until_a_legacy_retarget_condition_occurs() {
        let current = candidate(20, MobAlignment::Enemy);
        let mut input = context(&[], &[]);
        input.current_enemy = Some(current);
        input.current_enemy_registered = true;

        let result = choose_enemy(&input);
        selected(result, 20);
        assert_eq!(result.reason, MobSelectionReason::ExistingTarget);

        input.current_enemy_registered = false;
        let replacement_mobs = [candidate(21, MobAlignment::Ally)];
        input.level_mobs = &replacement_mobs;
        let result = choose_enemy(&input);
        selected(result, 21);
    }

    #[test]
    fn can_attack_preference_beats_a_closer_non_attackable_target() {
        let mut input = context(&[], &[]);
        let mut attackable = candidate(20, MobAlignment::Ally);
        attackable.can_attack = true;
        attackable.approach_distance = 7;
        let mut closer = candidate(21, MobAlignment::Ally);
        closer.approach_distance = 1;
        let targets = [attackable, closer];
        input.level_mobs = &targets;

        let result = choose_enemy(&input);
        selected(result, 20);
    }

    #[test]
    fn later_attackable_candidate_wins_when_both_can_attack() {
        let mut input = context(&[], &[]);
        let mut first = candidate(20, MobAlignment::Ally);
        first.can_attack = true;
        first.approach_distance = 1;
        let mut second = candidate(21, MobAlignment::Ally);
        second.can_attack = true;
        second.approach_distance = 9;
        let targets = [first, second];
        input.level_mobs = &targets;

        let result = choose_enemy(&input);
        selected(result, 21);
    }

    #[test]
    fn hero_tie_break_and_afterimage_substitution_match_legacy_order() {
        let mut hero = candidate(2, MobAlignment::Ally);
        hero.is_hero = true;
        hero.approach_distance = 5;
        let mut ally = candidate(20, MobAlignment::Ally);
        ally.approach_distance = 5;
        let mut after_image = candidate(22, MobAlignment::Ally);
        after_image.is_after_image = true;
        after_image.approach_distance = 6;
        let actors = [hero];
        let mobs = [ally, after_image];
        let input = context(&actors, &mobs);

        let result = choose_enemy(&input);
        selected(result, 22);
    }

    #[test]
    fn candidate_order_can_match_legacy_hash_set_iteration() {
        let mut input = context(&[], &[]);
        let a = candidate(20, MobAlignment::Ally);
        let b = candidate(21, MobAlignment::Ally);
        let targets = [a, b];
        let legacy_order = [21, 20];
        input.level_mobs = &targets;
        input.enemy_tie_break_order = &legacy_order;

        let result = choose_enemy(&input);
        selected(result, 21);
    }

    #[test]
    fn amok_can_choose_passive_enemy_mobs() {
        let mut passive_enemy = candidate(20, MobAlignment::Enemy);
        passive_enemy.state = MobAiState::Passive;
        let passive_mobs = [passive_enemy];
        let mut input = context(&[], &passive_mobs);
        input.amok = true;

        let result = choose_enemy(&input);

        selected(result, 20);
    }

    #[test]
    fn amok_retargets_hero_even_when_current_target_is_still_valid() {
        let mut hero = candidate(2, MobAlignment::Ally);
        hero.is_hero = true;
        let ally = candidate(21, MobAlignment::Ally);
        let actors = [hero];
        let allies = [ally];
        let mut input = context(&actors, &allies);
        input.current_enemy = Some(hero);
        input.current_enemy_registered = true;
        input.amok = true;

        let result = choose_enemy(&input);

        selected(result, 21);
        assert_eq!(result.reason, MobSelectionReason::NewTarget);
    }

    #[test]
    fn neutral_mobs_do_not_choose_new_targets() {
        let mobs = [candidate(20, MobAlignment::Enemy)];
        let mut input = context(&[], &mobs);
        input.alignment = MobAlignment::Neutral;

        let result = choose_enemy(&input);

        assert_eq!(result.enemy_id, None);
        assert_eq!(result.reason, MobSelectionReason::NoTarget);
    }
}
