//! Continuous perception, pursuit and telegraphed attacks for FPS enemies.
//!
//! The host supplies player visibility and a collision grid snapshot. This
//! brain advances in simulation seconds, emits attack events and moves its
//! capsule with wall sliding; it does not use the legacy turn scheduler.

use crate::controller::{GridCollision, Vec2};

/// Gameplay delivery style for a telegraphed enemy attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyAttackStyle {
    Melee,
    MagicBolt,
    /// A separately simulated hostile projectile with world/actor collision.
    Projectile,
}

/// Original campaign debuffs that a successful enemy ability can apply to the
/// FPS player. Timers are expressed in real-time seconds while the Rust FPS
/// simulation is active. The campaign bridge exports remaining durations so
/// the Java Hero can resume with the corresponding buffs after leaving FPS mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyStatusEffect {
    Weakness,
    Vulnerable,
    Hex,
    Degrade,
    Cripple,
}

impl EnemyStatusEffect {
    pub const fn duration_seconds(self) -> f32 {
        match self {
            Self::Weakness | Self::Vulnerable => 20.0,
            Self::Hex | Self::Degrade => 30.0,
            Self::Cripple => 10.0,
        }
    }

    pub const fn snapshot_slot(self) -> usize {
        match self {
            Self::Weakness => 0,
            Self::Vulnerable => 1,
            Self::Hex => 2,
            Self::Degrade => 3,
            Self::Cripple => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyConfig {
    pub sight_range: f32,
    pub hearing_range: f32,
    pub attack_range: f32,
    /// Close-range fallback radius for ranged styles that also support melee.
    pub melee_range: f32,
    /// Zero for a stationary actor that still perceives and reacts.
    pub move_speed: f32,
    pub acceleration: f32,
    pub collision_radius: f32,
    pub attack_windup_seconds: f32,
    pub attack_recovery_seconds: f32,
    pub memory_seconds: f32,
    pub attack_damage: u16,
    /// Original campaign attack-skill value used by the source hit-roll formula.
    /// Zero preserves guaranteed-hit behavior for profiles not yet ported.
    pub attack_skill: u16,
    /// Optional NormalIntRange-compatible roll for ranged attacks.
    pub attack_damage_range: Option<(u16, u16)>,
    /// Close-range fallback damage range for a ranged enemy's melee attack.
    pub melee_damage_range: Option<(u16, u16)>,
    pub attack_style: EnemyAttackStyle,
    /// Debuff applied only when a ranged attack hits and its chance roll succeeds.
    pub on_hit_status_effect: Option<EnemyStatusEffect>,
    pub on_hit_status_chance_percent: u8,
    /// World units travelled per second by `Projectile` attacks.
    pub projectile_speed: f32,
    /// Hunting enemies with this flag steer away from a visible player.
    pub retreat_when_hunting: bool,
}

impl Default for EnemyConfig {
    fn default() -> Self {
        Self {
            sight_range: 8.0,
            hearing_range: 6.0,
            attack_range: 1.0,
            melee_range: 1.0,
            move_speed: 2.0,
            acceleration: 20.0,
            collision_radius: 0.2,
            attack_windup_seconds: 0.25,
            attack_recovery_seconds: 0.5,
            memory_seconds: 1.5,
            attack_damage: 12,
            attack_skill: 0,
            attack_damage_range: None,
            melee_damage_range: None,
            attack_style: EnemyAttackStyle::Melee,
            on_hit_status_effect: None,
            on_hit_status_chance_percent: 0,
            projectile_speed: 18.0,
            retreat_when_hunting: false,
        }
    }
}

impl EnemyConfig {
    fn validate(self) -> Result<(), EnemyError> {
        let positive = [
            self.sight_range,
            self.hearing_range,
            self.attack_range,
            self.melee_range,
            self.acceleration,
            self.collision_radius,
            self.attack_windup_seconds,
            self.attack_recovery_seconds,
            self.memory_seconds,
            self.projectile_speed,
        ];
        let valid_range = |range: Option<(u16, u16)>| match range {
            Some((minimum, maximum)) => minimum > 0 && minimum <= maximum,
            None => true,
        };
        if positive
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
            || !self.move_speed.is_finite()
            || self.move_speed < 0.0
            || self.attack_damage == 0
            || !valid_range(self.attack_damage_range)
            || !valid_range(self.melee_damage_range)
            || self.on_hit_status_chance_percent > 100
            || (self.on_hit_status_effect.is_none() && self.on_hit_status_chance_percent != 0)
        {
            return Err(EnemyError::InvalidConfiguration);
        }
        Ok(())
    }
}

/// A sound stimulus with normalized loudness in the inclusive range [0, 1].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseStimulus {
    pub source_id: u64,
    pub position: Vec2,
    pub intensity: f32,
}

/// Perception snapshot computed by the world/visibility system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyPerception {
    pub player_id: u64,
    pub player_position: Vec2,
    pub player_alive: bool,
    /// True only when world line-of-sight is unobstructed.
    pub player_visible: bool,
    /// The exact campaign Ballistica.MAGIC_BOLT trace reaches the player cell.
    pub magic_bolt_path_clear: bool,
    /// Current Hero defense-skill snapshot from the Rust-backed campaign formula.
    pub player_defense_skill: i32,
    /// Char.hit modifier applied after the defender's uniform accuracy roll.
    pub player_defense_roll_multiplier: f32,
    /// Campaign-derived attacker modifiers applied after its uniform accuracy roll.
    pub enemy_attack_roll_multiplier: f32,
    pub noise: Option<NoiseStimulus>,
}

impl Default for EnemyPerception {
    fn default() -> Self {
        Self {
            player_id: 0,
            player_position: Vec2::default(),
            player_alive: false,
            player_visible: false,
            magic_bolt_path_clear: false,
            player_defense_skill: 0,
            player_defense_roll_multiplier: 1.0,
            enemy_attack_roll_multiplier: 1.0,
            noise: None,
        }
    }
}

/// Shared fixed-step Lullaby state, separate from serialized campaign status slots.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Lullaby {
    remaining: f64,
}

impl Lullaby {
    const DROWSY_SECONDS: f64 = 5.0;
    const SLEEP_SECONDS: f64 = 8.0;

    pub(crate) fn apply(&mut self) {
        self.remaining = Self::DROWSY_SECONDS + Self::SLEEP_SECONDS;
    }

    pub(crate) fn advance(&mut self, delta_seconds: f32) {
        self.remaining = (self.remaining - f64::from(delta_seconds)).max(0.0);
    }

    pub(crate) const fn asleep(self) -> bool {
        self.remaining > 0.0 && self.remaining <= Self::SLEEP_SECONDS
    }

    pub(crate) fn drowsy_seconds(self) -> f32 {
        (self.remaining - Self::SLEEP_SECONDS).max(0.0) as f32
    }

    pub(crate) fn sleep_seconds(self) -> f32 {
        if self.asleep() {
            self.remaining as f32
        } else {
            0.0
        }
    }

    pub(crate) fn wake(&mut self) {
        self.remaining = 0.0;
    }

    pub(crate) fn snapshot(self) -> u64 {
        self.remaining.to_bits()
    }

