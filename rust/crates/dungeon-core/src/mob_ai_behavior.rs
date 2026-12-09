// SPDX-License-Identifier: GPL-3.0-or-later
//
// Mob state decisions adapted from Shattered Pixel Dungeon Mob.java.
// Pixel Dungeon Copyright (C) 2012-2015 Oleg Dolya.
// Shattered Pixel Dungeon portions Copyright (C) 2014-2026 Evan Debenham.

//! Platform-independent decisions for the legacy Mob state machine.
//!
//! Actor/Level lookups, pathfinder queries, random draws, sprite effects and
//! scheduler calls are resolved by the application adapter and supplied as
//! facts. This module decides only the state transition and requested action.
//! Cell indices remain logical grid coordinates and are unrelated to rendering.

use crate::mob_ai::{ActorId, MobAiState};

/// The action selected by one legacy Mob AI state tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobBehaviorAction {
    Wait,
    MoveToward,
    MoveAway,
    Attack,
    NoticeEnemy,
    Wake,
    SideStep,
    ReevaluateTarget,
    LostTarget,
}

/// Time spent by the legacy actor after selecting an action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MobTimeCost {
    None,
    Tick,
    Movement,
    WakeUp,
}

/// A recent attacker after the legacy ordered-list checks have been applied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecentAttackerReplacement {
    pub actor_id: ActorId,
    pub position: usize,
    pub should_replace: bool,
    pub can_attack: bool,
}

/// All external facts needed to decide one Mob state tick.
///
/// Random values are supplied only for branches that consume them in Java.
/// The adapter must leave a value as None when the corresponding Java branch
/// would short-circuit before drawing from Random.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobBehaviorInput {
    pub state: MobAiState,
    pub enemy_id: Option<ActorId>,
    pub enemy_position: Option<usize>,
    pub target: Option<usize>,
    pub just_alerted: bool,
    /// Whether the hero currently sees this mob on the logical FOV map.
    pub hero_can_see_mob: bool,
    pub enemy_in_field_of_view: bool,
    pub enemy_invisible: bool,
    pub enemy_charmed: bool,
    pub enemy_can_attack: bool,
    pub negative_debuff_present: bool,
    pub paralysed: bool,
    /// Resolved detection chance for the least-stealthy hostile in the mob's FOV.
    pub sleeping_detection_chance: Option<f32>,
    /// Detection chance used by Wandering/Investigating.
    pub detection_chance: f32,
    /// Value from Random.Float(), supplied only when Java evaluates that draw.
    pub detection_roll: Option<f32>,
    /// Value from Random.Int(distance-to-target), supplied only on the fleeing
    /// branch which evaluates that expression.
    pub flee_roll: Option<usize>,
    pub distance_to_target: usize,
    /// Results of the legacy getCloser/getFurther path query.
    pub can_move_toward: bool,
    pub can_move_away: bool,
    /// Random destination selected by the adapter when the Java branch needs one.
    pub random_destination: Option<usize>,
    /// First eligible open-space cell in legacy NEIGHBOURS8 order for a large
    /// alerted mob that cannot see its target.
    pub large_mob_side_step: Option<usize>,
    pub large_mob: bool,
    /// Result of processing recentlyAttackedBy in its legacy insertion order.
    pub recent_attacker: Option<RecentAttackerReplacement>,
    /// Result of chooseEnemy after an unreachable target is discarded.
    pub reselected_enemy: Option<RecentAttackerReplacement>,
    /// Terror/Dread presence controls the Fleeing.nowhereToRun transition.
    pub terror_or_dread_present: bool,
    /// State after a subclass-specific escaped() hook, if that hook changed it.
    pub state_after_escape_hook: Option<MobAiState>,
    /// The stealth gameplay variants are active for this mob.
    pub stealth_gameplay: bool,
}

/// Result of one AI tick. The adapter performs the returned operation and
/// applies these state/target updates to the live Mob object.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MobBehaviorDecision {
    pub state: MobAiState,
    pub enemy_id: Option<ActorId>,
    pub target: Option<usize>,
    pub enemy_seen: bool,
    pub alerted: bool,
    pub action: MobBehaviorAction,
    pub time_cost: MobTimeCost,
    pub clear_recent_attackers: bool,
    pub show_lost: bool,
    pub show_investigate: bool,
    pub reset_investigating_turns: bool,
    pub notify_hero_awareness: bool,
}