    pub(crate) fn restore(word: u64) -> Option<Self> {
        let remaining = f64::from_bits(word);
        (0.0..=Self::DROWSY_SECONDS + Self::SLEEP_SECONDS)
            .contains(&remaining)
            .then_some(Self { remaining })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyMode {
    Idle,
    Investigating,
    Chasing,
    WindingUp,
    Recovering,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnemyAttackEvent {
    pub enemy_id: u64,
    pub target_id: u64,
    pub damage: u16,
    pub style: EnemyAttackStyle,
    pub status_effect: Option<EnemyStatusEffect>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyFrame {
    pub mode: EnemyMode,
    pub position: Vec2,
    pub velocity: Vec2,
    pub facing: Vec2,
    /// True for the simulation step that begins a visible attack telegraph.
    pub attack_windup_started: bool,
    /// Emitted once, after the full wind-up elapses while the target remains visible.
    pub attack: Option<EnemyAttackEvent>,
    pub target_position: Option<Vec2>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyError {
    InvalidConfiguration,
    InvalidDelta,
    NonFinitePosition,
    InvalidNoise,
    InvalidCombatModifier,
}

/// Real-time enemy decision and movement state.
///
/// LOS and audio propagation are world responsibilities. This agent consumes
/// their snapshots and resolves state timers, movement intent, collision and
/// attack timing in the same fixed simulation domain as the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyBrain {
    id: u64,
    position: Vec2,
    velocity: Vec2,
    facing: Vec2,
    config: EnemyConfig,
    mode: EnemyMode,
    last_known_target: Option<Vec2>,
    memory_remaining: f32,
    timer_remaining: f32,
    fear_remaining: f32,
    potion_control: [f32; 2],
    lullaby: Lullaby,
    investigation_arrived: bool,
    investigation_search_elapsed: f32,
    windup_target_id: Option<u64>,
    random_state: u64,
}

impl EnemyBrain {
    pub fn new(id: u64, position: Vec2, config: EnemyConfig) -> Result<Self, EnemyError> {
        config.validate()?;
        if !finite_vec(position) {
            return Err(EnemyError::NonFinitePosition);
        }
        Ok(Self {
            id,
            position,
            velocity: Vec2::default(),
            facing: Vec2::new(0.0, 1.0),
            config,
            mode: EnemyMode::Idle,
            last_known_target: None,
            memory_remaining: 0.0,
            timer_remaining: 0.0,
            fear_remaining: 0.0,
            potion_control: [0.0; 2],
            lullaby: Lullaby::default(),
            investigation_arrived: false,
            investigation_search_elapsed: 0.0,
            windup_target_id: None,
            random_state: seed_random(id),
        })
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    pub const fn config(self) -> EnemyConfig {
        self.config
    }

    pub const fn position(self) -> Vec2 {
        self.position
    }

    /// Apply a campaign-owned relocation without retaining an obsolete velocity.
    pub fn sync_campaign_position(&mut self, position: Vec2) -> Result<(), EnemyError> {
        if !finite_vec(position) {
            return Err(EnemyError::NonFinitePosition);
        }
        self.position = position;
        self.velocity = Vec2::default();
        self.last_known_target = None;
        self.memory_remaining = 0.0;
        self.investigation_arrived = false;
        self.investigation_search_elapsed = 0.0;
        self.fear_remaining = 0.0;
        self.lullaby.wake();
        // This method is called by campaign sync only for living actors. A
        // reserved boss slot may have been inactive between fight phases.
        self.mode = EnemyMode::Idle;
        Ok(())
    }

    pub const fn velocity(self) -> Vec2 {
        self.velocity
    }

    pub const fn mode(self) -> EnemyMode {
        self.mode
    }

    /// Remaining telegraph time for attacks resolved as melee at the current range.
    pub(crate) fn melee_windup(&self, player_id: u64, player: Vec2) -> Option<f32> {
        if self.mode != EnemyMode::WindingUp || self.windup_target_id != Some(player_id) {
            return None;
        }
        let range = distance(self.position, player);
        let melee = self.config.attack_style == EnemyAttackStyle::Melee
            || (self.config.attack_style == EnemyAttackStyle::MagicBolt
                && range <= self.config.melee_range);
        (melee && range <= self.config.attack_range && range <= self.config.sight_range)
            .then_some(self.timer_remaining)
    }

    pub const fn last_known_target(self) -> Option<Vec2> {
        self.last_known_target
    }

    /// A near-miss shot interrupts an attack telegraph and briefly forces
    /// the agent into recovery. It never changes health.
    pub fn apply_suppression(&mut self, duration_seconds: f32) {
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 || self.mode == EnemyMode::Dead
        {
            return;
        }
        self.mode = EnemyMode::Recovering;
        self.timer_remaining = self.timer_remaining.max(duration_seconds);
        self.windup_target_id = None;
        self.velocity.x *= 0.25;
        self.velocity.y *= 0.25;
    }

    /// A confirmed player hit interrupts a telegraphed attack and briefly
    /// staggers the enemy. A lethal hit must use `mark_dead` instead.
    pub fn apply_hit_stagger(&mut self, duration_seconds: f32) {
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 || self.mode == EnemyMode::Dead
        {
            return;
        }
        self.lullaby.wake();
        self.mode = EnemyMode::Recovering;
        self.timer_remaining = self.timer_remaining.max(duration_seconds);
        self.windup_target_id = None;
        self.velocity.x *= 0.12;
        self.velocity.y *= 0.12;
    }

    /// Start a drowsy period; interrupt an attack without changing health.
    pub(crate) fn apply_lullaby(&mut self) {
        if self.mode != EnemyMode::Dead {
            self.lullaby.apply();
            self.fear_remaining = 0.0;
            self.velocity = Vec2::default();
            self.mode = EnemyMode::Recovering;
            self.timer_remaining = 0.0;
            self.windup_target_id = None;
        }
    }

    pub(crate) fn wake_from_lullaby(&mut self) {
        self.lullaby.wake();
    }

    pub(crate) const fn asleep(self) -> bool {
        self.lullaby.asleep()
    }

    pub(crate) fn apply_potion_control(&mut self, paralyzed: bool, duration: f32) {
        if self.mode != EnemyMode::Dead {
            let timer = &mut self.potion_control[usize::from(!paralyzed)];
            *timer = timer.max(duration);
            self.timer_remaining = 0.0;
            self.windup_target_id = None;
            self.last_known_target = None;
            self.memory_remaining = 0.0;
        }
    }

    pub(crate) fn potion_disoriented(self) -> bool {
        self.potion_control.iter().any(|&timer| timer > 0.0)
    }

    /// A fear spell interrupts the current attack without changing health.
    pub fn apply_fear(&mut self, duration_seconds: f32) {
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 || self.mode == EnemyMode::Dead
        {
            return;
        }
        self.lullaby.wake();
        self.fear_remaining = self.fear_remaining.max(duration_seconds.min(10.0));
        self.timer_remaining = 0.0;
        self.windup_target_id = None;
        self.last_known_target = None;
        self.memory_remaining = 0.0;
        self.mode = EnemyMode::Chasing;
    }

    pub(crate) fn advance_scroll_panic(
        &mut self,
        delta: f32,
        mut perception: EnemyPerception,
        collision: GridCollision<'_>,
        speed: f32,
        dread: bool,
        owner: Vec2,
    ) -> Result<EnemyFrame, EnemyError> {
        perception.player_position = owner;
        if dread {
            // Pick a free local steering direction, preferring travel away
            // from the caster without repeatedly walking into the same wall.
            let away = subtract(self.position, owner);
            let norm = away.length();
            let direction = if norm <= f32::EPSILON {
                scale(self.facing, -1.0)
            } else {
                scale(away, 1.0 / norm)
            };
            for (s, c) in [
                (0., 1.),
                (0.71, 0.71),
                (-0.71, 0.71),
                (1., 0.),
                (-1., 0.),
                (0.71, -0.71),
                (-0.71, -0.71),
                (0., -1.),
            ] {
                let heading = Vec2::new(
                    direction.x * c - direction.y * s,
                    direction.x * s + direction.y * c,
                );
                let probe = Vec2::new(
                    self.position.x + heading.x * 0.55,
                    self.position.y + heading.y * 0.55,
                );
                if collision.can_traverse(self.position, probe, self.config.collision_radius) {
                    perception.player_position = subtract(self.position, heading);
                    break;
                }
            }
        }
        // Reuse movement interruption/slow/paralysis handling, but keep the
        // exotic timer and actor lifecycle wholly outside ordinary Terror.
        self.fear_remaining = delta;
        self.timer_remaining = 0.0;
        self.windup_target_id = None;
        let result = self.advance_with_speed_multiplier(
            delta,
            perception,
            collision,
            speed * if dread { 2.0 } else { 1.0 },
        );
        self.fear_remaining = 0.0;
        result
    }

    pub const fn fear_remaining(self) -> f32 {
        self.fear_remaining
    }

    /// Mark the agent dead after the authoritative health system reports death.
    pub fn mark_dead(&mut self) {
        self.mode = EnemyMode::Dead;
        self.potion_control = [0.0; 2];
        self.lullaby.wake();
        self.fear_remaining = 0.0;
        self.velocity = Vec2::default();
        self.last_known_target = None;
        self.memory_remaining = 0.0;
        self.timer_remaining = 0.0;
        self.investigation_arrived = false;
        self.investigation_search_elapsed = 0.0;
        self.windup_target_id = None;
    }

    fn random_u32(&mut self) -> u32 {
        let mut state = self.random_state;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        self.random_state = state;
        (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    fn random_unit(&mut self) -> f32 {
        (self.random_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// Shattered Pixel Dungeon's NormalIntRange is the average of two uniform
    /// floats, scaled into an inclusive integer interval.
    pub(crate) fn normal_int_range(&mut self, minimum: u16, maximum: u16) -> u16 {
        let span = u32::from(maximum - minimum) + 1;
        let average = (self.random_unit() + self.random_unit()) * 0.5;
        let offset = ((average * span as f32) as u32).min(span - 1);
        minimum + offset as u16
    }

    /// Mirrors Char.hit's two independent Random.Float(stat) rolls.
    /// The magic flag doubles attack skill for MAGIC_BOLT, as in the Java source.
    fn attack_hits(
        &mut self,
        style: EnemyAttackStyle,
        defense_skill: i32,
        defense_roll_multiplier: f32,
        attack_roll_multiplier: f32,
    ) -> bool {
        if self.config.attack_skill == 0 {
            return true;
        }

        let accuracy_multiplier = if style == EnemyAttackStyle::MagicBolt {
            2.0
        } else {
            1.0
        };
        let attack_stat = f32::from(self.config.attack_skill) * accuracy_multiplier;
        let defense_stat = defense_skill.max(0) as f32;

        // Match Hero's INFINITE_EVASION sentinel and the corresponding
        // infinite-accuracy short-circuit used by Char.hit.
        if defense_stat >= 1_000_000.0 {
            return false;
        }
        if attack_stat >= 1_000_000.0 {
            return true;
        }

        let attack_roll = self.random_unit() * attack_stat * attack_roll_multiplier;
        let defense_roll = self.random_unit() * defense_stat * defense_roll_multiplier;
        attack_roll >= defense_roll
    }

    fn attack_damage(&mut self, style: EnemyAttackStyle) -> u16 {
        let range = match style {
            EnemyAttackStyle::Melee => self.config.melee_damage_range,
            EnemyAttackStyle::MagicBolt | EnemyAttackStyle::Projectile => self
                .config
                .attack_damage_range
                .or(self.config.melee_damage_range),
        };
        match range {
            Some((minimum, maximum)) => self.normal_int_range(minimum, maximum),
            None => self.config.attack_damage,
        }
    }

    fn attack_status_effect(&mut self, style: EnemyAttackStyle) -> Option<EnemyStatusEffect> {
        if !matches!(
            style,
            EnemyAttackStyle::MagicBolt | EnemyAttackStyle::Projectile
        ) {
            return None;
        }
        let effect = self.config.on_hit_status_effect?;
        let chance = self.config.on_hit_status_chance_percent;
        if chance == 0 {
            return None;
        }
        if chance == 100 || self.random_u32() % 100 < u32::from(chance) {
            Some(effect)
        } else {
            None
        }
    }

    /// Apply a transient movement modifier without changing the campaign profile.
    pub(crate) fn advance_with_speed_multiplier(
        &mut self,
        delta_seconds: f32,
        perception: EnemyPerception,
        collision: GridCollision<'_>,
        speed_multiplier: f32,
    ) -> Result<EnemyFrame, EnemyError> {
        let original_speed = self.config.move_speed;
        self.config.move_speed *= speed_multiplier;
        let result = self.advance(delta_seconds, perception, collision);
        self.config.move_speed = original_speed;
        result
    }

    /// Advance one fixed simulation step using a single world perception snapshot.
    pub fn advance(
        &mut self,
        delta_seconds: f32,
        perception: EnemyPerception,
        collision: GridCollision<'_>,
    ) -> Result<EnemyFrame, EnemyError> {
        validate_input(delta_seconds, perception)?;

        if self.mode == EnemyMode::Dead {
            return Ok(self.frame(false, None));
        }

        if !perception.player_alive {
            self.lullaby.wake();
            self.fear_remaining = 0.0;
            self.mode = EnemyMode::Idle;
            self.last_known_target = None;
            self.memory_remaining = 0.0;
            self.timer_remaining = 0.0;
            self.windup_target_id = None;
            self.advance_position(delta_seconds, None, 0.0, collision);
            return Ok(self.frame(false, None));
        }

        let [paralysis, confusion] = self.potion_control;
        for timer in &mut self.potion_control {
            *timer = (*timer - delta_seconds).max(0.0);
        }
        // An affected enemy cannot attack or broadcast new visual contact
        // while asleep. Drowsiness also interrupts the current attack.
        self.lullaby.advance(delta_seconds);
        if self.lullaby.drowsy_seconds() > 0.0 || self.lullaby.asleep() {
            self.mode = EnemyMode::Recovering;
            self.velocity = Vec2::default();
            self.timer_remaining = 0.0;
            self.windup_target_id = None;
            return Ok(self.frame(false, None));
        }

        if paralysis > 0.0 {
            self.mode = EnemyMode::Recovering;
            self.velocity = Vec2::default();
            return Ok(self.frame(false, None));
        }
        if confusion > 0.0 {
            let (s, c) = (delta_seconds * 2.8).sin_cos();
            let heading = Vec2::new(
                self.facing.x * c - self.facing.y * s,
                self.facing.x * s + self.facing.y * c,
            );
            let destination = Vec2::new(self.position.x + heading.x, self.position.y + heading.y);
            self.mode = EnemyMode::Recovering;
            self.face_towards(destination);
            self.advance_position(delta_seconds, Some(destination), 0.45, collision);
            return Ok(self.frame(false, None));
        }

        if self.fear_remaining > 0.0 {
            let active = delta_seconds.min(self.fear_remaining);
            self.fear_remaining = (self.fear_remaining - active).max(0.0);
            let away = subtract(self.position, perception.player_position);
            let length = away.length();
            let direction = if length > f32::EPSILON {
                scale(away, 1.0 / length)
            } else {
                scale(self.facing, -1.0)
            };
            let destination = Vec2::new(
                self.position.x + direction.x * 1.5,
                self.position.y + direction.y * 1.5,
            );
            self.mode = EnemyMode::Chasing;
            self.face_towards(destination);
            self.advance_position(active, Some(destination), 0.08, collision);
            return Ok(self.frame(false, None));
        }

        let distance_to_player = distance(self.position, perception.player_position);
        let player_visible =
            perception.player_visible && distance_to_player <= self.config.sight_range;

        let heard_noise = if player_visible {
            None
        } else {
            perception.noise.filter(|noise| {
                noise.intensity > 0.0
                    && distance(self.position, noise.position)
                        <= self.config.hearing_range * noise.intensity
            })
        };

        if player_visible {
            self.remember(perception.player_position);
        } else if let Some(noise) = heard_noise {
            self.remember(noise.position);
        } else {
            self.memory_remaining = (self.memory_remaining - delta_seconds).max(0.0);
            if self.memory_remaining <= 0.0 {
                self.last_known_target = None;
            }
        }

        let mut attack_windup_started = false;
        let mut attack = None;

        match self.mode {
            EnemyMode::WindingUp => {
                let same_target = self.windup_target_id == Some(perception.player_id);
                if !player_visible
                    || !same_target
                    || distance_to_player > self.config.attack_range
                    || (self.config.attack_style == EnemyAttackStyle::Projectile
                        && distance_to_player <= self.config.melee_range)
                    || (self.config.attack_style == EnemyAttackStyle::MagicBolt
                        && distance_to_player > self.config.melee_range
                        && !perception.magic_bolt_path_clear)
                {
                    self.cancel_windup(player_visible);
                } else {
                    self.timer_remaining -= delta_seconds;
                    if self.timer_remaining <= 0.0 {
                        if let Some(target_id) = self.windup_target_id {
                            let style = if self.config.attack_style == EnemyAttackStyle::MagicBolt
                                && distance_to_player <= self.config.melee_range
                            {
                                EnemyAttackStyle::Melee
                            } else {
                                self.config.attack_style
                            };
                            // Char.hit resolves accuracy before the source damage roll.
                            // A miss consumes no damage/debuff RNG and emits zero damage.
                            let hit = self.attack_hits(
                                style,
                                perception.player_defense_skill,
                                perception.player_defense_roll_multiplier,
                                perception.enemy_attack_roll_multiplier,
                            );
                            let status_effect = if hit {
                                self.attack_status_effect(style)
                            } else {
                                None
                            };
                            let damage = if hit { self.attack_damage(style) } else { 0 };
                            attack = Some(EnemyAttackEvent {
                                enemy_id: self.id,
                                target_id,
                                damage,
                                style,
                                status_effect,
                            });
                        }
                        self.windup_target_id = None;
                        self.mode = EnemyMode::Recovering;
                        self.timer_remaining = self.config.attack_recovery_seconds;
                    }
                }
            }
            EnemyMode::Recovering => {
                self.timer_remaining -= delta_seconds;
                if self.timer_remaining <= 0.0 {
                    self.timer_remaining = 0.0;
                    self.mode = if player_visible {
                        EnemyMode::Chasing
                    } else if self.memory_remaining > 0.0 {
                        EnemyMode::Investigating
                    } else {
                        EnemyMode::Idle
                    };
                }
            }
            EnemyMode::Dead => {}
            EnemyMode::Idle | EnemyMode::Investigating | EnemyMode::Chasing => {
                if player_visible {
                    if distance_to_player <= self.config.attack_range
                        && (self.config.attack_style != EnemyAttackStyle::Projectile
                            || distance_to_player > self.config.melee_range)
                        && (self.config.attack_style != EnemyAttackStyle::MagicBolt
                            || distance_to_player <= self.config.melee_range
                            || perception.magic_bolt_path_clear)
                    {
                        self.mode = EnemyMode::WindingUp;
                        self.timer_remaining = self.config.attack_windup_seconds;
                        self.windup_target_id = Some(perception.player_id);
                        attack_windup_started = true;
                    } else {
                        self.mode = EnemyMode::Chasing;
                    }
                } else if self.memory_remaining > 0.0 {
                    self.mode = EnemyMode::Investigating;
                } else {
                    self.mode = EnemyMode::Idle;
                }
            }
        }

        let target_position = self.last_known_target;
        let investigation_target = if self.mode == EnemyMode::Investigating {
            target_position.map(|target| {
                if !self.investigation_arrived && distance(self.position, target) <= 0.25 {
                    self.investigation_arrived = true;
                    self.investigation_search_elapsed = 0.0;
                }
                if self.investigation_arrived {
                    self.investigation_search_elapsed += delta_seconds;
                    const SEARCH_INTERVAL: f32 = 0.55;
                    const SEARCH_RADIUS: f32 = 0.65;
                    const SEARCH_OFFSETS: [Vec2; 4] = [
                        Vec2::new(SEARCH_RADIUS, 0.0),
                        Vec2::new(0.0, SEARCH_RADIUS),
                        Vec2::new(-SEARCH_RADIUS, 0.0),
                        Vec2::new(0.0, -SEARCH_RADIUS),
                    ];
                    let phase = (self.investigation_search_elapsed / SEARCH_INTERVAL) as usize;
                    if phase == 0 {
                        target
                    } else {
                        let offset_index = (phase - 1 + self.id as usize % SEARCH_OFFSETS.len())
                            % SEARCH_OFFSETS.len();
                        let offset = SEARCH_OFFSETS[offset_index];
                        let candidate = Vec2::new(target.x + offset.x, target.y + offset.y);
                        if collision.can_occupy(candidate, self.config.collision_radius) {
                            candidate
                        } else {
                            target
                        }
                    }
                } else {
                    target
                }
            })
        } else {
            self.investigation_arrived = false;
            self.investigation_search_elapsed = 0.0;
            target_position
        };
        let retreating =
            self.config.retreat_when_hunting && self.mode == EnemyMode::Chasing && player_visible;
        let retreat_position = if retreating {
            let away = subtract(self.position, perception.player_position);
            let length = away.length();
            let direction = if length > f32::EPSILON {
                scale(away, 1.0 / length)
            } else {
                scale(self.facing, -1.0)
            };
            Some(Vec2::new(
                self.position.x + direction.x * 1.5,
                self.position.y + direction.y * 1.5,
            ))
        } else {
            None
        };
        let movement_target = if retreating {
            retreat_position
        } else {
            match self.mode {
                EnemyMode::Chasing => target_position,
                EnemyMode::Investigating => investigation_target,
                EnemyMode::Idle
                | EnemyMode::WindingUp
                | EnemyMode::Recovering
                | EnemyMode::Dead => None,
            }
        };

        let stop_distance = if retreating {
            0.08
        } else {
            match self.mode {
                EnemyMode::Chasing
                    if self.config.attack_style == EnemyAttackStyle::MagicBolt
                        && !perception.magic_bolt_path_clear =>
                {
                    // A blocked caster must close distance/reposition instead of
                    // stopping at its normal ranged attack radius.
                    self.config.melee_range * 0.8
                }
                EnemyMode::Chasing => self.config.attack_range * 0.9,
                EnemyMode::Investigating => 0.08,
                _ => 0.0,
            }
        };
        if let Some(target) = target_position {
            self.face_towards(target);
        } else if player_visible {
            self.face_towards(perception.player_position);
        }
        self.advance_position(delta_seconds, movement_target, stop_distance, collision);

        Ok(self.frame(attack_windup_started, attack))
    }

    pub(crate) fn cancel_target_for_faction_change(&mut self) {
        if self.mode != EnemyMode::Dead {
            self.last_known_target = None;
            self.memory_remaining = 0.0;
            self.velocity = Vec2::default();
            self.cancel_windup(false);
        }
    }

    pub(crate) fn beckon(&mut self, position: Vec2) {
        if self.mode != EnemyMode::Dead {
            self.remember(position);
        }
    }

    fn remember(&mut self, position: Vec2) {
        let target_changed = match self.last_known_target {
            Some(previous) => distance(previous, position) > 0.15,
            None => true,
        };
        if target_changed {
            self.investigation_arrived = false;
            self.investigation_search_elapsed = 0.0;
        }
        self.last_known_target = Some(position);
        self.memory_remaining = self.config.memory_seconds;
    }

    fn cancel_windup(&mut self, player_visible: bool) {
        self.timer_remaining = 0.0;
        self.windup_target_id = None;
        self.mode = if player_visible {
            EnemyMode::Chasing
        } else if self.memory_remaining > 0.0 {
            EnemyMode::Investigating
        } else {
            EnemyMode::Idle
        };
    }

    fn face_towards(&mut self, target: Vec2) {
        let direction = subtract(target, self.position);
        let length = direction.length();
        if length > f32::EPSILON {
            self.facing = scale(direction, 1.0 / length);
        }
    }

    fn advance_position(
        &mut self,
        delta_seconds: f32,
        target: Option<Vec2>,
        stop_distance: f32,
        collision: GridCollision<'_>,
    ) {
        if self.config.move_speed == 0.0 {
            self.velocity = Vec2::default();
            return;
        }
        // Perception and timers have already advanced. An agent at rest with no
        // movement request needs neither steering nor a pair of grid queries.
        if target.is_none() && self.velocity == Vec2::default() {
            return;
        }

        let (desired_velocity, remaining) = if let Some(destination) = target {
            let direction = subtract(destination, self.position);
            let distance = direction.length();
            let desired = if distance <= stop_distance || distance <= f32::EPSILON {
                Vec2::default()
            } else {
                scale(direction, self.config.move_speed / distance)
            };
            (desired, Some((distance - stop_distance).max(0.0)))
        } else {
            (Vec2::default(), None)
        };
        self.velocity = move_towards(
            self.velocity,
            desired_velocity,
            self.config.acceleration * delta_seconds,
        );

        let mut displacement = scale(self.velocity, delta_seconds);
        if let Some(remaining) = remaining {
            let travel = displacement.length();
            if travel > remaining && travel > f32::EPSILON {
                displacement = scale(displacement, remaining / travel);
                self.velocity = scale(displacement, 1.0 / delta_seconds);
            }
        }

        // Preserve X-then-Y wall sliding, testing only axes with motion.
        if self.velocity.x != 0.0 {
            let next_x = Vec2::new(self.position.x + displacement.x, self.position.y);
            if collision.can_occupy(next_x, self.config.collision_radius) {
                self.position.x = next_x.x;
            } else {
                self.velocity.x = 0.0;
            }
        }

        if self.velocity.y != 0.0 {
            let next_y = Vec2::new(self.position.x, self.position.y + displacement.y);
            if collision.can_occupy(next_y, self.config.collision_radius) {
                self.position.y = next_y.y;
            } else {
                self.velocity.y = 0.0;
            }
        }
    }

    fn frame(self, attack_windup_started: bool, attack: Option<EnemyAttackEvent>) -> EnemyFrame {
        EnemyFrame {
            mode: self.mode,
            position: self.position,
            velocity: self.velocity,
            facing: self.facing,
            attack_windup_started,
            attack,
            target_position: self.last_known_target,
        }
    }
}

fn validate_input(delta_seconds: f32, perception: EnemyPerception) -> Result<(), EnemyError> {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return Err(EnemyError::InvalidDelta);
    }
    if !finite_vec(perception.player_position) {
        return Err(EnemyError::NonFinitePosition);
    }
    if !perception.player_defense_roll_multiplier.is_finite()
        || perception.player_defense_roll_multiplier <= 0.0
        || !perception.enemy_attack_roll_multiplier.is_finite()
        || perception.enemy_attack_roll_multiplier <= 0.0
    {
        return Err(EnemyError::InvalidCombatModifier);
    }
    if let Some(noise) = perception.noise {
        if !finite_vec(noise.position)
            || !noise.intensity.is_finite()
            || !(0.0..=1.0).contains(&noise.intensity)
        {
            return Err(EnemyError::InvalidNoise);
        }
    }
    Ok(())
}

fn seed_random(id: u64) -> u64 {
    let mut value = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (value ^ (value >> 31)).max(1)
}

fn finite_vec(value: Vec2) -> bool {
    value.x.is_finite() && value.y.is_finite()
}

fn distance(left: Vec2, right: Vec2) -> f32 {
    subtract(left, right).length()
}

fn subtract(left: Vec2, right: Vec2) -> Vec2 {
    Vec2::new(left.x - right.x, left.y - right.y)
}

fn scale(value: Vec2, factor: f32) -> Vec2 {
    Vec2::new(value.x * factor, value.y * factor)
}

fn move_towards(current: Vec2, target: Vec2, max_delta: f32) -> Vec2 {
    let difference = subtract(target, current);
    let distance = difference.length();
    if distance <= max_delta || distance <= f32::EPSILON {
        target
    } else {
        Vec2::new(
            current.x + difference.x * (max_delta / distance),
            current.y + difference.y * (max_delta / distance),
        )
    }
}

impl core::fmt::Display for EnemyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidConfiguration => f.write_str("invalid real-time enemy configuration"),
            Self::InvalidDelta => f.write_str("enemy delta must be finite and positive"),
            Self::NonFinitePosition => {
                f.write_str("enemy perception contains a non-finite position")
            }
            Self::InvalidNoise => f.write_str("noise stimulus has invalid position or intensity"),
            Self::InvalidCombatModifier => {
                f.write_str("combat roll modifier must be finite and positive")
            }
        }
    }
}

impl std::error::Error for EnemyError {}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 120.0;

    fn enemy() -> EnemyBrain {
        EnemyBrain::new(42, Vec2::new(2.0, 2.0), EnemyConfig::default()).unwrap()
    }

    fn perception(x: f32, y: f32, visible: bool) -> EnemyPerception {
        EnemyPerception {
            player_id: 7,
            player_position: Vec2::new(x, y),
            player_alive: true,
            player_visible: visible,
            magic_bolt_path_clear: true,
            player_defense_skill: 5,
            player_defense_roll_multiplier: 1.0,
            enemy_attack_roll_multiplier: 1.0,
            noise: None,
        }
    }

    #[test]
    fn stationary_enemy_detects_the_player_without_changing_cells() {
        let map = [false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let position = Vec2::new(2.5, 2.5);
        let mut actor = EnemyBrain::new(
            42,
            position,
            EnemyConfig {
                move_speed: 0.0,
                ..EnemyConfig::default()
            },
        )
        .unwrap();
        for _ in 0..120 {
            let frame = actor
                .advance(STEP, perception(6.5, 2.5, true), collision)
                .unwrap();
            assert_eq!(frame.position, position);
            assert_eq!(frame.velocity, Vec2::default());
            assert_eq!(frame.target_position, Some(Vec2::new(6.5, 2.5)));
        }
    }

    #[test]
    fn defense_roll_multiplier_matches_char_hit_order_and_keeps_two_rng_draws() {
        let config = EnemyConfig {
            attack_skill: 11,
            ..EnemyConfig::default()
        };
        let mut expected = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();
        let attack_roll = expected.random_unit() * 11.0;
        let defense_roll = expected.random_unit() * 5.0;
        let expected_hit = attack_roll * 0.8 >= defense_roll * 1.25;
        let expected_random_state = expected.random_state;

        let mut actual = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();
        let actual_hit = actual.attack_hits(EnemyAttackStyle::Melee, 5, 1.25, 0.8);

        assert_eq!(actual_hit, expected_hit);
        assert_eq!(actual.random_state, expected_random_state);
    }

    #[test]
    fn invalid_defense_roll_multiplier_is_rejected() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut sense = perception(3.0, 2.0, true);
        sense.player_defense_roll_multiplier = f32::NAN;
        assert_eq!(
            enemy().advance(STEP, sense, collision),
            Err(EnemyError::InvalidCombatModifier)
        );
        sense.player_defense_roll_multiplier = 1.0;
        sense.enemy_attack_roll_multiplier = f32::INFINITY;
        assert_eq!(
            enemy().advance(STEP, sense, collision),
            Err(EnemyError::InvalidCombatModifier)
        );
    }

    #[test]
    fn magic_bolt_windup_requires_a_clear_campaign_tile_trace() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_range: 7.0,
            melee_range: 1.0,
            attack_windup_seconds: 0.2,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();
        let mut sense = perception(5.0, 2.0, true);
        sense.magic_bolt_path_clear = false;

        let blocked = ai.advance(STEP, sense, collision).unwrap();
        assert_eq!(blocked.mode, EnemyMode::Chasing);
        assert!(!blocked.attack_windup_started);
        assert!(blocked.position.x > 2.0, "blocked caster should reposition");

        sense.magic_bolt_path_clear = true;
        let clear = ai.advance(STEP, sense, collision).unwrap();
        assert_eq!(clear.mode, EnemyMode::WindingUp);
        assert!(clear.attack_windup_started);

        sense.magic_bolt_path_clear = false;
        let reblocked = ai.advance(STEP, sense, collision).unwrap();
        assert_eq!(reblocked.mode, EnemyMode::Chasing);
        assert!(!reblocked.attack_windup_started);
        assert!(reblocked.attack.is_none());
    }

    #[test]
    fn projectile_enemy_winds_up_only_outside_its_melee_exclusion_radius() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            attack_style: EnemyAttackStyle::Projectile,
            attack_range: 8.0,
            melee_range: 1.5,
            retreat_when_hunting: true,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();

        let too_close = ai
            .advance(0.01, perception(3.0, 2.0, true), collision)
            .unwrap();
        assert_eq!(too_close.mode, EnemyMode::Chasing);
        assert!(!too_close.attack_windup_started);
        assert!(too_close.position.x < 2.0);

        let in_range = ai
            .advance(0.01, perception(6.0, 2.0, true), collision)
            .unwrap();
        assert_eq!(in_range.mode, EnemyMode::WindingUp);
        assert!(in_range.attack_windup_started);
    }

    #[test]
    fn projectile_enemy_retreats_while_hunting_a_visible_player() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            attack_style: EnemyAttackStyle::Projectile,
            attack_range: 8.0,
            melee_range: 1.5,
            retreat_when_hunting: true,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(42, Vec2::new(5.0, 5.0), config).unwrap();

        let frame = ai
            .advance(0.1, perception(6.0, 5.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Chasing);
        assert!(frame.position.x < 5.0);
    }

    #[test]
    fn visible_player_outside_attack_range_starts_continuous_pursuit() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();

        let frame = ai
            .advance(0.1, perception(6.0, 2.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Chasing);
        assert!(frame.position.x > 2.0);
        assert!((frame.position.y - 2.0).abs() < 0.0001);
        assert!(frame.velocity.x > 0.0);
        assert_eq!(frame.target_position, Some(Vec2::new(6.0, 2.0)));
    }

    #[test]
    fn entering_attack_range_starts_a_telegraph_without_immediate_damage() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();

        let frame = ai
            .advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::WindingUp);
        assert!(frame.attack_windup_started);
        assert!(frame.attack.is_none());
        assert_eq!(frame.position, Vec2::new(2.0, 2.0));
        assert_eq!(frame.velocity, Vec2::default());
    }

    #[test]
    fn losing_sight_during_windup_cancels_the_pending_attack() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();

        let frame = ai
            .advance(0.05, perception(2.5, 2.0, false), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Investigating);
        assert!(!frame.attack_windup_started);
        assert!(frame.attack.is_none());
    }

    #[test]
    fn changing_target_during_windup_cancels_the_previous_attack() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();

        let mut replacement = perception(2.75, 2.0, true);
        replacement.player_id = 8;
        let frame = ai.advance(0.25, replacement, collision).unwrap();

        assert_eq!(frame.mode, EnemyMode::Chasing);
        assert!(!frame.attack_windup_started);
        assert!(frame.attack.is_none());
        assert_eq!(frame.target_position, Some(replacement.player_position));
    }

    #[test]
    fn full_windup_emits_one_attack_event_and_enters_recovery() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();

        let frame = ai
            .advance(0.25, perception(2.5, 2.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Recovering);
        assert_eq!(
            frame.attack,
            Some(EnemyAttackEvent {
                enemy_id: 42,
                target_id: 7,
                damage: 12,
                style: EnemyAttackStyle::Melee,
                status_effect: None,
            })
        );
    }

    #[test]
    fn magic_bolt_uses_a_ranged_band_and_full_one_second_telegraph() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            move_speed: 1.4,
            attack_windup_seconds: 1.0,
            attack_recovery_seconds: 0.75,
            attack_damage: 7,
            attack_style: EnemyAttackStyle::MagicBolt,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();
        let target = perception(8.0, 2.0, true);

        let started = ai.advance(0.01, target, collision).unwrap();
        assert_eq!(started.mode, EnemyMode::WindingUp);
        assert!(started.attack_windup_started);
        assert!(started.attack.is_none());
        assert_eq!(started.position, Vec2::new(2.0, 2.0));

        let charging = ai.advance(0.90, target, collision).unwrap();
        assert_eq!(charging.mode, EnemyMode::WindingUp);
        assert!(charging.attack.is_none());

        let fired = ai.advance(0.12, target, collision).unwrap();
        assert_eq!(fired.mode, EnemyMode::Recovering);
        assert_eq!(
            fired.attack,
            Some(EnemyAttackEvent {
                enemy_id: 42,
                target_id: 7,
                damage: 7,
                style: EnemyAttackStyle::MagicBolt,
                status_effect: None,
            })
        );
    }

    #[test]
    fn magic_bolt_rolls_original_range_and_applies_debuff_deterministically() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage: 10,
            attack_damage_range: Some((6, 15)),
            on_hit_status_effect: Some(EnemyStatusEffect::Weakness),
            on_hit_status_chance_percent: 100,
            ..EnemyConfig::default()
        };
        let target = perception(8.0, 2.0, true);

        let mut first = EnemyBrain::new(91, Vec2::new(2.0, 2.0), config).unwrap();
        first.advance(0.01, target, collision).unwrap();
        let first_event = first
            .advance(0.25, target, collision)
            .unwrap()
            .attack
            .unwrap();

        let mut replay = EnemyBrain::new(91, Vec2::new(2.0, 2.0), config).unwrap();
        replay.advance(0.01, target, collision).unwrap();
        let replay_event = replay
            .advance(0.25, target, collision)
            .unwrap()
            .attack
            .unwrap();

        assert_eq!(first_event, replay_event);
        assert!((6..=15).contains(&first_event.damage));
        assert_eq!(first_event.style, EnemyAttackStyle::MagicBolt);
        assert_eq!(first_event.status_effect, Some(EnemyStatusEffect::Weakness));
    }

    #[test]
    fn dm100_magic_bolt_rolls_original_damage_range_deterministically() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage: 7,
            attack_skill: 11,
            attack_damage_range: Some((3, 10)),
            ..EnemyConfig::default()
        };
        let mut target = perception(8.0, 2.0, true);
        target.player_defense_skill = 0;

        let mut first = EnemyBrain::new(100, Vec2::new(2.0, 2.0), config).unwrap();
        first.advance(0.01, target, collision).unwrap();
        let first_event = first
            .advance(0.25, target, collision)
            .unwrap()
            .attack
            .unwrap();

        let mut replay = EnemyBrain::new(100, Vec2::new(2.0, 2.0), config).unwrap();
        replay.advance(0.01, target, collision).unwrap();
        let replay_event = replay
            .advance(0.25, target, collision)
            .unwrap()
            .attack
            .unwrap();

        assert_eq!(first_event, replay_event);
        assert!((3..=10).contains(&first_event.damage));
        assert_eq!(first_event.style, EnemyAttackStyle::MagicBolt);
    }

    #[test]
    fn dm100_adjacent_melee_fallback_uses_two_to_eight_damage() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            melee_range: 1.5,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage: 7,
            attack_skill: 11,
            attack_damage_range: Some((3, 10)),
            melee_damage_range: Some((2, 8)),
            ..EnemyConfig::default()
        };
        let mut brain = EnemyBrain::new(102, Vec2::new(2.0, 2.0), config).unwrap();
        let mut adjacent = perception(3.0, 2.0, true);
        adjacent.player_defense_skill = 0;
        brain.advance(0.01, adjacent, collision).unwrap();
        let attack = brain
            .advance(0.25, adjacent, collision)
            .unwrap()
            .attack
            .unwrap();

        assert_eq!(attack.style, EnemyAttackStyle::Melee);
        assert!((2..=8).contains(&attack.damage));
    }

    #[test]
    fn magic_bolt_accuracy_uses_campaign_attack_and_defense_skills() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage: 7,
            attack_skill: 11,
            attack_damage_range: Some((3, 10)),
            ..EnemyConfig::default()
        };

        let mut guaranteed_hit = EnemyBrain::new(101, Vec2::new(2.0, 2.0), config).unwrap();
        let mut low_defense = perception(8.0, 2.0, true);
        low_defense.player_defense_skill = 0;
        guaranteed_hit
            .advance(0.01, low_defense, collision)
            .unwrap();
        let hit = guaranteed_hit
            .advance(0.25, low_defense, collision)
            .unwrap()
            .attack
            .unwrap();
        assert!((3..=10).contains(&hit.damage));

        let mut guaranteed_miss = EnemyBrain::new(101, Vec2::new(2.0, 2.0), config).unwrap();
        let mut infinite_evasion = perception(8.0, 2.0, true);
        infinite_evasion.player_defense_skill = 1_000_000;
        guaranteed_miss
            .advance(0.01, infinite_evasion, collision)
            .unwrap();
        let miss = guaranteed_miss
            .advance(0.25, infinite_evasion, collision)
            .unwrap()
            .attack
            .unwrap();
        assert_eq!(miss.damage, 0);
        assert_eq!(miss.status_effect, None);

        let mut replay = EnemyBrain::new(101, Vec2::new(2.0, 2.0), config).unwrap();
        replay.advance(0.01, low_defense, collision).unwrap();
        let replay_hit = replay
            .advance(0.25, low_defense, collision)
            .unwrap()
            .attack
            .unwrap();
        assert_eq!(hit, replay_hit);
    }

    #[test]
    fn magic_bolt_uses_twice_the_melee_attack_skill_multiplier() {
        let config = EnemyConfig {
            attack_skill: 11,
            ..EnemyConfig::default()
        };
        let mut magic_hits = 0;
        let mut melee_hits = 0;

        for id in 1..=256 {
            let mut magic = EnemyBrain::new(id, Vec2::new(2.0, 2.0), config).unwrap();
            let mut melee = EnemyBrain::new(id, Vec2::new(2.0, 2.0), config).unwrap();
            let magic_hit = magic.attack_hits(EnemyAttackStyle::MagicBolt, 5, 1.0, 1.0);
            let melee_hit = melee.attack_hits(EnemyAttackStyle::Melee, 5, 1.0, 1.0);

            // Both brains consume identical random rolls; doubling attack skill
            // must never turn a melee hit into a magic-bolt miss.
            assert!(!melee_hit || magic_hit);
            if magic_hit {
                magic_hits += 1;
            }
            if melee_hit {
                melee_hits += 1;
            }
        }

        assert!(
            magic_hits >= melee_hits + 10,
            "magic={magic_hits}, melee={melee_hits}"
        );
    }

    #[test]
    fn magic_bolt_debuff_probability_is_approximately_fifty_percent() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage_range: Some((6, 15)),
            on_hit_status_effect: Some(EnemyStatusEffect::Vulnerable),
            on_hit_status_chance_percent: 50,
            ..EnemyConfig::default()
        };
        let target = perception(8.0, 2.0, true);
        let mut applied = 0;

        for id in 1..=128 {
            let mut ai = EnemyBrain::new(id, Vec2::new(2.0, 2.0), config).unwrap();
            ai.advance(0.01, target, collision).unwrap();
            let attack = ai.advance(0.25, target, collision).unwrap().attack.unwrap();
            if attack.status_effect == Some(EnemyStatusEffect::Vulnerable) {
                applied += 1;
            }
        }

        assert!(
            (32..=96).contains(&applied),
            "unexpected debuff count: {applied}"
        );
    }

    #[test]
    fn original_shaman_and_warlock_debuff_durations_are_preserved() {
        assert_eq!(EnemyStatusEffect::Weakness.duration_seconds(), 20.0);
        assert_eq!(EnemyStatusEffect::Vulnerable.duration_seconds(), 20.0);
        assert_eq!(EnemyStatusEffect::Hex.duration_seconds(), 30.0);
        assert_eq!(EnemyStatusEffect::Degrade.duration_seconds(), 30.0);
        assert_eq!(EnemyStatusEffect::Cripple.duration_seconds(), 10.0);
        assert_eq!(EnemyStatusEffect::Cripple.snapshot_slot(), 4);
    }

    #[test]
    fn magic_bolt_profile_falls_back_to_melee_at_close_range() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            melee_range: 1.0,
            attack_windup_seconds: 0.25,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage_range: Some((6, 15)),
            melee_damage_range: Some((5, 10)),
            on_hit_status_effect: Some(EnemyStatusEffect::Weakness),
            on_hit_status_chance_percent: 100,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(42, Vec2::new(2.0, 2.0), config).unwrap();
        let target = perception(2.5, 2.0, true);

        ai.advance(0.01, target, collision).unwrap();
        let fired = ai.advance(0.25, target, collision).unwrap();

        let attack = fired.attack.unwrap();
        assert_eq!(attack.style, EnemyAttackStyle::Melee);
        assert!((5..=10).contains(&attack.damage));
        assert_eq!(attack.status_effect, None);
    }

    #[test]
    fn recovery_prevents_attacks_until_its_timer_expires() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();
        assert!(ai
            .advance(0.25, perception(2.5, 2.0, true), collision)
            .unwrap()
            .attack
            .is_some());

        let recovering = ai
            .advance(0.49, perception(2.5, 2.0, true), collision)
            .unwrap();
        assert_eq!(recovering.mode, EnemyMode::Recovering);
        assert!(recovering.attack.is_none());

        let ready = ai
            .advance(0.02, perception(2.5, 2.0, true), collision)
            .unwrap();
        assert_eq!(ready.mode, EnemyMode::Chasing);
        assert!(ready.attack.is_none());

        let next = ai
            .advance(STEP, perception(2.5, 2.0, true), collision)
            .unwrap();
        assert!(next.attack_windup_started);
        assert!(next.attack.is_none());
    }

    #[test]
    fn losing_line_of_sight_investigates_the_last_known_position() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.1, perception(6.0, 2.0, true), collision)
            .unwrap();

        let frame = ai
            .advance(0.1, perception(8.0, 8.0, false), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Investigating);
        assert_eq!(frame.target_position, Some(Vec2::new(6.0, 2.0)));
        assert!(frame.position.x > 2.2);
        assert!((frame.position.y - 2.0).abs() < 0.0001);
    }

    #[test]
    fn audible_noise_starts_investigation_only_inside_intensity_scaled_range() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        let mut input = perception(10.0, 10.0, false);
        input.noise = Some(NoiseStimulus {
            source_id: 99,
            position: Vec2::new(4.0, 2.0),
            intensity: 0.5,
        });

        let heard = ai.advance(0.1, input, collision).unwrap();
        assert_eq!(heard.mode, EnemyMode::Investigating);
        assert_eq!(heard.target_position, Some(Vec2::new(4.0, 2.0)));

        let mut far_noise = perception(10.0, 10.0, false);
        far_noise.noise = Some(NoiseStimulus {
            source_id: 99,
            position: Vec2::new(6.0, 2.0),
            intensity: 0.5,
        });
        let mut idle = enemy();
        let ignored = idle.advance(0.1, far_noise, collision).unwrap();
        assert_eq!(ignored.mode, EnemyMode::Idle);
        assert_eq!(ignored.target_position, None);

        let mut silent = perception(10.0, 10.0, false);
        silent.noise = Some(NoiseStimulus {
            source_id: 99,
            position: Vec2::new(2.0, 2.0),
            intensity: 0.0,
        });
        let mut idle = enemy();
        let ignored = idle.advance(0.1, silent, collision).unwrap();
        assert_eq!(ignored.mode, EnemyMode::Idle);
        assert_eq!(ignored.target_position, None);
    }

    #[test]
    fn losing_a_target_still_brakes_before_rest_and_can_resume_on_another_axis() {
        let map = [false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        let chase = ai
            .advance(0.1, perception(6.0, 2.0, true), collision)
            .unwrap();
        assert_eq!(chase.velocity, Vec2::new(2.0, 0.0));

        let no_target = EnemyPerception::default();
        let braking = ai.advance(0.05, no_target, collision).unwrap();
        assert_eq!(braking.mode, EnemyMode::Idle);
        assert_eq!(braking.velocity, Vec2::new(1.0, 0.0));
        assert!(braking.position.x > chase.position.x);
        let stopped = ai.advance(0.05, no_target, collision).unwrap();
        assert_eq!(stopped.velocity, Vec2::default());
        assert_eq!(stopped.position, braking.position);
        assert_eq!(ai.advance(STEP, no_target, collision).unwrap(), stopped);

        let resumed = ai
            .advance(0.1, perception(stopped.position.x, 6.0, true), collision)
            .unwrap();
        assert_eq!(resumed.mode, EnemyMode::Chasing);
        assert_eq!(resumed.position.x, stopped.position.x);
        assert!(resumed.position.y > stopped.position.y);
    }

    #[test]
    fn investigating_caps_travel_and_velocity_at_the_stop_distance() {
        let map = [false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        let mut input = perception(10.0, 10.0, false);
        let destination = Vec2::new(2.3, 2.4);
        input.noise = Some(NoiseStimulus {
            source_id: 1,
            position: destination,
            intensity: 1.0,
        });

        let frame = ai.advance(0.4, input, collision).unwrap();
        assert_eq!(frame.mode, EnemyMode::Investigating);
        assert!((distance(frame.position, destination) - 0.08).abs() < 1e-6);
        assert!((frame.velocity.length() - (0.5 - 0.08) / 0.4).abs() < 1e-6);
    }

    #[test]
    fn enemy_capsule_slides_against_solid_cells() {
        let mut map = vec![false; 12 * 12];
        for y in 0..12 {
            map[y * 12 + 3] = true;
        }
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();

        let frame = ai
            .advance(0.5, perception(8.0, 2.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Chasing);
        assert!((frame.position.x - 2.0).abs() < 0.0001);
        assert_eq!(frame.velocity.x, 0.0);
    }

    #[test]
    fn investigating_enemy_sweeps_around_the_last_noise_position() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let target = Vec2::new(3.5, 2.5);
        let config = EnemyConfig {
            memory_seconds: 4.0,
            ..EnemyConfig::default()
        };
        let mut ai = EnemyBrain::new(7, Vec2::new(2.5, 2.5), config).unwrap();
        let noise = NoiseStimulus {
            source_id: 1,
            position: target,
            intensity: 1.0,
        };

        ai.advance(
            0.01,
            EnemyPerception {
                player_id: 1,
                player_position: target,
                player_alive: true,
                player_visible: false,
                noise: Some(noise),
                ..EnemyPerception::default()
            },
            collision,
        )
        .unwrap();

        for _ in 0..180 {
            ai.advance(
                1.0 / 120.0,
                EnemyPerception {
                    player_id: 1,
                    player_position: target,
                    player_alive: true,
                    player_visible: false,
                    ..EnemyPerception::default()
                },
                collision,
            )
            .unwrap();
        }

        assert_eq!(ai.mode(), EnemyMode::Investigating);
        assert!(distance(ai.position(), target) > 0.2);
        assert!(distance(ai.position(), target) < 1.0);
    }

    #[test]
    fn player_hit_stagger_interrupts_attack_windup() {
        let mut ai = EnemyBrain::new(9, Vec2::new(4.0, 4.0), EnemyConfig::default()).unwrap();
        ai.mode = EnemyMode::WindingUp;
        ai.timer_remaining = 0.8;
        ai.windup_target_id = Some(1);
        ai.velocity = Vec2::new(2.0, 1.0);

        ai.apply_hit_stagger(0.24);

        assert_eq!(ai.mode(), EnemyMode::Recovering);
        assert_eq!(ai.windup_target_id, None);
        assert!(ai.timer_remaining >= 0.24);
        assert!(ai.velocity.length() < Vec2::new(2.0, 1.0).length());
    }

    #[test]
    fn lullaby_has_bounded_phases_and_confirmed_hits_wake_the_enemy() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.apply_lullaby();
        assert_eq!(ai.lullaby.drowsy_seconds(), 5.0);
        for _ in 0..601 {
            let frame = ai
                .advance(1.0 / 120.0, perception(2.5, 2.0, true), collision)
                .unwrap();
            assert!(frame.attack.is_none());
        }
        assert!(ai.asleep());
        assert!(ai.lullaby.sleep_seconds() > 7.9);
        ai.apply_suppression(0.2);
        assert!(ai.asleep());
        ai.apply_hit_stagger(0.2);
        assert!(!ai.asleep());
        assert_eq!(ai.lullaby.drowsy_seconds(), 0.0);
        ai.apply_lullaby();
        ai.mark_dead();
        assert_eq!(ai.lullaby, Lullaby::default());
    }

    #[test]
    fn suppression_interrupts_windup_and_does_not_affect_dead_agents() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.advance(0.01, perception(2.5, 2.0, true), collision)
            .unwrap();
        assert_eq!(ai.mode(), EnemyMode::WindingUp);

        ai.apply_suppression(0.4);
        assert_eq!(ai.mode(), EnemyMode::Recovering);
        assert!(ai.velocity().length() < 0.01);

        ai.mark_dead();
        let dead = ai;
        ai.apply_suppression(1.0);
        assert_eq!(ai, dead);
        ai.apply_suppression(f32::NAN);
        assert_eq!(ai, dead);
    }

    #[test]
    fn campaign_reactivation_restores_inactive_boss_brain() {
        let mut ai = enemy();
        ai.mark_dead();
        let position = Vec2::new(5.5, 6.5);
        ai.sync_campaign_position(position).unwrap();
        assert_eq!(ai.mode(), EnemyMode::Idle);
        assert_eq!(ai.position(), position);
        assert_eq!(ai.velocity(), Vec2::default());
    }

    #[test]
    fn dead_enemy_never_moves_or_attacks_again() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        ai.mark_dead();

        let frame = ai
            .advance(0.25, perception(2.5, 2.0, true), collision)
            .unwrap();

        assert_eq!(frame.mode, EnemyMode::Dead);
        assert_eq!(frame.velocity, Vec2::default());
        assert!(frame.attack.is_none());
        assert!(!frame.attack_windup_started);
    }

    #[test]
    fn rejects_invalid_steps_and_noise_without_changing_state() {
        let map = vec![false; 12 * 12];
        let collision = GridCollision::new(12, 12, &map).unwrap();
        let mut ai = enemy();
        let before = ai;

        assert_eq!(
            ai.advance(0.0, perception(6.0, 2.0, true), collision),
            Err(EnemyError::InvalidDelta)
        );
        assert_eq!(ai, before);

        let mut invalid_noise = perception(6.0, 2.0, false);
        invalid_noise.noise = Some(NoiseStimulus {
            source_id: 99,
            position: Vec2::new(3.0, 2.0),
            intensity: 1.5,
        });
        assert_eq!(
            ai.advance(STEP, invalid_noise, collision),
            Err(EnemyError::InvalidNoise)
        );
        assert_eq!(ai, before);
    }
}