impl MobBehaviorDecision {
    fn from_input(input: MobBehaviorInput) -> Self {
        Self {
            state: input.state,
            enemy_id: input.enemy_id,
            target: input.target,
            enemy_seen: false,
            alerted: false,
            action: MobBehaviorAction::Wait,
            time_cost: MobTimeCost::Tick,
            clear_recent_attackers: false,
            show_lost: false,
            show_investigate: false,
            reset_investigating_turns: false,
            notify_hero_awareness: false,
        }
    }
}

/// Decide the platform-independent portion of one call to Mob.act/state.act.
pub fn decide_mob_behavior(input: MobBehaviorInput) -> MobBehaviorDecision {
    let mut decision = MobBehaviorDecision::from_input(input);

    // Mob.act handles paralysis before dispatching to the selected AI state.
    if input.paralysed {
        return decision;
    }

    match input.state {
        MobAiState::Sleeping => decide_sleeping(input, decision),
        MobAiState::Wandering => decide_wandering(input, decision, false),
        MobAiState::Hunting => decide_hunting(input, decision),
        MobAiState::Investigating => decide_investigating(input, decision),
        MobAiState::Fleeing => decide_fleeing(input, decision),
        MobAiState::Passive => {
            decision.enemy_seen = input.enemy_in_field_of_view;
            decision
        }
    }
}

fn decide_sleeping(
    input: MobBehaviorInput,
    mut decision: MobBehaviorDecision,
) -> MobBehaviorDecision {
    let can_detect_enemy =
        input.enemy_in_field_of_view || (input.enemy_id.is_some() && input.enemy_invisible);
    let detected = can_detect_enemy
        && input
            .sleeping_detection_chance
            .zip(input.detection_roll)
            .is_some_and(|(chance, roll)| roll < chance);

    if input.negative_debuff_present || detected {
        let awake_state = if input.enemy_in_field_of_view {
            decision.enemy_seen = true;
            decision.target = input.enemy_position;
            MobAiState::Hunting
        } else {
            decision.target = input.random_destination.or(input.target);
            MobAiState::Wandering
        };
        decision.state = awake_state;
        decision.action = MobBehaviorAction::Wake;
        decision.time_cost = MobTimeCost::WakeUp;

        // StealthGameplaySleeping awakens into Investigating instead of Hunting.
        if input.stealth_gameplay && awake_state == MobAiState::Hunting {
            decision.state = MobAiState::Investigating;
            decision.alerted = false;
            decision.show_investigate = true;
            decision.reset_investigating_turns = true;
            decision.notify_hero_awareness = !input.hero_can_see_mob;
        }
    }

    decision
}

fn decide_wandering(
    input: MobBehaviorInput,
    mut decision: MobBehaviorDecision,
    investigating: bool,
) -> MobBehaviorDecision {
    // The just-alerted condition short-circuits Random.Float() in Java.
    let noticed = input.enemy_in_field_of_view
        && (input.just_alerted
            || input
                .detection_roll
                .is_some_and(|roll| roll < input.detection_chance));

    if noticed {
        decision.enemy_seen = true;
        decision.target = input.enemy_position;
        decision.state = if input.stealth_gameplay && !investigating {
            MobAiState::Investigating
        } else {
            MobAiState::Hunting
        };
        decision.alerted = !(input.stealth_gameplay && !investigating);
        decision.show_investigate = input.stealth_gameplay && !investigating;
        decision.reset_investigating_turns = input.stealth_gameplay && !investigating;
        decision.notify_hero_awareness =
            input.stealth_gameplay && !investigating && !input.hero_can_see_mob;
        decision.action = MobBehaviorAction::NoticeEnemy;
        decision.time_cost = if input.stealth_gameplay && !investigating {
            MobTimeCost::Tick
        } else {
            MobTimeCost::None
        };
    } else {
        decision.enemy_seen = false;
        if input.target.is_some() && input.can_move_toward {
            decision.action = MobBehaviorAction::MoveToward;
            decision.time_cost = MobTimeCost::Movement;
        } else {
            decision.target = input.random_destination.or(input.target);
            decision.action = MobBehaviorAction::Wait;
            decision.time_cost = MobTimeCost::Tick;
        }
    }

    decision
}

fn decide_hunting(
    input: MobBehaviorInput,
    mut decision: MobBehaviorDecision,
) -> MobBehaviorDecision {
    decision.enemy_seen = input.enemy_in_field_of_view;

    let mut enemy_id = input.enemy_id;
    let mut enemy_position = input.enemy_position;
    let mut enemy_in_fov = input.enemy_in_field_of_view;
    let mut can_attack = input.enemy_can_attack;

    if enemy_in_fov && !input.enemy_charmed && can_attack {
        decision.target = enemy_position;
        decision.action = MobBehaviorAction::Attack;
        decision.time_cost = MobTimeCost::None;
        decision.clear_recent_attackers = true;
        return decision;
    }

    // Hunting.handleRecentAttackers runs before movement. Its ordered Java
    // list traversal is performed by the adapter, which supplies the result.
    if let Some(replacement) = input.recent_attacker {
        if replacement.should_replace {
            enemy_id = Some(replacement.actor_id);
            enemy_position = Some(replacement.position);
            enemy_in_fov = true;
            can_attack = replacement.can_attack;
            decision.enemy_id = enemy_id;
            decision.enemy_seen = true;
            if can_attack {
                decision.target = enemy_position;
                decision.action = MobBehaviorAction::Attack;
                decision.time_cost = MobTimeCost::None;
                decision.clear_recent_attackers = true;
                return decision;
            }
        }
    }

    if enemy_in_fov {
        decision.target = enemy_position;
    } else if enemy_id.is_none() {
        decision.state = MobAiState::Wandering;
        decision.target = input.random_destination.or(input.target);
        decision.action = MobBehaviorAction::LostTarget;
        decision.time_cost = MobTimeCost::Tick;
        decision.show_lost = true;
        return decision;
    }

    if decision.target.is_some() && input.can_move_toward {
        decision.enemy_id = enemy_id;
        decision.action = MobBehaviorAction::MoveToward;
        decision.time_cost = MobTimeCost::Movement;
        return decision;
    }

    if enemy_id.is_some() && input.large_mob && !enemy_in_fov && input.just_alerted {
        if let Some(side_step) = input.large_mob_side_step {
            decision.target = Some(side_step);
            decision.enemy_id = enemy_id;
            decision.action = MobBehaviorAction::SideStep;
            decision.time_cost = MobTimeCost::None;
            return decision;
        }
    }

    if let Some(replacement) = input.reselected_enemy {
        if replacement.should_replace && Some(replacement.actor_id) != enemy_id {
            decision.enemy_id = Some(replacement.actor_id);
            decision.action = MobBehaviorAction::ReevaluateTarget;
            decision.time_cost = MobTimeCost::None;
            return decision;
        }
    }

    decision.enemy_id = enemy_id;
    decision.action = MobBehaviorAction::Wait;
    decision.time_cost = MobTimeCost::Tick;
    if !enemy_in_fov {
        decision.state = MobAiState::Wandering;
        decision.target = input.random_destination.or(input.target);
        decision.show_lost = true;
    }
    decision
}

fn decide_investigating(
    input: MobBehaviorInput,
    mut decision: MobBehaviorDecision,
) -> MobBehaviorDecision {
    let mut effective_input = input;
    if input.enemy_in_field_of_view {
        decision.target = input.enemy_position;
        effective_input.target = input.enemy_position;
    } else if input.distance_to_target <= 1 {
        decision.state = MobAiState::Wandering;
        decision.target = input.random_destination.or(input.target);
        decision.action = MobBehaviorAction::LostTarget;
        decision.time_cost = MobTimeCost::Tick;
        decision.show_lost = true;
        return decision;
    }

    // Investigating inherits Wandering.act, but its inherited noticeEnemy
    // transitions to Hunting rather than back to Investigating.
    decision = decide_wandering(effective_input, decision, true);
    decision.state = if decision.action == MobBehaviorAction::NoticeEnemy {
        MobAiState::Hunting
    } else {
        MobAiState::Investigating
    };
    decision
}

fn decide_fleeing(
    input: MobBehaviorInput,
    mut decision: MobBehaviorDecision,
) -> MobBehaviorDecision {
    decision.enemy_seen = input.enemy_in_field_of_view;

    let should_escape = input.enemy_id.is_none()
        || (!input.enemy_in_field_of_view
            && input
                .flee_roll
                .is_some_and(|roll| roll.saturating_add(1) >= 6));

    if should_escape {
        decision.state = input.state_after_escape_hook.unwrap_or(MobAiState::Fleeing);
        if decision.state != MobAiState::Fleeing {
            decision.action = MobBehaviorAction::Wait;
            decision.time_cost = MobTimeCost::Tick;
            return decision;
        }
    } else if input.enemy_in_field_of_view {
        decision.target = input.enemy_position;
    }

    if decision.target.is_some() && input.can_move_away {
        decision.action = MobBehaviorAction::MoveAway;
        decision.time_cost = MobTimeCost::Movement;
    } else {
        decision.action = MobBehaviorAction::Wait;
        decision.time_cost = MobTimeCost::Tick;
        if !input.terror_or_dread_present {
            decision.state = if decision.enemy_seen {
                MobAiState::Hunting
            } else {
                MobAiState::Wandering
            };
        }
    }

    decision
}

/// Classic Sleeping detection chance: 1 / (distance + stealth).
pub fn sleeping_detection_chance(distance: f32, stealth: f32) -> f32 {
    1.0 / (distance + stealth)
}

/// Classic Wandering detection chance: 1 / (distance / 2 + stealth).
pub fn wandering_detection_chance(distance: f32, stealth: f32) -> f32 {
    1.0 / (distance / 2.0 + stealth)
}

/// Stealth gameplay Sleeping chance, disabled below the legacy 10% threshold.
pub fn stealth_sleeping_detection_chance(distance: f32, stealth: f32) -> f32 {
    let total = f64::from(distance + stealth);
    let chance = (1.0 / total.powi(2)) as f32;
    if chance < 0.1 {
        0.0
    } else {
        chance
    }
}

/// Stealth gameplay Investigating uses Wandering chance, reduced on its first
/// visible turn by 0.33 when the unmodified chance is at most 100%.
pub fn stealth_investigating_detection_chance(
    distance: f32,
    stealth: f32,
    investigating_turns: u32,
) -> f32 {
    let mut chance = wandering_detection_chance(distance, stealth);
    if investigating_turns == 1 && chance <= 1.0 {
        chance -= 0.33;
    }
    chance
}

/// Stealth gameplay Wandering detection follows the legacy movement-facing
/// cones. The angle difference is intentionally not normalized across 360°:
/// Java compares the absolute difference of the two raw angles directly.
pub fn stealth_wandering_detection_chance(
    distance: f32,
    stealth: f32,
    previous_position_is_adjacent: bool,
    angle_difference_degrees: f32,
) -> f32 {
    if !previous_position_is_adjacent {
        return sleeping_detection_chance(distance, stealth);
    }

    if angle_difference_degrees.abs() <= 37.5 && distance <= 6.0 {
        wandering_detection_chance(distance, stealth)
    } else if angle_difference_degrees.abs() <= 75.0 {
        sleeping_detection_chance(distance, stealth)
    } else {
        let total = f64::from(distance + stealth);
        let chance = (1.0 / total.powi(3)) as f32;
        if chance < 0.1 {
            0.0
        } else {
            chance
        }
    }
}

/// Next deterministic waypoint in the stealth-gameplay wander list.
///
/// The Java implementation advances one slot only when the current waypoint
/// equals the mob's current cell. A one-element list at the current cell means
/// "look around in place": the adapter resets previousPos and idles the sprite.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StealthWanderDestination {
    pub destination: usize,
    pub next_index: usize,
    pub reset_previous_position: bool,
}

pub fn next_stealth_wander_destination(
    current_position: usize,
    positions: &[usize],
    starting_index: usize,
) -> Option<StealthWanderDestination> {
    if positions.is_empty() || starting_index >= positions.len() {
        return None;
    }

    let mut next_index = starting_index;
    let mut destination = positions[next_index];
    let mut reset_previous_position = false;

    if destination == current_position {
        if positions.len() > 1 {
            next_index += 1;
            if next_index == positions.len() {
                next_index = 0;
            }
            destination = positions[next_index];
        } else {
            reset_previous_position = true;
        }
    }

    Some(StealthWanderDestination {
        destination,
        next_index,
        reset_previous_position,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(state: MobAiState) -> MobBehaviorInput {
        MobBehaviorInput {
            state,
            enemy_id: Some(2),
            enemy_position: Some(12),
            target: Some(12),
            just_alerted: false,
            hero_can_see_mob: true,
            enemy_in_field_of_view: false,
            enemy_invisible: false,
            enemy_charmed: false,
            enemy_can_attack: false,
            negative_debuff_present: false,
            paralysed: false,
            sleeping_detection_chance: None,
            detection_chance: 0.5,
            detection_roll: None,
            flee_roll: None,
            distance_to_target: 4,
            can_move_toward: false,
            can_move_away: false,
            random_destination: Some(20),
            large_mob_side_step: None,
            large_mob: false,
            recent_attacker: None,
            reselected_enemy: None,
            terror_or_dread_present: false,
            state_after_escape_hook: None,
            stealth_gameplay: false,
        }
    }

    #[test]
    fn paralysis_short_circuits_every_state_and_hides_enemy() {
        let mut value = input(MobAiState::Hunting);
        value.paralysed = true;
        value.enemy_in_field_of_view = true;
        value.enemy_can_attack = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::Wait);
        assert_eq!(result.time_cost, MobTimeCost::Tick);
        assert!(!result.enemy_seen);
        assert_eq!(result.state, MobAiState::Hunting);
    }

    #[test]
    fn negative_debuff_wakes_sleeping_mob_without_a_random_draw() {
        let mut value = input(MobAiState::Sleeping);
        value.negative_debuff_present = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Wandering);
        assert_eq!(result.target, Some(20));
        assert_eq!(result.action, MobBehaviorAction::Wake);
        assert_eq!(result.time_cost, MobTimeCost::WakeUp);
    }

    #[test]
    fn sleeping_detection_wakes_into_hunting_when_enemy_is_visible() {
        let mut value = input(MobAiState::Sleeping);
        value.enemy_in_field_of_view = true;
        value.sleeping_detection_chance = Some(0.4);
        value.detection_roll = Some(0.2);

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Hunting);
        assert_eq!(result.target, Some(12));
        assert!(result.enemy_seen);
    }

    #[test]
    fn stealth_sleeping_wakes_into_investigating() {
        let mut value = input(MobAiState::Sleeping);
        value.enemy_in_field_of_view = true;
        value.sleeping_detection_chance = Some(1.0);
        value.detection_roll = Some(0.0);
        value.stealth_gameplay = true;
        value.hero_can_see_mob = false;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Investigating);
        assert!(!result.alerted);
        assert!(result.show_investigate);
        assert!(result.reset_investigating_turns);
        assert!(result.notify_hero_awareness);
    }

    #[test]
    fn sleeping_mob_does_not_wake_when_detection_roll_fails() {
        let mut value = input(MobAiState::Sleeping);
        value.enemy_in_field_of_view = true;
        value.sleeping_detection_chance = Some(0.2);
        value.detection_roll = Some(0.8);

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Sleeping);
        assert_eq!(result.action, MobBehaviorAction::Wait);
        assert_eq!(result.time_cost, MobTimeCost::Tick);
    }

    #[test]
    fn wandering_notice_by_alert_does_not_require_a_random_draw() {
        let mut value = input(MobAiState::Wandering);
        value.enemy_in_field_of_view = true;
        value.just_alerted = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::NoticeEnemy);
        assert_eq!(result.state, MobAiState::Hunting);
        assert_eq!(result.target, Some(12));
        assert!(result.alerted);
    }

    #[test]
    fn stealth_wandering_notice_enters_investigating_and_spends_a_tick() {
        let mut value = input(MobAiState::Wandering);
        value.enemy_in_field_of_view = true;
        value.just_alerted = true;
        value.stealth_gameplay = true;
        value.hero_can_see_mob = false;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Investigating);
        assert!(result.show_investigate);
        assert!(result.notify_hero_awareness);
        assert!(!result.alerted);
        assert_eq!(result.time_cost, MobTimeCost::Tick);
    }

    #[test]
    fn wandering_uses_the_supplied_detection_roll() {
        let mut value = input(MobAiState::Wandering);
        value.enemy_in_field_of_view = true;
        value.detection_chance = 0.25;
        value.detection_roll = Some(0.1);

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::NoticeEnemy);
        assert_eq!(result.state, MobAiState::Hunting);
    }

    #[test]
    fn wandering_moves_toward_existing_destination() {
        let mut value = input(MobAiState::Wandering);
        value.can_move_toward = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::MoveToward);
        assert_eq!(result.time_cost, MobTimeCost::Movement);
        assert_eq!(result.target, Some(12));
    }

    #[test]
    fn wandering_picks_a_new_destination_when_path_is_unavailable() {
        let result = decide_mob_behavior(input(MobAiState::Wandering));

        assert_eq!(result.action, MobBehaviorAction::Wait);
        assert_eq!(result.target, Some(20));
        assert_eq!(result.time_cost, MobTimeCost::Tick);
    }

    #[test]
    fn hunting_attacks_visible_attackable_enemy_and_clears_recent_attackers() {
        let mut value = input(MobAiState::Hunting);
        value.enemy_in_field_of_view = true;
        value.enemy_can_attack = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::Attack);
        assert_eq!(result.time_cost, MobTimeCost::None);
        assert!(result.clear_recent_attackers);
        assert_eq!(result.target, Some(12));
    }

    #[test]
    fn hunting_retargets_to_an_eligible_recent_attacker_before_moving() {
        let mut value = input(MobAiState::Hunting);
        value.recent_attacker = Some(RecentAttackerReplacement {
            actor_id: 9,
            position: 19,
            should_replace: true,
            can_attack: false,
        });
        value.can_move_toward = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.enemy_id, Some(9));
        assert_eq!(result.target, Some(19));
        assert_eq!(result.action, MobBehaviorAction::MoveToward);
        assert!(result.enemy_seen);
    }

    #[test]
    fn hunting_moves_toward_target_when_path_exists() {
        let mut value = input(MobAiState::Hunting);
        value.can_move_toward = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::MoveToward);
        assert_eq!(result.time_cost, MobTimeCost::Movement);
    }

    #[test]
    fn hunting_loses_missing_target_and_returns_to_wandering() {
        let mut value = input(MobAiState::Hunting);
        value.enemy_id = None;
        value.enemy_position = None;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Wandering);
        assert_eq!(result.target, Some(20));
        assert_eq!(result.action, MobBehaviorAction::LostTarget);
        assert!(result.show_lost);
    }

    #[test]
    fn large_alerted_mob_uses_first_resolved_side_step_before_retargeting() {
        let mut value = input(MobAiState::Hunting);
        value.large_mob = true;
        value.just_alerted = true;
        value.large_mob_side_step = Some(11);
        value.reselected_enemy = Some(RecentAttackerReplacement {
            actor_id: 8,
            position: 18,
            should_replace: true,
            can_attack: false,
        });

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::SideStep);
        assert_eq!(result.target, Some(11));
        assert_eq!(result.time_cost, MobTimeCost::None);
    }

    #[test]
    fn unreachable_hunting_target_requests_target_reselection() {
        let mut value = input(MobAiState::Hunting);
        value.reselected_enemy = Some(RecentAttackerReplacement {
            actor_id: 8,
            position: 18,
            should_replace: true,
            can_attack: false,
        });

        let result = decide_mob_behavior(value);

        assert_eq!(result.action, MobBehaviorAction::ReevaluateTarget);
        assert_eq!(result.enemy_id, Some(8));
        assert_eq!(result.time_cost, MobTimeCost::None);
    }

    #[test]
    fn investigating_loses_target_one_cell_before_reaching_it() {
        let mut value = input(MobAiState::Investigating);
        value.distance_to_target = 1;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Wandering);
        assert_eq!(result.action, MobBehaviorAction::LostTarget);
        assert!(result.show_lost);
    }

    #[test]
    fn investigating_updates_last_known_position_when_enemy_is_visible() {
        let mut value = input(MobAiState::Investigating);
        value.enemy_in_field_of_view = true;
        value.enemy_position = Some(33);
        value.can_move_toward = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.target, Some(33));
        assert_eq!(result.action, MobBehaviorAction::MoveToward);
        assert_eq!(result.state, MobAiState::Investigating);
    }

    #[test]
    fn fleeing_uses_the_legacy_one_plus_random_distance_threshold() {
        let mut value = input(MobAiState::Fleeing);
        value.flee_roll = Some(5);
        value.can_move_away = true;
        value.terror_or_dread_present = true;

        let result = decide_mob_behavior(value);

        // A qualifying escape hook that keeps the state fleeing continues movement.
        assert_eq!(result.state, MobAiState::Fleeing);
        assert_eq!(result.action, MobBehaviorAction::MoveAway);
    }

    #[test]
    fn fleeing_uses_supplied_enemy_position_and_moves_away() {
        let mut value = input(MobAiState::Fleeing);
        value.enemy_in_field_of_view = true;
        value.enemy_position = Some(30);
        value.can_move_away = true;
        value.terror_or_dread_present = true;

        let result = decide_mob_behavior(value);

        assert_eq!(result.target, Some(30));
        assert_eq!(result.action, MobBehaviorAction::MoveAway);
    }

    #[test]
    fn fleeing_with_no_escape_path_turns_to_fight_when_enemy_is_seen() {
        let mut value = input(MobAiState::Fleeing);
        value.enemy_in_field_of_view = true;
        value.can_move_away = false;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Hunting);
        assert_eq!(result.action, MobBehaviorAction::Wait);
    }

    #[test]
    fn fleeing_without_enemy_or_terror_returns_to_wandering() {
        let mut value = input(MobAiState::Fleeing);
        value.enemy_id = None;
        value.enemy_position = None;
        value.can_move_away = false;

        let result = decide_mob_behavior(value);

        assert_eq!(result.state, MobAiState::Wandering);
        assert_eq!(result.action, MobBehaviorAction::Wait);
    }

    #[test]
    fn passive_mob_waits_for_one_tick() {
        let result = decide_mob_behavior(input(MobAiState::Passive));

        assert_eq!(result.action, MobBehaviorAction::Wait);
        assert_eq!(result.time_cost, MobTimeCost::Tick);
        assert_eq!(result.state, MobAiState::Passive);
    }

    #[test]
    fn stealth_wander_waypoints_advance_once_and_wrap() {
        assert_eq!(
            next_stealth_wander_destination(10, &[10, 20, 30], 0),
            Some(StealthWanderDestination {
                destination: 20,
                next_index: 1,
                reset_previous_position: false,
            })
        );
        assert_eq!(
            next_stealth_wander_destination(30, &[10, 20, 30], 2),
            Some(StealthWanderDestination {
                destination: 10,
                next_index: 0,
                reset_previous_position: false,
            })
        );
    }

    #[test]
    fn a_single_current_stealth_waypoint_resets_previous_position() {
        assert_eq!(
            next_stealth_wander_destination(7, &[7], 0),
            Some(StealthWanderDestination {
                destination: 7,
                next_index: 0,
                reset_previous_position: true,
            })
        );
        assert_eq!(next_stealth_wander_destination(7, &[], 0), None);
    }

    #[test]
    fn detection_formulas_preserve_legacy_thresholds() {
        assert_eq!(sleeping_detection_chance(2.0, 1.0), 1.0 / 3.0);
        assert_eq!(wandering_detection_chance(2.0, 1.0), 0.5);
        assert_eq!(stealth_sleeping_detection_chance(2.0, 1.0), 1.0 / 9.0);
        assert_eq!(stealth_sleeping_detection_chance(4.0, 0.0), 0.0);
        assert!((stealth_investigating_detection_chance(2.0, 1.0, 1) - 0.17).abs() < 0.0001);
        assert_eq!(stealth_investigating_detection_chance(2.0, 1.0, 2), 0.5);
    }

    #[test]
    fn stealth_wandering_uses_the_three_legacy_detection_cones() {
        assert_eq!(
            stealth_wandering_detection_chance(4.0, 1.0, false, 120.0),
            0.2
        );
        assert_eq!(
            stealth_wandering_detection_chance(4.0, 1.0, true, 30.0),
            1.0 / 3.0
        );
        assert_eq!(
            stealth_wandering_detection_chance(4.0, 1.0, true, 60.0),
            0.2
        );
        assert_eq!(
            stealth_wandering_detection_chance(4.0, 1.0, true, 100.0),
            0.0
        );
    }
}
