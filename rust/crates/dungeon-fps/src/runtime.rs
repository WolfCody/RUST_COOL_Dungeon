//! Frame-level orchestration for the first-person real-time simulation.
//!
//! The host supplies one input snapshot, static collision data, wall raycast
//! distance and per-enemy line-of-sight/audio queries. This runtime owns the
//! authoritative player, weapon, enemy, hitbox and health state and advances
//! them together at one fixed simulation step. It has no Android/JNI or render
//! dependency, making it suitable for a coarse-grained platform bridge.

mod berserk;
pub use berserk::{BladeEvent, BERSERK_HEAVY_REACH};
mod challenge;
pub mod guntest;
pub use challenge::ChallengeTerrain;
mod exotic_scroll;
use exotic_scroll::PendingExoticScroll;
pub use exotic_scroll::{ExoticScrollKind, ExoticScrollReceipt};
mod parry;
mod red_moon;
pub use parry::ParryEvent;

use crate::aim_stability::AimStability;
use crate::combat::{
    advance_combat_with_pellet_query, CombatError, CombatProfile, PelletContact, PelletQuery,
    ShotImpact,
};
use crate::combat_adrenaline::CombatAdrenaline;
use crate::consumable::{
    drink_effect, Catalog, DrinkEffect, Entry, ExoticDrinkKind, ExoticDrinkReceipt, PendingScroll,
    PotionTimer, Receipt, ScrollReceipt, UseError,
};
use crate::controller::{ControlInput, ControllerError, GridCollision, PlayerController, Vec2};
use crate::drink_fx::DrinkFx;
use crate::enemy::{
    EnemyAttackEvent, EnemyAttackStyle, EnemyBrain, EnemyError, EnemyFrame, EnemyPerception,
    EnemyStatusEffect, Lullaby, NoiseStimulus,
};
use crate::enemy_alert::EnemyAlertNetwork;
use crate::hitscan::{CylinderHitbox, HitscanError};
use crate::identification::{Appearance, Family, IdentificationBook, Identity};
use crate::projectile::{
    DirectedProjectileShot, Projectile, ProjectileError, ProjectileImpact, ProjectileSystem,
};
use crate::ray::{AimRay, Vec3};
use crate::rune_fx::{RuneFx, RunePhase, RuneTint};
use crate::stamina::Stamina;
use crate::status_effects::{StatusEffects, StatusError, StatusKind};
use crate::stress::StressResponse;
use crate::suppression::{SuppressionConfig, SuppressionError, SuppressionState};
use crate::tactical_slot::{Action as TacticalAction, Reservation, TacticalSlot};
use crate::target_damage::{FpsDamageEvent, FpsDamageKind, FpsTargetState, TargetDamageError};
use crate::weapon::{WeaponError, WeaponFrame, WeaponInput, WeaponState};
use dungeon_core::character_damage::{DamageModifiers, DamageResolution};

const RETRIBUTION_BLIND_SECONDS: f32 = 10.0;
const BLIND_SIGHT_DISTANCE_SQUARED: f32 = 2.0;

fn retribution_damage(hero_hp: i32, hero_max_hp: i32, hp: i32, max_hp: i32) -> u16 {
    let missing = 1.0 - hero_hp as f32 / hero_max_hp.max(1) as f32;
    let power = (4.45 * missing).clamp(0.0, 4.0);
    (max_hp as f32 / 10.0 + hp as f32 * power * 0.225).round() as u16
}

fn within_blind_sight(origin: Vec2, target: Vec2, remaining: f32) -> bool {
    let dx = target.x - origin.x;
    let dy = target.y - origin.y;
    remaining <= 0.0 || dx * dx + dy * dy <= BLIND_SIGHT_DISTANCE_SQUARED
}

/// Active campaign debuffs carried by the Rust-owned FPS player.
///
/// Durations use real-time simulation seconds. Degrade is tracked and exposed
/// to the HUD, but does not change the base FPS weapons until campaign upgrade
/// levels are represented in the weapon snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct PlayerStatusEffects {
    remaining_seconds: [f32; 5],
}

impl PlayerStatusEffects {
    fn advance(&mut self, delta_seconds: f32) {
        for remaining in &mut self.remaining_seconds {
            *remaining = (*remaining - delta_seconds).max(0.0);
        }
    }

    fn apply(&mut self, effect: EnemyStatusEffect) {
        let slot = effect.snapshot_slot();
        self.remaining_seconds[slot] = self.remaining_seconds[slot].max(effect.duration_seconds());
    }

    fn is_active(&self, effect: EnemyStatusEffect) -> bool {
        self.remaining_seconds[effect.snapshot_slot()] > 0.0
    }

    fn remaining_seconds(&self, effect: EnemyStatusEffect) -> f32 {
        self.remaining_seconds[effect.snapshot_slot()]
    }

    fn outgoing_damage(&self, base_damage: u16) -> u16 {
        // Weakness reduces the hero's outgoing attack damage by 1/3, matching
        // Char.attack's 0.67 factor and Java Math.round for positive damage.
        let multiplier = if self.is_active(EnemyStatusEffect::Weakness) {
            0.67
        } else {
            1.0
        };
        ((f32::from(base_damage) * multiplier).round() as u16).max(1)
    }

    fn spread_multiplier(&self) -> f32 {
        // Hex lowers the hero's accuracy roll by 20%; wider projectile bloom is
        // the continuous-FPS analogue of that reduced hit probability.
        if self.is_active(EnemyStatusEffect::Hex) {
            1.25
        } else {
            1.0
        }
    }

    fn is_vulnerable(&self) -> bool {
        self.is_active(EnemyStatusEffect::Vulnerable)
    }

    fn movement_multiplier(&self) -> f32 {
        if self.is_active(EnemyStatusEffect::Cripple) {
            0.5
        } else {
            1.0
        }
    }
}

/// Per-enemy world query results for the current simulation step.
///
/// Visibility must already account for static/dynamic world occlusion. The
/// runtime owns the enemy's reaction to the query, not the renderer's
/// visibility heuristics.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FpsEnemySense {
    pub enemy_id: u64,
    pub player_visible: bool,
    /// Exact legacy tile trace for MAGIC_BOLT attacks; visibility remains separate.
    pub magic_bolt_path_clear: bool,
    pub noise: Option<NoiseStimulus>,
}

/// Inputs shared by all simulation systems during one fixed step.
#[derive(Debug, Clone, Copy)]
pub struct FpsStepInput<'a> {
    pub delta_seconds: f32,
    pub controls: ControlInput,
    pub weapon: WeaponInput,
    /// Optional camera-origin-adjusted ray matching the rendered bodycam pose.
    /// None keeps the controller-centred ray for platform-independent callers.
    pub aim_ray_override: Option<AimRay>,
    /// Nearest wall distance along the player's current aim ray.
    pub wall_distance: Option<f32>,
    /// World-space muzzle socket from the shared Rust viewmodel transform.
    /// None keeps a calibrated camera-relative fallback for platform-independent callers.
    pub muzzle_position: Option<crate::ray::Vec3>,
    pub enemy_senses: &'a [FpsEnemySense],
    /// Live campaign-derived Hero defense skill for source-compatible enemy hit rolls.
    pub player_defense_skill: i32,
    /// Multipliers applied to the defender roll by the original Char.hit rules.
    pub player_defense_roll_multiplier: f32,
    /// Optional campaign accuracy modifiers in the stable Rust enemy order.
    /// An empty slice means all enemies use the neutral multiplier.
    pub enemy_attack_roll_multipliers: &'a [f32],
}

/// An enemy and its authoritative health/hitbox state.
#[derive(Clone, Debug, PartialEq)]
pub struct FpsEnemyUnit {
    brain: EnemyBrain,
    health: FpsTargetState,
    hitbox_radius: f32,
    hitbox_half_height: f32,
    hitbox_center_height: f32,
    swept: bool,
    terror_vulnerable: bool,
    campaign_ally: bool,
    siren_charm_remaining: f32,
    icy_chill: f32,
    chill_resistance: f32,
    blindness_remaining: f32,
    amok: crate::amok::Amok,
    last_rival_damage_source: Option<u64>,
    corrosion: crate::corrosive::CorrosiveExposure,
    // Positive is departing flight, negative is the immune target's Terror fallback.
    dread_remaining: f32,
    dread_sight: f32,
    dread_escaped: bool,
}

impl FpsEnemyUnit {
    pub fn new(
        mut brain: EnemyBrain,
        health: FpsTargetState,
        hitbox_radius: f32,
        hitbox_half_height: f32,
        hitbox_center_height: f32,
    ) -> Result<Self, FpsRuntimeError> {
        if brain.id() != health.target_id() {
            return Err(FpsRuntimeError::EnemyHealthIdMismatch {
                enemy_id: brain.id(),
                health_id: health.target_id(),
            });
        }
        if !hitbox_radius.is_finite()
            || hitbox_radius <= 0.0
            || !hitbox_half_height.is_finite()
            || hitbox_half_height <= 0.0
            || !hitbox_center_height.is_finite()
        {
            return Err(FpsRuntimeError::InvalidHitbox {
                target_id: brain.id(),
            });
        }

        if !health.vitals().is_alive() {
            brain.mark_dead();
        }

        Ok(Self {
            brain,
            health,
            hitbox_radius,
            hitbox_half_height,
            hitbox_center_height,
            swept: false,
            terror_vulnerable: true,
            campaign_ally: false,
            siren_charm_remaining: 0.0,
            icy_chill: 0.0,
            chill_resistance: 1.0,
            blindness_remaining: 0.0,
            amok: crate::amok::Amok::default(),
            last_rival_damage_source: None,
            corrosion: Default::default(),
            dread_remaining: 0.0,
            dread_sight: 8.0,
            dread_escaped: false,
        })
    }

    pub const fn id(&self) -> u64 {
        self.brain.id()
    }

    pub fn dread_readout(&self) -> f32 {
        if self.dread_escaped {
            -1024.0
        } else if self.health.vitals().is_alive() {
            self.dread_remaining
        } else {
            0.0
        }
    }

    fn recover_from_dread(&mut self) {
        self.dread_remaining =
            self.dread_remaining.signum() * (self.dread_remaining.abs() - 5.0).max(0.0);
    }

    pub const fn campaign_ally(&self) -> bool {
        self.campaign_ally
    }

    fn is_living_hostile(&self) -> bool {
        !self.campaign_ally && self.health.vitals().is_alive()
    }

    pub const fn last_rival_damage_source(&self) -> Option<u64> {
        self.last_rival_damage_source
    }

    pub const fn brain(&self) -> EnemyBrain {
        self.brain
    }

    pub fn health(&self) -> &FpsTargetState {
        &self.health
    }

    pub fn health_mut(&mut self) -> &mut FpsTargetState {
        &mut self.health
    }

    /// Reconcile this FPS actor with an original campaign Mob after a legacy
    /// trap, plant, or other cell-entry callback has changed its state.
    pub fn sync_campaign_state(
        &mut self,
        position: Vec2,
        hp: i32,
        alive: bool,
    ) -> Result<(), FpsRuntimeError> {
        // A cell-entry callback can change HP while echoing the live position.
        // Resetting the brain on that echo interrupts pursuit and attack timers.
        if alive && hp < self.health.vitals().hp() {
            self.recover_from_dread();
            self.brain.wake_from_lullaby();
        }
        if !alive {
            self.corrosion = Default::default();
            self.dread_remaining = 0.0;
            self.amok = crate::amok::Amok::default();
            self.siren_charm_remaining = 0.0;
            self.brain.mark_dead();
        } else if !self.health.vitals().is_alive()
            || self.brain.mode() == crate::enemy::EnemyMode::Dead
            || self.brain.position() != position
        {
            self.brain
                .sync_campaign_position(position)
                .map_err(FpsRuntimeError::Enemy)?;
        }
        if alive {
            // A reserved slot may have been created with just one placeholder HP.
            // Also allow a legacy callback to heal an actor above its loaded HP.
            if !self.health.vitals().is_alive() {
                self.last_rival_damage_source = None;
                self.dread_remaining = 0.0;
                self.dread_escaped = false;
                self.amok = crate::amok::Amok::default();
                self.health = FpsTargetState::new(
                    self.id(),
                    dungeon_core::character_damage::CharacterVitals::new(hp, hp),
                );
            } else {
                self.health.ensure_campaign_max_health(hp);
            }
        }
        self.health.sync_campaign_health(hp, alive);
        Ok(())
    }

    fn hitbox(&self) -> CylinderHitbox {
        let position = self.brain.position();
        CylinderHitbox {
            target_id: self.id(),
            center: crate::ray::Vec3::new(position.x, position.y, self.hitbox_center_height),
            radius: self.hitbox_radius,
            half_height: self.hitbox_half_height,
        }
    }
}

/// Compact damage feedback for HUD, audio and animation consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FpsDamageFeedback {
    pub event: FpsDamageEvent,
    pub hp_before: i32,
    pub hp_after: i32,
    pub damage_absorbed: i32,
    pub damage_after_shields: i32,
    pub target_died: bool,
}

impl FpsDamageFeedback {
    fn from_resolution(event: FpsDamageEvent, result: DamageResolution) -> Self {
        Self {
            event,
            hp_before: result.hp_before,
            hp_after: result.hp_after,
            damage_absorbed: result.damage_absorbed,
            damage_after_shields: result.damage_after_shields,
            target_died: result.target_died,
        }
    }
}

/// A cosmetic tracer for a shot already resolved by the camera-origin hitscan.
///
/// This record has no collision or damage authority. The renderer may animate
/// it from the weapon muzzle to the fixed hit/world endpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotTracer {
    pub muzzle: Vec3,
    pub end: Vec3,
    pub impact: bool,
}

impl ShotTracer {
    fn from_contact(muzzle: Vec3, contact: PelletContact) -> Result<Self, FpsRuntimeError> {
        let (end, impact) = match contact {
            PelletContact::Target(hit) => (hit.point, true),
            PelletContact::Surface(point) => (point, true),
            PelletContact::Range(point) => (point, false),
        };
        let trace = Self {
            muzzle,
            end,
            impact,
        };
        if !trace.length_squared().is_finite() {
            return Err(FpsRuntimeError::Combat(CombatError::InvalidMuzzlePosition));
        }
        Ok(trace)
    }

    fn length_squared(self) -> f32 {
        let dx = self.end.x - self.muzzle.x;
        let dy = self.end.y - self.muzzle.y;
        let dz = self.end.z - self.muzzle.z;
        dx * dx + dy * dy + dz * dz
    }
}

/// Immutable output from one fixed simulation step.
#[derive(Debug, Clone, PartialEq)]
pub struct FpsRuntimeFrame {
    pub player_position: Vec2,
    pub player_yaw_radians: f32,
    pub player_pitch_radians: f32,
    pub player_hp: i32,
    pub player_alive: bool,
    /// One-shot marker for a scroll cast, not a render callback.
    pub rune_cast_marker: bool,
    /// Discontinuous relocation; campaign cell callbacks skip crossed cells.
    pub player_teleported: bool,
    pub rune_fx: Option<RuneFx>,
    pub aim_ray: AimRay,
    pub weapon: WeaponFrame,
    /// Movement-induced spread multiplier applied to authoritative hitscan.
    pub aim_spread_multiplier: f32,
    /// Damage-driven stress intensity in [0, 1].
    pub stress_intensity: f32,
    /// Incoming hostile-round suppression intensity in [0, 1].
    pub suppression_intensity: f32,
    /// Remaining movement stamina in [0, 1].
    pub stamina_energy: f32,
    /// Short-lived focus response earned by confirmed kills, normalized to [0, 1].
    pub adrenaline_intensity: f32,
    /// Nearest target impact resolved immediately on the firing simulation step.
    pub shot: Option<ShotImpact>,
    /// Presentation-only tracer; does not participate in collision or damage.
    pub tracer: Option<ShotTracer>,
    /// Individual paths for Jack's shot, including misses at max range.
    /// All share the same visual origin and end at their own resolved points.
    pub pellet_traces: Vec<ShotTracer>,
    /// Collision impacts from simulated hostile projectiles.
    pub projectile_impacts: Vec<ProjectileImpact>,
    /// Render snapshot of simulated hostile projectiles only.
    pub projectiles: Vec<Projectile>,
    pub enemies: Vec<FpsEnemyFrame>,
    pub damage: Vec<FpsDamageFeedback>,
}

/// Render-facing state of one enemy after a fixed simulation step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FpsEnemyFrame {
    pub enemy_id: u64,
    pub health: i32,
    pub alive: bool,
    /// Visibility is geometric perception, not billboard animation visibility.
    pub visible: bool,
    pub scanned: bool,
    pub brain: EnemyFrame,
}

/// Errors that reject a frame before partially updating live simulation state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FpsRuntimeError {
    InvalidHitbox { target_id: u64 },
    EnemyHealthIdMismatch { enemy_id: u64, health_id: u64 },
    DuplicateEntityId { entity_id: u64 },
    MissingHitTarget { target_id: u64 },
    MissingAttackSource { enemy_id: u64 },
    UnknownEnemySense { enemy_id: u64 },
    DuplicateEnemySense { enemy_id: u64 },
    CampaignSnapshotMismatch { expected: usize, actual: usize },
    EnemyAttackMultiplierCountMismatch { expected: usize, actual: usize },
    InvalidPlayerStatusEffectDuration,
    Controller(ControllerError),
    Combat(CombatError),
    Projectile(ProjectileError),
    Enemy(EnemyError),
    Damage(TargetDamageError),
    Suppression(SuppressionError),
}

/// Session-local scratch storage shared across fixed ticks.
/// No state in these buffers is authoritative, even after a rejected step.
#[derive(Default)]
pub struct FpsStepBuffers {
    staged_enemies: Vec<FpsEnemyUnit>,
    staged_projectiles: Vec<Projectile>,
    hitboxes: Vec<CylinderHitbox>,
    pellet_contacts: Vec<PelletContact>,
    pellet_traces: Vec<ShotTracer>,
    enemy_attacks: Vec<EnemyAttackEvent>,
    amok_candidates: Vec<crate::amok::Candidate>,
    enemy_frames: Vec<FpsEnemyFrame>,
    // Presentation storage stays separate from the staged simulation.
    projectile_frames: Vec<Projectile>,
    damage: Vec<FpsDamageFeedback>,
}

impl FpsStepBuffers {
    /// Return a superseded presentation snapshot after publishing its successor.
    pub fn recycle(&mut self, frame: FpsRuntimeFrame) {
        self.enemy_frames = frame.enemies;
        self.projectile_frames = frame.projectiles;
        self.damage = frame.damage;
        self.pellet_traces = frame.pellet_traces;
    }
}

fn apply_pharmacophobia(
    effects: &mut StatusEffects,
    player_id: u64,
    hero_level: u16,
) -> Result<(), UseError> {
    let seconds = f32::from(4 + hero_level.clamp(1, 30) / 2);
    let total = dungeon_core::poison::total_incoming_damage(seconds);
    let potency = ((total as f32 / seconds).ceil() as u16).max(1);
    effects
        .apply(StatusKind::Poison, seconds, potency, player_id)
        .map_err(|_| UseError::EffectRejected)
}

/// Authoritative platform-independent FPS simulation state.
///
/// A step is transactional: systems advance on a staged clone and are committed
/// only if movement, weapon, hitscan, AI and target-damage processing all
/// succeed. A bad world snapshot therefore cannot consume a round or partially
/// advance another actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingDrink {
    reservation: Reservation,
    no_healing: bool,
    hero_level: u16,
    exotic: Option<ExoticDrinkKind>,
}

/// Wand charge credits, deliberately separate from the firearm inventory.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ChargePulseClock {
    until_pulse: f64,
    pulses_left: u8,
    earned: u8,
}

impl ChargePulseClock {
    fn refresh(&mut self) {
        if self.pulses_left == 0 {
            self.until_pulse = 1.0;
        }
        self.pulses_left = 30;
    }

    fn advance(&mut self, delta: f32) {
        if self.pulses_left == 0 || !delta.is_finite() || delta <= 0.0 {
            return;
        }
        self.until_pulse -= f64::from(delta);
        while self.until_pulse <= 1e-7 && self.pulses_left > 0 {
            self.pulses_left -= 1;
            self.earned = self.earned.saturating_add(1);
            self.until_pulse += 1.0;
        }
    }

    fn snapshot(self) -> [u64; 2] {
        let until_pulse = if self.pulses_left == 0 {
            0.0
        } else {
            self.until_pulse.clamp(0.0, 1.0)
        };
        [
            until_pulse.to_bits(),
            u64::from(self.pulses_left) | (u64::from(self.earned) << 8),
        ]
    }

    fn restore(words: &[u64]) -> Option<Self> {
        let [time, counters] = <[u64; 2]>::try_from(words).ok()?;
        let until_pulse = f64::from_bits(time);
        let pulses_left = (counters & 255) as u8;
        let earned = u8::try_from(counters >> 8).ok()?;
        if pulses_left > 30
            || !until_pulse.is_finite()
            || !(0.0..=1.0).contains(&until_pulse)
            || (pulses_left == 0 && until_pulse != 0.0)
        {
            return None;
        }
        Some(Self {
            until_pulse,
            pulses_left,
            earned,
        })
    }

    fn poll(&mut self) -> i32 {
        if self.earned != 0 {
            i32::from(std::mem::take(&mut self.earned))
        } else if self.pulses_left != 0 {
            0
        } else {
            -1
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaterskinUse {
    Idle,
    Waiting,
    Contact,
}

/// The bridge activates exactly one specialty while its matching slot is
/// equipped. No cooldown, extra save field or second source of ammo state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldTraining {
    None,
    Breach,
    LastRound,
    QuietStep,
    Marksman,
    Riposte,
    LastStand,
    ControlledFire,
}

impl FieldTraining {
    // Resolve once per confirmed target, after pellet grouping. A weapon
    // specialty must never turn a body shot into a head stagger.
    fn damage(self, amount: u16, head: bool, empty: bool, settled: bool, wounded: bool) -> u16 {
        let percent = match self {
            Self::LastRound if empty => 125,
            Self::Marksman if head => 125,
            Self::LastStand if wounded => 115,
            Self::ControlledFire if settled => 115,
            _ => return amount,
        };
        ((u32::from(amount) * percent + 50) / 100).min(u32::from(u16::MAX)) as u16
    }
}

#[derive(Debug, PartialEq)]
pub struct FpsRuntime {
    player_corrosion: crate::corrosive::CorrosiveExposure,
    player: PlayerController,
    player_health: FpsTargetState,
    weapon: WeaponState,
    combat_profile: CombatProfile,
    enemy_projectiles: ProjectileSystem,
    enemies: Vec<FpsEnemyUnit>,
    player_status_effects: PlayerStatusEffects,
    tactical_slot: TacticalSlot,
    consumable_catalog: Option<Catalog>,
    pending_scroll: Option<PendingScroll>,
    pending_exotic_scroll: Option<PendingExoticScroll>,
    exotic_scroll_receipt: Option<ExoticScrollReceipt>,
    challenge: challenge::Arena,
    challenge_receipt_used: bool,
    pending_drink: Option<PendingDrink>,
    drink_fx: Option<DrinkFx>,
    waterskin: WaterskinUse,
    scroll_receipt: Option<ScrollReceipt>,
    exotic_drink_receipt: Option<ExoticDrinkReceipt>,
    exotic_stamina_remaining: f64,
    aquatic_budget: i32,
    aquatic_fraction: f64,
    aim_stability: AimStability,
    stress: StressResponse,
    suppression: SuppressionState,
    stamina: Stamina,
    enemy_alert_network: EnemyAlertNetwork,
    adrenaline: CombatAdrenaline,
    parry: parry::Parry,
    katana: bool,
    training: FieldTraining,
    /// Operator steel profile in the shared sword slot. Zero is Dzek's original.
    pub personal_blade: u8,
    pub gun_test: Option<guntest::Drill>,
    pub field_tree: crate::field_tree::FieldTree,
    berserk: Option<berserk::Berserk>,
    red_moon: Option<crate::red_moon_boss::RedMoonBoss>,
    tavern_impairment: u8,
    rune_fx: Option<RuneFx>,
    lullaby: Lullaby,
    scanner_remaining: f64,
    mirrors: [Option<crate::mirror::Image>; crate::mirror::SLOTS],
    prism: crate::prism::Guard,
    player_blindness_remaining: f32,
    cleansing_remaining: f64,
    magical_sight_remaining: f64,
    anti_magic_remaining: f64,
    icy_touch_remaining: f64,
    barkskin: crate::barkskin::Barkskin,
    barkskin_roll_state: u64,
    arcane_armor: crate::arcane_armor::ArcaneArmor,
    barrier_tick: f32,
    barrier_loss: f32,
    potion_timers: [f64; PotionTimer::COUNT],
    wand_recharge: ChargePulseClock,
    artifact_recharge: ChargePulseClock,
}

impl Clone for FpsRuntime {
    fn clone(&self) -> Self {
        self.stage(&mut FpsStepBuffers::default())
    }
}

impl FpsRuntime {
    pub fn set_training(&mut self, training: FieldTraining) {
        self.training = training;
    }
    pub fn training(&self) -> FieldTraining {
        self.training
    }

    fn stage(&self, buffers: &mut FpsStepBuffers) -> Self {
        let mut enemies = std::mem::take(&mut buffers.staged_enemies);
        enemies.clone_from(&self.enemies);
        Self {
            player: self.player,
            player_health: self.player_health.clone(),
            player_corrosion: self.player_corrosion,
            weapon: self.weapon,
            combat_profile: self.combat_profile,
            enemy_projectiles: self
                .enemy_projectiles
                .stage(std::mem::take(&mut buffers.staged_projectiles)),
            enemies,
            player_status_effects: self.player_status_effects,
            tactical_slot: self.tactical_slot,
            consumable_catalog: self.consumable_catalog,
            pending_scroll: self.pending_scroll,
            pending_exotic_scroll: self.pending_exotic_scroll,
            exotic_scroll_receipt: self.exotic_scroll_receipt,
            challenge: self.challenge.clone(),
            challenge_receipt_used: self.challenge_receipt_used,
            pending_drink: self.pending_drink,
            drink_fx: self.drink_fx,
            waterskin: self.waterskin,
            scroll_receipt: self.scroll_receipt,
            exotic_drink_receipt: self.exotic_drink_receipt,
            exotic_stamina_remaining: self.exotic_stamina_remaining,
            aquatic_budget: self.aquatic_budget,
            aquatic_fraction: self.aquatic_fraction,
            aim_stability: self.aim_stability,
            stress: self.stress,
            suppression: self.suppression,
            stamina: self.stamina,
            enemy_alert_network: self.enemy_alert_network,
            adrenaline: self.adrenaline,
            parry: self.parry,
            katana: self.katana,
            training: self.training,
            gun_test: self.gun_test,
            field_tree: self.field_tree,
            personal_blade: self.personal_blade,
            berserk: self.berserk,
            red_moon: self.red_moon,
            tavern_impairment: self.tavern_impairment,
            rune_fx: self.rune_fx,
            lullaby: self.lullaby,
            scanner_remaining: self.scanner_remaining,
            mirrors: self.mirrors,
            prism: self.prism,
            player_blindness_remaining: self.player_blindness_remaining,
            cleansing_remaining: self.cleansing_remaining,
            magical_sight_remaining: self.magical_sight_remaining,
            anti_magic_remaining: self.anti_magic_remaining,
            icy_touch_remaining: self.icy_touch_remaining,
            barkskin: self.barkskin,
            barkskin_roll_state: self.barkskin_roll_state,
            arcane_armor: self.arcane_armor,
            barrier_tick: self.barrier_tick,
            barrier_loss: self.barrier_loss,
            potion_timers: self.potion_timers,
            wand_recharge: self.wand_recharge,
            artifact_recharge: self.artifact_recharge,
        }
    }

    pub fn new(
        player: PlayerController,
        player_health: FpsTargetState,
        weapon: WeaponState,
        combat_profile: CombatProfile,
        enemies: Vec<FpsEnemyUnit>,
    ) -> Result<Self, FpsRuntimeError> {
        combat_profile.validate().map_err(FpsRuntimeError::Combat)?;

        let player_id = player_health.target_id();
        for (index, enemy) in enemies.iter().enumerate() {
            if enemy.id() == player_id
                || enemies[..index]
                    .iter()
                    .any(|previous| previous.id() == enemy.id())
            {
                return Err(FpsRuntimeError::DuplicateEntityId {
                    entity_id: enemy.id(),
                });
            }
        }

        Ok(Self {
            player,
            player_health,
            player_corrosion: Default::default(),
            weapon,
            combat_profile,
            enemy_projectiles: ProjectileSystem::with_first_id(1 << 63),
            enemies,
            player_status_effects: PlayerStatusEffects::default(),
            tactical_slot: TacticalSlot::default(),
            consumable_catalog: None,
            pending_scroll: None,
            pending_exotic_scroll: None,
            exotic_scroll_receipt: None,
            challenge: Default::default(),
            challenge_receipt_used: false,
            pending_drink: None,
            drink_fx: None,
            waterskin: WaterskinUse::Idle,
            scroll_receipt: None,
            exotic_drink_receipt: None,
            exotic_stamina_remaining: 0.0,
            aquatic_budget: 0,
            aquatic_fraction: 0.0,
            aim_stability: AimStability::default(),
            stress: StressResponse::default(),
            suppression: SuppressionState::new(SuppressionConfig::default())
                .expect("static suppression config is valid"),
            stamina: Stamina::default(),
            enemy_alert_network: EnemyAlertNetwork::default(),
            adrenaline: CombatAdrenaline::default(),
            parry: parry::Parry::default(),
            katana: false,
            training: FieldTraining::None,
            gun_test: None,
            field_tree: Default::default(),
            personal_blade: 0,
            berserk: None,
            red_moon: None,
            tavern_impairment: 0,
            rune_fx: None,
            lullaby: Lullaby::default(),
            scanner_remaining: 0.0,
            mirrors: [None; crate::mirror::SLOTS],
            prism: crate::prism::Guard::default(),
            player_blindness_remaining: 0.0,
            cleansing_remaining: 0.0,
            magical_sight_remaining: 0.0,
            anti_magic_remaining: 0.0,
            icy_touch_remaining: 0.0,
            barkskin: crate::barkskin::Barkskin::default(),
            barkskin_roll_state: (u64::from(player.position().x.to_bits()) << 32)
                | u64::from(player.position().y.to_bits()),
            arcane_armor: crate::arcane_armor::ArcaneArmor::default(),
            barrier_tick: 0.0,
            barrier_loss: 0.0,
            potion_timers: [0.0; PotionTimer::COUNT],
            wand_recharge: ChargePulseClock::default(),
            artifact_recharge: ChargePulseClock::default(),
        })
    }

    /// Start a cosmetic scroll sequence. Inventory ownership is a separate
    /// transaction; this method alone does not consume an item or apply magic.
    pub fn start_rune_fx(&mut self, seed: u64, tint: RuneTint) -> bool {
        if !self.player_health.vitals().is_alive() || self.hands_busy() || self.red_moon_cinematic()
        {
            return false;
        }
        self.rune_fx = Some(RuneFx::new(seed, tint));
        true
    }

    /// Cosmetic development preview; does not reserve, reveal or spend items.
    pub fn preview_rune_fx(&mut self, seed: u64, label: u8, tint: RuneTint) -> bool {
        if label >= 24 || !self.start_rune_fx(seed, tint) {
            return false;
        }
        self.rune_fx = self.rune_fx.map(|fx| fx.with_appearance(label));
        true
    }

    pub const fn rune_fx(&self) -> Option<RuneFx> {
        self.rune_fx
    }

    /// The viewmodel's hands are occupied until the fixed-step animation ends.
    /// A committed inventory receipt alone does not keep the hands occupied.
    pub const fn hands_busy(&self) -> bool {
        self.rune_fx.is_some()
            || self.drink_fx.is_some()
            || self.incapacitated()
            || matches!(&self.gun_test, Some(drill) if drill.patient.treating())
    }

    pub fn scanner_remaining(&self) -> f32 {
        (self.scanner_remaining as f32).max(self.potion_remaining(PotionTimer::MindVision))
    }

    /// Keep the renderer's pre-shot query on the same potion-transformed
    /// controller path as the real movement step.
    pub fn preview_potion_aim_ray(
        &self,
        delta: f32,
        mut controls: ControlInput,
        collision: GridCollision<'_>,
    ) -> Result<AimRay, ControllerError> {
        let mut player = self.player;
        self.lab_controls(&mut controls, delta);
        self.apply_confusion(&mut controls, delta);
        player.update_with_levitation(
            delta,
            controls,
            collision,
            self.player_health.status_effects().movement_multiplier()
                * self.exotic_movement_multiplier(delta),
            self.potion_remaining(PotionTimer::Levitation) > delta,
        )?;
        player.aim_ray()
    }

    fn lab_controls(&self, controls: &mut ControlInput, delta: f32) {
        if let Some(drill) = &self.gun_test {
            let p = &drill.patient;
            controls.sprint &= p.can_run();
            controls.jump_pressed &= p.can_run();
            controls.move_forward *= p.movement();
            controls.move_right *= p.movement();
            let t = drill.time;
            controls.look_delta_x +=
                p.tremor() * 0.58 * ((t * 9.3).sin() - ((t - delta) * 9.3).sin());
            controls.look_delta_y +=
                p.tremor() * 0.47 * ((t * 13.7).sin() - ((t - delta) * 13.7).sin());
        }
    }

    fn apply_confusion(&self, controls: &mut ControlInput, time_offset: f32) {
        if self.potion_remaining(PotionTimer::Confusion) > time_offset {
            let forward = controls.move_forward;
            controls.move_forward = -controls.move_right;
            controls.move_right = forward;
        }
    }

    pub fn potion_remaining(&self, timer: PotionTimer) -> f32 {
        self.potion_timers[timer as usize] as f32
    }

    pub const MAGICAL_SIGHT_RADIUS: usize = 12;
    const MAGICAL_SIGHT_DURATION: f64 = 50.0;

    pub fn arcane_armor(&self) -> (u8, f32) {
        (self.arcane_armor.level, self.arcane_armor.remaining())
    }

    // Apply campaign-level scaling only after Java validates the actual stack.
    pub fn confirm_arcane_armor(&mut self, token: u64, level: u8) -> bool {
        if !(1..=30).contains(&level)
            || !self.player_health.vitals().is_alive()
            || !self
                .exotic_drink_receipt()
                .is_some_and(|r| r.token == token && r.kind == ExoticDrinkKind::ArcaneArmor)
        {
            return false;
        }
        self.arcane_armor.refresh(level);
        self.acknowledge_scroll_receipt(token)
    }

    pub fn barrier(&self) -> i32 {
        self.player_health.barrier()
    }

    pub fn barrier_loss(&self) -> f32 {
        if self.barrier() > 0 {
            self.barrier_loss
        } else {
            0.0
        }
    }

    pub fn reconcile_barrier(&mut self, points: i32, partial_loss: f32) -> bool {
        if points < 0 || !(0.0..1.0).contains(&partial_loss) {
            return false;
        }
        if self.barrier() == 0 || points == 0 {
            self.barrier_tick = 0.0;
        }
        self.player_health.set_barrier(points);
        self.barrier_loss = if points > 0 { partial_loss } else { 0.0 };
        true
    }

    const ICY_TOUCH_DURATION: f64 = 50.0;

    pub fn icy_touch_remaining(&self) -> f32 {
        self.icy_touch_remaining as f32
    }

    pub fn set_chill_resistances(&mut self, resistances: &[f32]) -> bool {
        if resistances.len() != self.enemies.len()
            || resistances.iter().any(|v| !(0.0..=1.0).contains(v))
        {
            return false;
        }
        for (enemy, &resist) in self.enemies.iter_mut().zip(resistances) {
            enemy.chill_resistance = resist;
        }
        true
    }

    pub fn confirm_icy_touch(&mut self, token: u64, resistances: &[f32]) -> bool {
        if !self.player_health.vitals().is_alive()
            || !self
                .exotic_drink_receipt()
                .is_some_and(|r| r.token == token && r.kind == ExoticDrinkKind::IcyTouch)
            || !self.set_chill_resistances(resistances)
        {
            return false;
        }
        self.icy_touch_remaining = Self::ICY_TOUCH_DURATION;
        self.player_health
            .status_effects_mut()
            .clear(StatusKind::Slow);
        self.acknowledge_scroll_receipt(token)
    }

    fn apply_icy_touch_to_hits(&mut self, hits: &[FpsDamageFeedback]) {
        if self.icy_touch_remaining <= 0.0 {
            return;
        }
        let source = self.player_id();
        for hit in hits {
            let event = hit.event;
            if event.source_id == source
                && matches!(
                    event.kind,
                    FpsDamageKind::PlayerMelee | FpsDamageKind::PlayerCounter
                )
            {
                if let Some(enemy) = self.enemies.iter_mut().find(|e| {
                    e.id() == event.target_id && e.is_living_hostile() && e.chill_resistance > 0.0
                }) {
                    enemy.icy_chill = enemy.icy_chill.max(3.0 * enemy.chill_resistance);
                    enemy.health.status_effects_mut().clear(StatusKind::Burning);
                }
            }
        }
    }

    pub fn confirm_shielding(&mut self, token: u64, no_healing: bool, level: u16) -> bool {
        if !(1..=30).contains(&level)
            || !self.player_health.vitals().is_alive()
            || !self
                .exotic_drink_receipt()
                .is_some_and(|r| r.token == token && r.kind == ExoticDrinkKind::Shielding)
        {
            return false;
        }
        if no_healing {
            if self.cleansing_remaining <= 0.0 {
                let player_id = self.player_id();
                if apply_pharmacophobia(self.player_health.status_effects_mut(), player_id, level)
                    .is_err()
                {
                    return false;
                }
            }
        } else {
            let points = (0.6 * self.player_health.vitals().max_hp() as f32 + 10.0) as i32;
            if points >= self.barrier() {
                self.reconcile_barrier(points, 0.0);
            }
        }
        self.acknowledge_scroll_receipt(token)
    }

    fn advance_barrier(&mut self, delta: f32) {
        if self.barrier() <= 0 {
            self.reconcile_barrier(0, 0.0);
            return;
        }
        self.barrier_tick += delta;
        while self.barrier_tick >= 1.0 {
            self.barrier_tick -= 1.0;
            self.barrier_loss += (self.barrier() as f32 / 20.0).min(1.0);
            if self.barrier_loss >= 1.0 {
                self.reconcile_barrier(self.barrier() - 1, 0.0);
                if self.barrier() == 0 {
                    break;
                }
            }
        }
    }

    // The original campaign tracker stays authoritative across levels and modes.
    pub fn claim_divine_inspiration(&mut self, token: u64, tier: u8, boosted: u8) -> bool {
        (1..=4).contains(&tier)
            && boosted < 16
            && (boosted & (1 << (tier - 1))) == 0
            && self.player_health.vitals().is_alive()
            && self.exotic_drink_receipt().is_some_and(|receipt| {
                receipt.token == token && receipt.kind == ExoticDrinkKind::DivineInspiration
            })
            && self.acknowledge_scroll_receipt(token)
    }

    const ANTI_MAGIC_DURATION: f64 = 20.0;

    pub fn anti_magic_remaining(&self) -> f32 {
        self.anti_magic_remaining as f32
    }

    fn anti_magic_resists_status(effect: EnemyStatusEffect) -> bool {
        matches!(
            effect,
            EnemyStatusEffect::Weakness
                | EnemyStatusEffect::Vulnerable
                | EnemyStatusEffect::Hex
                | EnemyStatusEffect::Degrade
        )
    }

    fn clear_magic_afflictions(&mut self) {
        for effect in [
            EnemyStatusEffect::Weakness,
            EnemyStatusEffect::Vulnerable,
            EnemyStatusEffect::Hex,
            EnemyStatusEffect::Degrade,
        ] {
            self.player_status_effects.remaining_seconds[effect.snapshot_slot()] = 0.0;
        }
        self.lullaby.wake();
    }

    fn start_anti_magic(&mut self) {
        self.anti_magic_remaining = Self::ANTI_MAGIC_DURATION;
        self.clear_magic_afflictions();
    }

    pub fn magical_sight_remaining(&self) -> f32 {
        self.magical_sight_remaining as f32
    }

    fn within_magical_sight(viewer: Vec2, contact: Vec2) -> bool {
        let dx = (contact.x.floor() as i32).abs_diff(viewer.x.floor() as i32) as usize;
        let dy = (contact.y.floor() as i32).abs_diff(viewer.y.floor() as i32) as usize;
        dy <= Self::MAGICAL_SIGHT_RADIUS
            && dx
                <= dungeon_core::visibility::discoverable_horizontal_radius(
                    Self::MAGICAL_SIGHT_RADIUS,
                    dy,
                )
    }

    pub fn cleansing_remaining(&self) -> f32 {
        self.cleansing_remaining as f32
    }

    fn cleanse_player(&mut self) {
        self.player_corrosion = Default::default();
        for kind in [StatusKind::Burning, StatusKind::Poison, StatusKind::Slow] {
            self.player_health.status_effects_mut().clear(kind);
        }
        self.player_status_effects = PlayerStatusEffects::default();
        self.player_blindness_remaining = 0.0;
        self.lullaby.wake();
        self.potion_timers[PotionTimer::Paralysis as usize] = 0.0;
        self.potion_timers[PotionTimer::Confusion as usize] = 0.0;
        self.cleansing_remaining = 5.0;
    }

    pub fn apply_potion_timer(&mut self, timer: PotionTimer, seconds: f32) {
        if self.cleansing_remaining > 0.0
            && matches!(timer, PotionTimer::Paralysis | PotionTimer::Confusion)
        {
            return;
        }
        if seconds.is_finite() && seconds > 0.0 && self.player_health.vitals().is_alive() {
            let remaining = &mut self.potion_timers[timer as usize];
            *remaining = remaining.max(f64::from(seconds.min(600.0)));
        }
    }

    pub const fn incapacitated(&self) -> bool {
        self.lullaby.asleep() || self.potion_timers[PotionTimer::Paralysis as usize] > 0.0
    }

    pub fn lullaby_timers(&self) -> [f32; 2] {
        [self.lullaby.drowsy_seconds(), self.lullaby.sleep_seconds()]
    }

    pub const MAX_TAVERN_IMPAIRMENT: u8 = 4;

    /// Bounded combined strength from the campaign-owned tavern drink stack.
    pub fn set_tavern_impairment(&mut self, strength: u8) {
        self.tavern_impairment = strength.min(Self::MAX_TAVERN_IMPAIRMENT);
    }

    pub fn tavern_spread_multiplier(&self) -> f32 {
        match self.tavern_impairment {
            1 => 1.10,
            2 => 1.25,
            3 => 1.40,
            4 => 1.55,
            _ => 1.0,
        }
    }

    pub const fn player_id(&self) -> u64 {
        self.player_health.target_id()
    }

    pub const fn player_controller(&self) -> PlayerController {
        self.player
    }

    /// Stop horizontal drift when a separate moving support takes control.
    pub fn hold_ground_anchor(&mut self) -> Result<(), FpsRuntimeError> {
        self.player
            .sync_campaign_position(self.player.position())
            .map_err(FpsRuntimeError::Controller)
    }

    pub fn sync_player_floor_height(&mut self, height: f32) -> Result<(), FpsRuntimeError> {
        self.player
            .sync_floor_height(height)
            .map_err(FpsRuntimeError::Controller)
    }

    /// Retype a returned campaign slot on a summon or scripted phase change.
    /// An ordinary snapshot with the same config must not reset its motion.
    pub fn reconfigure_campaign_enemy(
        &mut self,
        index: usize,
        position: Vec2,
        config: crate::enemy::EnemyConfig,
    ) -> Result<(), FpsRuntimeError> {
        let enemy = &mut self.enemies[index];
        if enemy.brain.config() != config {
            if self.berserk.and_then(|blade| blade.target()) == Some(enemy.id()) {
                self.berserk = Some(Default::default());
            }
            if self.parry.target() == Some(enemy.id()) {
                self.parry = parry::Parry::default();
            }
            enemy.brain =
                EnemyBrain::new(enemy.id(), position, config).map_err(FpsRuntimeError::Enemy)?;
        }
        Ok(())
    }

    /// The campaign adapter marks boss and mechanical proxies immune.
    /// Consume only the verified, dedicated exotic receipt. Class and immunity
    /// checks belong to the actual campaign roster, not a visual ID.
    pub fn confirm_dread(
        &mut self,
        token: u64,
        radius: f32,
        policy: &[f32],
        senses: &[FpsEnemySense],
    ) -> bool {
        if !self.player_health.vitals().is_alive()
            || !(1.0..=32.0).contains(&radius)
            || policy.len() != self.enemies.len()
            || policy
                .iter()
                .any(|&rule| rule != 1.0 && !(-20.0..=0.0).contains(&rule))
            || !self
                .exotic_scroll_receipt()
                .is_some_and(|r| r.token == token && r.kind == ExoticScrollKind::Dread)
        {
            return false;
        }
        let owner = self.player.position();
        let mindsight = self.potion_timers[PotionTimer::MindVision as usize] > 0.0;
        let radius = if self.magical_sight_remaining > 0.0 {
            radius.max(12.0)
        } else {
            radius
        };
        for (index, (enemy, &policy)) in self.enemies.iter_mut().zip(policy).enumerate() {
            let pos = enemy.brain.position();
            let distance = (pos.x.floor() - owner.x.floor())
                .abs()
                .max((pos.y.floor() - owner.y.floor()).abs());
            if !enemy.health.vitals().is_alive()
                || !mindsight
                    && !(sense_for_enemy(senses, index, enemy.id()).player_visible
                        && distance <= radius)
            {
                continue;
            }
            if policy == 1.0 && enemy.dread_remaining <= 0.0 {
                enemy.dread_remaining = 20.0;
                enemy.dread_sight = radius;
                enemy.brain.wake_from_lullaby();
            } else if policy < 0.0 && enemy.dread_remaining <= 0.0 {
                enemy.dread_remaining = (enemy.dread_remaining + policy).max(-120.0);
                enemy.brain.wake_from_lullaby();
            }
        }
        self.acknowledge_scroll_receipt(token)
    }

    pub fn restore_dread(&mut self, radius: f32, remaining: &[f32]) -> bool {
        if !(1.0..=32.0).contains(&radius)
            || remaining.len() != self.enemies.len()
            || remaining
                .iter()
                .any(|&value| !(-120.0..=20.0).contains(&value))
        {
            return false;
        }
        for (enemy, &time) in self.enemies.iter_mut().zip(remaining) {
            if time != 0.0 && enemy.health.vitals().is_alive() {
                enemy.dread_remaining = time;
                enemy.dread_sight = radius;
            }
        }
        true
    }

    /// Synchronize an authoritative campaign faction without replacing the
    /// actor ID, health, renderer slot, or original combat capabilities.
    pub fn set_campaign_enemy_ally(&mut self, index: usize, allied: bool) -> bool {
        let Some(enemy) = self.enemies.get_mut(index) else {
            return false;
        };
        if allied && !enemy.health.vitals().is_alive() {
            return false;
        }
        if enemy.campaign_ally != allied {
            let id = enemy.id();
            if self.berserk.and_then(|blade| blade.target()) == Some(id) {
                self.berserk = Some(Default::default());
            }
            if self.parry.target() == Some(id) {
                self.parry = parry::Parry::default();
            }
            enemy.campaign_ally = allied;
            if allied {
                enemy.dread_remaining = 0.0;
            }
            enemy.siren_charm_remaining = 0.0;
            enemy.amok = crate::amok::Amok::default();
            enemy.last_rival_damage_source = None;
            enemy.brain.cancel_target_for_faction_change();
        }
        true
    }

    /// The campaign validates its original Mob reference and immunity flags
    /// before handing off the typed receipt. Apply once, only to the pinned slot.
    pub fn commit_sirens_song(
        &mut self,
        token: u64,
        selected: usize,
        effect_flags: &[i32],
        visible: &[bool],
    ) -> bool {
        let valid_receipt = self.exotic_scroll_receipt.is_some_and(|receipt| {
            receipt.token == token && receipt.kind == ExoticScrollKind::SirensSong
        });
        if !valid_receipt
            || !self.player_health.vitals().is_alive()
            || effect_flags.len() != self.enemies.len()
            || visible.len() != self.enemies.len()
            || selected >= self.enemies.len()
            || !visible[selected]
            || !self.enemies[selected].is_living_hostile()
            || effect_flags.iter().any(|&flags| !(0..=3).contains(&flags))
        {
            return false;
        }
        // Bit 0: permitted to become ally. Bit 1: susceptible to charm.
        if effect_flags[selected] & 1 != 0 && !self.set_campaign_enemy_ally(selected, true) {
            return false;
        }
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            if enemy.is_living_hostile() && visible[index] && effect_flags[index] & 2 != 0 {
                enemy.siren_charm_remaining = enemy.siren_charm_remaining.max(10.0);
                enemy.brain.cancel_target_for_faction_change();
            }
        }
        self.player_health
            .status_effects_mut()
            .clear(StatusKind::Invisibility);
        self.exotic_scroll_receipt = None;
        true
    }

    pub fn siren_aim_target(
        &self,
        ray: AimRay,
        wall_distance: Option<f32>,
        collision: GridCollision<'_>,
    ) -> Option<usize> {
        use crate::hitscan::resolve_hitscan;
        let mut best = None;
        let mut nearest = 12.0;
        for (index, enemy) in self.enemies.iter().enumerate() {
            if !enemy.is_living_hostile() {
                continue;
            }
            let mut hitbox = enemy.hitbox();
            hitbox.center.z += collision
                .floor_height_at(enemy.brain.position())
                .unwrap_or(0.0);
            if let Ok(Some(hit)) =
                resolve_hitscan(ray, std::slice::from_ref(&hitbox), nearest, wall_distance)
            {
                nearest = hit.distance;
                best = Some(index);
            }
        }
        best
    }

    pub fn set_enemy_terror_vulnerable(&mut self, index: usize, vulnerable: bool) {
        if let Some(enemy) = self.enemies.get_mut(index) {
            enemy.terror_vulnerable = vulnerable;
        }
    }

    /// An optional authoritative HT packet accompanies campaign roster updates.
    /// Never replace the whole target: shields and ongoing effects must survive.
    pub fn sync_campaign_enemy_max_hp(&mut self, maximums: &[i32]) -> bool {
        if maximums.len() != self.enemies.len()
            || self
                .enemies
                .iter()
                .zip(maximums)
                .any(|(enemy, &ht)| ht <= 0 || ht < enemy.health.vitals().hp())
        {
            return false;
        }
        for (enemy, &max_hp) in self.enemies.iter_mut().zip(maximums) {
            enemy.health.set_campaign_max_hp(max_hp);
        }
        true
    }

    /// Reconcile campaign-owned actor effects and world position into the
    /// running FPS session. The adapter validates and supplies stable enemy order.
    pub fn sync_campaign_snapshot(
        &mut self,
        player_position: Vec2,
        player_hp: i32,
        player_alive: bool,
        enemies: &[(Vec2, i32, bool)],
    ) -> Result<(), FpsRuntimeError> {
        if enemies.len() != self.enemies.len() {
            return Err(FpsRuntimeError::CampaignSnapshotMismatch {
                expected: self.enemies.len(),
                actual: enemies.len(),
            });
        }
        // Most cell-entry callbacks echo the exact authoritative Rust position.
        // Reapplying that position resets controller velocity and forces a new
        // acceleration ramp at every tile boundary. Only relocate on a real
        // position correction (or death, which must still stop motion).
        if player_position != self.player.position() || !player_alive {
            self.player
                .sync_campaign_position(player_position)
                .map_err(FpsRuntimeError::Controller)?;
            self.parry = parry::Parry::default();
            self.berserk = self.berserk.map(|_| Default::default());
        }
        if player_hp < self.player_health.vitals().hp() {
            self.lullaby.wake();
            self.parry.break_streak();
        }
        self.player_health
            .sync_campaign_health(player_hp, player_alive);
        if !self.player_health.vitals().is_alive() {
            self.lullaby.wake();
            self.scanner_remaining = 0.0;
            self.mirrors.fill(None);
            self.prism = crate::prism::Guard::default();
            self.player_blindness_remaining = 0.0;
            self.cleansing_remaining = 0.0;
            self.player_corrosion = Default::default();
            self.magical_sight_remaining = 0.0;
            self.anti_magic_remaining = 0.0;
            self.icy_touch_remaining = 0.0;
            self.barkskin = crate::barkskin::Barkskin::default();
            self.arcane_armor = Default::default();
            self.challenge = Default::default();
            self.reconcile_barrier(0, 0.0);
            self.potion_timers.fill(0.0);
            self.exotic_stamina_remaining = 0.0;
            self.aquatic_budget = 0;
            self.aquatic_fraction = 0.0;
            self.wand_recharge = ChargePulseClock::default();
            self.artifact_recharge = ChargePulseClock::default();
            self.cancel_uncommitted_cast();
        }
        for (enemy, (position, hp, alive)) in self.enemies.iter_mut().zip(enemies.iter().copied()) {
            if !alive || position != enemy.brain.position() {
                if self.parry.target() == Some(enemy.id()) {
                    self.parry = parry::Parry::default();
                }
                if self.berserk.and_then(|blade| blade.target()) == Some(enemy.id()) {
                    self.berserk = Some(Default::default());
                }
            }
            enemy.sync_campaign_state(position, hp, alive)?;
        }
        Ok(())
    }

    /// Apply a successful shot's kick to the authoritative view and hitscan direction.
    pub fn apply_camera_recoil(
        &mut self,
        pitch_radians: f32,
        yaw_radians: f32,
    ) -> Result<(), FpsRuntimeError> {
        self.player
            .apply_recoil_impulse(pitch_radians, yaw_radians)
            .map_err(FpsRuntimeError::Controller)
    }

    pub const fn player_health(&self) -> &FpsTargetState {
        &self.player_health
    }

    /// Apply a new real-time effect to a living actor. Unknown/dead targets
    /// return false without consuming an item in a future tactical transaction.
    pub fn apply_status_effect(
        &mut self,
        target_id: u64,
        kind: StatusKind,
        duration_seconds: f32,
        potency: u16,
        source_id: u64,
    ) -> Result<bool, StatusError> {
        // Dzek is an oathbound duel state, not a generic status-bearing NPC.
        if target_id == red_moon::ID && self.red_moon.is_some() {
            return Ok(false);
        }
        let target = if target_id == self.player_id() {
            // All existing native callers of Slow are cold sources (Frost).
            if kind == StatusKind::Slow && self.icy_touch_remaining > 0.0 {
                return Ok(false);
            }
            if self.cleansing_remaining > 0.0
                && matches!(
                    kind,
                    StatusKind::Burning | StatusKind::Poison | StatusKind::Slow
                )
            {
                return Ok(false);
            }
            Some(&mut self.player_health)
        } else {
            self.enemies
                .iter_mut()
                .find(|enemy| enemy.id() == target_id)
                .map(|enemy| &mut enemy.health)
        };
        let Some(target) = target.filter(|target| target.vitals().is_alive()) else {
            return Ok(false);
        };
        target
            .status_effects_mut()
            .apply(kind, duration_seconds, potency, source_id)?;
        Ok(true)
    }

    /// Import the campaign's actual mapping and item appearances. A rejected
    /// snapshot changes neither inventory nor identification knowledge.
    pub fn bind_consumables(
        &mut self,
        book: IdentificationBook,
        entries: &[Entry],
    ) -> Result<(), UseError> {
        if self.pending_scroll.is_some() || self.hands_busy() || self.has_consumable_receipt() {
            return Err(UseError::CastBusy);
        }
        self.consumable_catalog = Some(Catalog::bind(&mut self.tactical_slot, book, entries)?);
        Ok(())
    }

    /// UI receives only appearance and already-known identity, never the
    /// private resolution used to apply an unknown potion.
    pub fn selected_consumable(&self) -> Option<(Appearance, Option<Identity>)> {
        let item = self.tactical_slot.selected()?;
        let catalog = self.consumable_catalog.as_ref()?;
        let appearance = catalog.appearance(item.id)?;
        Some((appearance, catalog.book.inspect(appearance)))
    }

    pub fn identification_book(&self) -> Option<IdentificationBook> {
        self.consumable_catalog.map(|catalog| catalog.book)
    }

    /// Resolve a supported drink and its identification atomically. The
    /// receipt is the only consumption delta the durable inventory owner needs.
    pub fn drink_selected_consumable(&mut self) -> Result<Receipt, UseError> {
        self.drink_selected_consumable_with_rules(false, 1)
    }

    /// Campaign policy is supplied as data; all effect math and consumption stay in Rust.
    pub fn drink_selected_consumable_with_rules(
        &mut self,
        no_healing: bool,
        hero_level: u16,
    ) -> Result<Receipt, UseError> {
        if self.red_moon_cinematic() {
            return Err(UseError::CastBusy);
        }
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.pending_scroll.is_some() || self.hands_busy() || self.has_consumable_receipt() {
            return Err(UseError::CastBusy);
        }
        let mut slot = self.tactical_slot;
        let reservation = slot.begin(TacticalAction::Drink)?;
        self.commit_drink(slot, reservation, no_healing, hero_level)
    }

    /// The campaign owns the flask and the volume. Rust only signals the
    /// one-shot point at which that exact flask may spend water.
    pub fn start_waterskin(&mut self) -> bool {
        if self.red_moon_cinematic()
            || !self.player_health.vitals().is_alive()
            || self.hands_busy()
            || self.lullaby.drowsy_seconds() > 0.0
            || self.has_consumable_receipt()
            || self.weapon.is_reloading()
            || self.blade_action_busy()
        {
            return false;
        }
        self.waterskin = WaterskinUse::Waiting;
        self.drink_fx = Some(DrinkFx::new(crate::drink_fx::WATERSKIN_VISUAL));
        true
    }

    pub const fn waterskin_status(&self) -> i32 {
        match self.waterskin {
            WaterskinUse::Idle => -1,
            WaterskinUse::Waiting => 0,
            WaterskinUse::Contact => 1,
        }
    }

    pub fn finish_waterskin(&mut self) {
        if self.waterskin == WaterskinUse::Waiting {
            self.drink_fx = None;
        }
        self.waterskin = WaterskinUse::Idle;
    }

    /// Reserve the potion without spending or revealing it until contact.
    pub fn start_drink(&mut self, no_healing: bool, hero_level: u16) -> Result<u64, UseError> {
        if self.red_moon_cinematic() {
            return Err(UseError::CastBusy);
        }
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.hands_busy()
            || self.lullaby.drowsy_seconds() > 0.0
            || self.pending_scroll.is_some()
            || self.has_consumable_receipt()
            || self.weapon.is_reloading()
            || self.blade_action_busy()
        {
            return Err(UseError::CastBusy);
        }
        let mut slot = self.tactical_slot;
        let reservation = slot.begin(TacticalAction::Drink)?;
        let catalog = self.consumable_catalog.ok_or(UseError::InvalidBinding)?;
        let appearance = catalog
            .appearance(reservation.item.id)
            .ok_or(UseError::InvalidBinding)?;
        let identity = catalog
            .book
            .resolve(appearance)
            .ok_or(UseError::InvalidBinding)?;
        if drink_effect(identity).is_none() {
            return Err(UseError::Unsupported);
        }
        self.tactical_slot = slot;
        self.pending_drink = Some(PendingDrink {
            reservation,
            no_healing,
            hero_level,
            exotic: None,
        });
        self.drink_fx = Some(DrinkFx::new(appearance.label));
        Ok(reservation.token)
    }

    /// Store a direct exotic kind. The separately supplied color is used only
    /// by the bottle animation, never by the gameplay resolver.
    pub fn start_exotic_drink(
        &mut self,
        kind: ExoticDrinkKind,
        visual_label: u8,
        count: u16,
    ) -> Result<u64, UseError> {
        self.reserve_exotic_drink(kind, visual_label, count, false, None)
    }

    pub fn start_targeted_exotic_drink(
        &mut self,
        kind: ExoticDrinkKind,
        visual_label: u8,
        count: u16,
    ) -> Result<u64, UseError> {
        self.reserve_exotic_drink(kind, visual_label, count, true, None)
    }

    pub fn start_aquatic_elixir(
        &mut self,
        count: u16,
        no_healing: bool,
        hero_level: u16,
    ) -> Result<u64, UseError> {
        // Crafted aqua uses the solid teal visual, never a saved potion mapping.
        self.reserve_exotic_drink(
            ExoticDrinkKind::AquaticRejuvenation,
            4,
            count,
            false,
            Some((no_healing, hero_level)),
        )
    }

    pub fn start_honeyed_elixir(
        &mut self,
        count: u16,
        no_healing: bool,
        hero_level: u16,
    ) -> Result<u64, UseError> {
        self.reserve_exotic_drink(
            ExoticDrinkKind::HoneyedHealing,
            1,
            count,
            false,
            Some((no_healing, hero_level)),
        )
    }

    pub fn start_earthen_armor(
        &mut self,
        label: u8,
        count: u16,
        hero_level: u16,
    ) -> Result<u64, UseError> {
        if !(1..=30).contains(&hero_level) {
            return Err(UseError::InvalidBinding);
        }
        self.reserve_exotic_drink(
            ExoticDrinkKind::EarthenArmor,
            label,
            count,
            false,
            Some((false, hero_level)),
        )
    }

    pub fn barkskin_level(&self) -> u8 {
        self.barkskin.level()
    }

    fn physical_armor_reduction(&mut self, event: FpsDamageEvent) -> i32 {
        if matches!(
            event.kind,
            FpsDamageKind::EnemyMelee | FpsDamageKind::EnemyProjectile
        ) {
            self.barkskin.roll(&mut self.barkskin_roll_state)
        } else {
            0
        }
    }

    fn reserve_exotic_drink(
        &mut self,
        kind: ExoticDrinkKind,
        visual_label: u8,
        count: u16,
        has_campaign_target: bool,
        campaign_healing_policy: Option<(bool, u16)>,
    ) -> Result<u64, UseError> {
        if matches!(
            kind,
            ExoticDrinkKind::AquaticRejuvenation
                | ExoticDrinkKind::HoneyedHealing
                | ExoticDrinkKind::EarthenArmor
        ) != campaign_healing_policy.is_some()
        {
            return Err(UseError::InvalidBinding);
        }
        if matches!(
            kind,
            ExoticDrinkKind::Mastery | ExoticDrinkKind::DivineInspiration
        ) != has_campaign_target
        {
            return Err(if has_campaign_target {
                UseError::InvalidTarget
            } else {
                UseError::TargetRequired
            });
        }
        if self.red_moon_cinematic() {
            return Err(UseError::CastBusy);
        }
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.hands_busy()
            || self.lullaby.drowsy_seconds() > 0.0
            || self.pending_scroll.is_some()
            || self.has_consumable_receipt()
            || self.weapon.is_reloading()
            || self.blade_action_busy()
        {
            return Err(UseError::CastBusy);
        }
        if visual_label >= 12 || count == 0 {
            return Err(UseError::InvalidBinding);
        }
        let mut slot = self.tactical_slot;
        slot.sync(&[crate::tactical_slot::Item {
            id: 1,
            kind: crate::tactical_slot::ItemKind::Potion,
            count,
        }])?;
        let reservation = slot.begin(TacticalAction::Drink)?;
        self.tactical_slot = slot;
        self.consumable_catalog = None;
        let (no_healing, hero_level) = campaign_healing_policy.unwrap_or((false, 1));
        self.pending_drink = Some(PendingDrink {
            reservation,
            no_healing,
            hero_level,
            exotic: Some(kind),
        });
        self.drink_fx = Some(DrinkFx::new(visual_label));
        Ok(reservation.token)
    }

    pub const fn exotic_drink_receipt(&self) -> Option<ExoticDrinkReceipt> {
        self.exotic_drink_receipt
    }

    pub const fn aquatic_healing_budget(&self) -> i32 {
        self.aquatic_budget
    }

    fn advance_aquatic_healing(&mut self, collision: GridCollision<'_>, delta: f32) {
        let vitals = self.player_health.vitals();
        if self.aquatic_budget <= 0
            || !vitals.is_alive()
            || vitals.hp() >= vitals.max_hp()
            || !self.player.grounded()
            || !collision.is_campaign_water(self.player.position())
        {
            return;
        }
        // Same average healing as the original HT/50 rate, at least 1 HP/s,
        // with fractional credit instead of mutating the campaign RNG stream.
        let points =
            self.aquatic_fraction + f64::from(delta) * (f64::from(vitals.max_hp()) / 50.0).max(1.0);
        self.aquatic_fraction = points.fract();
        let restored = self.heal_player((points as i32).min(self.aquatic_budget));
        self.aquatic_budget -= restored;
        if self.aquatic_budget == 0 {
            self.aquatic_fraction = 0.0;
        }
    }

    pub fn exotic_stamina_remaining(&self) -> f32 {
        self.exotic_stamina_remaining as f32
    }

    fn exotic_movement_multiplier(&self, time_offset: f32) -> f32 {
        if self.exotic_stamina_remaining > f64::from(time_offset) {
            1.5
        } else {
            1.0
        }
    }

    pub const fn drink_fx(&self) -> Option<DrinkFx> {
        self.drink_fx
    }

    fn finish_drink(&mut self) {
        if self.waterskin == WaterskinUse::Waiting {
            self.waterskin = WaterskinUse::Contact;
            return;
        }
        let Some(pending) = self.pending_drink.take() else {
            return;
        };
        if let Some(kind) = pending.exotic {
            let mut slot = self.tactical_slot;
            match slot.commit(pending.reservation.token) {
                Ok(item) => {
                    match kind {
                        ExoticDrinkKind::Stamina => {
                            self.exotic_stamina_remaining =
                                self.exotic_stamina_remaining.max(100.0);
                        }
                        // The campaign owns saved equipment, buffs and progression.
                        ExoticDrinkKind::Mastery
                        | ExoticDrinkKind::FeatherFall
                        | ExoticDrinkKind::CorrosiveGas
                        | ExoticDrinkKind::Might
                        | ExoticDrinkKind::ArcaneArmor
                        | ExoticDrinkKind::DivineInspiration
                        | ExoticDrinkKind::Shielding
                        | ExoticDrinkKind::IcyTouch => {}
                        ExoticDrinkKind::Cleansing => self.cleanse_player(),
                        ExoticDrinkKind::EarthenArmor => self.barkskin.drink(pending.hero_level),
                        ExoticDrinkKind::MagicalSight => {
                            self.player_blindness_remaining = 0.0;
                            self.magical_sight_remaining = Self::MAGICAL_SIGHT_DURATION;
                        }
                        ExoticDrinkKind::HoneyedHealing => {
                            let Ok((effects, campaign_effects, heal_amount)) =
                                self.healing_potion_outcome(pending.no_healing, pending.hero_level)
                            else {
                                self.cancel_uncommitted_cast();
                                return;
                            };
                            *self.player_health.status_effects_mut() = effects;
                            self.player_status_effects = campaign_effects;
                            self.player_blindness_remaining = 0.0;
                            if heal_amount > 0 {
                                self.heal_player(heal_amount);
                            }
                        }
                        ExoticDrinkKind::AquaticRejuvenation => {
                            if pending.no_healing && self.cleansing_remaining <= 0.0 {
                                let mut effects = *self.player_health.status_effects();
                                if apply_pharmacophobia(
                                    &mut effects,
                                    self.player_id(),
                                    pending.hero_level,
                                )
                                .is_err()
                                {
                                    self.cancel_uncommitted_cast();
                                    return;
                                }
                                *self.player_health.status_effects_mut() = effects;
                            } else if !pending.no_healing {
                                let max_hp = i64::from(self.player_health.vitals().max_hp().max(1));
                                let budget = ((max_hp * 3 + 1) / 2).min(i64::from(i32::MAX)) as i32;
                                self.aquatic_budget = self.aquatic_budget.max(budget);
                            }
                        }
                    }
                    self.tactical_slot = slot;
                    self.exotic_drink_receipt = Some(ExoticDrinkReceipt {
                        kind,
                        token: pending.reservation.token,
                        remaining_count: item.count,
                    });
                }
                Err(_) => self.cancel_uncommitted_cast(),
            }
            return;
        }
        match self.commit_drink(
            self.tactical_slot,
            pending.reservation,
            pending.no_healing,
            pending.hero_level,
        ) {
            Ok(consumed) => {
                if !consumed.stolen && consumed.identity.code == 1 {
                    if let Some(fx) = &mut self.drink_fx {
                        fx.reveal_smash();
                    }
                }
                self.scroll_receipt = Some(ScrollReceipt {
                    token: pending.reservation.token,
                    identified: consumed.revealed,
                    consumed,
                });
            }
            Err(_) => self.cancel_uncommitted_cast(),
        }
    }

    fn healing_potion_outcome(
        &self,
        no_healing: bool,
        hero_level: u16,
    ) -> Result<(StatusEffects, PlayerStatusEffects, i32), UseError> {
        let mut effects = *self.player_health.status_effects();
        let mut campaign_effects = self.player_status_effects;
        let mut heal_amount = 0;
        // FPS analogue of the original healing potion. The short combat
        // action restores the original budget immediately, capped at max HP.
        effects.clear(StatusKind::Poison);
        effects.clear(StatusKind::Slow);
        for kind in [
            EnemyStatusEffect::Weakness,
            EnemyStatusEffect::Vulnerable,
            EnemyStatusEffect::Cripple,
        ] {
            campaign_effects.remaining_seconds[kind.snapshot_slot()] = 0.0;
        }
        if no_healing && self.cleansing_remaining <= 0.0 {
            apply_pharmacophobia(&mut effects, self.player_id(), hero_level)?;
        } else if !no_healing {
            heal_amount = (0.8 * self.player_health.vitals().max_hp() as f32 + 14.0) as i32;
        }
        Ok((effects, campaign_effects, heal_amount))
    }

    fn commit_drink(
        &mut self,
        mut slot: TacticalSlot,
        reservation: Reservation,
        no_healing: bool,
        hero_level: u16,
    ) -> Result<Receipt, UseError> {
        let mut catalog = self.consumable_catalog.ok_or(UseError::InvalidBinding)?;
        let appearance = catalog
            .appearance(reservation.item.id)
            .ok_or(UseError::InvalidBinding)?;
        let identity = catalog
            .book
            .resolve(appearance)
            .ok_or(UseError::InvalidBinding)?;
        let mut effects = *self.player_health.status_effects();
        let effect = drink_effect(identity).ok_or(UseError::Unsupported)?;
        let healing = effect == DrinkEffect::Heal;
        let mut heal_amount = 0;
        let mut campaign_effects = self.player_status_effects;
        if healing {
            (effects, campaign_effects, heal_amount) =
                self.healing_potion_outcome(no_healing, hero_level)?;
        } else if let DrinkEffect::Status(kind, duration, potency) = effect {
            let blocked_by_cleanse = self.cleansing_remaining > 0.0
                && matches!(
                    kind,
                    StatusKind::Slow | StatusKind::Poison | StatusKind::Burning
                );
            if !blocked_by_cleanse
                && (kind != StatusKind::Slow || self.icy_touch_remaining <= 0.0)
                && (!matches!(identity.code, 3..=5)
                    || self.potion_remaining(PotionTimer::Purity) <= 0.0)
            {
                effects
                    .apply(kind, duration, potency, self.player_id())
                    .map_err(|_| UseError::EffectRejected)?;
            }
        }
        let item = slot.commit(reservation.token)?;
        catalog
            .book
            .identify(appearance)
            .map_err(|_| UseError::InvalidBinding)?;
        let stolen =
            healing && !no_healing && self.red_moon.as_mut().is_some_and(|b| b.intercept(false));
        if !stolen {
            *self.player_health.status_effects_mut() = effects;
            self.player_status_effects = campaign_effects;
            if healing {
                self.player_blindness_remaining = 0.0;
            }
            if heal_amount > 0 {
                self.heal_player(heal_amount);
            }
            if let DrinkEffect::Timer(timer, duration) = effect {
                if timer != PotionTimer::Paralysis
                    || self.potion_remaining(PotionTimer::Purity) <= 0.0
                {
                    self.apply_potion_timer(timer, duration);
                }
            }
        }
        self.tactical_slot = slot;
        self.consumable_catalog = Some(catalog);
        Ok(Receipt {
            stolen,
            item_id: item.id,
            remaining_count: item.count,
            revealed: appearance,
            identity,
        })
    }

    /// Reserve a Scroll of Identify; apply only on the fixed-step rune marker.
    /// The target must still belong to the imported quick-use inventory.
    pub fn start_identify_scroll(
        &mut self,
        target: Appearance,
        seed: u64,
    ) -> Result<u64, UseError> {
        self.start_scroll(Some(target), seed)
    }

    /// Targeted and untargeted spells share one reservation and cast marker.
    pub fn start_scroll(&mut self, target: Option<Appearance>, seed: u64) -> Result<u64, UseError> {
        self.start_scroll_inner(target, false, seed)
    }

    /// The campaign retains ownership of equipment and other non-consumable
    /// targets. The native cast still owns reservation, timing and receipt.
    pub fn start_campaign_target_scroll(&mut self, seed: u64) -> Result<u64, UseError> {
        self.start_scroll_inner(None, true, seed)
    }

    fn start_scroll_inner(
        &mut self,
        target: Option<Appearance>,
        campaign_target: bool,
        seed: u64,
    ) -> Result<u64, UseError> {
        if self.red_moon_cinematic() {
            return Err(UseError::CastBusy);
        }
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.player_blindness_remaining > 0.0 || self.anti_magic_remaining > 0.0 {
            return Err(UseError::Unsupported);
        }
        if self.hands_busy()
            || self.lullaby.drowsy_seconds() > 0.0
            || self.pending_scroll.is_some()
            || self.has_consumable_receipt()
            || self.weapon.is_reloading()
            || self.blade_action_busy()
        {
            return Err(UseError::CastBusy);
        }
        let mut slot = self.tactical_slot;
        let catalog = self.consumable_catalog.ok_or(UseError::InvalidBinding)?;
        let reservation = slot.begin(TacticalAction::Read)?;
        let source = catalog
            .appearance(reservation.item.id)
            .ok_or(UseError::InvalidBinding)?;
        let identity = catalog
            .book
            .resolve(source)
            .ok_or(UseError::InvalidBinding)?;
        if identity.family != Family::Scroll {
            return Err(UseError::Unsupported);
        }
        match identity.code {
            0 | 1 | 2 | 11 if campaign_target && target.is_none() => {}
            0 | 2 | 11 if target.is_none() => return Err(UseError::TargetRequired),
            _ if campaign_target => return Err(UseError::InvalidTarget),
            1 => {
                let target = target.ok_or(UseError::TargetRequired)?;
                if target == source
                    || catalog.book.inspect(target).is_some()
                    || !slot
                        .entries()
                        .iter()
                        .flatten()
                        .any(|item| catalog.appearance(item.id) == Some(target))
                {
                    return Err(UseError::InvalidTarget);
                }
            }
            3..=10 if target.is_none() => {}
            _ => return Err(UseError::Unsupported),
        }
        let tint = if catalog.book.inspect(source).is_none() {
            RuneTint::Ember
        } else if identity.code == 5 {
            RuneTint::Azure
        } else if matches!(identity.code, 4 | 7) {
            RuneTint::Gold
        } else if matches!(identity.code, 6 | 10) {
            RuneTint::Violet
        } else {
            RuneTint::Emerald
        };
        self.tactical_slot = slot;
        self.pending_scroll = Some(PendingScroll {
            reservation,
            source,
            identity,
            target,
            seed,
        });
        self.rune_fx = Some(RuneFx::new(seed, tint).with_appearance(source.label));
        Ok(reservation.token)
    }

    /// Drain native quarter-charge pulses; 0 means active, -1 means finished.
    pub fn poll_wand_recharge(&mut self) -> i32 {
        self.wand_recharge.poll()
    }

    /// Drain native one-turn artifact charge pulses, independent of wands.
    pub fn poll_artifact_recharge(&mut self) -> i32 {
        self.artifact_recharge.poll()
    }

    /// A committed receipt survives catch-up frames until the campaign owner
    /// acknowledges it. Never clear this on a render read or player death.
    pub const fn scroll_receipt(&self) -> Option<ScrollReceipt> {
        self.scroll_receipt
    }

    fn has_consumable_receipt(&self) -> bool {
        self.scroll_receipt.is_some()
            || self.exotic_drink_receipt.is_some()
            || self.exotic_scroll_receipt.is_some()
            || self.waterskin == WaterskinUse::Contact
    }

    pub fn has_committed_consumable(&self, token: u64) -> bool {
        self.scroll_receipt.map(|receipt| receipt.token) == Some(token)
            || self.exotic_drink_receipt.map(|receipt| receipt.token) == Some(token)
            || self.exotic_scroll_receipt.map(|receipt| receipt.token) == Some(token)
    }

    pub fn acknowledge_scroll_receipt(&mut self, token: u64) -> bool {
        if self.scroll_receipt.map(|receipt| receipt.token) == Some(token) {
            self.scroll_receipt = None;
            return true;
        }
        if self.exotic_drink_receipt.map(|receipt| receipt.token) == Some(token) {
            self.exotic_drink_receipt = None;
            return true;
        }
        if self.exotic_scroll_receipt.map(|receipt| receipt.token) == Some(token) {
            self.exotic_scroll_receipt = None;
            return true;
        }
        false
    }

    /// Clear native Degrade only after the campaign has applied the committed
    /// Upgrade to its owned target or Remove Curse to its target or spirit.
    /// A rejected target can
    /// discard the receipt through the ordinary acknowledgement without curing.
    pub fn confirm_campaign_cleanse(&mut self, token: u64) -> bool {
        if !self.scroll_receipt.is_some_and(|receipt| {
            receipt.token == token
                && receipt.consumed.identity.family == Family::Scroll
                && matches!(receipt.consumed.identity.code, 0 | 2)
        }) {
            return false;
        }
        self.player_status_effects.remaining_seconds[EnemyStatusEffect::Degrade.snapshot_slot()] =
            0.0;
        self.acknowledge_scroll_receipt(token)
    }

    pub fn cancel_identify_scroll(&mut self, token: u64) -> bool {
        if self.pending_scroll.map(|pending| pending.reservation.token) != Some(token)
            && self.pending_drink.map(|pending| pending.reservation.token) != Some(token)
            && self
                .pending_exotic_scroll
                .map(|pending| pending.reservation.token)
                != Some(token)
        {
            return false;
        }
        self.cancel_uncommitted_cast();
        true
    }

    /// Death may arrive from a campaign callback between simulation ticks.
    /// Cancel only uncommitted work; a durable receipt still needs its debit.
    fn cancel_uncommitted_cast(&mut self) {
        self.tactical_slot.cancel_pending();
        self.pending_scroll = None;
        self.pending_exotic_scroll = None;
        self.pending_drink = None;
        if self.waterskin == WaterskinUse::Waiting {
            self.waterskin = WaterskinUse::Idle;
        }
        self.drink_fx = None;
        self.rune_fx = None;
    }

    pub const fn player_blindness_remaining(&self) -> f32 {
        self.player_blindness_remaining
    }

    pub fn restore_player_blindness_remaining(&mut self, seconds: f32) -> bool {
        if !(0.0..=RETRIBUTION_BLIND_SECONDS).contains(&seconds) {
            return false;
        }
        self.player_blindness_remaining = seconds;
        true
    }

    pub fn mirror_render_positions(&self) -> [Option<Vec2>; crate::mirror::COUNT] {
        std::array::from_fn(|i| self.mirrors[i].map(|image| image.position))
    }

    pub fn mirror_render_poses(&self) -> [Option<(f32, f32)>; crate::mirror::COUNT] {
        std::array::from_fn(|i| self.mirrors[i].map(crate::mirror::Image::pose))
    }

    pub fn renew_prism(&mut self, token: u64, level: u8) -> bool {
        if !self.player_health.vitals().is_alive()
            || !self.exotic_scroll_receipt().is_some_and(|receipt| {
                receipt.token == token && receipt.kind == ExoticScrollKind::PrismaticImage
            })
        {
            return false;
        }
        self.prism.renew(level) && self.acknowledge_scroll_receipt(token)
    }

    pub fn prism_render(&self) -> (f32, Option<(Vec2, f32, f32)>) {
        (
            self.prism.hp(),
            self.mirrors[crate::mirror::PRISM].map(|image| {
                let (yaw, anim) = image.pose();
                (image.position, yaw, anim)
            }),
        )
    }

    fn update_prism(&mut self, delta: f32, collision: GridCollision<'_>) {
        use crate::amok::Candidate;
        use crate::enemy::EnemyMode::{Chasing, Recovering, WindingUp};
        let owner = self.player.position();
        if let Some(active) = self.mirrors[crate::mirror::PRISM] {
            let still_engaged = self.enemies.iter().any(|enemy| {
                let p = enemy.brain.position();
                enemy.health.vitals().is_alive()
                    && Vec2::new(p.x - active.position.x, p.y - active.position.y).length() <= 8.0
                    && Vec2::new(p.x - owner.x, p.y - owner.y).length() <= 10.0
            });
            if !still_engaged {
                self.mirrors[crate::mirror::PRISM] = None;
            }
            return;
        }
        if self.prism.hp() < 1.0 || !self.player_health.vitals().is_alive() {
            return;
        }
        self.prism.recover(delta);
        let source = Candidate {
            id: self.player_id(),
            position: owner,
            alive: true,
        };
        let danger = self
            .enemies
            .iter()
            .filter_map(|enemy| {
                if !enemy.health.vitals().is_alive()
                    || !matches!(enemy.brain.mode(), Chasing | WindingUp | Recovering)
                {
                    return None;
                }
                let target = Candidate {
                    id: enemy.id(),
                    position: enemy.brain.position(),
                    alive: true,
                };
                crate::amok::target(source, 5.0, &[target], collision)
            })
            .min_by(|a, b| {
                let distance = |p: Vec2| Vec2::new(owner.x - p.x, owner.y - p.y).length();
                distance(a.position)
                    .total_cmp(&distance(b.position))
                    .then(a.id.cmp(&b.id))
            });
        let Some(danger) = danger else {
            return;
        };
        let center = Vec2::new(owner.x.floor() + 0.5, owner.y.floor() + 0.5);
        let spawn = [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .into_iter()
        .map(|(x, y)| Vec2::new(center.x + x as f32, center.y + y as f32))
        .filter(|p| {
            !crate::mirror::overlaps(owner, *p)
                && collision.safe_mirror_position(*p, owner, crate::mirror::RADIUS)
                && self
                    .mirrors
                    .iter()
                    .flatten()
                    .all(|ally| !crate::mirror::overlaps(ally.position, *p))
                && self.enemies.iter().all(|enemy| {
                    !enemy.health.vitals().is_alive()
                        || !crate::mirror::overlaps(enemy.brain.position(), *p)
                })
        })
        .min_by(|a, b| {
            let distance =
                |p: Vec2| Vec2::new(danger.position.x - p.x, danger.position.y - p.y).length();
            distance(*a).total_cmp(&distance(*b))
        });
        if let Some(position) = spawn {
            self.mirrors[crate::mirror::PRISM] = Some(crate::mirror::Image::new(position, true));
        }
    }
    fn update_mirrors(
        &mut self,
        delta: f32,
        collision: GridCollision<'_>,
        candidates: &mut Vec<crate::amok::Candidate>,
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        self.update_prism(delta, collision);
        if self.mirrors.iter().all(Option::is_none) {
            return Ok(());
        }
        candidates.clear();
        candidates.extend(self.enemies.iter().map(|enemy| crate::amok::Candidate {
            id: enemy.id(),
            position: enemy.brain.position(),
            alive: enemy.is_living_hostile(),
        }));
        for index in 0..self.mirrors.len() {
            let Some(mut image) = self.mirrors[index] else {
                continue;
            };
            let target = image.tick(
                index,
                delta,
                self.player.position(),
                candidates,
                collision,
                |position| {
                    !crate::mirror::overlaps(position, self.player.position())
                        && candidates.iter().all(|enemy| {
                            !enemy.alive || !crate::mirror::overlaps(position, enemy.position)
                        })
                        && self.mirrors.iter().enumerate().all(|(other, slot)| {
                            other == index
                                || slot.map_or(true, |mirror| {
                                    !crate::mirror::overlaps(mirror.position, position)
                                })
                        })
                },
            );
            self.mirrors[index] = Some(image);
            if let Some(target_id) = target {
                // The ally's hit credits its caster as in the original campaign.
                // Fixed low contact damage is intentionally independent of FPS guns.
                self.apply_hostile_hit(
                    FpsDamageEvent {
                        source_id: self.player_id(),
                        target_id,
                        damage: if index == crate::mirror::PRISM {
                            self.prism.damage()
                        } else {
                            2
                        },
                        kind: FpsDamageKind::PlayerMelee,
                    },
                    damage,
                )?;
                if let Some(candidate) = candidates.iter_mut().find(|enemy| enemy.id == target_id) {
                    candidate.alive = self
                        .enemies
                        .iter()
                        .find(|enemy| enemy.id() == target_id)
                        .is_some_and(|enemy| enemy.health.vitals().is_alive());
                }
            }
        }
        Ok(())
    }

    fn apply_hostile_hit(
        &mut self,
        event: FpsDamageEvent,
        damage: &mut Vec<FpsDamageFeedback>,
    ) -> Result<(), FpsRuntimeError> {
        if let Some(index) = crate::mirror::slot(event.target_id) {
            if index == crate::mirror::PRISM {
                self.prism.hurt(event.damage);
            }
            if event.damage != 0 && (index != crate::mirror::PRISM || self.prism.hp() == 0.0) {
                self.mirrors[index] = None;
            }
            return Ok(());
        }
        let Some(enemy) = self
            .enemies
            .iter_mut()
            .find(|e| e.id() == event.target_id && e.health.vitals().is_alive())
        else {
            return Ok(());
        };
        let result = enemy
            .health
            .apply_damage_event(event, DamageModifiers::neutral())
            .map_err(FpsRuntimeError::Damage)?;
        if result.target_died {
            enemy.brain.mark_dead();
            self.enemy_alert_network
                .report_ally_down(enemy.id(), enemy.brain.position());
        } else if result.hp_after < result.hp_before {
            enemy.brain.wake_from_lullaby();
        }
        damage.push(FpsDamageFeedback::from_resolution(event, result));
        Ok(())
    }

    fn apply_scroll_blast(
        &mut self,
        senses: &[FpsEnemySense],
        damage: &mut Vec<FpsDamageFeedback>,
        psionic: Option<exotic_scroll::PsionicResistance>,
    ) -> Result<(), FpsRuntimeError> {
        let player = self.player_health.vitals();
        let source_id = self.player_id();
        let origin = self.player.position();
        let already_blind = self.player_blindness_remaining;
        let (hero_hp, hero_max_hp) = (player.hp(), player.max_hp());
        let mut affected = 0i32;
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            let vitals = enemy.health.vitals();
            if !vitals.is_alive()
                || !sense_for_enemy(senses, index, enemy.id()).player_visible
                || !within_blind_sight(origin, enemy.brain.position(), already_blind)
            {
                continue;
            }
            affected += 1;
            let event = FpsDamageEvent {
                source_id,
                target_id: enemy.id(),
                damage: if let Some(profile) = psionic {
                    let base = (vitals.max_hp() as f32 * 0.5 + vitals.hp() as f32 * 0.5).round();
                    (base * profile.enemy.get(index).copied().unwrap_or_default()).round() as u16
                } else {
                    retribution_damage(hero_hp, hero_max_hp, vitals.hp(), vitals.max_hp())
                },
                kind: FpsDamageKind::PlayerPulse,
            };
            let result = enemy
                .health
                .apply_damage_event(event, DamageModifiers::neutral())
                .map_err(FpsRuntimeError::Damage)?;
            damage.push(FpsDamageFeedback::from_resolution(event, result));
            if result.target_died {
                enemy.brain.mark_dead();
                self.adrenaline.register_kill();
                self.enemy_alert_network
                    .report_ally_down(enemy.id(), enemy.brain.position());
            } else {
                if !psionic.is_some_and(|profile| {
                    profile
                        .immune_to_blindness
                        .get(index)
                        .copied()
                        .unwrap_or(true)
                }) {
                    enemy.blindness_remaining = RETRIBUTION_BLIND_SECONDS;
                }
                if result.hp_after < result.hp_before {
                    enemy.brain.wake_from_lullaby();
                }
            }
        }
        if let Some(profile) = psionic.filter(|_| self.anti_magic_remaining <= 0.0) {
            let base = (hero_max_hp as f32 * 0.5 * 0.9f32.powi(affected)).round();
            let event = FpsDamageEvent {
                source_id,
                target_id: source_id,
                damage: (base * profile.self_damage).round() as u16,
                kind: FpsDamageKind::PlayerPulse,
            };
            let reductions = [self.arcane_armor.backlash_reduction(profile.armor_seed)];
            let result = self
                .player_health
                .apply_damage_event(
                    event,
                    DamageModifiers {
                        post_champion_reductions: &reductions,
                        pre_resistance_multipliers: self.challenge_damage_multipliers(),
                        ..DamageModifiers::neutral()
                    },
                )
                .map_err(FpsRuntimeError::Damage)?;
            damage.push(FpsDamageFeedback::from_resolution(event, result));
        }
        if self.player_health.vitals().is_alive() && self.cleansing_remaining <= 0.0 {
            if self.magical_sight_remaining <= 0.0 {
                self.player_blindness_remaining = RETRIBUTION_BLIND_SECONDS;
            }
            let weakness = EnemyStatusEffect::Weakness;
            if self.anti_magic_remaining <= 0.0 {
                self.player_status_effects.apply(weakness);
            }
            if psionic.is_some() && self.anti_magic_remaining <= 0.0 {
                let remaining =
                    &mut self.player_status_effects.remaining_seconds[weakness.snapshot_slot()];
                *remaining = remaining.max(weakness.duration_seconds() * 5.0);
            }
        }
        Ok(())
    }

    fn finish_scroll(&mut self, senses: &[FpsEnemySense], collision: GridCollision<'_>) -> bool {
        let Some(pending) = self.pending_scroll.take() else {
            return false;
        };
        let teleport = if pending.identity.code == 5 {
            let destination = self.player.teleport_destination(
                collision,
                pending.seed ^ pending.reservation.token,
                |pos, radius| {
                    self.enemies.iter().any(|enemy| {
                        let other = enemy.brain.position();
                        let separation = radius + enemy.hitbox_radius;
                        enemy.health.vitals().is_alive()
                            && Vec2::new(pos.x - other.x, pos.y - other.y).length() < separation
                    })
                },
            );
            if destination.is_none() {
                self.tactical_slot.cancel_pending();
                return false;
            }
            destination
        } else {
            None
        };
        let Some(mut catalog) = self.consumable_catalog else {
            self.tactical_slot.cancel_pending();
            return false;
        };
        let mut slot = self.tactical_slot;
        let Ok(item) = slot.commit(pending.reservation.token) else {
            self.tactical_slot.cancel_pending();
            return false;
        };
        if catalog.book.identify(pending.source).is_err()
            || pending
                .target
                .is_some_and(|target| catalog.book.identify(target).is_err())
        {
            self.tactical_slot.cancel_pending();
            return false;
        }
        if let Some((pos, floor)) = teleport {
            // Both arguments were validated by the collision search.
            if self.player.sync_campaign_position(pos).is_err()
                || self.player.sync_floor_height(floor).is_err()
            {
                self.tactical_slot.cancel_pending();
                return false;
            }
        }
        self.tactical_slot = slot;
        self.consumable_catalog = Some(catalog);
        // Committed scroll reads reveal the player, like campaign readAnimation.
        self.player_health
            .status_effects_mut()
            .clear(StatusKind::Invisibility);
        if pending.identity.code == 3 {
            crate::mirror::spawn(
                self.player.position(),
                collision,
                pending.seed ^ pending.reservation.token,
                |position| {
                    self.enemies.iter().all(|enemy| {
                        !enemy.health.vitals().is_alive()
                            || !crate::mirror::overlaps(position, enemy.brain.position())
                    })
                },
                (&mut self.mirrors[..crate::mirror::COUNT])
                    .try_into()
                    .expect("ordinary ally prefix"),
            );
        } else if pending.identity.code == 4 {
            self.wand_recharge.refresh();
        } else if pending.identity.code == 6 {
            if self.cleansing_remaining <= 0.0 && self.anti_magic_remaining <= 0.0 {
                self.lullaby.apply();
            }
            for (index, enemy) in self.enemies.iter_mut().enumerate() {
                if enemy.terror_vulnerable
                    && enemy.is_living_hostile()
                    && sense_for_enemy(senses, index, enemy.id()).player_visible
                {
                    enemy.brain.apply_lullaby();
                }
            }
        } else if pending.identity.code == 7 {
            self.scanner_remaining = 5.0;
        } else if pending.identity.code == 8 {
            let position = self.player.position();
            for (index, enemy) in self.enemies.iter_mut().enumerate() {
                if enemy.is_living_hostile() {
                    enemy.brain.beckon(position);
                    if sense_for_enemy(senses, index, enemy.id()).player_visible
                        && within_blind_sight(
                            position,
                            enemy.brain.position(),
                            self.player_blindness_remaining,
                        )
                    {
                        enemy.amok.apply();
                    }
                }
            }
        } else if pending.identity.code == 10 {
            let position = self.player.position();
            for (index, enemy) in self.enemies.iter_mut().enumerate() {
                let other = enemy.brain.position();
                let distance = Vec2::new(other.x - position.x, other.y - position.y).length();
                if enemy.terror_vulnerable
                    && enemy.is_living_hostile()
                    && distance <= 4.0
                    && sense_for_enemy(senses, index, enemy.id()).player_visible
                {
                    enemy.brain.apply_fear(2.5);
                }
            }
        }
        self.scroll_receipt = Some(ScrollReceipt {
            token: pending.reservation.token,
            consumed: Receipt {
                stolen: false,
                item_id: item.id,
                remaining_count: item.count,
                revealed: pending.source,
                identity: pending.identity,
            },
            identified: pending.target.unwrap_or(pending.source),
        });
        teleport.is_some()
    }

    pub const fn tactical_slot(&self) -> &TacticalSlot {
        &self.tactical_slot
    }

    pub fn tactical_slot_mut(&mut self) -> &mut TacticalSlot {
        &mut self.tactical_slot
    }

    /// Historical effects stay an unchanged prefix; potion timers and blindness append.
    const POTION_EFFECT_SNAPSHOT_WORDS: usize =
        crate::status_effects::STATUS_SNAPSHOT_WORDS + 1 + PotionTimer::COUNT;
    const BLINDNESS_EFFECT_SNAPSHOT_WORDS: usize = Self::POTION_EFFECT_SNAPSHOT_WORDS + 1;
    const WAND_EFFECT_SNAPSHOT_WORDS: usize = Self::BLINDNESS_EFFECT_SNAPSHOT_WORDS + 2;
    const STAMINA_EFFECT_SNAPSHOT_WORDS: usize = Self::WAND_EFFECT_SNAPSHOT_WORDS + 1;
    const AQUATIC_EFFECT_SNAPSHOT_WORDS: usize = Self::STAMINA_EFFECT_SNAPSHOT_WORDS + 2;
    const ARTIFACT_EFFECT_SNAPSHOT_WORDS: usize = Self::AQUATIC_EFFECT_SNAPSHOT_WORDS + 2;
    const PRISM_EFFECT_SNAPSHOT_WORDS: usize = Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS + 1;
    const CLEANSING_EFFECT_SNAPSHOT_WORDS: usize = Self::PRISM_EFFECT_SNAPSHOT_WORDS + 1;
    const MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS: usize = Self::CLEANSING_EFFECT_SNAPSHOT_WORDS + 1;
    const BARKSKIN_EFFECT_SNAPSHOT_WORDS: usize = Self::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS + 1;
    const ARCANE_EFFECT_SNAPSHOT_WORDS: usize = Self::BARKSKIN_EFFECT_SNAPSHOT_WORDS + 1;
    const BARRIER_EFFECT_SNAPSHOT_WORDS: usize = Self::ARCANE_EFFECT_SNAPSHOT_WORDS + 2;
    const ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS: usize = Self::BARRIER_EFFECT_SNAPSHOT_WORDS + 1;
    pub const PLAYER_EFFECT_SNAPSHOT_WORDS: usize = Self::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS + 1;

    pub fn player_effect_snapshot(&self) -> [u64; Self::PLAYER_EFFECT_SNAPSHOT_WORDS] {
        let mut words = [0; Self::PLAYER_EFFECT_SNAPSHOT_WORDS];
        let status = self.player_realtime_status().snapshot();
        words[..status.len()].copy_from_slice(&status);
        words[status.len()] = self.lullaby.snapshot();
        words[status.len() + 1..Self::POTION_EFFECT_SNAPSHOT_WORDS]
            .copy_from_slice(&self.potion_timers.map(f64::to_bits));
        words[Self::POTION_EFFECT_SNAPSHOT_WORDS] =
            u64::from(self.player_blindness_remaining.to_bits());
        words[Self::BLINDNESS_EFFECT_SNAPSHOT_WORDS..Self::WAND_EFFECT_SNAPSHOT_WORDS]
            .copy_from_slice(&self.wand_recharge.snapshot());
        words[Self::WAND_EFFECT_SNAPSHOT_WORDS] = self.exotic_stamina_remaining.to_bits();
        words[Self::STAMINA_EFFECT_SNAPSHOT_WORDS] = self.aquatic_budget as u64;
        words[Self::STAMINA_EFFECT_SNAPSHOT_WORDS + 1] = self.aquatic_fraction.to_bits();
        words[Self::AQUATIC_EFFECT_SNAPSHOT_WORDS..Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS]
            .copy_from_slice(&self.artifact_recharge.snapshot());
        words[Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS] = self.prism.snapshot();
        words[Self::PRISM_EFFECT_SNAPSHOT_WORDS] = self.cleansing_remaining.to_bits();
        words[Self::CLEANSING_EFFECT_SNAPSHOT_WORDS] = self.magical_sight_remaining.to_bits();
        words[Self::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS] = self.barkskin.snapshot();
        words[Self::BARKSKIN_EFFECT_SNAPSHOT_WORDS] = self.arcane_armor.snapshot();
        if self.barrier() > 0 {
            words[Self::ARCANE_EFFECT_SNAPSHOT_WORDS] = self.barrier() as u64;
            words[Self::ARCANE_EFFECT_SNAPSHOT_WORDS + 1] =
                (u64::from(self.barrier_tick.to_bits()) << 32)
                    | u64::from(self.barrier_loss.to_bits());
        }
        words[Self::BARRIER_EFFECT_SNAPSHOT_WORDS] = self.anti_magic_remaining.to_bits();
        words[Self::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS] = self.icy_touch_remaining.to_bits();
        words
    }

    pub const fn accepts_player_effect_snapshot_words(len: usize) -> bool {
        let status_len = crate::status_effects::STATUS_SNAPSHOT_WORDS;
        len == status_len
            || len == status_len + 1
            || len == Self::POTION_EFFECT_SNAPSHOT_WORDS
            || len == Self::BLINDNESS_EFFECT_SNAPSHOT_WORDS
            || len == Self::WAND_EFFECT_SNAPSHOT_WORDS
            || len == Self::STAMINA_EFFECT_SNAPSHOT_WORDS
            || len == Self::AQUATIC_EFFECT_SNAPSHOT_WORDS
            || len == Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS
            || len == Self::PRISM_EFFECT_SNAPSHOT_WORDS
            || len == Self::CLEANSING_EFFECT_SNAPSHOT_WORDS
            || len == Self::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS
            || len == Self::BARKSKIN_EFFECT_SNAPSHOT_WORDS
            || len == Self::ARCANE_EFFECT_SNAPSHOT_WORDS
            || len == Self::BARRIER_EFFECT_SNAPSHOT_WORDS
            || len == Self::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS
            || len == Self::PLAYER_EFFECT_SNAPSHOT_WORDS
    }

    pub fn restore_player_effect_snapshot(&mut self, words: &[u64]) -> Result<(), StatusError> {
        let status_len = crate::status_effects::STATUS_SNAPSHOT_WORDS;
        let len = words.len();
        if !Self::accepts_player_effect_snapshot_words(len) {
            return Err(StatusError::InvalidSnapshot);
        }
        let lullaby = if len > status_len {
            Lullaby::restore(words[status_len]).ok_or(StatusError::InvalidSnapshot)?
        } else {
            Lullaby::default()
        };
        let mut timings = [0.0; PotionTimer::COUNT];
        if len >= Self::POTION_EFFECT_SNAPSHOT_WORDS {
            for (timer, &word) in timings.iter_mut().zip(&words[status_len + 1..]) {
                *timer = f64::from_bits(word);
                if !timer.is_finite() || !(0.0..=600.0).contains(timer) {
                    return Err(StatusError::InvalidSnapshot);
                }
            }
        }
        let blindness = if len >= Self::BLINDNESS_EFFECT_SNAPSHOT_WORDS {
            let bits = u32::try_from(words[Self::POTION_EFFECT_SNAPSHOT_WORDS])
                .map_err(|_| StatusError::InvalidSnapshot)?;
            let seconds = f32::from_bits(bits);
            if !seconds.is_finite() || !(0.0..=10.0).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let recharge = if len >= Self::WAND_EFFECT_SNAPSHOT_WORDS {
            ChargePulseClock::restore(
                &words[Self::BLINDNESS_EFFECT_SNAPSHOT_WORDS..Self::WAND_EFFECT_SNAPSHOT_WORDS],
            )
            .ok_or(StatusError::InvalidSnapshot)?
        } else {
            ChargePulseClock::default()
        };
        let exotic_stamina = if len >= Self::STAMINA_EFFECT_SNAPSHOT_WORDS {
            let seconds = f64::from_bits(words[Self::WAND_EFFECT_SNAPSHOT_WORDS]);
            if !seconds.is_finite() || !(0.0..=100.0).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let (aquatic_budget, aquatic_fraction) = if len >= Self::AQUATIC_EFFECT_SNAPSHOT_WORDS {
            let budget = i32::try_from(words[Self::STAMINA_EFFECT_SNAPSHOT_WORDS])
                .map_err(|_| StatusError::InvalidSnapshot)?;
            let phase = f64::from_bits(words[Self::STAMINA_EFFECT_SNAPSHOT_WORDS + 1]);
            if !(0.0..1.0).contains(&phase) || (budget == 0 && phase != 0.0) {
                return Err(StatusError::InvalidSnapshot);
            }
            (budget, phase)
        } else {
            (0, 0.0)
        };
        let artifact_recharge = if len >= Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS {
            ChargePulseClock::restore(
                &words[Self::AQUATIC_EFFECT_SNAPSHOT_WORDS..Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS],
            )
            .ok_or(StatusError::InvalidSnapshot)?
        } else {
            ChargePulseClock::default()
        };
        let prism = if len >= Self::PRISM_EFFECT_SNAPSHOT_WORDS {
            crate::prism::Guard::restore(words[Self::ARTIFACT_EFFECT_SNAPSHOT_WORDS])
                .ok_or(StatusError::InvalidSnapshot)?
        } else {
            crate::prism::Guard::default()
        };
        let cleansing = if len >= Self::CLEANSING_EFFECT_SNAPSHOT_WORDS {
            let seconds = f64::from_bits(words[Self::PRISM_EFFECT_SNAPSHOT_WORDS]);
            if !(0.0..=5.0).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let magical_sight = if len >= Self::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS {
            let seconds = f64::from_bits(words[Self::CLEANSING_EFFECT_SNAPSHOT_WORDS]);
            if !(0.0..=Self::MAGICAL_SIGHT_DURATION).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let barkskin = if len >= Self::BARKSKIN_EFFECT_SNAPSHOT_WORDS {
            crate::barkskin::Barkskin::restore(words[Self::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS])
                .ok_or(StatusError::InvalidSnapshot)?
        } else {
            crate::barkskin::Barkskin::default()
        };
        let arcane_armor = if len >= Self::ARCANE_EFFECT_SNAPSHOT_WORDS {
            crate::arcane_armor::ArcaneArmor::restore(words[Self::BARKSKIN_EFFECT_SNAPSHOT_WORDS])
                .ok_or(StatusError::InvalidSnapshot)?
        } else {
            Default::default()
        };
        let (barrier, barrier_tick, barrier_loss) = if len >= Self::BARRIER_EFFECT_SNAPSHOT_WORDS {
            let amount = i32::try_from(words[Self::ARCANE_EFFECT_SNAPSHOT_WORDS])
                .map_err(|_| StatusError::InvalidSnapshot)?;
            let phases = words[Self::ARCANE_EFFECT_SNAPSHOT_WORDS + 1];
            let tick = f32::from_bits((phases >> 32) as u32);
            let loss = f32::from_bits(phases as u32);
            if !(0.0..1.0).contains(&tick)
                || !(0.0..1.0).contains(&loss)
                || (amount == 0 && phases != 0)
            {
                return Err(StatusError::InvalidSnapshot);
            }
            (amount, tick, loss)
        } else {
            (0, 0.0, 0.0)
        };
        let anti_magic = if len >= Self::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS {
            let seconds = f64::from_bits(words[Self::BARRIER_EFFECT_SNAPSHOT_WORDS]);
            if !(0.0..=Self::ANTI_MAGIC_DURATION).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let icy_touch = if len == Self::PLAYER_EFFECT_SNAPSHOT_WORDS {
            let seconds = f64::from_bits(words[Self::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS]);
            if !(0.0..=Self::ICY_TOUCH_DURATION).contains(&seconds) {
                return Err(StatusError::InvalidSnapshot);
            }
            seconds
        } else {
            0.0
        };
        let status = words[..status_len]
            .try_into()
            .map_err(|_| StatusError::InvalidSnapshot)?;
        self.restore_player_realtime_status(status)?;
        if self.player_health.vitals().is_alive() {
            self.lullaby = lullaby;
            self.potion_timers = timings;
            self.exotic_stamina_remaining = exotic_stamina;
            self.aquatic_budget = aquatic_budget;
            self.aquatic_fraction = aquatic_fraction;
            self.player_blindness_remaining = if magical_sight > 0.0 { 0.0 } else { blindness };
            self.wand_recharge = recharge;
            self.artifact_recharge = artifact_recharge;
            self.prism = prism;
            if prism.hp() < 1.0 {
                self.mirrors[crate::mirror::PRISM] = None;
            }
            self.cleansing_remaining = cleansing;
            self.magical_sight_remaining = magical_sight;
            self.barkskin = barkskin;
            self.arcane_armor = arcane_armor;
            self.player_health.set_barrier(barrier);
            self.barrier_tick = barrier_tick;
            self.barrier_loss = barrier_loss;
            self.anti_magic_remaining = anti_magic;
            self.icy_touch_remaining = icy_touch;
            if icy_touch > 0.0 {
                self.player_health
                    .status_effects_mut()
                    .clear(StatusKind::Slow);
            }
            if anti_magic > 0.0 {
                self.clear_magic_afflictions();
            }
        }
        Ok(())
    }

    pub fn player_realtime_status(&self) -> &StatusEffects {
        self.player_health.status_effects()
    }

    pub fn restore_player_realtime_status(
        &mut self,
        words: [u64; crate::status_effects::STATUS_SNAPSHOT_WORDS],
    ) -> Result<(), StatusError> {
        let effects = StatusEffects::restore(words)?;
        if self.player_health.vitals().is_alive() {
            *self.player_health.status_effects_mut() = effects;
        }
        Ok(())
    }

    pub fn player_status_effect_remaining(&self, effect: EnemyStatusEffect) -> f32 {
        self.player_status_effects.remaining_seconds(effect)
    }

    /// An original campaign trap, scripted attack or cure updated this timer.
    pub fn reconcile_campaign_cripple(&mut self, remaining: f32) -> Result<(), FpsRuntimeError> {
        if !remaining.is_finite() || remaining < 0.0 {
            return Err(FpsRuntimeError::InvalidPlayerStatusEffectDuration);
        }
        self.player_status_effects.remaining_seconds[EnemyStatusEffect::Cripple.snapshot_slot()] =
            remaining;
        Ok(())
    }

    /// Restore active campaign debuff timers when a seeded floor enters FPS mode.
    /// The array order is Weakness, Vulnerable, Hex, Degrade and Cripple.
    pub fn restore_player_status_effects(
        &mut self,
        remaining_seconds: [f32; 5],
    ) -> Result<(), FpsRuntimeError> {
        if remaining_seconds
            .iter()
            .any(|remaining| !remaining.is_finite() || *remaining < 0.0)
        {
            return Err(FpsRuntimeError::InvalidPlayerStatusEffectDuration);
        }
        self.player_status_effects.remaining_seconds = remaining_seconds;
        Ok(())
    }

    pub const fn weapon(&self) -> WeaponState {
        self.weapon
    }

    /// Replace the active weapon and return the previous state (including its magazine).
    pub fn replace_weapon(&mut self, weapon: WeaponState) -> WeaponState {
        core::mem::replace(&mut self.weapon, weapon)
    }

    /// Update the game-balance damage for the selected weapon.
    /// The range and status modifiers remain in the existing combat resolver.
    pub fn set_weapon_damage(&mut self, damage: u16) {
        self.combat_profile.damage = damage.max(1);
    }

    /// Add reserve rounds to whichever weapon is currently active.
    pub fn add_reserve_ammo(&mut self, amount: u16) -> u16 {
        if self.berserk.is_some() {
            return 0;
        }
        self.weapon.add_reserve_ammo(amount)
    }

    /// Mirror authoritative campaign vitals after applying progression rewards.
    pub fn sync_campaign_player_vitals(&mut self, hp: i32, max_hp: i32) -> bool {
        if !self.player_health.vitals().is_alive() || hp <= 0 || max_hp < hp {
            return false;
        }
        self.player_health.set_campaign_max_hp(max_hp);
        self.player_health.sync_campaign_health(hp, true);
        true
    }

    pub fn reject_duel_grant(&mut self) -> bool {
        self.red_moon.as_mut().is_some_and(|b| b.reject_grant())
    }

    pub fn use_medkit(&mut self, amount: i32) -> i32 {
        let v = self.player_health.vitals();
        if self.red_moon_cinematic()
            || amount <= 0
            || !v.is_alive()
            || v.hp() <= 0
            || v.hp() >= v.max_hp()
        {
            return 0;
        }
        if self.red_moon.as_mut().is_some_and(|b| b.intercept(true)) {
            return -2;
        }
        self.heal_player(amount)
    }

    pub fn heal_player(&mut self, amount: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let vitals = self.player_health.vitals();
        let current_hp = vitals.hp();
        if current_hp <= 0 || !vitals.is_alive() {
            return 0;
        }
        let healed = amount.min((vitals.max_hp() - current_hp).max(0));
        if healed > 0 {
            self.player_health
                .sync_campaign_health(current_hp + healed, true);
        }
        healed
    }

    /// Start a reload; ammunition transfers only when the reload timer elapses.
    pub fn start_reload(&mut self) -> Result<(), WeaponError> {
        if self.hands_busy() {
            return Err(WeaponError::AlreadyReloading);
        }
        if self.berserk.is_some() {
            return Err(WeaponError::NoReserveAmmo);
        }
        self.weapon.start_reload()
    }

    /// A single game pulse evaluates each living hostile once. Campaign
    /// shields, death and alert state stay in the normal target pipeline.
    /// A fictional alchemical field uses the same authoritative actor status
    /// slots as drinking. The world adapter supplies the unobstructed targets.
    pub fn apply_potion_area(
        &mut self,
        impact: crate::consumable::PotionImpact,
        player_affected: bool,
        mut enemy_affected: impl FnMut(Vec3) -> bool,
    ) -> Result<(), StatusError> {
        let Some(effect) = impact.field_effect() else {
            return Ok(());
        };
        let source = self.player_id();
        if player_affected
            && self.player_health.vitals().is_alive()
            && self.potion_remaining(PotionTimer::Purity) <= 0.0
            && self.cleansing_remaining <= 0.0
        {
            match effect {
                DrinkEffect::Status(kind, duration, potency) => self
                    .player_health
                    .status_effects_mut()
                    .apply(kind, duration, potency, source)?,
                DrinkEffect::Timer(timer, duration) => self.apply_potion_timer(timer, duration),
                _ => {}
            }
        }
        for enemy in &mut self.enemies {
            if enemy.is_living_hostile() && enemy_affected(enemy.hitbox().center) {
                match effect {
                    DrinkEffect::Status(kind, duration, potency) => enemy
                        .health
                        .status_effects_mut()
                        .apply(kind, duration, potency, source)?,
                    DrinkEffect::Timer(timer, duration) => enemy
                        .brain
                        .apply_potion_control(timer == PotionTimer::Paralysis, duration),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub fn expose_to_corrosive_gas(
        &mut self,
        depth: i32,
        player_affected: bool,
        mut enemy_affected: impl FnMut(usize, Vec2) -> bool,
    ) {
        if player_affected
            && self.player_health.vitals().is_alive()
            && self.potion_remaining(PotionTimer::Purity) <= 0.0
            && self.cleansing_remaining <= 0.0
        {
            self.player_corrosion.expose(depth);
        }
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            if enemy.is_living_hostile() && enemy_affected(index, enemy.brain.position()) {
                enemy.corrosion.expose(depth);
            }
        }
    }

    pub fn apply_pulse(
        &mut self,
        mut affected: impl FnMut(Vec3) -> bool,
    ) -> Result<(), FpsRuntimeError> {
        for enemy in &mut self.enemies {
            if !enemy.is_living_hostile() || !affected(enemy.hitbox().center) {
                continue;
            }
            let event = FpsDamageEvent {
                source_id: self.player_health.target_id(),
                target_id: enemy.id(),
                damage: 30,
                kind: FpsDamageKind::PlayerPulse,
            };
            let result = enemy
                .health
                .apply_damage_event(event, DamageModifiers::neutral())
                .map_err(FpsRuntimeError::Damage)?;
            if result.hp_after < result.hp_before {
                enemy.last_rival_damage_source = None;
                enemy.brain.wake_from_lullaby();
            }
            if result.target_died {
                enemy.brain.mark_dead();
                self.adrenaline.register_kill();
                self.enemy_alert_network
                    .report_ally_down(enemy.id(), enemy.brain.position());
            }
        }
        Ok(())
    }

    pub fn enemies(&self) -> &[FpsEnemyUnit] {
        &self.enemies
    }

    /// Active simulated hostile projectiles; player firearms use immediate hitscan.
    pub fn projectiles(&self) -> &[Projectile] {
        self.enemy_projectiles.active()
    }

    /// Advance movement, weapon, hitscan, enemy AI and damage as one transaction.
    ///
    /// Enemy line-of-sight and noise are supplied by the world query system;
    /// all resulting gameplay movement, hit selection, attack timing, target
    /// health and shield mutation are resolved in this runtime.
    pub fn step(
        &mut self,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
    ) -> Result<FpsRuntimeFrame, FpsRuntimeError> {
        self.step_with_buffers(input, collision, &mut FpsStepBuffers::default())
    }

    /// Same transaction as [`Self::step`], reusing storage across fixed ticks.
    pub fn step_with_buffers(
        &mut self,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
        buffers: &mut FpsStepBuffers,
    ) -> Result<FpsRuntimeFrame, FpsRuntimeError> {
        self.step_with_pellet_query(input, collision, buffers, |_| Ok(input.wall_distance))
    }

    /// Query the world only for Jack's emitted pellets. The host returns the
    /// first blocking surface along each normalized camera ray. Other slots
    /// keep using the centre-ray distance in the input snapshot.
    pub fn step_with_pellet_query(
        &mut self,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
        buffers: &mut FpsStepBuffers,
        mut query: impl FnMut(AimRay) -> Result<Option<f32>, HitscanError>,
    ) -> Result<FpsRuntimeFrame, FpsRuntimeError> {
        validate_senses(&self.enemies, input.enemy_senses)?;
        if !input.enemy_attack_roll_multipliers.is_empty()
            && input.enemy_attack_roll_multipliers.len() != self.enemies.len()
        {
            return Err(FpsRuntimeError::EnemyAttackMultiplierCountMismatch {
                expected: self.enemies.len(),
                actual: input.enemy_attack_roll_multipliers.len(),
            });
        }
        if input
            .enemy_attack_roll_multipliers
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err(FpsRuntimeError::Enemy(EnemyError::InvalidCombatModifier));
        }

        let mut staged = self.stage(buffers);
        let result = staged.step_inner(input, collision, buffers, &mut query);
        if result.is_ok() {
            std::mem::swap(self, &mut staged);
        }
        // On failure only the staging area was mutated. Its contents will be
        // overwritten from the current runtime before the next attempt.
        buffers.staged_enemies = staged.enemies;
        buffers.staged_projectiles = staged.enemy_projectiles.into_storage();
        result
    }

    fn step_inner(
        &mut self,
        input: FpsStepInput<'_>,
        collision: GridCollision<'_>,
        buffers: &mut FpsStepBuffers,
        query: &mut dyn FnMut(AimRay) -> Result<Option<f32>, HitscanError>,
    ) -> Result<FpsRuntimeFrame, FpsRuntimeError> {
        let mut rune_cast_marker = false;
        // Status can change after reservation (for example on a campaign
        // callback). Losing the ability to read must not commit the scroll.
        if (self.player_blindness_remaining > 0.0 || self.anti_magic_remaining > 0.0)
            && (self.pending_scroll.is_some() || self.pending_exotic_scroll.is_some())
        {
            self.cancel_uncommitted_cast();
        }
        self.player_blindness_remaining =
            (self.player_blindness_remaining - input.delta_seconds).max(0.0);
        for enemy in &mut self.enemies {
            enemy.blindness_remaining = (enemy.blindness_remaining - input.delta_seconds).max(0.0);
            enemy.amok.advance(input.delta_seconds);
        }
        self.cleansing_remaining =
            (self.cleansing_remaining - f64::from(input.delta_seconds)).max(0.0);
        self.magical_sight_remaining =
            (self.magical_sight_remaining - f64::from(input.delta_seconds)).max(0.0);
        self.anti_magic_remaining =
            (self.anti_magic_remaining - f64::from(input.delta_seconds)).max(0.0);
        self.barkskin.advance(input.delta_seconds);
        self.arcane_armor.advance(input.delta_seconds);
        self.icy_touch_remaining =
            (self.icy_touch_remaining - f64::from(input.delta_seconds)).max(0.0);
        for enemy in &mut self.enemies {
            enemy.icy_chill = (enemy.icy_chill - input.delta_seconds).max(0.0);
        }
        self.advance_challenge(
            input.delta_seconds,
            collision.cell_at(self.player.position()),
        );
        self.advance_barrier(input.delta_seconds);
        self.wand_recharge.advance(input.delta_seconds);
        self.artifact_recharge.advance(input.delta_seconds);
        self.scanner_remaining = (self.scanner_remaining - f64::from(input.delta_seconds)).max(0.0);
        // Keep controls blocked for the entire tick in which sleep expires.
        let was_asleep = self.incapacitated();
        self.lullaby.advance(input.delta_seconds);
        for timer in &mut self.potion_timers {
            *timer = (*timer - f64::from(input.delta_seconds)).max(0.0);
        }
        self.exotic_stamina_remaining =
            (self.exotic_stamina_remaining - f64::from(input.delta_seconds)).max(0.0);
        let asleep = was_asleep || self.incapacitated();
        // An incoming status (e.g. a lingering paralysis cloud) can block
        // actions after reservation. Do not spend or reveal an item on the
        // contact tick, even if the disabling timer expires during that tick.
        let cinematic = self.red_moon_cinematic();
        let protected_scene = cinematic
            && self
                .red_moon_boss()
                .is_some_and(|boss| boss.hp == 0 || boss.changing_phase());
        if cinematic {
            // A conversation-opening swing must not repeat its sound or finish
            // a buffered combo on the first vulnerable tick after the ritual.
            self.berserk = Some(berserk::Berserk::default());
        }
        if (asleep || cinematic)
            && (self.pending_scroll.is_some()
                || self.pending_exotic_scroll.is_some()
                || self.pending_drink.is_some()
                || self.waterskin == WaterskinUse::Waiting)
        {
            self.cancel_uncommitted_cast();
        }
        let hands_busy = self.hands_busy() || asleep || cinematic;
        if !self.player_health.vitals().is_alive() {
            self.lullaby.wake();
            self.scanner_remaining = 0.0;
            self.mirrors.fill(None);
            self.prism = crate::prism::Guard::default();
            self.player_blindness_remaining = 0.0;
            self.cleansing_remaining = 0.0;
            self.player_corrosion = Default::default();
            self.magical_sight_remaining = 0.0;
            self.anti_magic_remaining = 0.0;
            self.icy_touch_remaining = 0.0;
            self.barkskin = crate::barkskin::Barkskin::default();
            self.arcane_armor = Default::default();
            self.challenge = Default::default();
            self.reconcile_barrier(0, 0.0);
            self.potion_timers.fill(0.0);
            self.exotic_stamina_remaining = 0.0;
            self.aquatic_budget = 0;
            self.aquatic_fraction = 0.0;
            self.wand_recharge = ChargePulseClock::default();
            self.artifact_recharge = ChargePulseClock::default();
            self.cancel_uncommitted_cast();
        } else if let Some(fx) = &mut self.rune_fx {
            rune_cast_marker = fx
                .advance(input.delta_seconds)
                .map_err(|_| FpsRuntimeError::Controller(ControllerError::InvalidDelta))?;
            if fx.phase() == RunePhase::Finished {
                self.rune_fx = None;
            }
        }
        // Teleport after this tick's movement and AI queries, not before:
        // the adapter's perception and aim snapshot refer to the old position.
        let teleport_cast =
            rune_cast_marker && self.pending_scroll.is_some_and(|p| p.identity.code == 5);
        let retribution_cast =
            rune_cast_marker && self.pending_scroll.is_some_and(|p| p.identity.code == 9);
        let damage = &mut buffers.damage;
        damage.clear();
        if rune_cast_marker && self.pending_exotic_scroll.is_some() {
            let psionic = self
                .pending_exotic_scroll
                .and_then(|pending| pending.psionic);
            self.finish_exotic_scroll();
            if psionic.is_some() && self.exotic_scroll_receipt.is_some() {
                self.apply_scroll_blast(input.enemy_senses, damage, psionic)?;
            }
        } else if rune_cast_marker && !teleport_cast {
            self.finish_scroll(input.enemy_senses, collision);
            if retribution_cast && self.scroll_receipt.is_some() {
                self.apply_scroll_blast(input.enemy_senses, damage, None)?;
            }
        }
        if let Some(fx) = &mut self.drink_fx {
            let contact = fx
                .advance(input.delta_seconds)
                .map_err(|_| FpsRuntimeError::Controller(ControllerError::InvalidDelta))?;
            if fx.finished() {
                self.drink_fx = None;
            }
            if contact {
                self.finish_drink();
            }
        }
        let player_hp_before_step = self.player_health.vitals().hp();
        self.player_status_effects.advance(input.delta_seconds);
        self.enemy_alert_network.advance(input.delta_seconds);
        self.adrenaline.advance(input.delta_seconds);
        self.stress
            .advance(input.delta_seconds * self.field_tree.calm());
        let suppression_frame = self
            .suppression
            .advance(input.delta_seconds)
            .map_err(FpsRuntimeError::Suppression)?;
        let movement_multiplier = self.player_status_effects.movement_multiplier();
        let mut controls = if asleep || cinematic {
            self.player.stop_ground_motion();
            ControlInput::default()
        } else {
            input.controls
        };
        self.lab_controls(&mut controls, input.delta_seconds);
        let movement_intent = if controls.sprint {
            (controls.move_forward * controls.move_forward
                + controls.move_right * controls.move_right)
                .sqrt()
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.stamina.advance_with_recovery(
            input.delta_seconds,
            movement_intent,
            self.adrenaline.stamina_recovery_multiplier() * self.field_tree.recovery(),
        );
        let movement_multiplier = movement_multiplier * self.stamina.movement_multiplier();
        controls.move_forward *= movement_multiplier;
        controls.move_right *= movement_multiplier;
        self.apply_confusion(&mut controls, 0.0);
        let levitating = self.potion_remaining(PotionTimer::Levitation) > 0.0;
        self.player
            .update_with_levitation(
                input.delta_seconds,
                controls,
                collision,
                self.player_health.status_effects().movement_multiplier()
                    * self.exotic_movement_multiplier(0.0),
                levitating,
            )
            .map_err(FpsRuntimeError::Controller)?;
        let adrenaline_focus = self.adrenaline.intensity();
        let handling_penalty_scale = 1.0 - 0.18 * adrenaline_focus;
        let movement_spread = self
            .aim_stability
            .advance(input.delta_seconds, self.player.velocity().length());
        let stamina_spread = self.stamina.spread_multiplier();
        let aim_spread_multiplier = (1.0
            + (movement_spread - 1.0) * handling_penalty_scale * self.field_tree.motion())
            * (1.0 + (stamina_spread - 1.0) * handling_penalty_scale)
            * self
                .gun_test
                .as_ref()
                .map_or(1., |a| 1. + a.patient.tremor());
        let aim_ray = match input.aim_ray_override {
            Some(ray) => ray,
            None => self.player.aim_ray().map_err(FpsRuntimeError::Controller)?,
        };

        // A released trigger cannot produce a shot. Avoid building a
        // temporary player-shot target list on non-firing ticks.
        let hitboxes = &mut buffers.hitboxes;
        hitboxes.clear();
        if self.berserk.is_none() && input.weapon.trigger_held && !hands_busy {
            hitboxes.extend(
                self.enemies
                    .iter()
                    .filter(|enemy| enemy.is_living_hostile())
                    .map(FpsEnemyUnit::hitbox),
            );
        }

        let settled = self.weapon.recoil() <= f32::EPSILON;
        let shot_damage = self
            .player_status_effects
            .outgoing_damage(self.combat_profile.damage);
        let combat_profile = CombatProfile {
            damage: shot_damage,
            ..self.combat_profile
        };
        let tavern_spread = self.tavern_spread_multiplier();
        let contacts = &mut buffers.pellet_contacts;
        contacts.clear();
        let combat_frame = if self.berserk.is_some() {
            crate::combat::CombatFrame::default()
        } else {
            advance_combat_with_pellet_query(
                &mut self.weapon,
                input.delta_seconds,
                WeaponInput {
                    trigger_held: input.weapon.trigger_held && !hands_busy,
                },
                aim_ray,
                hitboxes,
                input.wall_distance,
                combat_profile,
                self.player_status_effects.spread_multiplier()
                    * aim_spread_multiplier
                    * self.stress.spread_multiplier()
                    * suppression_frame.aim_spread_multiplier
                    * tavern_spread
                    * self.field_tree.spread(),
                Some(PelletQuery {
                    cast: query,
                    contacts,
                }),
            )
            .map_err(FpsRuntimeError::Combat)?
        };
        let weapon_frame = combat_frame.weapon;
        // Attacking breaks potion stealth, matching the campaign's attack
        // dispel rule. A blocked trigger or reload must not reveal the player.
        if weapon_frame.shot.is_some() {
            self.player_health
                .status_effects_mut()
                .clear(StatusKind::Invisibility);
        }
        let first_target_impact = combat_frame.impact;

        // Hitscan target selection and damage are complete on this fixed step.
        // The tracer below only animates from the muzzle to that fixed endpoint.
        let pellet_traces = &mut buffers.pellet_traces;
        pellet_traces.clear();
        let tracer = if weapon_frame.shot.is_some() {
            let muzzle = input.muzzle_position.unwrap_or(aim_ray.origin);
            pellet_traces.reserve(contacts.len());
            for &contact in contacts.iter() {
                pellet_traces.push(ShotTracer::from_contact(muzzle, contact)?);
            }

            // Keep one representative path for legacy consumers. With no
            // target, show the inner pellet instead of inventing a centre hit.
            let primary = if let Some(impact) = first_target_impact {
                PelletContact::Target(impact.hit)
            } else if let Some(&contact) = contacts.first() {
                contact
            } else {
                let direction = aim_ray.direction.normalized().map_err(|_| {
                    FpsRuntimeError::Combat(CombatError::Hitscan(HitscanError::ZeroDirection))
                })?;
                PelletContact::resolve(
                    AimRay {
                        direction,
                        ..aim_ray
                    },
                    None,
                    input.wall_distance,
                    self.combat_profile.max_range,
                )
            };
            let trace = ShotTracer::from_contact(muzzle, primary)?;
            (trace.length_squared() > 0.000001).then_some(trace)
        } else {
            None
        };

        damage.reserve(combat_frame.impacts.len());
        for impact in combat_frame.impacts.iter().copied() {
            let target_id = impact.hit.target_id;
            // Reward precise aim without changing the hitbox or allowing
            // shots through cover: only the upper head zone receives the bonus.
            let base_damage = impact.damage;
            let enemy = self
                .enemies
                .iter_mut()
                .find(|enemy| enemy.id() == target_id)
                .ok_or(FpsRuntimeError::MissingHitTarget { target_id })?;
            let hitbox = enemy.hitbox();
            let hit_damage = if contacts.is_empty() {
                precision_headshot_damage(impact, hitbox)
            } else {
                // Only pellets in the precision zone earn the bonus. Apply
                // their sum once so shields and kill feedback stay grouped.
                contacts.iter().fold(0_u16, |sum, contact| match *contact {
                    PelletContact::Target(hit) if hit.target_id == target_id => {
                        sum.saturating_add(precision_headshot_damage(
                            ShotImpact {
                                hit,
                                damage: shot_damage,
                            },
                            hitbox,
                        ))
                    }
                    _ => sum,
                })
            };
            let stagger = player_hit_stagger_seconds(base_damage, hit_damage);
            let vitals = self.player_health.vitals();
            let head = hit_damage > base_damage;
            let hit_damage = self.training.damage(
                hit_damage,
                hit_damage > base_damage,
                self.weapon.magazine() == 0,
                settled,
                vitals.hp() <= vitals.max_hp() / 2,
            );
            let hit_damage =
                self.field_tree
                    .shot(hit_damage, self.training, head, self.weapon.magazine() == 0);
            let hit_damage = if let Some(drill) = self.gun_test.as_mut() {
                drill.plate_hit(target_id, hit_damage, head, impact.hit.point.z)
            } else {
                hit_damage
            };
            let impact = ShotImpact {
                damage: hit_damage,
                ..impact
            };
            let event = FpsDamageEvent {
                source_id: self.player_health.target_id(),
                target_id,
                damage: hit_damage,
                kind: FpsDamageKind::PlayerFirearm,
            };
            let resolution = enemy
                .health
                .apply_impact(impact, DamageModifiers::neutral())
                .map_err(FpsRuntimeError::Damage)?;
            if resolution.target_died {
                let downed_position = enemy.brain.position();
                enemy.brain.mark_dead();
                self.adrenaline.register_kill();
                self.enemy_alert_network
                    .report_ally_down(target_id, downed_position);
            } else {
                let stagger_seconds = stagger
                    + if self.training == FieldTraining::Breach && impact.hit.distance <= 3. {
                        0.10
                    } else {
                        0.
                    };
                enemy.brain.apply_hit_stagger(stagger_seconds);
            }
            damage.push(FpsDamageFeedback::from_resolution(event, resolution));
        }

        // A live rifle/shotgun report suppresses nearby hostiles along the
        // actually visible segment. The first impact and the nearest wall cap
        // the segment, so targets behind cover are never affected.
        if weapon_frame.shot.is_some() {
            suppress_enemies_near_shot_path(
                &mut self.enemies,
                aim_ray,
                self.combat_profile.max_range,
                input.wall_distance,
                first_target_impact,
            );
        }

        let player_id = self.player_id();
        self.advance_challenge(0.0, collision.cell_at(self.player.position()));
        let environmental = self.challenge_damage_multipliers();
        // The offer can wait for an arbitrarily long time. Freeze periodic
        // damage after the duel, so reading the farewell cannot kill a winner.
        // The exact remaining pulses resume after the handover.
        if !protected_scene {
            advance_realtime_status(
                &mut self.player_health,
                input.delta_seconds,
                environmental,
                damage,
            )?;
            apply_corrosion_tick(
                &mut self.player_corrosion,
                &mut self.player_health,
                input.delta_seconds,
                player_id,
                environmental,
                damage,
            )?;
        }
        for enemy in &mut self.enemies {
            let hp_before = enemy.health.vitals().hp();
            let died =
                advance_realtime_status(&mut enemy.health, input.delta_seconds, &[], damage)?;
            let corroded = apply_corrosion_tick(
                &mut enemy.corrosion,
                &mut enemy.health,
                input.delta_seconds,
                player_id,
                &[],
                damage,
            )?;
            let died = died.or(corroded.then_some(player_id));
            if enemy.health.vitals().hp() < hp_before {
                enemy.brain.wake_from_lullaby();
            }
            if let Some(source_id) = died {
                enemy.brain.mark_dead();
                if source_id == player_id {
                    self.adrenaline.register_kill();
                }
                self.enemy_alert_network
                    .report_ally_down(enemy.id(), enemy.brain.position());
            }
        }

        let player_position = self.player.position();
        let player_alive_before_projectiles = self.player_health.vitals().is_alive();
        // Projectiles spawned by enemy AI later in this tick are advanced
        // on the next tick. No active projectile means no collision targets
        // need to be allocated here, but still validate/advance the system.
        let has_projectiles = !self.enemy_projectiles.active().is_empty();
        // Rebuild after damage so a newly dead actor cannot block this tick.
        hitboxes.clear();
        if has_projectiles {
            hitboxes.extend(
                self.enemies
                    .iter()
                    .filter(|enemy| enemy.health.vitals().is_alive())
                    .map(|enemy| {
                        let mut hitbox = enemy.hitbox();
                        hitbox.center.z += collision
                            .floor_height_at(enemy.brain.position())
                            .unwrap_or(0.0);
                        hitbox
                    }),
            );
        }
        if has_projectiles {
            hitboxes.extend(self.mirrors.iter().enumerate().filter_map(|(index, slot)| {
                let image = slot.filter(|image| image.revealed)?;
                Some(CylinderHitbox {
                    target_id: crate::mirror::id(index),
                    center: Vec3::new(
                        image.position.x,
                        image.position.y,
                        collision.floor_height_at(image.position).unwrap_or(0.0) + 0.8,
                    ),
                    radius: crate::mirror::RADIUS,
                    half_height: 0.68,
                })
            }));
        }
        if has_projectiles && player_alive_before_projectiles {
            hitboxes.push(CylinderHitbox {
                target_id: player_id,
                center: Vec3::new(
                    player_position.x,
                    player_position.y,
                    self.player.floor_height() + 0.8,
                ),
                radius: 0.32,
                half_height: 0.68,
            });
        }
        let projectile_impacts = self
            .enemy_projectiles
            .advance(input.delta_seconds, hitboxes, collision)
            .map_err(FpsRuntimeError::Projectile)?;

        // Hostile rounds passing close to the player cause suppression without a hit.
        let player_floor = self.player.floor_height();
        for projectile in self.enemy_projectiles.active() {
            if projectile.source_id == 0
                || self
                    .enemies
                    .iter()
                    .any(|enemy| enemy.id() == projectile.source_id && enemy.campaign_ally)
            {
                continue;
            }
            let dx = projectile.position.x - player_position.x;
            let dy = projectile.position.y - player_position.y;
            let dz = projectile.position.z - (player_floor + 0.8);
            let closest_distance = (dx * dx + dy * dy + dz * dz).sqrt();
            if closest_distance < 3.5 {
                self.suppression
                    .register_near_miss(closest_distance)
                    .map_err(FpsRuntimeError::Suppression)?;
            }
        }
        for impact in projectile_impacts.iter().copied() {
            let allied_source = self
                .enemies
                .iter()
                .any(|enemy| enemy.id() == impact.source_id && enemy.campaign_ally);
            if let Some(target_id) = impact.target_id.filter(|&id| id != player_id) {
                if impact.can_hit_hostile
                    && (!allied_source
                        || !self
                            .enemies
                            .iter()
                            .any(|enemy| enemy.id() == target_id && enemy.campaign_ally))
                {
                    self.apply_hostile_hit(
                        FpsDamageEvent {
                            source_id: impact.source_id,
                            target_id,
                            damage: impact.damage,
                            kind: FpsDamageKind::EnemyProjectile,
                        },
                        damage,
                    )?;
                }
                continue;
            }
            if allied_source
                || impact.target_id != Some(player_id)
                || !player_alive_before_projectiles
            {
                continue;
            }
            let event = FpsDamageEvent {
                source_id: impact.source_id,
                target_id: player_id,
                damage: impact.damage,
                kind: FpsDamageKind::EnemyProjectile,
            };
            let post_armor_multipliers: &[f32] = if self.player_status_effects.is_vulnerable() {
                &[1.33]
            } else {
                &[]
            };
            let reduction = [self.physical_armor_reduction(event)];
            let modifiers = DamageModifiers {
                post_champion_reductions: &reduction,
                pre_resistance_multipliers: self.challenge_damage_multipliers(),
                post_armor_multipliers,
                ..DamageModifiers::neutral()
            };
            let resolution = self
                .player_health
                .apply_damage_event(event, modifiers)
                .map_err(FpsRuntimeError::Damage)?;
            damage.push(FpsDamageFeedback::from_resolution(event, resolution));
            if !impact.can_hit_hostile && self.cleansing_remaining <= 0.0 {
                if let Some(effect) = impact.on_hit_status_effect {
                    if self.anti_magic_remaining <= 0.0 || !Self::anti_magic_resists_status(effect)
                    {
                        self.player_status_effects.apply(effect);
                    }
                }
            }
        }
        let player_position = self.player.position();
        let player_id = self.player_health.target_id();
        let player_alive = self.player_health.vitals().is_alive();
        // A projectile can interrupt the chain before this tick's counter.
        if self.player_health.vitals().hp() < player_hp_before_step {
            self.parry.break_streak();
        }
        if hands_busy {
            // A queued press from before the cast must not execute afterwards.
            self.parry = parry::Parry::default();
        } else {
            self.advance_parry(input, collision, damage)?;
        }
        // A visible, living enemy broadcasts its position to nearby allies.
        // Pick the closest valid spotter with an ID tie-break so this remains
        // deterministic even if the host sends perception entries reordered.
        let player_invisible = self
            .player_health
            .status_effects()
            .is_active(StatusKind::Invisibility);
        let mut closest_spotter: Option<(f32, u64, Vec2)> = None;
        for (index, enemy) in self.enemies.iter().enumerate() {
            if player_invisible
                || enemy.brain.asleep()
                || enemy.dread_remaining != 0.0
                || enemy.brain.potion_disoriented()
                || !enemy.is_living_hostile()
                || !sense_for_enemy(input.enemy_senses, index, enemy.id()).player_visible
                || !within_blind_sight(
                    enemy.brain.position(),
                    player_position,
                    enemy.blindness_remaining,
                )
            {
                continue;
            }
            let position = enemy.brain.position();
            let dx = player_position.x - position.x;
            let dy = player_position.y - position.y;
            let distance_squared = dx * dx + dy * dy;
            let sight_range = enemy.brain.config().sight_range;
            if !distance_squared.is_finite() || distance_squared > sight_range * sight_range {
                continue;
            }
            let candidate = (distance_squared, enemy.id(), position);
            let replace = match closest_spotter {
                None => true,
                Some(best) => {
                    candidate.0 < best.0 || (candidate.0 == best.0 && candidate.1 < best.1)
                }
            };
            if replace {
                closest_spotter = Some(candidate);
            }
        }
        if let Some((_, source_id, position)) = closest_spotter {
            self.enemy_alert_network
                .report_visual_contact(source_id, position);
        }
        let enemy_alert_network = self.enemy_alert_network;

        let enemy_frames = &mut buffers.enemy_frames;
        enemy_frames.clear();
        enemy_frames.reserve(self.enemies.len());
        let enemy_attacks = &mut buffers.enemy_attacks;
        enemy_attacks.clear();
        // A player firearm report is an authoritative noise stimulus. Enemies
        // that cannot see the player can still investigate the last shot position.
        let player_shot_noise = weapon_frame.shot.map(|_| NoiseStimulus {
            source_id: player_id,
            position: player_position,
            intensity: self.weapon.report_loudness(),
        });
        // Locomotion creates a continuous, speed-scaled sound source. Sprinting
        // is deliberately much louder than walking, allowing enemies that lack
        // line of sight to investigate the operator without turning every slow
        // movement tick into a global aggro event.
        let horizontal_speed = self.player.velocity().length();
        let player_footstep_noise = if player_alive && horizontal_speed >= 0.6 {
            let stance_loudness = if controls.sprint {
                0.78
            } else if self.training == FieldTraining::QuietStep {
                0.21
            } else {
                0.42
            };
            let speed_gain = (horizontal_speed / 4.5).clamp(0.0, 1.0);
            Some(NoiseStimulus {
                source_id: player_id,
                position: player_position,
                intensity: stance_loudness * self.field_tree.quiet() * (0.45 + 0.55 * speed_gain),
            })
        } else {
            None
        };

        self.update_mirrors(
            input.delta_seconds,
            collision,
            &mut buffers.amok_candidates,
            damage,
        )?;
        for hit in damage.iter() {
            if hit.hp_after < hit.hp_before {
                if let Some(enemy) = self
                    .enemies
                    .iter_mut()
                    .find(|enemy| enemy.id() == hit.event.target_id)
                {
                    enemy.recover_from_dread();
                }
            }
        }
        self.apply_icy_touch_to_hits(damage);
        let before_hostile_attacks = damage.len();
        let mirror_candidates = std::array::from_fn::<_, { crate::mirror::SLOTS }, _>(|index| {
            let image = self.mirrors[index].filter(|image| image.revealed);
            crate::amok::Candidate {
                id: crate::mirror::id(index),
                position: image.map_or(Vec2::default(), |image| image.position),
                alive: image.is_some(),
            }
        });
        let has_visible_mirrors = mirror_candidates.iter().any(|candidate| candidate.alive);
        let amok_candidates = &mut buffers.amok_candidates;
        amok_candidates.clear();
        let has_campaign_allies = self
            .enemies
            .iter()
            .any(|enemy| enemy.campaign_ally && enemy.health.vitals().is_alive());
        let mut campaign_allies = [crate::amok::Candidate {
            id: 0,
            position: Vec2::default(),
            alive: false,
        }; 32];
        if has_campaign_allies {
            for (entry, enemy) in campaign_allies.iter_mut().zip(&self.enemies) {
                *entry = crate::amok::Candidate {
                    id: enemy.id(),
                    position: enemy.brain.position(),
                    alive: enemy.campaign_ally && enemy.health.vitals().is_alive(),
                };
            }
        }
        if has_campaign_allies || self.enemies.iter().any(|enemy| enemy.amok.active()) {
            amok_candidates.extend(self.enemies.iter().map(|enemy| crate::amok::Candidate {
                id: enemy.id(),
                position: enemy.brain.position(),
                alive: enemy.is_living_hostile(),
            }));
        }
        if let Some(drill) = &mut self.gun_test {
            drill.tick(
                input.delta_seconds,
                collision,
                &mut self.enemies,
                player_position,
                horizontal_speed,
                controls.sprint,
                player_shot_noise.or(player_footstep_noise),
                enemy_frames,
            )?;
            let lost = self.player_health.vitals().hp() - drill.patient.vitality();
            if lost > 0 {
                let event = FpsDamageEvent {
                    source_id: drill.patient.source(),
                    target_id: player_id,
                    damage: lost as u16,
                    kind: FpsDamageKind::EnemyProjectile,
                };
                let resolution = self
                    .player_health
                    .apply_damage_event(event, DamageModifiers::neutral())
                    .map_err(FpsRuntimeError::Damage)?;
                damage.push(FpsDamageFeedback::from_resolution(event, resolution));
            }
        } else {
            for (enemy_index, enemy) in self.enemies.iter_mut().enumerate() {
                let charmed = enemy.siren_charm_remaining > 0.0;
                enemy.siren_charm_remaining =
                    (enemy.siren_charm_remaining - input.delta_seconds).max(0.0);
                let sense = sense_for_enemy(input.enemy_senses, enemy_index, enemy.id());
                let rival = if enemy.campaign_ally {
                    let source = crate::amok::Candidate {
                        id: enemy.id(),
                        position: enemy.brain.position(),
                        alive: enemy.health.vitals().is_alive(),
                    };
                    crate::amok::target(
                        source,
                        enemy.brain.config().sight_range,
                        amok_candidates,
                        collision,
                    )
                } else if enemy.amok.active() {
                    let sight = enemy.brain.config().sight_range;
                    enemy.amok.choose(
                        amok_candidates[enemy_index],
                        if enemy.blindness_remaining > 0.0 {
                            sight.min(BLIND_SIGHT_DISTANCE_SQUARED.sqrt())
                        } else {
                            sight
                        },
                        amok_candidates,
                        collision,
                    )
                } else {
                    None
                };
                let mut perception = EnemyPerception {
                    player_id,
                    player_position,
                    player_alive,
                    player_visible: sense.player_visible
                        && !charmed
                        && !player_invisible
                        && within_blind_sight(
                            enemy.brain.position(),
                            player_position,
                            enemy.blindness_remaining,
                        ),
                    magic_bolt_path_clear: sense.magic_bolt_path_clear,
                    player_defense_skill: input.player_defense_skill,
                    player_defense_roll_multiplier: input.player_defense_roll_multiplier,
                    enemy_attack_roll_multiplier: input
                        .enemy_attack_roll_multipliers
                        .get(enemy_index)
                        .copied()
                        .unwrap_or(1.0),
                    noise: sense
                        .noise
                        .or(enemy_alert_network.noise_for(enemy.id()))
                        .or(player_shot_noise)
                        .or(player_footstep_noise),
                };
                if enemy.campaign_ally {
                    // A follower can approach its owner without seeing that owner as prey.
                    if rival.is_none()
                        && player_alive
                        && !crate::mirror::overlaps(enemy.brain.position(), player_position)
                    {
                        enemy.brain.beckon(player_position);
                    }
                    perception.player_visible = false;
                    perception.noise = None;
                }
                let rival = rival.or_else(|| {
                    if enemy.campaign_ally
                        || (!has_visible_mirrors && !has_campaign_allies)
                        || !enemy.health.vitals().is_alive()
                    {
                        return None;
                    }
                    let source = crate::amok::Candidate {
                        id: enemy.id(),
                        position: enemy.brain.position(),
                        alive: true,
                    };
                    let mut sight = enemy.brain.config().sight_range;
                    if enemy.blindness_remaining > 0.0 {
                        sight = sight.min(BLIND_SIGHT_DISTANCE_SQUARED.sqrt());
                    }
                    // A visible engaged Prismatic guard actively intercepts threats
                    // around the hero without forcing aggro through walls.
                    let guard = mirror_candidates[crate::mirror::PRISM];
                    if guard.alive
                        && perception.player_visible
                        && Vec2::new(
                            guard.position.x - player_position.x,
                            guard.position.y - player_position.y,
                        )
                        .length()
                            <= 4.0
                    {
                        if let Some(protector) =
                            crate::amok::target(source, sight.min(5.0), &[guard], collision)
                        {
                            return Some(protector);
                        }
                    }
                    if perception.player_visible && !enemy.amok.active() {
                        sight = sight.min(
                            Vec2::new(
                                source.position.x - player_position.x,
                                source.position.y - player_position.y,
                            )
                            .length(),
                        );
                    }
                    crate::amok::target(source, sight, &mirror_candidates, collision)
                        .or_else(|| crate::amok::target(source, sight, &campaign_allies, collision))
                });
                if let Some(rival) = rival {
                    perception.player_id = rival.id;
                    perception.player_position = rival.position;
                    perception.player_alive = true;
                    perception.player_visible = true;
                    perception.magic_bolt_path_clear = true;
                    // The supplied defense values belong to the hero, not the rival.
                    perception.player_defense_skill = 0;
                    perception.player_defense_roll_multiplier = 1.0;
                    perception.noise = None;
                }
                let panic = enemy.dread_remaining;
                if panic > 0.0 && enemy.health.vitals().is_alive() && player_alive {
                    let pos = enemy.brain.position();
                    let tile_distance = (pos.x.floor() - player_position.x.floor())
                        .abs()
                        .max((pos.y.floor() - player_position.y.floor()).abs());
                    let dread_visible = self.potion_timers[PotionTimer::MindVision as usize] > 0.0
                        || within_blind_sight(
                            player_position,
                            pos,
                            self.player_blindness_remaining,
                        ) && (sense.player_visible && tile_distance <= enemy.dread_sight
                            || self.magical_sight_remaining > 0.0 && tile_distance <= 12.0);
                    if tile_distance >= 6.0 && !dread_visible {
                        enemy.dread_remaining = 0.0;
                        enemy.dread_escaped = true;
                        enemy.health.sync_campaign_health(0, false);
                        enemy.brain.mark_dead();
                    }
                }
                let speed = enemy
                    .health
                    .status_effects()
                    .movement_multiplier()
                    .min((1.0 - 0.1 * enemy.icy_chill).max(0.5));
                let brain_frame =
                    if panic != 0.0 && enemy.health.vitals().is_alive() && player_alive {
                        enemy.dread_remaining =
                            panic.signum() * (panic.abs() - input.delta_seconds).max(0.0);
                        enemy.brain.advance_scroll_panic(
                            input.delta_seconds,
                            perception,
                            collision,
                            speed,
                            panic > 0.0,
                            player_position,
                        )
                    } else {
                        if !player_alive {
                            enemy.dread_remaining = 0.0;
                        }
                        enemy.brain.advance_with_speed_multiplier(
                            input.delta_seconds,
                            perception,
                            collision,
                            speed,
                        )
                    }
                    .map_err(FpsRuntimeError::Enemy)?;

                if let Some(event) = brain_frame.attack {
                    enemy_attacks.push(event);
                }
                let alive = enemy.health.vitals().is_alive();
                let visible = sense.player_visible
                    && alive
                    && within_blind_sight(
                        player_position,
                        brain_frame.position,
                        self.player_blindness_remaining,
                    );
                let dx = brain_frame.position.x - player_position.x;
                let dy = brain_frame.position.y - player_position.y;
                let scanned = alive
                    && !enemy.campaign_ally
                    && !visible
                    && (self.potion_timers[PotionTimer::MindVision as usize] > 0.0
                        || self.scanner_remaining > 0.0 && dx * dx + dy * dy <= 14.0 * 14.0
                        || self.magical_sight_remaining > 0.0
                            && Self::within_magical_sight(player_position, brain_frame.position));
                enemy_frames.push(FpsEnemyFrame {
                    enemy_id: enemy.id(),
                    health: enemy.health.vitals().hp(),
                    alive,
                    visible,
                    scanned,
                    brain: brain_frame,
                });
            }
        }
        if player_alive {
            self.tick_moon(input.delta_seconds, aim_ray, enemy_attacks);
        }
        for attack in enemy_attacks.drain(..) {
            if attack.damage == 0 {
                continue;
            }
            if self
                .enemies
                .iter()
                .any(|enemy| enemy.id() == attack.enemy_id && enemy.campaign_ally)
                && (attack.target_id == player_id
                    || self
                        .enemies
                        .iter()
                        .any(|enemy| enemy.id() == attack.target_id && enemy.campaign_ally))
            {
                continue;
            }
            let rival = if attack.target_id != player_id {
                let position = if let Some(index) = crate::mirror::slot(attack.target_id) {
                    self.mirrors[index].map(|image| image.position)
                } else {
                    self.enemies
                        .iter()
                        .find(|e| e.id() == attack.target_id && e.health.vitals().is_alive())
                        .map(|e| e.brain.position())
                };
                let Some(position) = position else {
                    continue;
                };
                Some(position)
            } else {
                None
            };
            if attack.style == EnemyAttackStyle::Projectile {
                let shooter = self
                    .enemies
                    .iter()
                    .find(|enemy| enemy.id() == attack.enemy_id)
                    .ok_or(FpsRuntimeError::MissingAttackSource {
                        enemy_id: attack.enemy_id,
                    })?;
                let shooter_position = shooter.brain.position();
                let shooter_config = shooter.brain.config();
                let origin_floor = collision.floor_height_at(shooter_position).unwrap_or(0.0);
                let target = rival.unwrap_or(player_position);
                let target_floor = collision
                    .floor_height_at(target)
                    .unwrap_or(self.player.floor_height());
                self.enemy_projectiles
                    .spawn_directed_with_hostile_damage(
                        DirectedProjectileShot {
                            source_id: attack.enemy_id,
                            origin: Vec3::new(
                                shooter_position.x,
                                shooter_position.y,
                                origin_floor + 0.8,
                            ),
                            target: Vec3::new(target.x, target.y, target_floor + 0.8),
                            damage: attack.damage,
                            max_distance: shooter_config.attack_range,
                            speed: shooter_config.projectile_speed,
                            on_hit_status_effect: attack.status_effect,
                        },
                        rival.is_some(),
                    )
                    .map_err(FpsRuntimeError::Projectile)?;
                continue;
            }

            let event = FpsDamageEvent::from(attack);
            if rival.is_some() {
                self.apply_hostile_hit(event, damage)?;
                continue;
            }
            let immune =
                attack.style == EnemyAttackStyle::MagicBolt && self.anti_magic_remaining > 0.0;
            let arcane_reduction = if !immune
                && attack.style == EnemyAttackStyle::MagicBolt
                && self.arcane_armor.level > 0
            {
                if let Some(boss) = self
                    .red_moon_boss()
                    .filter(|_| attack.enemy_id == red_moon::ID)
                {
                    // Use the saved encounter clock. The wolf has no generic
                    // AI slot and must not draw from the campaign's RNG.
                    self.arcane_armor
                        .backlash_reduction(u64::from(boss.time().to_bits()) ^ red_moon::ID)
                } else {
                    self.enemies
                        .iter_mut()
                        .find(|enemy| enemy.brain.id() == attack.enemy_id)
                        .map_or(0, |enemy| {
                            i32::from(
                                enemy
                                    .brain
                                    .normal_int_range(0, u16::from(self.arcane_armor.level)),
                            )
                        })
                }
            } else {
                0
            };
            let post_armor_multipliers: &[f32] = if self.player_status_effects.is_vulnerable() {
                &[1.33]
            } else {
                &[]
            };
            let armor_reductions = [self.physical_armor_reduction(event), arcane_reduction];
            let modifiers = DamageModifiers {
                immune,
                post_champion_reductions: &armor_reductions,
                pre_resistance_multipliers: self.challenge_damage_multipliers(),
                post_armor_multipliers,
                ..DamageModifiers::neutral()
            };
            let resolution = self
                .player_health
                .apply_damage_event(event, modifiers)
                .map_err(FpsRuntimeError::Damage)?;
            damage.push(FpsDamageFeedback::from_resolution(event, resolution));
            if self.cleansing_remaining <= 0.0 {
                if let Some(effect) = attack.status_effect {
                    if self.anti_magic_remaining <= 0.0 || !Self::anti_magic_resists_status(effect)
                    {
                        self.player_status_effects.apply(effect);
                    }
                }
            }
        }

        for hit in &damage[before_hostile_attacks..] {
            if hit.hp_after < hit.hp_before {
                if let Some(enemy) = self
                    .enemies
                    .iter_mut()
                    .find(|enemy| enemy.id() == hit.event.target_id)
                {
                    enemy.recover_from_dread();
                }
            }
        }

        // Campaign sync applies one HP delta per actor. Preserve the last
        // HP-changing source across ticks so a rival hit is never presented
        // as a hero hit solely because the victim survived.
        for hit in damage.iter().filter(|hit| hit.hp_after < hit.hp_before) {
            if let Some(target) = self
                .enemies
                .iter_mut()
                .find(|e| e.id() == hit.event.target_id)
            {
                target.siren_charm_remaining = (target.siren_charm_remaining - 5.0).max(0.0);
                target.last_rival_damage_source = (hit.event.source_id != player_id
                    && hit.event.source_id != 0)
                    .then_some(hit.event.source_id);
            }
        }
        for (enemy, frame) in self.enemies.iter().zip(enemy_frames.iter_mut()) {
            frame.health = enemy.health.vitals().hp();
            frame.alive = enemy.health.vitals().is_alive();
            frame.visible &= frame.alive;
            frame.scanned &= frame.alive;
        }
        if !self.player_health.vitals().is_alive() {
            self.lullaby.wake();
            self.scanner_remaining = 0.0;
            self.mirrors.fill(None);
            self.prism = crate::prism::Guard::default();
            self.player_blindness_remaining = 0.0;
            self.cleansing_remaining = 0.0;
            self.player_corrosion = Default::default();
            self.magical_sight_remaining = 0.0;
            self.anti_magic_remaining = 0.0;
            self.icy_touch_remaining = 0.0;
            self.barkskin = crate::barkskin::Barkskin::default();
            self.arcane_armor = Default::default();
            self.challenge = Default::default();
            self.reconcile_barrier(0, 0.0);
            self.potion_timers.fill(0.0);
            self.exotic_stamina_remaining = 0.0;
            self.aquatic_budget = 0;
            self.aquatic_fraction = 0.0;
            self.wand_recharge = ChargePulseClock::default();
            self.artifact_recharge = ChargePulseClock::default();
            self.parry = parry::Parry::default();
            self.cancel_uncommitted_cast();
        }
        let damage_taken = player_hp_before_step
            .saturating_sub(self.player_health.vitals().hp())
            .max(0)
            .min(u16::MAX as i32) as u16;
        if damage_taken > 0 {
            self.lullaby.wake();
            self.parry.break_streak();
        }
        self.stress.register_damage(damage_taken);
        // Recovery never masks damage feedback or revives a lethal hit.
        self.advance_aquatic_healing(collision, input.delta_seconds);

        let player_teleported = teleport_cast
            && self.player_health.vitals().is_alive()
            && self.finish_scroll(input.enemy_senses, collision);
        if player_teleported {
            self.advance_challenge(0.0, collision.cell_at(self.player.position()));
        }
        let aim_ray = if player_teleported {
            self.player.aim_ray().map_err(FpsRuntimeError::Controller)?
        } else {
            aim_ray
        };
        let projectile_frames = &mut buffers.projectile_frames;
        projectile_frames.clear();
        projectile_frames.extend_from_slice(self.enemy_projectiles.active());
        Ok(FpsRuntimeFrame {
            player_position: self.player.position(),
            player_yaw_radians: self.player.yaw_radians(),
            player_pitch_radians: self.player.pitch_radians(),
            player_hp: self.player_health.vitals().hp(),
            player_alive: self.player_health.vitals().is_alive(),
            rune_cast_marker,
            player_teleported,
            rune_fx: self.rune_fx,
            aim_ray,
            weapon: weapon_frame,
            aim_spread_multiplier,
            stress_intensity: self.stress.intensity(),
            suppression_intensity: self.suppression.intensity(),
            stamina_energy: self.stamina.energy(),
            adrenaline_intensity: self.adrenaline.intensity(),
            shot: first_target_impact,
            tracer,
            pellet_traces: std::mem::take(pellet_traces),
            projectile_impacts,
            projectiles: std::mem::take(projectile_frames),
            enemies: std::mem::take(enemy_frames),
            damage: std::mem::take(damage),
        })
    }
}

/// Tick real-time effects through the canonical target damage pipeline.
fn apply_corrosion_tick(
    effect: &mut crate::corrosive::CorrosiveExposure,
    target: &mut FpsTargetState,
    delta: f32,
    source_id: u64,
    environmental: &[f32],
    feedback: &mut Vec<FpsDamageFeedback>,
) -> Result<bool, FpsRuntimeError> {
    let Some(damage) = effect.step(delta, target.vitals().is_alive()) else {
        return Ok(false);
    };
    let event = FpsDamageEvent {
        source_id,
        target_id: target.target_id(),
        damage,
        kind: FpsDamageKind::Corrosion,
    };
    let result = target
        .apply_damage_event(
            event,
            DamageModifiers {
                pre_resistance_multipliers: environmental,
                ..DamageModifiers::neutral()
            },
        )
        .map_err(FpsRuntimeError::Damage)?;
    feedback.push(FpsDamageFeedback::from_resolution(event, result));
    Ok(result.target_died)
}

fn advance_realtime_status(
    target: &mut FpsTargetState,
    delta_seconds: f32,
    pre_resistance_multipliers: &[f32],
    damage: &mut Vec<FpsDamageFeedback>,
) -> Result<Option<u64>, FpsRuntimeError> {
    if !target.vitals().is_alive() {
        target.status_effects_mut().clear_all();
        return Ok(None);
    }
    let pulses = target
        .status_effects_mut()
        .advance(delta_seconds)
        .map_err(|_| FpsRuntimeError::Controller(ControllerError::InvalidDelta))?;
    for pulse in pulses.into_iter().flatten() {
        let event = FpsDamageEvent {
            source_id: pulse.source_id,
            target_id: target.target_id(),
            damage: pulse.damage,
            kind: match pulse.kind {
                StatusKind::Burning => FpsDamageKind::Burning,
                _ => FpsDamageKind::Poison,
            },
        };
        let resolution = target
            .apply_damage_event(
                event,
                DamageModifiers {
                    pre_resistance_multipliers,
                    ..DamageModifiers::neutral()
                },
            )
            .map_err(FpsRuntimeError::Damage)?;
        damage.push(FpsDamageFeedback::from_resolution(event, resolution));
        if resolution.target_died {
            target.status_effects_mut().clear_all();
            return Ok(Some(pulse.source_id));
        }
    }
    Ok(None)
}

/// Suppress living enemies close to the visible hitscan segment. The segment
/// ends at the first actor or blocking wall; the target actually hit is excluded.
fn suppress_enemies_near_shot_path(
    enemies: &mut [FpsEnemyUnit],
    ray: AimRay,
    max_range: f32,
    wall_distance: Option<f32>,
    first_impact: Option<ShotImpact>,
) {
    let Ok(direction) = ray.direction.normalized() else {
        return;
    };
    let mut segment_end = wall_distance.unwrap_or(max_range).min(max_range);
    if let Some(impact) = first_impact {
        segment_end = segment_end.min(impact.hit.distance);
    }
    if !segment_end.is_finite() || segment_end <= 0.0 {
        return;
    }

    const SUPPRESSION_MARGIN: f32 = 0.55;
    const RECOVERY_SECONDS: f32 = 0.42;
    let hit_target = first_impact.map(|impact| impact.hit.target_id);
    for enemy in enemies {
        if !enemy.is_living_hostile() || Some(enemy.id()) == hit_target {
            continue;
        }
        let hitbox = enemy.hitbox();
        let dx = hitbox.center.x - ray.origin.x;
        let dy = hitbox.center.y - ray.origin.y;
        let dz = hitbox.center.z - ray.origin.z;
        let along = dx * direction.x + dy * direction.y + dz * direction.z;
        if !(0.0..=segment_end).contains(&along) {
            continue;
        }

        let closest_x = ray.origin.x + direction.x * along;
        let closest_y = ray.origin.y + direction.y * along;
        let closest_z = ray.origin.z + direction.z * along;
        let offset_x = hitbox.center.x - closest_x;
        let offset_y = hitbox.center.y - closest_y;
        let offset_z = hitbox.center.z - closest_z;
        let radius = hitbox.radius + SUPPRESSION_MARGIN;
        let distance_squared = offset_x * offset_x + offset_y * offset_y + offset_z * offset_z;
        if distance_squared <= radius * radius {
            enemy.brain.apply_suppression(RECOVERY_SECONDS);
        }
    }
}

/// Apply a precision bonus when the confirmed hitscan point enters the
/// upper 28% of an enemy's vertical hit volume. This uses the exact same
/// wall-occluded hit result as ordinary damage, so it cannot bypass cover.
fn precision_headshot_damage(impact: ShotImpact, hitbox: CylinderHitbox) -> u16 {
    let head_threshold = hitbox.center.z + hitbox.half_height * 0.72;
    if impact.hit.point.z >= head_threshold {
        impact.damage.saturating_mul(2)
    } else {
        impact.damage
    }
}

fn player_hit_stagger_seconds(base_damage: u16, resolved_damage: u16) -> f32 {
    if resolved_damage > base_damage {
        0.28
    } else {
        0.16
    }
}

fn validate_senses(
    enemies: &[FpsEnemyUnit],
    senses: &[FpsEnemySense],
) -> Result<(), FpsRuntimeError> {
    // Android writes one entry per enemy in runtime order. Matching the
    // unique IDs established by FpsRuntime::new also rules out duplicates.
    if enemies.len() == senses.len()
        && enemies
            .iter()
            .zip(senses)
            .all(|(enemy, sense)| enemy.id() == sense.enemy_id)
    {
        return Ok(());
    }

    for (index, sense) in senses.iter().enumerate() {
        if !enemies.iter().any(|enemy| enemy.id() == sense.enemy_id) {
            return Err(FpsRuntimeError::UnknownEnemySense {
                enemy_id: sense.enemy_id,
            });
        }
        if senses[..index]
            .iter()
            .any(|previous| previous.enemy_id == sense.enemy_id)
        {
            return Err(FpsRuntimeError::DuplicateEnemySense {
                enemy_id: sense.enemy_id,
            });
        }
    }
    Ok(())
}

fn sense_for_enemy(senses: &[FpsEnemySense], index: usize, id: u64) -> FpsEnemySense {
    // Other hosts may omit or reorder records. Keep their ID-based lookup.
    senses
        .get(index)
        .filter(|sense| sense.enemy_id == id)
        .or_else(|| senses.iter().find(|sense| sense.enemy_id == id))
        .copied()
        .unwrap_or_default()
}

impl core::fmt::Display for FpsRuntimeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidHitbox { target_id } => {
                write!(f, "enemy {target_id} has an invalid FPS hitbox")
            }
            Self::EnemyHealthIdMismatch {
                enemy_id,
                health_id,
            } => write!(
                f,
                "enemy brain ID {enemy_id} does not match health target ID {health_id}"
            ),
            Self::DuplicateEntityId { entity_id } => {
                write!(f, "FPS world contains duplicate entity ID {entity_id}")
            }
            Self::MissingHitTarget { target_id } => {
                write!(f, "hitscan resolved unknown enemy target {target_id}")
            }
            Self::MissingAttackSource { enemy_id } => {
                write!(f, "enemy attack references unknown source {enemy_id}")
            }
            Self::UnknownEnemySense { enemy_id } => {
                write!(f, "perception snapshot references unknown enemy {enemy_id}")
            }
            Self::DuplicateEnemySense { enemy_id } => {
                write!(f, "perception snapshot contains duplicate enemy {enemy_id}")
            }
            Self::CampaignSnapshotMismatch { expected, actual } => write!(
                f,
                "campaign sync supplied {actual} enemy records for {expected} FPS actors"
            ),
            Self::EnemyAttackMultiplierCountMismatch { expected, actual } => write!(
                f,
                "enemy attack multiplier snapshot has {actual} entries; expected {expected}"
            ),
            Self::InvalidPlayerStatusEffectDuration => {
                f.write_str("campaign status-effect durations must be finite and non-negative")
            }
            Self::Controller(error) => write!(f, "player update failed: {error}"),
            Self::Combat(error) => write!(f, "weapon update failed: {error}"),
            Self::Projectile(error) => write!(f, "projectile simulation failed: {error}"),
            Self::Enemy(error) => write!(f, "enemy update failed: {error}"),
            Self::Damage(error) => write!(f, "damage update failed: {error}"),
            Self::Suppression(error) => write!(f, "suppression update failed: {error:?}"),
        }
    }
}

impl std::error::Error for FpsRuntimeError {}

#[cfg(test)]
mod tests {
    #[test]
    fn specialty_damage_is_conditional_and_does_not_stack() {
        use FieldTraining::*;
        for role in [LastRound, Marksman, LastStand, ControlledFire] {
            assert_eq!(role.damage(20, false, false, false, false), 20);
            assert_eq!(role.damage(u16::MAX, true, true, true, true), u16::MAX);
        }
        assert_eq!(LastRound.damage(32, false, true, false, false), 40);
        assert_eq!(Marksman.damage(52, true, false, false, false), 65);
        assert_eq!(LastStand.damage(100, false, false, false, true), 115);
        assert_eq!(ControlledFire.damage(18, false, false, true, false), 21);
        assert_eq!(FieldTraining::None.damage(20, true, true, true, true), 20);
    }

    #[test]
    fn precision_headshots_double_damage_only_in_upper_head_zone() {
        let hitbox = CylinderHitbox {
            target_id: 7,
            center: Vec3::new(2.0, 3.0, 1.0),
            radius: 0.3,
            half_height: 0.8,
        };
        let impact = ShotImpact {
            hit: crate::hitscan::HitscanHit {
                target_id: 7,
                distance: 2.0,
                point: Vec3::new(2.0, 3.0, 1.7),
            },
            damage: 18,
        };
        let head_damage = precision_headshot_damage(impact, hitbox);
        assert_eq!(head_damage, 36);
        assert_eq!(player_hit_stagger_seconds(impact.damage, head_damage), 0.28);

        let body_impact = ShotImpact {
            hit: crate::hitscan::HitscanHit {
                point: Vec3::new(2.0, 3.0, 1.5),
                ..impact.hit
            },
            ..impact
        };
        let body_damage = precision_headshot_damage(body_impact, hitbox);
        assert_eq!(body_damage, 18);
        assert_eq!(
            player_hit_stagger_seconds(body_impact.damage, body_damage),
            0.16
        );
    }

    #[test]
    fn precision_headshot_damage_saturates_instead_of_overflowing() {
        let hitbox = CylinderHitbox {
            target_id: 7,
            center: Vec3::new(0.0, 0.0, 1.0),
            radius: 0.3,
            half_height: 0.8,
        };
        let impact = ShotImpact {
            hit: crate::hitscan::HitscanHit {
                target_id: 7,
                distance: 1.0,
                point: Vec3::new(0.0, 0.0, 2.0),
            },
            damage: u16::MAX,
        };
        assert_eq!(precision_headshot_damage(impact, hitbox), u16::MAX);
    }

    use super::*;
    use crate::controller::{ControllerConfig, Vec2};
    use crate::enemy::{EnemyAttackStyle, EnemyConfig, EnemyMode};
    use crate::target_damage::{FpsDamageKind, FpsTargetState};
    use crate::weapon::AK47_GAMEPLAY_PROFILE;
    use dungeon_core::character_damage::CharacterVitals;

    const STEP: f32 = 1.0 / 120.0;
    const COMBAT: CombatProfile = CombatProfile {
        max_range: 12.0,
        damage: 18,
    };

    fn runtime(enemy_position: Vec2) -> FpsRuntime {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let brain = EnemyBrain::new(7, enemy_position, EnemyConfig::default()).unwrap();
        let health = FpsTargetState::new(7, CharacterVitals::new(40, 40));
        // The enemy volume overlaps the calibrated 0.55-unit bodycam aim origin.
        let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
        FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap()
    }

    fn open_collision() -> Vec<bool> {
        vec![false; 20 * 20]
    }

    fn input(
        delta_seconds: f32,
        trigger_held: bool,
        senses: &[FpsEnemySense],
        wall_distance: Option<f32>,
    ) -> FpsStepInput<'_> {
        FpsStepInput {
            delta_seconds,
            controls: ControlInput::default(),
            weapon: WeaponInput { trigger_held },
            aim_ray_override: None,
            wall_distance,
            muzzle_position: None,
            enemy_senses: senses,
            player_defense_skill: 5,
            player_defense_roll_multiplier: 1.0,
            enemy_attack_roll_multipliers: &[],
        }
    }

    #[test]
    fn scroll_animation_exclusively_owns_hands_even_after_receipt() {
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let book = IdentificationBook::seeded(71);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 10,
            })
            .unwrap();
        game.bind_consumables(
            book,
            &[Entry {
                item: Item {
                    id: 40,
                    kind: ItemKind::Scroll,
                    count: 2,
                },
                appearance,
            }],
        )
        .unwrap();
        let token = game.start_scroll(None, 9).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let magazine = game.weapon().magazine();
        while game.hands_busy() {
            assert!(game.start_reload().is_err());
            game.press_parry();
            let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
            assert!(frame.weapon.shot.is_none());
            assert!(game.parry_event().is_none());
            if frame.rune_cast_marker {
                assert!(game.acknowledge_scroll_receipt(token));
            }
        }
        assert_eq!(game.weapon().magazine(), magazine);
        assert!(game
            .step(input(STEP, true, &[], None), collision)
            .unwrap()
            .weapon
            .shot
            .is_some());
        assert_eq!(game.weapon().magazine(), magazine - 1);
    }

    #[test]
    fn wand_recharge_snapshot_preserves_phase_and_pending_credit_once() {
        let mut source = runtime(Vec2::new(18.0, 18.0));
        source.wand_recharge.refresh();
        source.wand_recharge.advance(1.75);
        let saved = source.player_effect_snapshot();
        let mut target = runtime(Vec2::new(18.0, 18.0));
        target.restore_player_effect_snapshot(&saved).unwrap();
        assert_eq!(target.poll_wand_recharge(), 1);
        assert_eq!(target.poll_wand_recharge(), 0);
        target.wand_recharge.advance(0.25);
        assert_eq!(target.poll_wand_recharge(), 1);
        let mut invalid = saved;
        invalid[FpsRuntime::BLINDNESS_EFFECT_SNAPSHOT_WORDS] = f64::INFINITY.to_bits();
        assert_eq!(
            target.restore_player_effect_snapshot(&invalid),
            Err(StatusError::InvalidSnapshot)
        );
        assert_eq!(target.poll_wand_recharge(), 0);
        target
            .restore_player_effect_snapshot(&saved[..FpsRuntime::BLINDNESS_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(target.poll_wand_recharge(), -1);
    }

    #[test]
    fn artifact_charge_clock_restores_separately_from_wand_and_legacy_packets() {
        let mut source = runtime(Vec2::new(2.0, 2.0));
        source.aquatic_budget = 17;
        source.aquatic_fraction = 0.25;
        source.artifact_recharge.refresh();
        source.artifact_recharge.advance(1.75);
        let words = source.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(2.0, 2.0));
        restored.restore_player_effect_snapshot(&words).unwrap();
        assert_eq!(restored.aquatic_budget, 17);
        assert_eq!(restored.aquatic_fraction, 0.25);
        assert_eq!(restored.poll_artifact_recharge(), 1);
        assert_eq!(restored.poll_artifact_recharge(), 0);
        assert_eq!(restored.poll_wand_recharge(), -1);
        restored.artifact_recharge.advance(0.25);
        assert_eq!(restored.poll_artifact_recharge(), 1);
        let mut corrupt = words;
        corrupt[corrupt.len() - 2] = f64::NAN.to_bits();
        assert!(restored.restore_player_effect_snapshot(&corrupt).is_err());
        restored
            .restore_player_effect_snapshot(&words[..FpsRuntime::AQUATIC_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(restored.aquatic_budget, 17);
        assert_eq!(restored.poll_artifact_recharge(), -1);
        restored
            .restore_player_effect_snapshot(&words[..FpsRuntime::STAMINA_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(restored.poll_artifact_recharge(), -1);
    }

    #[test]
    fn wand_recharge_has_30_lossless_quarter_charge_pulses_and_does_not_stack() {
        let mut timer = super::ChargePulseClock::default();
        assert_eq!(timer.poll(), -1);
        timer.refresh();
        timer.advance(0.75);
        assert_eq!(timer.poll(), 0);
        timer.refresh();
        timer.advance(0.25);
        assert_eq!(timer.poll(), 1);
        assert_eq!(timer.poll(), 0);
        let mut count = 1;
        for _ in 0..(29 * 120) {
            timer.advance(1.0 / 120.0);
            let pulses = timer.poll();
            assert!(pulses >= 0);
            count += pulses;
        }
        assert_eq!(count, 30);
        assert_eq!(timer.poll(), -1);
    }

    #[test]
    fn magic_mapping_marks_occluded_nearby_living_enemies_only_until_expiry() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(71);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 7,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 42,
                kind: ItemKind::Scroll,
                count: 1,
            },
            appearance,
        };
        let map = vec![false; 30 * 30];
        let collision = GridCollision::new(30, 30, &map).unwrap();
        let mut game = runtime(Vec2::new(18.5, 18.5));
        game.bind_consumables(book, &[entry]).unwrap();
        let token = game.start_scroll(None, 9).unwrap();
        for _ in 0..53 {
            let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!frame.enemies[0].scanned);
            assert!(game.scroll_receipt().is_none());
        }
        let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert_eq!(game.scroll_receipt().unwrap().token, token);
        assert!(frame.enemies[0].scanned);
        assert!(!frame.enemies[0].visible);
        assert_eq!(game.scanner_remaining(), 5.0);
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert!(frame.enemies[0].visible);
        assert!(!frame.enemies[0].scanned);
        game.enemies[0]
            .brain
            .sync_campaign_position(Vec2::new(27.5, 27.5))
            .unwrap();
        let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(!frame.enemies[0].scanned);
        game.enemies[0]
            .sync_campaign_state(Vec2::new(18.5, 18.5), 0, false)
            .unwrap();
        let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(!frame.enemies[0].scanned);
        for _ in 0..601 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert_eq!(game.scanner_remaining(), 0.0);
        let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(!frame.enemies[0].scanned);
    }

    #[test]
    fn lullaby_snapshot_round_trips_sleep_and_rejects_corruption_atomically() {
        let mut game = runtime(Vec2::new(18.5, 18.5));
        game.lullaby.apply();
        game.lullaby.advance(6.25);
        game.apply_status_effect(1, StatusKind::Haste, 9.0, 0, 1)
            .unwrap();
        let saved = game.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(18.5, 18.5));
        restored.restore_player_effect_snapshot(&saved).unwrap();
        assert_eq!(restored.lullaby_timers(), [0.0, 6.75]);
        assert_eq!(restored.player_effect_snapshot(), saved);
        let n = crate::status_effects::STATUS_SNAPSHOT_WORDS;
        for corrupt in [f64::NAN, -1.0, 14.0, f64::INFINITY] {
            let mut bad = saved;
            bad[n] = corrupt.to_bits();
            assert_eq!(
                restored.restore_player_effect_snapshot(&bad),
                Err(StatusError::InvalidSnapshot)
            );
            assert_eq!(restored.player_effect_snapshot(), saved);
        }
        restored
            .restore_player_effect_snapshot(&saved[..n])
            .unwrap();
        assert_eq!(restored.lullaby_timers(), [0.0, 0.0]);
        assert!(restored
            .player_realtime_status()
            .is_active(StatusKind::Haste));
    }

    #[test]
    fn lullaby_commits_once_blocks_sleeping_controls_and_wakes_on_campaign_damage() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(71);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 6,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 41,
                kind: ItemKind::Scroll,
                count: 2,
            },
            appearance,
        };
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(18.5, 18.5));
        game.set_enemy_terror_vulnerable(0, true);
        game.bind_consumables(book, &[entry]).unwrap();
        let token = game.start_scroll(None, 9).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        for _ in 0..53 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert_eq!(game.lullaby_timers(), [0.0, 0.0]);
            assert!(game.scroll_receipt().is_none());
        }
        game.step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert_eq!(game.lullaby_timers(), [5.0, 0.0]);
        assert_eq!(game.scroll_receipt().unwrap().consumed.remaining_count, 1);
        assert!(game.acknowledge_scroll_receipt(token));
        for _ in 0..601 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
        }
        assert!(game.lullaby_timers()[1] > 7.9);
        assert!(game.enemies[0].brain.asleep());
        let position = game.player.position();
        let magazine = game.weapon.magazine();
        let mut blocked = input(STEP, true, &senses, None);
        blocked.controls.move_forward = 1.0;
        game.step(blocked, collision).unwrap();
        assert_eq!(game.player.position(), position);
        assert_eq!(game.weapon.magazine(), magazine);
        assert!(game.start_reload().is_err());
        assert!(game.start_scroll(None, 10).is_err());
        let enemy_position = game.enemies[0].brain.position();
        game.sync_campaign_snapshot(position, 99, true, &[(enemy_position, 39, true)])
            .unwrap();
        assert_eq!(game.lullaby_timers(), [0.0, 0.0]);
        assert!(!game.enemies[0].brain.asleep());
        assert_eq!(game.tactical_slot.selected().unwrap().count, 1);
    }

    #[test]
    fn teleport_scroll_is_atomic_reachable_and_avoids_campaign_hazards() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(71);
        let identity = Identity {
            family: Family::Scroll,
            code: 5,
        };
        let appearance = book.appearance(identity).unwrap();
        let entry = Entry {
            item: Item {
                id: 40,
                kind: ItemKind::Scroll,
                count: 2,
            },
            appearance,
        };
        // A wall splits the map into disconnected halves. Only one safe
        // candidate remains: all other floor cells are occupied or hazardous.
        let mut map = open_collision();
        for y in 0..20 {
            map[y * 20 + 12] = true;
        }
        let passable: Vec<_> = map.iter().map(|&v| !v).collect();
        let mut tiles = vec![1; 400];
        let mut avoid = vec![false; 400];
        let safe = 10 * 20 + 6;
        let mut occupied = Vec::new();
        for (cell, tile) in tiles.iter_mut().enumerate() {
            if cell != safe && cell != 210 {
                if cell % 2 == 0 {
                    occupied.push(cell);
                } else {
                    *tile = 17;
                }
            }
        }
        avoid[209] = true;
        let collision = GridCollision::new(20, 20, &map)
            .unwrap()
            .with_teleport_policy(&passable, &avoid, &tiles, &occupied)
            .unwrap();
        let mut game = runtime(Vec2::new(18.5, 10.5));
        game.bind_consumables(book, &[entry]).unwrap();
        let token = game.start_scroll(None, 9).unwrap();
        for _ in 0..53 {
            let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
            assert!(!frame.player_teleported);
            assert!(game.scroll_receipt().is_none());
        }
        let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
        assert!(frame.player_teleported);
        assert_eq!(frame.player_position, Vec2::new(6.5, 10.5));
        assert_eq!(frame.aim_ray.origin.x, 6.5);
        assert_eq!(game.player.velocity(), Vec2::default());
        assert_eq!(game.scroll_receipt().unwrap().consumed.remaining_count, 1);
        assert!(game.acknowledge_scroll_receipt(token));
        for _ in 0..150 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }

        // The only reachable legal landing is now occupied. No side effect,
        // item debit or identity reveal is allowed for a failed cast.
        let mut fresh = runtime(Vec2::new(18.5, 10.5));
        fresh.bind_consumables(book, &[entry]).unwrap();
        occupied.push(safe);
        let collision = GridCollision::new(20, 20, &map)
            .unwrap()
            .with_teleport_policy(&passable, &avoid, &tiles, &occupied)
            .unwrap();
        fresh.start_scroll(None, 9).unwrap();
        for _ in 0..54 {
            assert!(
                !fresh
                    .step(input(STEP, false, &[], None), collision)
                    .unwrap()
                    .player_teleported
            );
        }
        assert!(fresh.scroll_receipt().is_none());
        assert_eq!(fresh.selected_consumable(), Some((appearance, None)));
        assert_eq!(fresh.tactical_slot().selected().unwrap().count, 2);
        assert!(fresh.tactical_slot().pending().is_none());
    }

    #[test]
    fn divination_commits_a_separate_typed_receipt_on_the_rune_marker() {
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let book = IdentificationBook::seeded(83);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 1,
            })
            .unwrap();
        let ordinary = Entry {
            item: Item {
                id: 64,
                kind: ItemKind::Scroll,
                count: 2,
            },
            appearance,
        };
        game.bind_consumables(book, &[ordinary]).unwrap();
        assert_eq!(ExoticScrollKind::try_from(255), Err(UseError::Unsupported));
        assert_eq!(
            game.start_exotic_scroll(ExoticScrollKind::Divination, appearance.label, 2, 6),
            Err(UseError::InvalidBinding)
        );
        assert_eq!(game.selected_consumable(), Some((appearance, None)));
        let visual = 12 + appearance.label;
        let canceled = game
            .start_exotic_scroll(ExoticScrollKind::Divination, visual, 2, 6)
            .unwrap();
        assert!(game.cancel_identify_scroll(canceled));
        assert!(!game.has_committed_consumable(canceled));
        let token = game
            .start_exotic_scroll(ExoticScrollKind::Divination, visual, 2, 6)
            .unwrap();
        assert_ne!(token, canceled);
        for _ in 0..53 {
            let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!frame.rune_cast_marker);
            assert!(!game.has_committed_consumable(token));
            assert!(game.exotic_scroll_receipt().is_none());
        }
        let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(frame.rune_cast_marker);
        assert!(game.has_committed_consumable(token));
        assert!(game.scroll_receipt().is_none());
        assert_eq!(
            game.exotic_scroll_receipt(),
            Some(ExoticScrollReceipt {
                token,
                kind: ExoticScrollKind::Divination,
                remaining_count: 1
            })
        );
        assert!(!game.cancel_identify_scroll(token));
        assert!(!game.acknowledge_scroll_receipt(canceled));
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));
        for _ in 0..180 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        game.bind_consumables(book, &[ordinary]).unwrap();
        assert_eq!(game.selected_consumable(), Some((appearance, None)));
        assert_eq!(game.start_scroll(None, 6), Err(UseError::TargetRequired));
    }

    #[test]
    fn blindness_before_the_cast_marker_retains_standard_and_exotic_scrolls() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(83);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 7, // Magic Mapping
            })
            .unwrap();
        let item = Item {
            id: 64,
            kind: ItemKind::Scroll,
            count: 2,
        };
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for exotic in [false, true] {
            let mut game = runtime(Vec2::new(18.0, 18.0));
            let token = if exotic {
                game.start_exotic_scroll(ExoticScrollKind::Divination, 16, item.count, 6)
                    .unwrap()
            } else {
                game.bind_consumables(book, &[Entry { item, appearance }])
                    .unwrap();
                game.start_scroll(None, 6).unwrap()
            };
            for _ in 0..53 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
            }
            assert!(game.restore_player_blindness_remaining(1.0));
            let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!frame.rune_cast_marker);
            assert!(game.rune_fx().is_none());
            assert!(!game.has_committed_consumable(token));
            assert!(game.tactical_slot().pending().is_none());
            assert_eq!(game.tactical_slot().entries()[0].unwrap().count, item.count);
            if !exotic {
                assert_eq!(game.selected_consumable(), Some((appearance, None)));
                assert_eq!(game.scanner_remaining, 0.0);
            }
        }
    }

    #[test]
    fn incapacitation_on_contact_retains_regular_and_exotic_consumables() {
        use crate::tactical_slot::{Item, ItemKind};
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let book = IdentificationBook::seeded(83);
        for drink in [false, true] {
            for exotic in [false, true] {
                let mut game = runtime(Vec2::new(18.0, 18.0));
                game.player_health.sync_campaign_health(10, true);
                let (family, code, kind) = if drink {
                    (Family::Potion, 1, ItemKind::Potion)
                } else {
                    (Family::Scroll, 7, ItemKind::Scroll)
                };
                let appearance = book.appearance(Identity { family, code }).unwrap();
                if !exotic {
                    game.bind_consumables(
                        book,
                        &[Entry {
                            item: Item {
                                id: 64,
                                kind,
                                count: 2,
                            },
                            appearance,
                        }],
                    )
                    .unwrap();
                }
                let token = match (drink, exotic) {
                    (false, false) => game.start_scroll(None, 6),
                    (false, true) => {
                        game.start_exotic_scroll(ExoticScrollKind::Divination, 16, 2, 6)
                    }
                    (true, false) => game.start_drink(false, 1),
                    (true, true) => game.start_exotic_drink(ExoticDrinkKind::Stamina, 4, 2),
                }
                .unwrap();
                for _ in 0..if drink { 59 } else { 53 } {
                    game.step(input(STEP, false, &[], None), collision).unwrap();
                }
                // Already paralyzed at the start of the marker/contact tick;
                // this short status would expire before the animation advances.
                game.apply_potion_timer(PotionTimer::Paralysis, STEP * 0.5);
                let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
                assert!(!frame.rune_cast_marker);
                assert!(!game.incapacitated());
                assert!(game.rune_fx().is_none());
                assert!(game.drink_fx().is_none());
                assert!(!game.has_committed_consumable(token));
                assert!(game.tactical_slot().pending().is_none());
                assert_eq!(game.tactical_slot().selected().unwrap().count, 2);
                assert_eq!(game.player_health.vitals().hp(), 10);
                assert_eq!(game.scanner_remaining(), 0.0);
                assert_eq!(game.exotic_stamina_remaining(), 0.0);
                if !exotic {
                    assert_eq!(game.selected_consumable(), Some((appearance, None)));
                }
            }
        }
    }

    #[test]
    fn foresight_receipt_is_distinct_from_magic_mapping_and_divination() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let token = game
            .start_exotic_scroll(ExoticScrollKind::Foresight, 18, 1, 9)
            .unwrap();
        for _ in 0..53 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!game.has_committed_consumable(token));
        }
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert_eq!(
            game.exotic_scroll_receipt(),
            Some(ExoticScrollReceipt {
                token,
                kind: ExoticScrollKind::Foresight,
                remaining_count: 0
            })
        );
        assert!(game.scroll_receipt().is_none());
        assert_eq!(game.scanner_remaining(), 0.0);
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));
    }

    #[test]
    fn identify_scroll_commits_at_rune_marker_and_receipt_survives_catchup() {
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let book = IdentificationBook::seeded(77);
        let source = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 1,
            })
            .unwrap();
        let target = book
            .appearance(Identity {
                family: Family::Potion,
                code: 6,
            })
            .unwrap();
        let entries = [
            Entry {
                item: Item {
                    id: 40,
                    kind: ItemKind::Scroll,
                    count: 1,
                },
                appearance: source,
            },
            Entry {
                item: Item {
                    id: 41,
                    kind: ItemKind::Potion,
                    count: 2,
                },
                appearance: target,
            },
        ];
        game.bind_consumables(book, &entries).unwrap();
        game.apply_status_effect(1, StatusKind::Invisibility, 5.0, 0, 1)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Haste, 5.0, 0, 1)
            .unwrap();
        let canceled = game.start_identify_scroll(target, 9).unwrap();
        assert!(game.cancel_identify_scroll(canceled));
        assert!(game
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));
        assert!(game.scroll_receipt().is_none());
        assert_eq!(game.selected_consumable(), Some((source, None)));
        let token = game.start_identify_scroll(target, 9).unwrap();
        assert_ne!(token, canceled);
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..FpsEnemySense::default()
        }];
        for _ in 0..53 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert!(game.scroll_receipt().is_none());
            assert!(game
                .player_realtime_status()
                .is_active(StatusKind::Invisibility));
        }
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert!(frame.rune_cast_marker);
        assert!(!game
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));
        assert!(game.player_realtime_status().is_active(StatusKind::Haste));
        let receipt = game.scroll_receipt().unwrap();
        assert_eq!(receipt.token, token);
        assert_eq!(receipt.consumed.remaining_count, 0);
        assert_eq!(receipt.identified, target);
        assert!(game
            .identification_book()
            .unwrap()
            .inspect(target)
            .is_some());
        for _ in 0..150 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
        }
        assert_eq!(game.scroll_receipt(), Some(receipt));
        assert!(!game.acknowledge_scroll_receipt(canceled));
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));
    }

    #[test]
    fn upgrade_and_remove_curse_clear_native_degrade_only_on_campaign_confirmation() {
        use crate::tactical_slot::{Item, ItemKind};
        for identity in [0, 2] {
            let book = IdentificationBook::seeded(12);
            let appearance = book
                .appearance(Identity {
                    family: Family::Scroll,
                    code: identity,
                })
                .unwrap();
            let entry = Entry {
                item: Item {
                    id: 36,
                    kind: ItemKind::Scroll,
                    count: 1,
                },
                appearance,
            };
            let map = open_collision();
            let collision = GridCollision::new(20, 20, &map).unwrap();
            for accepted in [false, true] {
                let mut game = runtime(Vec2::new(18.0, 18.0));
                game.player_status_effects.apply(EnemyStatusEffect::Degrade);
                game.player_status_effects.apply(EnemyStatusEffect::Hex);
                game.bind_consumables(book, &[entry]).unwrap();
                let token = game.start_campaign_target_scroll(7).unwrap();
                assert!(!game.confirm_campaign_cleanse(token));
                for _ in 0..54 {
                    game.step(input(STEP, false, &[], None), collision).unwrap();
                }
                assert!(game.has_committed_consumable(token));
                assert!(!game.confirm_campaign_cleanse(token + 1));
                assert!(game.player_status_effect_remaining(EnemyStatusEffect::Degrade) > 0.0);
                if accepted {
                    assert!(game.confirm_campaign_cleanse(token));
                    assert_eq!(
                        game.player_status_effect_remaining(EnemyStatusEffect::Degrade),
                        0.0
                    );
                } else {
                    assert!(game.acknowledge_scroll_receipt(token));
                    assert!(game.player_status_effect_remaining(EnemyStatusEffect::Degrade) > 0.0);
                }
                assert!(!game.confirm_campaign_cleanse(token));
                assert!(game.player_status_effect_remaining(EnemyStatusEffect::Hex) > 0.0);
            }
        }
    }

    #[test]
    fn campaign_death_cancels_pending_scroll_but_preserves_committed_receipt() {
        use crate::tactical_slot::{Item, ItemKind};
        let position = Vec2::new(18.0, 18.0);
        let book = IdentificationBook::seeded(71);
        let source = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 10,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 40,
                kind: ItemKind::Scroll,
                count: 2,
            },
            appearance: source,
        };
        let mut game = runtime(position);
        game.bind_consumables(book, &[entry]).unwrap();
        let canceled = game.start_scroll(None, 9).unwrap();
        let player = game.player.position();
        let enemies = [(position, 40, true)];
        game.sync_campaign_snapshot(player, 0, false, &enemies)
            .unwrap();
        assert!(game.rune_fx().is_none());
        assert!(game.tactical_slot().pending().is_none());
        assert!(game.scroll_receipt().is_none());
        assert_eq!(game.tactical_slot().selected().unwrap().count, 2);
        assert_eq!(game.identification_book().unwrap().inspect(source), None);

        game.sync_campaign_snapshot(player, 100, true, &enemies)
            .unwrap();
        let token = game.start_scroll(None, 9).unwrap();
        assert_ne!(token, canceled);
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        let receipt = game.scroll_receipt().unwrap();
        assert_eq!(receipt.token, token);
        assert_eq!(receipt.consumed.remaining_count, 1);

        game.sync_campaign_snapshot(player, 0, false, &enemies)
            .unwrap();
        assert!(game.rune_fx().is_none());
        assert_eq!(game.scroll_receipt(), Some(receipt));
        assert!(!game.acknowledge_scroll_receipt(canceled));
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));
    }

    #[test]
    fn blindness_snapshot_keeps_legacy_words_and_rejects_bad_duration() {
        let mut source = runtime(Vec2::new(18.0, 18.0));
        assert!(source.restore_player_blindness_remaining(6.5));
        let saved = source.player_effect_snapshot();
        let mut target = runtime(Vec2::new(18.0, 18.0));
        target.restore_player_effect_snapshot(&saved).unwrap();
        assert_eq!(target.player_blindness_remaining(), 6.5);
        let mut invalid = saved;
        invalid[FpsRuntime::POTION_EFFECT_SNAPSHOT_WORDS] = u64::from(f32::NAN.to_bits());
        assert_eq!(
            target.restore_player_effect_snapshot(&invalid),
            Err(StatusError::InvalidSnapshot)
        );
        assert_eq!(target.player_blindness_remaining(), 6.5);
        target
            .restore_player_effect_snapshot(&saved[..FpsRuntime::POTION_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(target.player_blindness_remaining(), 0.0);
    }

    #[test]
    fn psionic_blast_uses_real_resistance_and_durable_self_damage_receipt() {
        for visible in [true, false] {
            let mut game = runtime(Vec2::new(10.0, 13.0));
            let map = open_collision();
            let collision = GridCollision::new(20, 20, &map).unwrap();
            let senses = [FpsEnemySense {
                enemy_id: 7,
                player_visible: visible,
                ..FpsEnemySense::default()
            }];
            let hp = game.enemies[0].health.vitals().hp();
            let hero = game.player_health.vitals();
            let token = game
                .start_psionic_scroll(18, 2, 7, &[1.0, 0.5, 1.0])
                .unwrap();
            for _ in 0..53 {
                game.step(input(STEP, false, &senses, None), collision)
                    .unwrap();
                assert_eq!(game.player_health.vitals().hp(), hero.hp());
            }
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert_eq!(game.exotic_scroll_receipt().unwrap().token, token);
            assert_eq!(game.exotic_scroll_receipt().unwrap().remaining_count, 1);
            assert_eq!(
                game.enemies[0].health.vitals().hp(),
                if visible { hp / 2 } else { hp }
            );
            assert_eq!(game.enemies[0].blindness_remaining, 0.0);
            assert_eq!(
                game.player_health.vitals().hp(),
                hero.hp() - if visible { 45 } else { 50 }
            );
            assert!(game.player_blindness_remaining > 9.0);
            assert!(
                game.player_status_effects
                    .remaining_seconds(EnemyStatusEffect::Weakness)
                    > 99.0
            );
        }
    }

    #[test]
    fn retribution_commits_damage_and_blindness_only_at_the_cast_marker() {
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let book = IdentificationBook::seeded(88);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 9,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 45,
                kind: ItemKind::Scroll,
                count: 1,
            },
            appearance,
        };
        game.bind_consumables(book, &[entry]).unwrap();
        let token = game.start_scroll(None, 4).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        let hp = game.enemies[0].health.vitals().hp();
        for _ in 0..53 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert_eq!(game.player_blindness_remaining(), 0.0);
            assert_eq!(game.enemies[0].health.vitals().hp(), hp);
        }
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert!(frame
            .damage
            .iter()
            .any(|feedback| feedback.event.target_id == 7));
        assert!(game.enemies[0].health.vitals().hp() < hp);
        assert_eq!(
            game.enemies[0].blindness_remaining,
            RETRIBUTION_BLIND_SECONDS
        );
        assert_eq!(game.player_blindness_remaining(), RETRIBUTION_BLIND_SECONDS);
        assert!(game
            .player_status_effects
            .is_active(EnemyStatusEffect::Weakness));
        assert_eq!(game.scroll_receipt().unwrap().token, token);
        assert!(game.acknowledge_scroll_receipt(token));
        assert_eq!(game.start_scroll(None, 0), Err(UseError::Unsupported));
        assert!(!game.restore_player_blindness_remaining(f32::NAN));
        assert_eq!(retribution_damage(100, 100, 50, 50), 5);
        assert_eq!(retribution_damage(10, 100, 50, 50), 50);
        assert!(!within_blind_sight(
            Vec2::new(10., 10.),
            Vec2::new(10., 13.),
            1.
        ));
        assert!(within_blind_sight(
            Vec2::new(10., 10.),
            Vec2::new(11., 11.),
            1.
        ));
    }

    #[test]
    fn prism_typed_marker_unlocks_a_saved_dormant_multi_hit_reserve() {
        let mut game = runtime(Vec2::new(12.5, 14.5));
        game.player
            .sync_campaign_position(Vec2::new(2.5, 2.5))
            .unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let token = game
            .start_exotic_scroll(ExoticScrollKind::PrismaticImage, 16, 1, 5)
            .unwrap();
        for _ in 0..53 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!game.renew_prism(token, 6));
        }
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(game.renew_prism(token, 6));
        assert!(!game.renew_prism(token, 6));
        assert_eq!(game.prism_render(), (25.0, None));
        let event = FpsDamageEvent {
            source_id: 7,
            target_id: crate::mirror::id(crate::mirror::PRISM),
            damage: 3,
            kind: FpsDamageKind::EnemyMelee,
        };
        game.mirrors[crate::mirror::PRISM] =
            Some(crate::mirror::Image::new(Vec2::new(3.5, 2.5), true));
        game.apply_hostile_hit(event, &mut Vec::new()).unwrap();
        assert_eq!(game.prism.hp(), 22.0);
        assert!(game.mirrors[crate::mirror::PRISM].is_some());
        let mut restored = runtime(Vec2::new(12.5, 14.5));
        restored
            .restore_player_effect_snapshot(&game.player_effect_snapshot())
            .unwrap();
        assert_eq!(restored.prism_render(), (22.0, None));
        assert_eq!(restored.mirror_render_positions(), [None; 2]);
    }

    #[test]
    fn mirror_cast_spawns_two_real_allies_whose_strike_draws_hostile_damage() {
        use crate::tactical_slot::{Item, ItemKind};
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for style in [
            EnemyAttackStyle::Melee,
            EnemyAttackStyle::MagicBolt,
            EnemyAttackStyle::Projectile,
        ] {
            let mut game = runtime(Vec2::new(12.5, 14.5));
            game.player
                .sync_campaign_position(Vec2::new(2.5, 2.5))
                .unwrap();
            game.enemies[0].brain = EnemyBrain::new(
                7,
                Vec2::new(12.5, 14.5),
                EnemyConfig {
                    sight_range: 8.0,
                    attack_range: 3.8,
                    melee_range: if style == EnemyAttackStyle::Melee {
                        1.0
                    } else {
                        0.35
                    },
                    attack_style: style,
                    attack_windup_seconds: 0.02,
                    attack_damage: 3,
                    projectile_speed: 8.0,
                    on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
                    ..EnemyConfig::default()
                },
            )
            .unwrap();
            let book = IdentificationBook::seeded(77);
            let appearance = book
                .appearance(Identity {
                    family: Family::Scroll,
                    code: 3,
                })
                .unwrap();
            game.bind_consumables(
                book,
                &[Entry {
                    item: Item {
                        id: 62,
                        kind: ItemKind::Scroll,
                        count: 1,
                    },
                    appearance,
                }],
            )
            .unwrap();
            let token = game.start_scroll(None, 9).unwrap();
            for _ in 0..53 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
                assert_eq!(game.mirror_render_positions(), [None; 2]);
            }
            game.step(input(STEP, false, &[], None), collision).unwrap();
            assert_eq!(game.scroll_receipt().unwrap().token, token);
            assert!(game.mirrors[..crate::mirror::COUNT]
                .iter()
                .all(|image| image.is_some_and(|image| !image.revealed)));
            assert!(game.mirrors[crate::mirror::PRISM].is_none());
            // Put one of the spawned allies into striking distance. Their other
            // real spawn still occupies its original slot and must survive.
            game.mirrors[0].as_mut().unwrap().position = Vec2::new(13.25, 14.5);
            let enemy_hp = game.enemies[0].health.vitals().hp();
            let hero_hp = game.player_health.vitals().hp();
            for _ in 0..16 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
                if game.enemies[0].health.vitals().hp() < enemy_hp {
                    break;
                }
            }
            assert_eq!(game.enemies[0].health.vitals().hp(), enemy_hp - 2);
            assert!(game.mirrors[0].unwrap().revealed);
            for _ in 0..180 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
                if game.mirrors[0].is_none() {
                    break;
                }
            }
            assert!(
                game.mirrors[0].is_none(),
                "{style:?} attack did not hit the revealed ally"
            );
            assert!(game.mirrors[1].is_some());
            assert_eq!(game.player_health.vitals().hp(), hero_hp);
            assert!(!game
                .player_status_effects
                .is_active(EnemyStatusEffect::Cripple));
        }
    }

    #[test]
    fn siren_receipt_rejects_stale_targets_and_charms_conversion_immune_enemy() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(12.5, 14.5));
        let token = game
            .start_exotic_scroll(ExoticScrollKind::SirensSong, 13, 1, 44)
            .unwrap();
        for _ in 0..53 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(!game.commit_sirens_song(token, 0, &[2], &[true]));
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(!game.commit_sirens_song(token, 0, &[2], &[false]));
        assert!(!game.commit_sirens_song(token, 1, &[2], &[true]));
        assert!(game.commit_sirens_song(token, 0, &[2], &[true]));
        assert!(!game.commit_sirens_song(token, 0, &[1], &[true]));
        assert!(!game.enemies[0].campaign_ally());
        assert_eq!(game.enemies[0].siren_charm_remaining, 10.0);
        for _ in 0..120 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!((game.enemies[0].siren_charm_remaining - 9.0).abs() < 0.001);
    }

    #[test]
    fn converted_actor_retains_real_health_and_fights_hostiles_not_hero() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(12.5, 14.5));
        game.player
            .sync_campaign_position(Vec2::new(11.5, 14.5))
            .unwrap();
        let config = EnemyConfig {
            sight_range: 8.0,
            attack_range: 2.0,
            melee_range: 1.0,
            attack_style: EnemyAttackStyle::Melee,
            attack_windup_seconds: 0.025,
            attack_damage: 3,
            move_speed: 0.01,
            ..EnemyConfig::default()
        };
        game.enemies[0].brain = EnemyBrain::new(7, Vec2::new(12.5, 14.5), config).unwrap();
        game.enemies.push(
            FpsEnemyUnit::new(
                EnemyBrain::new(8, Vec2::new(13.25, 14.5), config).unwrap(),
                FpsTargetState::new(8, CharacterVitals::new(120, 120)),
                0.4,
                0.68,
                0.8,
            )
            .unwrap(),
        );
        assert!(game.set_campaign_enemy_ally(0, true));
        assert!(game.enemies[0].campaign_ally());
        assert!(game.enemies[0].health.vitals().is_alive());
        assert!(!game.set_campaign_enemy_ally(2, true));
        let hero_hp = game.player_health().vitals().hp();
        let mut ally_struck = false;
        let mut hostile_struck = false;
        let senses = [7, 8].map(|id| FpsEnemySense {
            enemy_id: id,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        });
        for _ in 0..120 {
            let frame = game
                .step(input(STEP, false, &senses, None), collision)
                .unwrap();
            for hit in &frame.damage {
                ally_struck |= hit.event.source_id == 7 && hit.event.target_id == 8;
                hostile_struck |= hit.event.source_id == 8 && hit.event.target_id == 7;
            }
            if ally_struck && hostile_struck {
                break;
            }
        }
        assert!(ally_struck && hostile_struck);
        assert_eq!(game.player_health().vitals().hp(), hero_hp);
    }

    #[test]
    fn rage_cast_retargets_real_melee_and_projectiles_without_hero_debuffs() {
        use crate::tactical_slot::{Item, ItemKind};
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for style in [
            EnemyAttackStyle::Melee,
            EnemyAttackStyle::Projectile,
            EnemyAttackStyle::MagicBolt,
        ] {
            let mut game = runtime(Vec2::new(12.0, 14.0));
            game.player
                .sync_campaign_position(Vec2::new(2.0, 2.0))
                .unwrap();
            let shooter = Vec2::new(12.0, 14.0);
            let rival_x = if style == EnemyAttackStyle::Melee {
                13.0
            } else {
                15.0
            };
            game.enemies[0].brain = EnemyBrain::new(
                7,
                shooter,
                EnemyConfig {
                    sight_range: 8.0,
                    attack_range: if style == EnemyAttackStyle::Melee {
                        1.25
                    } else {
                        3.8
                    },
                    melee_range: 0.7,
                    attack_style: style,
                    attack_windup_seconds: 0.02,
                    attack_damage: 3,
                    projectile_speed: 8.0,
                    on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
                    ..EnemyConfig::default()
                },
            )
            .unwrap();
            game.enemies.push(
                FpsEnemyUnit::new(
                    EnemyBrain::new(
                        8,
                        Vec2::new(rival_x, 14.0),
                        EnemyConfig {
                            move_speed: 0.01,
                            ..EnemyConfig::default()
                        },
                    )
                    .unwrap(),
                    FpsTargetState::new(8, CharacterVitals::new(200, 200)),
                    0.4,
                    0.68,
                    0.8,
                )
                .unwrap(),
            );
            let book = IdentificationBook::seeded(77);
            let appearance = book
                .appearance(Identity {
                    family: Family::Scroll,
                    code: 8,
                })
                .unwrap();
            game.bind_consumables(
                book,
                &[Entry {
                    item: Item {
                        id: 61,
                        kind: ItemKind::Scroll,
                        count: 1,
                    },
                    appearance,
                }],
            )
            .unwrap();
            let token = game.start_scroll(None, 9).unwrap();
            let senses = [
                FpsEnemySense {
                    enemy_id: 7,
                    player_visible: true,
                    magic_bolt_path_clear: true,
                    noise: None,
                },
                FpsEnemySense {
                    enemy_id: 8,
                    ..FpsEnemySense::default()
                },
            ];
            let hp = game.player_health().vitals().hp();
            for _ in 0..53 {
                let frame = game
                    .step(input(STEP, false, &senses, None), collision)
                    .unwrap();
                assert!(frame.damage.is_empty());
                assert!(!game.enemies[0].amok.active());
            }
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert_eq!(game.scroll_receipt().unwrap().token, token);
            assert!(game.enemies[0].amok.active());
            assert!(!game.enemies[1].amok.active());
            assert!(game.acknowledge_scroll_receipt(token));
            let mut rival_hit = false;
            for _ in 0..180 {
                let frame = game
                    .step(input(STEP, false, &senses, None), collision)
                    .unwrap();
                if frame
                    .damage
                    .iter()
                    .any(|feedback| feedback.event.source_id == 7 && feedback.event.target_id == 8)
                {
                    rival_hit = true;
                    break;
                }
            }
            assert!(rival_hit, "{style:?} did not hit rival");
            assert!(game.enemies[1].health().vitals().hp() < 200);
            assert_eq!(game.enemies[1].last_rival_damage_source(), Some(7));
            assert_eq!(game.player_health().vitals().hp(), hp);
            assert_eq!(
                game.player_status_effect_remaining(EnemyStatusEffect::Cripple),
                0.0
            );
            for _ in 0..601 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
            }
            assert!(!game.enemies[0].amok.active());
        }
    }

    #[test]
    fn terror_is_untargeted_and_commits_once_at_the_rune_marker() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(71);
        let source = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 10,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 40,
                kind: ItemKind::Scroll,
                count: 1,
            },
            appearance: source,
        };
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for vulnerable in [false, true] {
            let mut game = runtime(Vec2::new(10.0, 13.0));
            game.apply_status_effect(1, StatusKind::Invisibility, 5.0, 0, 1)
                .unwrap();
            game.set_enemy_terror_vulnerable(0, vulnerable);
            game.bind_consumables(book, &[entry]).unwrap();
            let token = game.start_scroll(None, 9).unwrap();
            let senses = [FpsEnemySense {
                enemy_id: 7,
                player_visible: true,
                ..FpsEnemySense::default()
            }];
            for _ in 0..53 {
                game.step(input(STEP, false, &senses, None), collision)
                    .unwrap();
                assert!(game.scroll_receipt().is_none());
            }
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert_eq!(game.scroll_receipt().unwrap().token, token);
            assert!(!game
                .player_realtime_status()
                .is_active(StatusKind::Invisibility));
            assert_eq!(game.enemies[0].brain.fear_remaining() > 0.0, vulnerable);
            let before = game.enemies[0].brain.position().y;
            for _ in 0..30 {
                game.step(input(STEP, false, &senses, None), collision)
                    .unwrap();
            }
            if vulnerable {
                assert!(game.enemies[0].brain.position().y > before);
            }
            assert!(game.acknowledge_scroll_receipt(token));
            assert!(game.selected_consumable().is_none());
        }
    }

    #[test]
    fn healing_bottle_shatters_only_at_committed_contact() {
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let book = IdentificationBook::seeded(71);
        let identity = Identity {
            family: Family::Potion,
            code: 1,
        };
        let appearance = book.appearance(identity).unwrap();
        let entry = Entry {
            item: Item {
                id: 40,
                kind: ItemKind::Potion,
                count: 2,
            },
            appearance,
        };
        game.player_health.sync_campaign_health(10, true);
        game.bind_consumables(book, &[entry]).unwrap();
        let canceled = game.start_drink(false, 1).unwrap();
        assert!(game.cancel_identify_scroll(canceled));
        assert_eq!(game.player_health.vitals().hp(), 10);
        let token = game.start_drink(false, 1).unwrap();
        assert_ne!(token, canceled);
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for _ in 0..59 {
            let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
            assert!(frame.weapon.shot.is_none());
            assert!(game.scroll_receipt().is_none());
            assert_eq!(game.selected_consumable(), Some((appearance, None)));
            assert_eq!(game.drink_fx().unwrap().shatter_progress(), None);
        }
        assert_eq!(game.player_health.vitals().hp(), 10);
        assert!(game.start_reload().is_err());
        game.step(input(STEP, true, &[], None), collision).unwrap();
        let receipt = game.scroll_receipt().unwrap();
        assert_eq!(receipt.token, token);
        assert_eq!(receipt.consumed.remaining_count, 1);
        assert_eq!(receipt.consumed.identity, identity);
        assert_eq!(game.player_health.vitals().hp(), 100);
        assert!(game.drink_fx().unwrap().shatter_progress().is_some());
        assert!(!game.cancel_identify_scroll(token));
        assert!(game.acknowledge_scroll_receipt(token));
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(game.drink_fx().is_none());
        assert!(game.scroll_receipt().is_none());
        assert_eq!(game.tactical_slot().selected().unwrap().count, 1);
    }

    #[test]
    fn waterskin_publishes_one_durable_contact_and_cancels_before_sip() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        assert!(game.start_waterskin());
        assert!(!game.start_waterskin());
        assert_eq!(game.waterskin_status(), 0);
        for _ in 0..59 {
            let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
            assert!(frame.weapon.shot.is_none());
        }
        assert_eq!(game.waterskin_status(), 0);
        game.finish_waterskin();
        assert_eq!(game.waterskin_status(), -1);
        assert!(game.drink_fx().is_none());
        assert!(game.start_waterskin());
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert_eq!(game.waterskin_status(), 1);
        assert_eq!(game.drink_fx().unwrap().shatter_progress(), None);
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(game.drink_fx().is_none());
        assert_eq!(game.waterskin_status(), 1);
        assert!(!game.start_waterskin());
        game.finish_waterskin();
        assert_eq!(game.waterskin_status(), -1);
        assert!(game.start_waterskin());
        game.cancel_uncommitted_cast();
        assert_eq!(game.waterskin_status(), -1);
    }

    #[test]
    fn unknown_potion_is_consumed_and_revealed_only_after_effect_succeeds() {
        use crate::identification::Family;
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let book = IdentificationBook::seeded(42);
        let haste = Identity {
            family: Family::Potion,
            code: 6,
        };
        let appearance = book.appearance(haste).unwrap();
        let entry = Entry {
            item: Item {
                id: 30,
                kind: ItemKind::Potion,
                count: 2,
            },
            appearance,
        };
        game.bind_consumables(book, &[entry]).unwrap();
        assert_eq!(game.selected_consumable(), Some((appearance, None)));
        let receipt = game.drink_selected_consumable().unwrap();
        assert_eq!(receipt.item_id, 30);
        assert_eq!(receipt.remaining_count, 1);
        assert_eq!(receipt.identity, haste);
        assert!(game.player_realtime_status().is_active(StatusKind::Haste));
        assert_eq!(game.selected_consumable(), Some((appearance, Some(haste))));
        game.drink_selected_consumable().unwrap();
        assert!(game.selected_consumable().is_none());
        assert_eq!(
            game.drink_selected_consumable(),
            Err(UseError::Slot(crate::tactical_slot::SlotError::Empty))
        );
    }

    #[test]
    fn honeyed_elixir_reserves_and_applies_real_healing_policy_only_at_contact() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        for challenge in [false, true] {
            let mut game = runtime(Vec2::new(5.5, 5.5));
            game.player_health.sync_campaign_health(10, true);
            game.apply_status_effect(1, StatusKind::Slow, 10.0, 0, 1)
                .unwrap();
            let canceled = game.start_honeyed_elixir(2, challenge, 1).unwrap();
            assert!(game.cancel_identify_scroll(canceled));
            assert_eq!(game.tactical_slot().selected().unwrap().count, 2);
            assert_eq!(game.player_health.vitals().hp(), 10);

            let token = game.start_honeyed_elixir(2, challenge, 1).unwrap();
            for _ in 0..59 {
                game.step(input(STEP, false, &[], None), grid).unwrap();
                assert_eq!(game.player_health.vitals().hp(), 10);
                assert!(game.exotic_drink_receipt().is_none());
            }
            game.step(input(STEP, false, &[], None), grid).unwrap();
            assert_eq!(
                game.exotic_drink_receipt().unwrap().kind,
                ExoticDrinkKind::HoneyedHealing
            );
            assert_eq!(game.exotic_drink_receipt().unwrap().remaining_count, 1);
            assert!(game.scroll_receipt().is_none());
            assert_eq!(
                game.player_health.vitals().hp(),
                if challenge { 10 } else { 100 }
            );
            assert!(!game.player_realtime_status().is_active(StatusKind::Slow));
            assert_eq!(
                game.player_realtime_status().is_active(StatusKind::Poison),
                challenge
            );
            assert!(game.acknowledge_scroll_receipt(token));
            assert!(!game.acknowledge_scroll_receipt(token));
        }
    }

    #[test]
    fn magical_sight_resolves_occluded_contacts_with_legacy_tile_radius_and_persists() {
        let map = vec![false; 30 * 30];
        let grid = GridCollision::new(30, 30, &map).unwrap();
        let mut game = runtime(Vec2::new(18.5, 18.5));
        game.restore_player_blindness_remaining(10.0);
        let token = game
            .start_exotic_drink(ExoticDrinkKind::MagicalSight, 2, 2)
            .unwrap();
        for _ in 0..59 {
            let frame = game.step(input(STEP, false, &[], None), grid).unwrap();
            assert!(!frame.enemies[0].scanned);
            assert!(game.player_blindness_remaining() > 0.0);
        }
        let mut frame = game.step(input(STEP, false, &[], None), grid).unwrap();
        if !frame.enemies[0].scanned {
            frame = game.step(input(STEP, false, &[], None), grid).unwrap();
        }
        assert!(frame.enemies[0].scanned && !frame.enemies[0].visible);
        assert_eq!(game.player_blindness_remaining(), 0.0);
        assert!(game.magical_sight_remaining() > 49.9);
        assert!(game.acknowledge_scroll_receipt(token));
        let origin = Vec2::new(4.9, 5.2);
        assert!(FpsRuntime::within_magical_sight(
            origin,
            Vec2::new(16.9, 5.2)
        ));
        assert!(!FpsRuntime::within_magical_sight(
            origin,
            Vec2::new(17.1, 5.2)
        ));
        assert!(!FpsRuntime::within_magical_sight(
            origin,
            Vec2::new(16.9, 17.2)
        ));
        game.apply_scroll_blast(&[], &mut Vec::new(), None).unwrap();
        assert_eq!(game.player_blindness_remaining(), 0.0);
        assert!(game
            .player_status_effects
            .is_active(EnemyStatusEffect::Weakness));
        let words = game.player_effect_snapshot();
        let mut resumed = runtime(origin);
        resumed
            .restore_player_effect_snapshot(&words[..FpsRuntime::CLEANSING_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(resumed.magical_sight_remaining(), 0.0);
        resumed.restore_player_effect_snapshot(&words).unwrap();
        assert_eq!(
            resumed.magical_sight_remaining(),
            game.magical_sight_remaining()
        );
        for _ in 0..6100 {
            resumed.step(input(STEP, false, &[], None), grid).unwrap();
        }
        assert_eq!(resumed.magical_sight_remaining(), 0.0);
        resumed
            .apply_scroll_blast(&[], &mut Vec::new(), None)
            .unwrap();
        assert!(resumed.player_blindness_remaining() > 0.0);
    }

    #[test]
    fn cleansing_drink_commits_at_marker_and_rejects_only_negative_status_until_expiry() {
        let mut game = runtime(Vec2::new(5.5, 5.5));
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        game.apply_status_effect(1, StatusKind::Burning, 10.0, 1, 7)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Poison, 10.0, 1, 7)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Slow, 10.0, 0, 7)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Haste, 10.0, 0, 1)
            .unwrap();
        game.apply_potion_timer(PotionTimer::Confusion, 10.0);
        game.apply_potion_timer(PotionTimer::Levitation, 10.0);
        game.player_status_effects
            .apply(EnemyStatusEffect::Weakness);
        game.player_blindness_remaining = 8.0;
        let token = game
            .start_exotic_drink(ExoticDrinkKind::Cleansing, 2, 2)
            .unwrap();
        for _ in 0..59 {
            game.step(input(STEP, false, &[], None), grid).unwrap();
            assert_eq!(game.cleansing_remaining(), 0.0);
            assert_eq!(game.tactical_slot().selected().unwrap().count, 2);
        }
        game.step(input(STEP, false, &[], None), grid).unwrap();
        assert_eq!(game.cleansing_remaining(), 5.0);
        assert_eq!(game.exotic_drink_receipt().unwrap().remaining_count, 1);
        assert!(game.acknowledge_scroll_receipt(token));
        for kind in [StatusKind::Burning, StatusKind::Poison, StatusKind::Slow] {
            assert!(!game.player_realtime_status().is_active(kind));
        }
        assert_eq!(game.player_blindness_remaining(), 0.0);
        assert!(!game
            .player_status_effects
            .is_active(EnemyStatusEffect::Weakness));
        assert_eq!(game.potion_remaining(PotionTimer::Confusion), 0.0);
        assert!(game.potion_remaining(PotionTimer::Levitation) > 0.0);
        assert!(game.player_realtime_status().is_active(StatusKind::Haste));
        let snapshot = game.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(5.5, 5.5));
        restored
            .restore_player_effect_snapshot(&snapshot[..FpsRuntime::PRISM_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(restored.cleansing_remaining(), 0.0);
        restored.restore_player_effect_snapshot(&snapshot).unwrap();
        assert_eq!(restored.cleansing_remaining(), 5.0);
        assert!(!restored
            .apply_status_effect(1, StatusKind::Burning, 10.0, 1, 7)
            .unwrap());
        assert!(restored
            .apply_status_effect(1, StatusKind::Invisibility, 9.0, 0, 1)
            .unwrap());
        restored
            .apply_potion_area(crate::consumable::PotionImpact::Paralysis, true, |_| false)
            .unwrap();
        assert_eq!(restored.potion_remaining(PotionTimer::Paralysis), 0.0);
        for _ in 0..610 {
            restored.step(input(STEP, false, &[], None), grid).unwrap();
        }
        assert_eq!(restored.cleansing_remaining(), 0.0);
        assert!(restored
            .apply_status_effect(1, StatusKind::Burning, 10.0, 1, 7)
            .unwrap());
    }

    #[test]
    fn aquatic_elixir_heals_only_on_grounded_water_and_persists_its_budget() {
        let mut game = runtime(Vec2::new(5.5, 5.5));
        game.player_health.sync_campaign_health(10, true);
        let map = open_collision();
        let tiles = [29; 400];
        let passable = [true; 400];
        let avoid = [false; 400];
        let dry = GridCollision::new(20, 20, &map).unwrap();
        let wet = dry
            .with_teleport_policy(&passable, &avoid, &tiles, &[])
            .unwrap();
        let canceled = game.start_aquatic_elixir(2, false, 1).unwrap();
        assert!(game.cancel_identify_scroll(canceled));
        assert_eq!(game.aquatic_healing_budget(), 0);
        assert_eq!(game.tactical_slot().selected().unwrap().count, 2);

        let token = game.start_aquatic_elixir(2, false, 1).unwrap();
        for _ in 0..59 {
            game.step(input(STEP, false, &[], None), dry).unwrap();
            assert_eq!(game.aquatic_healing_budget(), 0);
        }
        game.step(input(STEP, false, &[], None), dry).unwrap();
        assert_eq!(game.aquatic_healing_budget(), 150);
        assert_eq!(
            game.exotic_drink_receipt().unwrap().kind,
            ExoticDrinkKind::AquaticRejuvenation
        );
        assert_eq!(game.exotic_drink_receipt().unwrap().remaining_count, 1);
        assert!(game.acknowledge_scroll_receipt(token));
        for _ in 0..120 {
            game.step(input(STEP, false, &[], None), dry).unwrap();
        }
        assert_eq!(game.player_health.vitals().hp(), 10);
        game.apply_potion_timer(PotionTimer::Levitation, 5.0);
        for _ in 0..120 {
            game.step(input(STEP, false, &[], None), wet).unwrap();
        }
        assert_eq!(game.aquatic_healing_budget(), 150);
        game.potion_timers[PotionTimer::Levitation as usize] = 0.0;
        let mut landed = runtime(Vec2::new(5.5, 5.5));
        landed.player_health.sync_campaign_health(10, true);
        let saved = game.player_effect_snapshot();
        landed.restore_player_effect_snapshot(&saved).unwrap();
        for _ in 0..120 {
            landed.step(input(STEP, false, &[], None), wet).unwrap();
        }
        assert_eq!(landed.player_health.vitals().hp(), 12);
        assert_eq!(landed.aquatic_healing_budget(), 148);
        let mut bad = saved;
        bad[FpsRuntime::STAMINA_EFFECT_SNAPSHOT_WORDS + 1] = f64::NAN.to_bits();
        let current = landed.player_effect_snapshot();
        assert_eq!(
            landed.restore_player_effect_snapshot(&bad),
            Err(StatusError::InvalidSnapshot)
        );
        assert_eq!(landed.player_effect_snapshot(), current);
        landed
            .restore_player_effect_snapshot(&saved[..FpsRuntime::STAMINA_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(landed.aquatic_healing_budget(), 0);
    }

    #[test]
    fn aquatic_challenge_commits_poison_not_a_healing_reserve() {
        let mut game = runtime(Vec2::new(5.5, 5.5));
        let map = open_collision();
        let dry = GridCollision::new(20, 20, &map).unwrap();
        let token = game.start_aquatic_elixir(1, true, 12).unwrap();
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), dry).unwrap();
        }
        assert_eq!(game.aquatic_healing_budget(), 0);
        assert!(game.player_realtime_status().is_active(StatusKind::Poison));
        assert!(game.acknowledge_scroll_receipt(token));
    }

    #[test]
    fn might_publishes_only_a_typed_drink_receipt_at_contact() {
        let mut game = runtime(Vec2::new(5.0, 5.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let token = game
            .start_exotic_drink(ExoticDrinkKind::Might, 0, 2)
            .unwrap();
        for _ in 0..59 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!game.has_committed_consumable(token));
        }
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert_eq!(game.scroll_receipt(), None);
        assert_eq!(
            game.exotic_drink_receipt(),
            Some(ExoticDrinkReceipt {
                kind: ExoticDrinkKind::Might,
                token,
                remaining_count: 1,
            })
        );
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));

        // Campaign progression is authoritative, even if a temporary buff expires.
        assert!(game.sync_campaign_player_vitals(10, 25));
        assert!(game.sync_campaign_player_vitals(10, 20));
        assert_eq!(game.heal_player(99), 10);
    }

    #[test]
    fn divine_inspiration_claim_requires_marker_unused_tier_and_exact_receipt() {
        let mut game = runtime(Vec2::new(5.0, 5.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let kind = ExoticDrinkKind::DivineInspiration;
        assert_eq!(
            game.start_exotic_drink(kind, 2, 1),
            Err(UseError::TargetRequired)
        );
        let token = game.start_targeted_exotic_drink(kind, 2, 1).unwrap();
        assert!(!game.claim_divine_inspiration(token, 1, 0));
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(!game.claim_divine_inspiration(token + 1, 1, 0));
        assert!(!game.claim_divine_inspiration(token, 0, 0));
        assert!(!game.claim_divine_inspiration(token, 5, 0));
        assert!(!game.claim_divine_inspiration(token, 4, 16));
        assert!(!game.claim_divine_inspiration(token, 4, 8));
        assert!(game.claim_divine_inspiration(token, 4, 7));
        assert!(!game.claim_divine_inspiration(token, 4, 0));
    }

    #[test]
    fn exotic_stamina_is_delayed_distinct_cancelable_and_persistent() {
        let mut game = runtime(Vec2::new(5.0, 5.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        assert_eq!(ExoticDrinkKind::try_from(0), Err(UseError::Unsupported));
        assert_eq!(ExoticDrinkKind::try_from(255), Err(UseError::Unsupported));
        assert_eq!(
            game.start_exotic_drink(ExoticDrinkKind::Stamina, 12, 2),
            Err(UseError::InvalidBinding)
        );
        let canceled = game
            .start_exotic_drink(ExoticDrinkKind::Stamina, 3, 2)
            .unwrap();
        for _ in 0..20 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(game.cancel_identify_scroll(canceled));
        assert_eq!(game.tactical_slot().selected().unwrap().count, 2);
        assert_eq!(game.exotic_stamina_remaining(), 0.0);
        let token = game
            .start_exotic_drink(ExoticDrinkKind::Stamina, 3, 2)
            .unwrap();
        assert!(token > canceled);
        for _ in 0..59 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
            assert!(!game.has_committed_consumable(token));
            assert_eq!(game.exotic_stamina_remaining(), 0.0);
        }
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert_eq!(
            game.scroll_receipt(),
            None,
            "never publish a regular receipt"
        );
        assert_eq!(
            game.exotic_drink_receipt(),
            Some(ExoticDrinkReceipt {
                kind: ExoticDrinkKind::Stamina,
                token,
                remaining_count: 1,
            })
        );
        assert_eq!(game.exotic_stamina_remaining(), 100.0);
        assert!(!game.player_realtime_status().is_active(StatusKind::Haste));
        assert!(!game.cancel_identify_scroll(token));
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game.acknowledge_scroll_receipt(token));
        let words = game.player_effect_snapshot();
        let mut resumed = runtime(Vec2::new(5.0, 5.0));
        let mut regular = resumed.clone();
        resumed.restore_player_effect_snapshot(&words).unwrap();
        regular
            .restore_player_effect_snapshot(&words[..FpsRuntime::WAND_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(regular.exotic_stamina_remaining(), 0.0);
        assert_eq!(resumed.exotic_stamina_remaining(), 100.0);
        for _ in 0..100 {
            let mut step = input(STEP, false, &[], None);
            step.controls.move_forward = 1.0;
            resumed.step(step, collision).unwrap();
            regular.step(step, collision).unwrap();
        }
        let ratio = resumed.player_controller().velocity().length()
            / regular.player_controller().velocity().length();
        assert!((ratio - 1.5).abs() < 0.001, "movement ratio: {ratio}");
        let prev = resumed.player_effect_snapshot();
        let mut corrupt = words;
        corrupt[FpsRuntime::WAND_EFFECT_SNAPSHOT_WORDS] = f64::INFINITY.to_bits();
        assert_eq!(
            resumed.restore_player_effect_snapshot(&corrupt),
            Err(StatusError::InvalidSnapshot)
        );
        assert_eq!(resumed.player_effect_snapshot(), prev);
        let mut expiring = words;
        expiring[FpsRuntime::WAND_EFFECT_SNAPSHOT_WORDS] = 0.01_f64.to_bits();
        resumed.restore_player_effect_snapshot(&expiring).unwrap();
        resumed
            .step(input(STEP, false, &[], None), collision)
            .unwrap();
        assert!(resumed.exotic_stamina_remaining() > 0.0);
        resumed
            .step(input(STEP, false, &[], None), collision)
            .unwrap();
        assert_eq!(resumed.exotic_stamina_remaining(), 0.0);
    }

    #[test]
    fn every_standard_potion_commits_only_on_contact_and_reveals_its_saved_identity() {
        use crate::tactical_slot::{Item, ItemKind};
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let book = IdentificationBook::seeded(913);
        for code in 0..12 {
            let mut game = runtime(Vec2::new(18.0, 18.0));
            game.player_health.sync_campaign_health(10, true);
            let identity = Identity {
                family: Family::Potion,
                code,
            };
            let appearance = book.appearance(identity).unwrap();
            game.bind_consumables(
                book,
                &[Entry {
                    item: Item {
                        id: 1,
                        kind: ItemKind::Potion,
                        count: 1,
                    },
                    appearance,
                }],
            )
            .unwrap();
            let token = game.start_drink(false, 1).unwrap();
            for _ in 0..59 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
                assert!(game.scroll_receipt().is_none());
                assert_eq!(game.tactical_slot().selected().unwrap().count, 1);
            }
            let frame = game.step(input(STEP, false, &[], None), collision).unwrap();
            let receipt = game.scroll_receipt().unwrap();
            assert_eq!(receipt.consumed.identity, identity);
            assert_eq!(receipt.consumed.remaining_count, 0);
            assert!(game.tactical_slot().selected().is_none());
            match code {
                1 => assert!(game.player_health.vitals().hp() > 10),
                2 => assert!(frame.enemies[0].scanned),
                8 => assert!(!game.player_controller().grounded()),
                9 => assert!(game.incapacitated()),
                10 => assert!(game.potion_remaining(PotionTimer::Purity) > 19.0),
                _ => {}
            }
            assert!(game.acknowledge_scroll_receipt(token));
            assert!(!game.acknowledge_scroll_receipt(token));
        }
    }

    #[test]
    fn potion_timers_restore_and_purity_does_not_inoculate_enemies() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        game.apply_potion_timer(PotionTimer::Purity, 15.0);
        game.apply_potion_timer(PotionTimer::Levitation, 6.0);
        let saved = game.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(18.0, 18.0));
        restored.restore_player_effect_snapshot(&saved).unwrap();
        assert_eq!(restored.potion_remaining(PotionTimer::Levitation), 6.0);
        restored
            .apply_potion_area(crate::consumable::PotionImpact::Toxic, true, |_| true)
            .unwrap();
        assert!(!restored
            .player_realtime_status()
            .is_active(StatusKind::Poison));
        assert!(restored.enemies[0]
            .health
            .status_effects()
            .is_active(StatusKind::Poison));
        let mut invalid = saved;
        invalid[22] = f64::NAN.to_bits();
        assert_eq!(
            restored.restore_player_effect_snapshot(&invalid),
            Err(StatusError::InvalidSnapshot)
        );
        assert_eq!(restored.player_effect_snapshot(), saved);
        restored
            .restore_player_effect_snapshot(&saved[..22])
            .unwrap();
        assert_eq!(restored.potion_remaining(PotionTimer::Purity), 0.0);
    }

    #[test]
    fn gas_controls_only_targets_in_the_field_and_paralysis_expires() {
        use crate::consumable::PotionImpact;
        let mut game = runtime(Vec2::new(18.0, 18.0));
        game.apply_potion_area(PotionImpact::Confusion, false, |_| true)
            .unwrap();
        assert!(game.enemies[0].brain.potion_disoriented());
        assert_eq!(game.potion_remaining(PotionTimer::Confusion), 0.0);
        game.apply_potion_area(PotionImpact::Paralysis, true, |_| false)
            .unwrap();
        assert!(game.incapacitated());
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let start = game.player_controller().position();
        for _ in 0..120 {
            let mut step = input(STEP, true, &[], None);
            step.controls.move_forward = 1.0;
            let frame = game.step(step, collision).unwrap();
            assert!(frame.weapon.shot.is_none());
            assert_eq!(game.player_controller().position(), start);
        }
        for _ in 0..250 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(!game.incapacitated());
        assert!(!game.enemies[0].brain.potion_disoriented());
    }

    #[test]
    fn potion_field_affects_player_and_only_selected_living_enemies() {
        use crate::consumable::PotionImpact;
        let mut game = runtime(Vec2::new(18.0, 18.0));
        game.apply_potion_area(PotionImpact::Toxic, true, |_| false)
            .unwrap();
        assert!(game.player_realtime_status().is_active(StatusKind::Poison));
        assert!(!game.enemies[0]
            .health
            .status_effects()
            .is_active(StatusKind::Poison));
        game.apply_potion_area(PotionImpact::Flame, false, |_| true)
            .unwrap();
        assert!(!game.player_realtime_status().is_active(StatusKind::Burning));
        assert!(game.enemies[0]
            .health
            .status_effects()
            .is_active(StatusKind::Burning));
    }

    #[test]
    fn moon_mixed_heals_charge_once_and_stolen_potion_does_not_cure() {
        use crate::red_moon_boss::RedMoonBoss;
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18., 18.));
        let mut state = RedMoonBoss::new().save();
        state[5] = 2;
        state[14] = 0;
        state[1] = 50000;
        game.red_moon = Some(RedMoonBoss::restore(&state).unwrap());
        assert_eq!(game.use_medkit(10), 0);
        game.player_health.sync_campaign_health(10, true);
        assert_eq!(game.use_medkit(10), 10);
        assert_eq!(game.use_medkit(10), 10);
        assert_eq!(game.red_moon.unwrap().save()[30] >> 16, 2);
        let book = IdentificationBook::seeded(12);
        let appearance = book
            .appearance(Identity {
                family: Family::Potion,
                code: 1,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 36,
                kind: ItemKind::Potion,
                count: 20,
            },
            appearance,
        };
        game.bind_consumables(book, &[entry]).unwrap();
        for i in 1..=20 {
            game.player_health.sync_campaign_health(10, true);
            game.apply_status_effect(1, StatusKind::Poison, 5., 2, 7)
                .unwrap();
            let receipt = game.drink_selected_consumable().unwrap();
            assert_eq!(receipt.remaining_count, 20 - i);
            if receipt.stolen {
                assert_eq!(game.player_health.vitals().hp(), 10);
                assert!(game.player_realtime_status().is_active(StatusKind::Poison));
                assert_eq!(game.red_moon.unwrap().save()[1], 50500);
                return;
            }
        }
        panic!("no intercepted bottle");
    }

    #[test]
    fn healing_potion_cures_and_respects_campaign_challenge() {
        use crate::tactical_slot::{Item, ItemKind};
        let book = IdentificationBook::seeded(12);
        let appearance = book
            .appearance(Identity {
                family: Family::Potion,
                code: 1,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 36,
                kind: ItemKind::Potion,
                count: 1,
            },
            appearance,
        };
        for restricted in [false, true] {
            let mut game = runtime(Vec2::new(18.0, 18.0));
            game.player_health.sync_campaign_health(10, true);
            game.apply_status_effect(1, StatusKind::Poison, 5.0, 2, 7)
                .unwrap();
            game.apply_status_effect(1, StatusKind::Slow, 5.0, 0, 7)
                .unwrap();
            game.player_status_effects
                .apply(EnemyStatusEffect::Weakness);
            game.player_status_effects.apply(EnemyStatusEffect::Hex);
            game.bind_consumables(book, &[entry]).unwrap();
            let receipt = game
                .drink_selected_consumable_with_rules(restricted, 8)
                .unwrap();
            assert_eq!(receipt.remaining_count, 0);
            assert_eq!(
                game.player_health().vitals().hp(),
                if restricted { 10 } else { 100 }
            );
            assert_eq!(
                game.player_realtime_status().is_active(StatusKind::Poison),
                restricted
            );
            assert!(!game.player_realtime_status().is_active(StatusKind::Slow));
            assert!(!game
                .player_status_effects
                .is_active(EnemyStatusEffect::Weakness));
            assert!(game.player_status_effects.is_active(EnemyStatusEffect::Hex));
            assert!(game
                .identification_book()
                .unwrap()
                .inspect(appearance)
                .is_some());
        }
    }

    #[test]
    fn attempt_to_drink_scroll_does_not_spend_or_reveal_the_item() {
        use crate::identification::Family;
        use crate::tactical_slot::{Item, ItemKind};
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let book = IdentificationBook::seeded(11);
        let appearance = book
            .appearance(Identity {
                family: Family::Scroll,
                code: 0,
            })
            .unwrap();
        let entry = Entry {
            item: Item {
                id: 31,
                kind: ItemKind::Scroll,
                count: 1,
            },
            appearance,
        };
        game.bind_consumables(book, &[entry]).unwrap();
        let before = game.clone();
        assert_eq!(
            game.drink_selected_consumable(),
            Err(UseError::Slot(crate::tactical_slot::SlotError::WrongAction))
        );
        assert_eq!(game, before);
    }

    #[test]
    fn rune_marker_is_transactional_and_cannot_retrigger() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..FpsEnemySense::default()
        }];
        assert!(game.start_rune_fx(7, RuneTint::Gold));
        assert!(!game.start_rune_fx(8, RuneTint::Azure));
        let before = game.rune_fx();
        assert!(game
            .step(input(-1.0, false, &senses, None), collision)
            .is_err());
        assert_eq!(game.rune_fx(), before);
        let mut markers = 0;
        for _ in 0..180 {
            let frame = game
                .step(input(STEP, false, &senses, None), collision)
                .unwrap();
            markers += usize::from(frame.rune_cast_marker);
        }
        assert_eq!(markers, 1);
        assert!(game.rune_fx().is_none());
    }

    #[test]
    fn realtime_status_damage_is_authoritative_for_player_and_enemy() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..FpsEnemySense::default()
        }];
        assert!(game
            .apply_status_effect(1, StatusKind::Poison, 2.0, 3, 7)
            .unwrap());
        assert!(game
            .apply_status_effect(7, StatusKind::Burning, 2.0, 40, 1)
            .unwrap());
        for _ in 0..119 {
            let frame = game
                .step(input(STEP, false, &senses, None), collision)
                .unwrap();
            assert!(frame.damage.is_empty());
        }
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert_eq!(frame.player_hp, 97);
        assert_eq!(frame.enemies[0].health, 0);
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Dead);
        assert!(frame.damage.iter().any(|feedback| {
            feedback.event.kind == FpsDamageKind::Burning
                && feedback.event.source_id == 1
                && feedback.target_died
        }));
        assert_eq!(game.enemies()[0].health().status_effects().flags(), 0);
        assert!(!game
            .apply_status_effect(7, StatusKind::Haste, 1.0, 0, 1)
            .unwrap());
    }

    #[test]
    fn realtime_invisibility_blocks_visual_contact_but_not_noise() {
        let mut game = runtime(Vec2::new(10.0, 14.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        assert!(game
            .apply_status_effect(1, StatusKind::Invisibility, 5.0, 0, 1)
            .unwrap());
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Idle);
        senses[0].noise = Some(NoiseStimulus {
            source_id: 1,
            position: Vec2::new(10.0, 10.0),
            intensity: 1.0,
        });
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Investigating);
    }

    #[test]
    fn firing_breaks_invisibility_but_blocked_trigger_does_not() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        game.apply_status_effect(1, StatusKind::Invisibility, 5.0, 0, 1)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Haste, 5.0, 0, 1)
            .unwrap();

        let idle = game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(idle.weapon.shot.is_none());
        assert!(game
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));

        let mut reloading = game.clone();
        reloading.start_reload().unwrap();
        let blocked = reloading
            .step(input(STEP, true, &[], None), collision)
            .unwrap();
        assert!(blocked.weapon.shot.is_none());
        assert!(reloading
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));

        // Even a miss reveals the operator; unrelated buffs are preserved.
        let fired = game.step(input(STEP, true, &[], None), collision).unwrap();
        assert!(fired.weapon.shot.is_some());
        assert!(!game
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));
        assert!(game.player_realtime_status().is_active(StatusKind::Haste));
    }

    #[test]
    fn berserk_swing_breaks_invisibility_but_drawing_it_does_not() {
        let mut game = runtime(Vec2::new(18.0, 18.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        game.apply_status_effect(1, StatusKind::Invisibility, 5.0, 0, 1)
            .unwrap();
        game.apply_status_effect(1, StatusKind::Haste, 5.0, 0, 1)
            .unwrap();
        game.equip_berserk(true);
        game.step(input(STEP, false, &[], None), collision).unwrap();
        assert!(game
            .player_realtime_status()
            .is_active(StatusKind::Invisibility));

        for _ in 0..120 {
            let frame = game.step(input(STEP, true, &[], None), collision).unwrap();
            assert!(frame.weapon.shot.is_none());
            if game.blade_event() == Some(BladeEvent::Sweep) {
                assert!(!game
                    .player_realtime_status()
                    .is_active(StatusKind::Invisibility));
                assert!(game.player_realtime_status().is_active(StatusKind::Haste));
                return;
            }
        }
        panic!("no committed sweep in one second");
    }

    #[test]
    fn realtime_haste_increases_full_axis_speed() {
        let mut normal = runtime(Vec2::new(18.0, 18.0));
        let mut hasted = normal.clone();
        assert!(hasted
            .apply_status_effect(1, StatusKind::Haste, 5.0, 0, 1)
            .unwrap());
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..FpsEnemySense::default()
        }];
        let mut step = input(STEP, false, &senses, None);
        step.controls.move_forward = 1.0;
        for _ in 0..120 {
            normal.step(step, collision).unwrap();
            hasted.step(step, collision).unwrap();
        }
        assert!(
            hasted.player_controller().velocity().length()
                > normal.player_controller().velocity().length()
        );
    }

    #[test]
    fn campaign_echo_preserves_pursuit_but_relocation_resets_motion() {
        let mut game = runtime(Vec2::new(10.5, 14.5));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        game.step(input(STEP, false, &senses, None), collision)
            .unwrap();
        let enemy = &mut game.enemies[0];
        let chasing = enemy.brain();
        assert_eq!(chasing.mode(), EnemyMode::Chasing);
        assert!(chasing.velocity().length() > 0.0);
        assert!(chasing.last_known_target().is_some());

        enemy
            .sync_campaign_state(chasing.position(), 27, true)
            .unwrap();
        assert_eq!(enemy.health().vitals().hp(), 27);
        assert_eq!(enemy.brain(), chasing);

        let corrected = Vec2::new(10.5, 14.5);
        assert_ne!(corrected, chasing.position());
        enemy.sync_campaign_state(corrected, 28, true).unwrap();
        assert_eq!(enemy.brain().position(), corrected);
        assert_eq!(enemy.brain().velocity(), Vec2::default());
        assert_eq!(enemy.brain().mode(), EnemyMode::Idle);
        assert_eq!(enemy.brain().last_known_target(), None);
        assert_eq!(enemy.health().vitals().hp(), 28);
    }

    #[test]
    fn campaign_echo_keeps_windup_and_same_position_revival_reactivates_enemy() {
        let position = Vec2::new(10.0, 10.5);
        let mut game = runtime(position);
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        game.step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert_eq!(game.enemies[0].brain().mode(), EnemyMode::WindingUp);
        for _ in 0..2 {
            game.enemies[0]
                .sync_campaign_state(position, 40, true)
                .unwrap();
            game.step(input(0.125, false, &senses, None), collision)
                .unwrap();
        }
        let enemy = &mut game.enemies[0];
        assert_eq!(enemy.brain().mode(), EnemyMode::Recovering);
        enemy.sync_campaign_state(position, 0, false).unwrap();
        assert_eq!(enemy.brain().mode(), EnemyMode::Dead);
        assert!(!enemy.health().vitals().is_alive());
        enemy.sync_campaign_state(position, 15, true).unwrap();
        assert_eq!(enemy.brain().mode(), EnemyMode::Idle);
        assert_eq!(enemy.health().vitals().hp(), 15);
    }

    #[test]
    fn killing_a_spotter_alerts_hidden_allies_to_the_downed_position() {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let spotter = FpsEnemyUnit::new(
            EnemyBrain::new(7, Vec2::new(10.0, 14.0), EnemyConfig::default()).unwrap(),
            FpsTargetState::new(7, CharacterVitals::new(18, 18)),
            0.4,
            0.68,
            0.8,
        )
        .unwrap();
        let ally = FpsEnemyUnit::new(
            EnemyBrain::new(8, Vec2::new(11.0, 14.0), EnemyConfig::default()).unwrap(),
            FpsTargetState::new(8, CharacterVitals::new(40, 40)),
            0.4,
            0.68,
            0.8,
        )
        .unwrap();
        let mut game =
            FpsRuntime::new(player, player_health, weapon, COMBAT, vec![spotter, ally]).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [
            FpsEnemySense {
                enemy_id: 7,
                player_visible: false,
                magic_bolt_path_clear: false,
                noise: None,
            },
            FpsEnemySense {
                enemy_id: 8,
                player_visible: false,
                magic_bolt_path_clear: false,
                noise: None,
            },
        ];

        let frame = game
            .step(input(STEP, true, &senses, None), collision)
            .unwrap();

        assert!(frame
            .damage
            .iter()
            .any(|event| event.target_died && event.event.target_id == 7));
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Dead);
        let down_alert = game
            .enemy_alert_network
            .noise_for(8)
            .expect("a downed ally must leave an active squad alert");
        assert_eq!(down_alert.position, Vec2::new(10.0, 14.0));
        assert_eq!(frame.enemies[1].brain.mode, EnemyMode::Investigating);
        assert_eq!(
            frame.enemies[1].brain.target_position,
            Some(Vec2::new(10.0, 14.0))
        );
    }

    #[test]
    fn shotgun_report_is_heard_farther_away_than_rifle_report() {
        let make_game = |spec| {
            let player =
                PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default())
                    .unwrap();
            let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
            let weapon = WeaponState::new(spec, spec.magazine_capacity, 60).unwrap();
            let brain = EnemyBrain::new(7, Vec2::new(10.0, 15.5), EnemyConfig::default()).unwrap();
            let health = FpsTargetState::new(7, CharacterVitals::new(40, 40));
            let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
            FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap()
        };

        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: false,
            magic_bolt_path_clear: false,
            noise: None,
        }];
        let side_ray = AimRay {
            origin: Vec3::new(10.0, 10.0, 0.55),
            direction: Vec3::new(1.0, 0.0, 0.0),
        };

        let mut rifle = make_game(AK47_GAMEPLAY_PROFILE);
        let mut rifle_input = input(STEP, true, &senses, None);
        rifle_input.aim_ray_override = Some(side_ray);
        let rifle_frame = rifle.step(rifle_input, collision).unwrap();

        let mut shotgun = make_game(crate::weapon::SAIGA12_GAMEPLAY_PROFILE);
        let mut shotgun_input = input(STEP, true, &senses, None);
        shotgun_input.aim_ray_override = Some(side_ray);
        let shotgun_frame = shotgun.step(shotgun_input, collision).unwrap();

        assert_eq!(rifle_frame.enemies[0].brain.mode, EnemyMode::Idle);
        assert_eq!(
            shotgun_frame.enemies[0].brain.mode,
            EnemyMode::Investigating
        );
    }

    #[test]
    fn confirmed_player_hit_interrupts_enemy_attack_windup() {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let config = EnemyConfig {
            attack_range: 5.0,
            attack_windup_seconds: 1.0,
            ..EnemyConfig::default()
        };
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 14.0), config).unwrap();
        let health = FpsTargetState::new(7, CharacterVitals::new(100, 100));
        let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let windup = game
            .step(input(0.01, false, &senses, None), collision)
            .unwrap();
        assert_eq!(windup.enemies[0].brain.mode, EnemyMode::WindingUp);

        let hit = game
            .step(input(STEP, true, &senses, None), collision)
            .unwrap();
        assert_eq!(hit.damage.len(), 1);
        assert_eq!(hit.enemies[0].brain.mode, EnemyMode::Recovering);
        assert!(!hit.enemies[0].brain.attack_windup_started);
        assert!(hit.enemies[0].brain.attack.is_none());
    }

    #[test]
    fn near_miss_player_fire_suppresses_hostiles_without_dealing_damage() {
        let mut game = runtime(Vec2::new(10.8, 14.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();

        let frame = game.step(input(STEP, true, &[], None), collision).unwrap();

        assert!(frame.weapon.shot.is_some());
        assert!(frame.damage.is_empty());
        assert_eq!(game.enemies()[0].health().vitals().hp(), 40);
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Recovering);
    }

    #[test]
    fn player_fire_does_not_suppress_hostiles_beyond_cover() {
        let mut game = runtime(Vec2::new(10.8, 14.0));
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();

        let frame = game
            .step(input(STEP, true, &[], Some(2.0)), collision)
            .unwrap();

        assert!(frame.weapon.shot.is_some());
        assert_eq!(game.enemies()[0].brain.mode(), EnemyMode::Investigating);
        assert!(frame.damage.is_empty());
    }

    #[test]
    fn icy_touch_blocks_frost_and_chills_only_resisted_melee_contacts() {
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let token = game
            .start_exotic_drink(ExoticDrinkKind::IcyTouch, 7, 1)
            .unwrap();
        assert!(!game.confirm_icy_touch(token, &[0.5]));
        game.apply_status_effect(1, StatusKind::Slow, 2.0, 0, 7)
            .unwrap();
        game.finish_drink();
        assert!(game.confirm_icy_touch(token, &[0.5]));
        assert!(!game.confirm_icy_touch(token, &[1.0]));
        assert!(!game.player_realtime_status().is_active(StatusKind::Slow));
        assert!(!game
            .apply_status_effect(1, StatusKind::Slow, 2.0, 0, 7)
            .unwrap());
        assert!(game
            .apply_status_effect(7, StatusKind::Burning, 5.0, 1, 1)
            .unwrap());
        for kind in [FpsDamageKind::PlayerFirearm, FpsDamageKind::PlayerMelee] {
            let event = FpsDamageEvent {
                source_id: 1,
                target_id: 7,
                damage: 1,
                kind,
            };
            let resolution = game.enemies[0]
                .health
                .apply_damage_event(event, DamageModifiers::neutral())
                .unwrap();
            game.apply_icy_touch_to_hits(&[FpsDamageFeedback::from_resolution(event, resolution)]);
            if kind == FpsDamageKind::PlayerFirearm {
                assert_eq!(game.enemies[0].icy_chill, 0.0);
                assert!(game.enemies[0]
                    .health
                    .status_effects()
                    .is_active(StatusKind::Burning));
            }
        }
        assert_eq!(game.enemies[0].icy_chill, 1.5);
        assert!(!game.enemies[0]
            .health
            .status_effects()
            .is_active(StatusKind::Burning));
        let saved = game.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(10.0, 13.0));
        restored.restore_player_effect_snapshot(&saved).unwrap();
        assert_eq!(restored.icy_touch_remaining(), 50.0);
        restored
            .restore_player_effect_snapshot(&saved[..FpsRuntime::ANTI_MAGIC_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(restored.icy_touch_remaining(), 0.0);
    }

    #[test]
    fn shielding_is_single_use_absorbs_hits_and_round_trips_decay() {
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let collision_tiles = open_collision();
        let collision = GridCollision::new(20, 20, &collision_tiles).unwrap();
        let token = game
            .start_exotic_drink(ExoticDrinkKind::Shielding, 2, 2)
            .unwrap();
        assert!(!game.confirm_shielding(token, false, 1));
        let senses: Vec<_> = game
            .enemies()
            .iter()
            .map(|enemy| FpsEnemySense {
                enemy_id: enemy.id(),
                player_visible: false,
                magic_bolt_path_clear: false,
                noise: None,
            })
            .collect();
        for _ in 0..64 {
            game.step(input(STEP, false, &senses, None), collision)
                .unwrap();
        }
        assert!(game.confirm_shielding(token, false, 1));
        assert!(!game.confirm_shielding(token, false, 1));
        let base = (0.6 * game.player_health.vitals().max_hp() as f32 + 10.0) as i32;
        assert_eq!(game.barrier(), base);
        let result = game
            .player_health
            .apply_damage_event(
                FpsDamageEvent {
                    source_id: 7,
                    target_id: 1,
                    damage: 8,
                    kind: FpsDamageKind::EnemyProjectile,
                },
                DamageModifiers::neutral(),
            )
            .unwrap();
        assert_eq!(result.damage_absorbed, 8);
        assert_eq!(result.hp_before, result.hp_after);
        game.advance_barrier(0.75);
        let saved = game.player_effect_snapshot();
        let mut restored = runtime(Vec2::new(10.0, 13.0));
        restored.restore_player_effect_snapshot(&saved).unwrap();
        restored.advance_barrier(0.25);
        assert_eq!(restored.barrier(), base - 9);
        assert!(restored
            .restore_player_effect_snapshot(&saved[..FpsRuntime::ARCANE_EFFECT_SNAPSHOT_WORDS])
            .is_ok());
        assert_eq!(restored.barrier(), 0);
        let mut bad = saved;
        bad[FpsRuntime::ARCANE_EFFECT_SNAPSHOT_WORDS + 1] = u64::from(f32::NAN.to_bits());
        assert!(restored.restore_player_effect_snapshot(&bad).is_err());
    }

    #[test]
    fn anti_magic_exotic_rune_blocks_magic_but_not_physical_after_its_marker() {
        let mut game = runtime(Vec2::new(10.0, 6.0));
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        game.player_status_effects.apply(EnemyStatusEffect::Degrade);
        game.player_status_effects.apply(EnemyStatusEffect::Cripple);
        let canceled = game
            .start_exotic_scroll(ExoticScrollKind::AntiMagic, 18, 2, 7)
            .unwrap();
        assert!(game.cancel_identify_scroll(canceled));
        assert_eq!(game.anti_magic_remaining(), 0.0);
        let token = game
            .start_exotic_scroll(ExoticScrollKind::AntiMagic, 18, 2, 7)
            .unwrap();
        for _ in 0..53 {
            game.step(input(STEP, false, &[], None), grid).unwrap();
            assert_eq!(game.anti_magic_remaining(), 0.0);
        }
        game.step(input(STEP, false, &[], None), grid).unwrap();
        assert_eq!(game.anti_magic_remaining(), 20.0);
        assert_eq!(game.exotic_scroll_receipt().unwrap().remaining_count, 1);
        assert!(game.acknowledge_scroll_receipt(token));
        assert!(!game
            .player_status_effects
            .is_active(EnemyStatusEffect::Degrade));
        assert!(game
            .player_status_effects
            .is_active(EnemyStatusEffect::Cripple));
        assert_eq!(
            game.start_exotic_scroll(ExoticScrollKind::Divination, 18, 1, 7),
            Err(UseError::Unsupported)
        );
        assert_eq!(game.start_scroll(None, 7), Err(UseError::Unsupported));
        let saved = game.player_effect_snapshot();

        let hit = |mut target: FpsRuntime, style| {
            target.enemies[0].brain = EnemyBrain::new(
                7,
                Vec2::new(
                    10.0,
                    if style == EnemyAttackStyle::Melee {
                        9.5
                    } else {
                        6.0
                    },
                ),
                EnemyConfig {
                    sight_range: 8.0,
                    attack_range: 7.0,
                    attack_windup_seconds: 0.01,
                    attack_style: style,
                    attack_damage: 26,
                    attack_skill: 11,
                    on_hit_status_effect: Some(EnemyStatusEffect::Hex),
                    on_hit_status_chance_percent: 100,
                    ..EnemyConfig::default()
                },
            )
            .unwrap();
            let visible = [FpsEnemySense {
                enemy_id: 7,
                player_visible: true,
                magic_bolt_path_clear: true,
                noise: None,
            }];
            let mut frame = input(0.01, false, &visible, None);
            frame.player_defense_skill = 0;
            let hp = target.player_health.vitals().hp();
            for _ in 0..5 {
                target.step(frame, grid).unwrap();
            }
            (
                hp - target.player_health.vitals().hp(),
                target
                    .player_status_effects
                    .is_active(EnemyStatusEffect::Hex),
            )
        };
        assert_eq!(hit(game.clone(), EnemyAttackStyle::MagicBolt), (0, false));
        assert!(hit(game.clone(), EnemyAttackStyle::Melee).0 > 0);
        game.restore_player_effect_snapshot(&saved[..FpsRuntime::BARRIER_EFFECT_SNAPSHOT_WORDS])
            .unwrap();
        assert_eq!(game.anti_magic_remaining(), 0.0);
        assert!(hit(game.clone(), EnemyAttackStyle::MagicBolt).0 > 0);

        game.restore_player_effect_snapshot(&saved).unwrap();
        game.player_health.sync_campaign_health(50, true);
        assert_eq!(
            game.heal_player(7),
            7,
            "ordinary healing is not AntiMagic damage"
        );
        for _ in 0..2410 {
            game.step(input(STEP, false, &[], None), grid).unwrap();
        }
        assert_eq!(game.anti_magic_remaining(), 0.0);
        assert!(hit(game, EnemyAttackStyle::MagicBolt).0 > 0);
    }

    #[test]
    fn arcane_armor_typed_receipt_mitigates_magic_not_physical_attacks() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let visible = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        let mut armored = runtime(Vec2::new(12.5, 14.5));
        let token = armored
            .start_exotic_drink(ExoticDrinkKind::ArcaneArmor, 6, 2)
            .unwrap();
        for _ in 0..59 {
            armored
                .step(input(STEP, false, &[], None), collision)
                .unwrap();
            assert!(!armored.confirm_arcane_armor(token, 30));
        }
        armored
            .step(input(STEP, false, &[], None), collision)
            .unwrap();
        let mut baseline = armored.clone();
        assert!(armored.confirm_arcane_armor(token, 30));
        assert!(!armored.confirm_arcane_armor(token, 30));
        assert_eq!(armored.arcane_armor(), (20, 79.0));

        let damage = |mut game: FpsRuntime, style| {
            game.enemies[0].brain = EnemyBrain::new(
                7,
                Vec2::new(
                    10.0,
                    if style == EnemyAttackStyle::Melee {
                        9.5
                    } else {
                        6.0
                    },
                ),
                EnemyConfig {
                    sight_range: 8.0,
                    attack_range: 7.0,
                    attack_windup_seconds: 0.01,
                    attack_style: style,
                    attack_damage: 25,
                    attack_skill: 11,
                    ..EnemyConfig::default()
                },
            )
            .unwrap();
            game.player
                .sync_campaign_position(Vec2::new(10., 10.))
                .unwrap();
            let _ = game.acknowledge_scroll_receipt(token);
            let mut frame = input(0.01, false, &visible, None);
            frame.player_defense_skill = 0;
            let before = game.player_health.vitals().hp();
            for _ in 0..5 {
                game.step(frame, collision).unwrap();
            }
            before - game.player_health.vitals().hp()
        };
        assert!(
            damage(armored.clone(), EnemyAttackStyle::MagicBolt)
                < damage(baseline.clone(), EnemyAttackStyle::MagicBolt)
        );
        assert_eq!(
            damage(armored.clone(), EnemyAttackStyle::Melee),
            damage(baseline.clone(), EnemyAttackStyle::Melee)
        );

        assert!(baseline.acknowledge_scroll_receipt(token));
        let cast_backlash = |mut game: FpsRuntime| {
            for _ in 0..90 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
            }
            let required = game.enemies().len() * 2 + 1;
            let mut resistance = vec![0.0; required];
            resistance[0] = 0.5;
            game.start_psionic_scroll(15, 1, 731, &resistance).unwrap();
            let before = game.player_health.vitals().hp();
            for _ in 0..60 {
                game.step(input(STEP, false, &[], None), collision).unwrap();
            }
            before - game.player_health.vitals().hp()
        };
        assert!(cast_backlash(armored) < cast_backlash(baseline));
    }

    #[test]
    fn dread_has_its_own_receipt_flight_recovery_and_non_damage_escape() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let seen = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let mut game = runtime(Vec2::new(14.5, 10.0));
        let token = game
            .start_exotic_scroll(ExoticScrollKind::Dread, 14, 2, 1)
            .unwrap();
        for _ in 0..53 {
            game.step(input(STEP, false, &[], None), grid).unwrap();
            assert!(!game.confirm_dread(token, 8.0, &[1.0], &seen));
        }
        game.step(input(STEP, false, &[], None), grid).unwrap();
        assert!(game.confirm_dread(token, 8.0, &[1.0], &seen));
        assert!(!game.confirm_dread(token, 8.0, &[1.0], &seen));
        assert_eq!(game.enemies()[0].dread_readout(), 20.0);
        let original = game.enemies()[0].brain.position();
        for _ in 0..35 {
            game.step(input(STEP, false, &seen, None), grid).unwrap();
        }
        let next = game.enemies()[0].brain.position();
        assert!(next.x > original.x + 0.5);
        let before = game.enemies()[0].dread_readout();
        game.enemies[0].sync_campaign_state(next, 39, true).unwrap();
        assert!((game.enemies()[0].dread_readout() - (before - 5.0)).abs() < 0.001);
        let mut escaped = false;
        for _ in 0..220 {
            let frame = game.step(input(STEP, false, &seen, None), grid).unwrap();
            assert!(frame.damage.is_empty(), "Dread escape became damage");
            if !frame.enemies[0].alive {
                escaped = true;
                break;
            }
        }
        assert!(escaped);
        assert_eq!(game.enemies()[0].dread_readout(), -1024.0);
    }

    #[test]
    fn dm100_magic_bolt_uses_live_player_defense_snapshot() {
        let make_game = || {
            let player =
                PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default())
                    .unwrap();
            let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
            let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
            let config = EnemyConfig {
                sight_range: 10.0,
                attack_range: 7.0,
                attack_windup_seconds: 0.01,
                attack_style: EnemyAttackStyle::MagicBolt,
                attack_damage: 7,
                attack_skill: 11,
                attack_damage_range: Some((3, 10)),
                melee_damage_range: Some((2, 8)),
                ..EnemyConfig::default()
            };
            let brain = EnemyBrain::new(7, Vec2::new(10.0, 6.0), config).unwrap();
            let health = FpsTargetState::new(7, CharacterVitals::new(40, 40));
            let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
            FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap()
        };

        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let mut vulnerable = make_game();
        let mut low_defense = input(0.01, false, &senses, None);
        low_defense.player_defense_skill = 0;
        vulnerable.step(low_defense, collision).unwrap();
        low_defense.delta_seconds = 0.25;
        let hit_frame = vulnerable.step(low_defense, collision).unwrap();
        let hit = hit_frame.damage.first().expect("zero defense must be hit");
        assert_eq!(hit.event.kind, FpsDamageKind::EnemyMagicBolt);
        assert!((3..=10).contains(&hit.event.damage));
        assert_eq!(
            vulnerable.player_health().vitals().hp(),
            100 - i32::from(hit.event.damage)
        );

        let mut protected = make_game();
        let mut infinite_evasion = input(0.01, false, &senses, None);
        infinite_evasion.player_defense_skill = 1_000_000;
        protected.step(infinite_evasion, collision).unwrap();
        infinite_evasion.delta_seconds = 0.25;
        let miss_frame = protected.step(infinite_evasion, collision).unwrap();
        assert!(miss_frame.damage.is_empty());
        assert_eq!(protected.player_health().vitals().hp(), 100);
    }

    #[test]
    fn dm100_attack_roll_uses_live_campaign_ascension_multiplier() {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.01,
            attack_style: EnemyAttackStyle::MagicBolt,
            attack_damage: 7,
            attack_skill: 11,
            attack_damage_range: Some((3, 10)),
            melee_damage_range: Some((2, 8)),
            ..EnemyConfig::default()
        };
        // This stable actor seed misses with the unmodified 11*2 MAGIC_BOLT
        // accuracy roll but hits when Ascension's DM100 factor (4.5) is applied.
        let brain = EnemyBrain::new(44, Vec2::new(10.0, 6.0), config).unwrap();
        let health = FpsTargetState::new(44, CharacterVitals::new(40, 40));
        let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 44,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        let mut step = input(0.01, false, &senses, None);
        let ascension_multiplier = [4.5_f32];
        step.enemy_attack_roll_multipliers = &ascension_multiplier;
        game.step(step, collision).unwrap();
        step.delta_seconds = 0.25;
        let frame = game.step(step, collision).unwrap();
        assert_eq!(frame.damage.len(), 1);
        assert_eq!(frame.damage[0].event.kind, FpsDamageKind::EnemyMagicBolt);
    }

    #[test]
    fn scorpio_projectile_applies_damage_and_cripple_only_on_impact() {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let config = EnemyConfig {
            sight_range: 8.0,
            attack_range: 8.0,
            melee_range: 1.5,
            move_speed: 2.15,
            acceleration: 18.0,
            collision_radius: 0.30,
            attack_windup_seconds: 0.5,
            attack_recovery_seconds: 0.9,
            attack_damage: 35,
            attack_damage_range: Some((30, 40)),
            attack_style: EnemyAttackStyle::Projectile,
            projectile_speed: 18.0,
            retreat_when_hunting: true,
            on_hit_status_effect: Some(EnemyStatusEffect::Cripple),
            on_hit_status_chance_percent: 100,
            ..EnemyConfig::default()
        };
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 5.0), config).unwrap();
        let enemy_health = FpsTargetState::new(7, CharacterVitals::new(110, 110));
        let enemy = FpsEnemyUnit::new(brain, enemy_health, 0.30, 0.68, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let mut hit = None;
        for _ in 0..140 {
            let frame = game
                .step(input(STEP, false, &senses, None), collision)
                .unwrap();
            if let Some(feedback) = frame.damage.first().copied() {
                hit = Some(feedback);
                break;
            }
        }

        let feedback = hit.expect("Scorpio projectile should reach the player");
        assert_eq!(feedback.event.kind, FpsDamageKind::EnemyProjectile);
        assert_eq!(feedback.event.source_id, 7);
        assert!((30..=40).contains(&feedback.event.damage));
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Cripple),
            10.0
        );
        assert_eq!(game.player_status_effects.movement_multiplier(), 0.5);
    }

    #[test]
    fn player_debuffs_refresh_and_expire_on_the_simulation_clock() {
        let mut effects = PlayerStatusEffects::default();
        effects.apply(EnemyStatusEffect::Weakness);
        assert_eq!(effects.remaining_seconds(EnemyStatusEffect::Weakness), 20.0);

        effects.advance(6.0);
        assert_eq!(effects.remaining_seconds(EnemyStatusEffect::Weakness), 14.0);
        effects.apply(EnemyStatusEffect::Weakness);
        assert_eq!(effects.remaining_seconds(EnemyStatusEffect::Weakness), 20.0);

        effects.advance(20.0);
        assert_eq!(effects.remaining_seconds(EnemyStatusEffect::Weakness), 0.0);
    }

    #[test]
    fn tavern_spread_is_bounded_and_reversible() {
        let mut game = runtime(Vec2::new(10.0, 13.0));
        assert_eq!(game.tavern_spread_multiplier(), 1.0);
        game.set_tavern_impairment(1);
        assert_eq!(game.tavern_spread_multiplier(), 1.10);
        game.set_tavern_impairment(3);
        assert_eq!(game.tavern_spread_multiplier(), 1.40);
        game.set_tavern_impairment(255);
        assert_eq!(game.tavern_spread_multiplier(), 1.55);
        game.set_tavern_impairment(0);
        assert_eq!(game.tavern_spread_multiplier(), 1.0);
    }

    #[test]
    fn campaign_cripple_reconciliation_does_not_touch_other_effects() {
        let mut game = runtime(Vec2::new(10.0, 13.0));
        game.restore_player_status_effects([8.0, 10.0, 12.0, 4.0, 0.0])
            .unwrap();

        game.reconcile_campaign_cripple(6.0).unwrap();
        assert_eq!(game.player_status_effects.movement_multiplier(), 0.5);
        for invalid in [-1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                game.reconcile_campaign_cripple(invalid),
                Err(FpsRuntimeError::InvalidPlayerStatusEffectDuration)
            );
        }
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Cripple),
            6.0
        );
        game.reconcile_campaign_cripple(0.0).unwrap();
        assert_eq!(game.player_status_effects.movement_multiplier(), 1.0);
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Weakness),
            8.0
        );
    }

    #[test]
    fn campaign_status_effect_snapshot_restores_remaining_timers() {
        let mut game = runtime(Vec2::new(10.0, 13.0));
        game.restore_player_status_effects([8.0, 10.0, 12.0, 4.0, 3.0])
            .unwrap();
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Weakness),
            8.0
        );
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Vulnerable),
            10.0
        );
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Hex),
            12.0
        );
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Degrade),
            4.0
        );
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Cripple),
            3.0
        );
        assert_eq!(game.player_status_effects.movement_multiplier(), 0.5);

        assert_eq!(
            game.restore_player_status_effects([1.0, -1.0, 0.0, 0.0, 0.0]),
            Err(FpsRuntimeError::InvalidPlayerStatusEffectDuration)
        );
        // Invalid input is atomic: no previously restored timer is overwritten.
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Weakness),
            8.0
        );

        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        for _ in 0..300 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(
            (game.player_status_effect_remaining(EnemyStatusEffect::Weakness) - 5.5).abs() < 0.01
        );
        assert!(
            (game.player_status_effect_remaining(EnemyStatusEffect::Vulnerable) - 7.5).abs() < 0.01
        );
        assert!((game.player_status_effect_remaining(EnemyStatusEffect::Hex) - 9.5).abs() < 0.01);
        assert!(
            (game.player_status_effect_remaining(EnemyStatusEffect::Degrade) - 1.5).abs() < 0.01
        );
        assert!(
            (game.player_status_effect_remaining(EnemyStatusEffect::Cripple) - 0.5).abs() < 0.01
        );
        assert_eq!(game.player_status_effects.movement_multiplier(), 0.5);
    }

    #[test]
    fn weakness_and_hex_change_outgoing_fps_combat_parameters() {
        let mut effects = PlayerStatusEffects::default();
        assert_eq!(effects.outgoing_damage(18), 18);
        assert_eq!(effects.spread_multiplier(), 1.0);

        effects.apply(EnemyStatusEffect::Weakness);
        effects.apply(EnemyStatusEffect::Hex);
        assert_eq!(effects.outgoing_damage(18), 12);
        assert_eq!(effects.spread_multiplier(), 1.25);
    }

    #[test]
    fn shaman_vulnerable_debuff_increases_the_next_enemy_hit_and_expires() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let config = EnemyConfig {
            sight_range: 10.0,
            attack_range: 7.0,
            attack_windup_seconds: 0.25,
            attack_recovery_seconds: 0.5,
            attack_damage: 10,
            attack_style: EnemyAttackStyle::MagicBolt,
            on_hit_status_effect: Some(EnemyStatusEffect::Vulnerable),
            on_hit_status_chance_percent: 100,
            ..EnemyConfig::default()
        };
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 13.0), config).unwrap();
        let health = FpsTargetState::new(7, CharacterVitals::new(40, 40));
        let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        game.step(input(STEP, false, &senses, None), collision)
            .unwrap();
        let first_hit = game
            .step(input(0.25, false, &senses, None), collision)
            .unwrap();
        assert_eq!(first_hit.player_hp, 90);
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Vulnerable),
            20.0
        );

        game.step(input(0.51, false, &senses, None), collision)
            .unwrap();
        game.step(input(0.01, false, &senses, None), collision)
            .unwrap();
        let second_hit = game
            .step(input(0.25, false, &senses, None), collision)
            .unwrap();

        assert_eq!(second_hit.player_hp, 77);
        assert_eq!(
            game.player_status_effect_remaining(EnemyStatusEffect::Vulnerable),
            20.0
        );
    }

    #[test]
    fn hitscan_applies_damage_on_the_firing_step_and_tracer_is_visual_only() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let fired = game
            .step(input(STEP, true, &senses, None), collision)
            .unwrap();
        let hit = fired
            .shot
            .expect("hitscan resolves on the firing fixed step");
        assert_eq!(hit.hit.target_id, 7);
        assert_eq!(hit.damage, 18);
        assert_eq!(fired.damage.len(), 1);
        assert_eq!(fired.damage[0].hp_before, 40);
        assert_eq!(fired.damage[0].hp_after, 22);
        assert_eq!(fired.damage[0].event.kind, FpsDamageKind::PlayerFirearm);
        assert_eq!(fired.weapon.magazine, 2);
        assert_eq!(game.enemies()[0].health().vitals().hp(), 22);
        assert!(fired.projectiles.is_empty());
        let trace = fired.tracer.expect("shot emits a visual-only tracer");
        assert_eq!(trace.muzzle, fired.aim_ray.origin);
        assert_eq!(trace.end, hit.hit.point);
        assert!(trace.impact);
        assert_eq!(fired.enemies[0].brain.mode, EnemyMode::Recovering);

        let cooldown = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        assert!(cooldown.shot.is_none());
        assert!(cooldown.damage.is_empty());
        assert!(cooldown.tracer.is_none());
    }

    fn jack(enemy_y: f32) -> FpsRuntime {
        let mut game = runtime(Vec2::new(10.0, enemy_y));
        game.replace_weapon(
            WeaponState::new(crate::weapon::JACK_THE_RIPPER_GAMEPLAY_PROFILE, 6, 36).unwrap(),
        );
        game
    }

    #[test]
    fn jack_partial_cover_clips_individual_paths_and_groups_damage() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..Default::default()
        }];
        let mut game = jack(13.0);
        let mut buffers = FpsStepBuffers::default();
        let mut tick = input(STEP, true, &senses, Some(1.0));
        let muzzle = Vec3::new(10.2, 10.2, 0.5);
        tick.muzzle_position = Some(muzzle);
        tick.aim_ray_override = Some(AimRay {
            origin: Vec3::new(10.0, 10.0, 0.8),
            direction: Vec3::new(0.0, 1.0, 0.0),
        });
        let mut blocked = 0_u16;
        let fired = game
            .step_with_pellet_query(tick, grid, &mut buffers, |ray| {
                if ray.direction.x >= 0.0 {
                    blocked += 1;
                    Ok(Some(1.0))
                } else {
                    Ok(None)
                }
            })
            .unwrap();
        assert!((1..10).contains(&blocked));
        assert_eq!(fired.pellet_traces.len(), 10);
        for trace in &fired.pellet_traces {
            assert_eq!(trace.muzzle, muzzle);
            assert!(trace.impact);
            if trace.end.x >= 10.0 {
                assert!(trace.end.y <= 11.0);
            } else {
                assert!(trace.end.y > 12.5);
            }
        }
        assert_eq!(fired.damage.len(), 1);
        assert_eq!(fired.damage[0].event.damage, (10 - blocked) * COMBAT.damage);
        assert_eq!(fired.tracer.unwrap().end, fired.shot.unwrap().hit.point);
        assert_eq!(fired.weapon.magazine, 5);
        buffers.recycle(fired);
        let held = game
            .step_with_pellet_query(tick, grid, &mut buffers, |_| panic!("cooldown cast"))
            .unwrap();
        assert!(held.pellet_traces.is_empty());
    }

    #[test]
    fn jack_only_counts_precision_for_pellets_inside_the_zone_and_lands_less_at_range() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..Default::default()
        }];
        let mut tick = input(STEP, true, &senses, None);
        let mut game = jack(12.0);
        let hitbox = game.enemies[0].hitbox();
        let threshold = hitbox.center.z + 0.72 * hitbox.half_height;
        tick.aim_ray_override = Some(AimRay {
            origin: Vec3::new(10.0, 10.0, threshold),
            direction: Vec3::new(0.0, 1.0, 0.0),
        });
        let close = game.step(tick, grid).unwrap();
        let precise = close
            .pellet_traces
            .iter()
            .filter(|t| t.end.z >= threshold)
            .count() as u16;
        assert!((1..10).contains(&precise));
        assert_eq!(close.shot.unwrap().damage, 10 * COMBAT.damage);
        assert_eq!(close.damage[0].event.damage, (10 + precise) * COMBAT.damage);
        let far = jack(19.0).step(tick, grid).unwrap();
        let landed = far.pellet_traces.iter().filter(|t| t.impact).count() as u16;
        assert!((1..10).contains(&landed));
        assert_eq!(far.shot.unwrap().damage, landed * COMBAT.damage);
    }

    #[test]
    fn jack_scatter_follows_shots_and_status_even_on_a_vertical_ray() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..Default::default()
        }];
        let mut tick = input(STEP, true, &senses, None);
        let origin = Vec3::new(10.0, 10.0, 0.8);
        tick.aim_ray_override = Some(AimRay {
            origin,
            direction: Vec3::new(0.0, 0.0, 1.0),
        });
        let mut game = jack(13.0);
        let mut hexed = game.clone();
        hexed.player_status_effects.apply(EnemyStatusEffect::Hex);
        let first = game.step(tick, grid).unwrap().pellet_traces;
        let wider = hexed.step(tick, grid).unwrap().pellet_traces;
        assert_eq!(first, jack(13.0).step(tick, grid).unwrap().pellet_traces);
        assert_eq!(first.len(), 10);
        let slope = |p: Vec3| (p.x - origin.x).hypot(p.y - origin.y) / (p.z - origin.z);
        let mut previous = 0.0;
        for (trace, wide) in first.iter().zip(&wider) {
            assert!(!trace.impact && slope(trace.end) > previous);
            previous = slope(trace.end);
            assert!((slope(wide.end) - previous * 1.25).abs() < 1e-5);
        }
        assert!(previous <= crate::weapon::JACK_THE_RIPPER_GAMEPLAY_PROFILE.spread_radians);
        for _ in 0..132 {
            game.step(input(STEP, false, &senses, None), grid).unwrap();
        }
        let second = game.step(tick, grid).unwrap().pellet_traces;
        assert_eq!(second.len(), 10);
        assert!(first.iter().zip(second).all(|(a, b)| a.end != b.end));
    }

    #[test]
    fn jack_query_failure_rolls_back_the_whole_step_and_other_slots_skip_queries() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            ..Default::default()
        }];
        let tick = input(STEP, true, &senses, None);
        let mut game = jack(13.0);
        let before = game.clone();
        let mut buffers = FpsStepBuffers::default();
        let mut calls = 0;
        let result = game.step_with_pellet_query(tick, grid, &mut buffers, |_| {
            calls += 1;
            Ok((calls == 7).then_some(f32::NAN))
        });
        assert_eq!(
            result,
            Err(FpsRuntimeError::Combat(CombatError::Hitscan(
                HitscanError::InvalidOcclusionDistance
            )))
        );
        assert_eq!(game, before);
        for profile in [
            AK47_GAMEPLAY_PROFILE,
            crate::weapon::SAIGA12_GAMEPLAY_PROFILE,
        ] {
            let mut other = runtime(Vec2::new(10.0, 13.0));
            other.replace_weapon(WeaponState::new(profile, 2, 8).unwrap());
            let fired = other
                .step_with_pellet_query(tick, grid, &mut buffers, |_| panic!("legacy cast"))
                .unwrap();
            assert!(fired.pellet_traces.is_empty() && fired.shot.is_some());
        }
    }

    #[test]
    fn melee_parry_staggers_and_counter_is_a_single_transaction_without_ammo() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let tick = input(STEP, false, &senses, None);
        for (lead, status, amount) in [(0.15, 1, 12), (0.05, 2, 16)] {
            let mut game = runtime(Vec2::new(10.5, 10.0));
            game.step(tick, grid).unwrap();
            game.step(input(0.25 - lead, false, &senses, None), grid)
                .unwrap();
            assert_eq!(game.parry_status(), status);
            game.press_parry();
            game.press_parry();
            let parried = game.step(tick, grid).unwrap();
            assert_eq!(game.parry_event(), Some(ParryEvent::Guard));
            assert_eq!(game.parry_status(), status + 2);
            assert_eq!(parried.enemies[0].brain.mode, EnemyMode::Recovering);
            assert!(parried.damage.is_empty());
            game.press_parry();
            let before = game.clone();
            let mut invalid = tick;
            invalid.player_defense_roll_multiplier = f32::NAN;
            assert!(game.step(invalid, grid).is_err());
            assert_eq!(before, game);
            let counter = game.step(tick, grid).unwrap();
            assert_eq!(counter.damage.len(), 1);
            assert_eq!(
                game.parry_event(),
                Some(ParryEvent::Counter {
                    perfect: status == 2
                })
            );
            assert_eq!(counter.damage[0].event.kind, FpsDamageKind::PlayerCounter);
            assert_eq!(counter.damage[0].event.damage, amount);
            assert_eq!(counter.damage[0].event.target_id, 7);
            assert_eq!(counter.enemies[0].health, 40 - i32::from(amount));
            assert_eq!(counter.weapon.magazine, 3);
            assert!(counter.weapon.shot.is_none());
            assert_eq!(game.parry_status(), 0);
            assert!(game.step(tick, grid).unwrap().damage.is_empty());
            assert_eq!(game.parry_event(), None);
        }
    }

    #[test]
    fn counter_streak_is_capped_and_resets_on_miss_damage_and_timeout() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let tick = input(STEP, false, &senses, None);
        let pos = Vec2::new(10.5, 10.0);
        let mut game = runtime(pos);
        game.enemies[0].health = FpsTargetState::new(7, CharacterVitals::new(100, 100));
        for (streak, damage) in [(1, 12), (2, 14), (3, 16), (3, 16)] {
            for _ in 0..180 {
                game.step(tick, grid).unwrap();
                if game.parry_status() == 1 {
                    break;
                }
            }
            assert_eq!(game.parry_status(), 1);
            game.press_parry();
            game.step(tick, grid).unwrap();
            game.press_parry();
            let frame = game.step(tick, grid).unwrap();
            assert_eq!(frame.damage[0].event.damage, damage);
            assert_eq!(game.counter_streak(), streak);
        }

        let mut missed = game.clone();
        missed.press_parry();
        missed.step(tick, grid).unwrap();
        assert_eq!(missed.counter_streak(), 0);

        let mut attacked = game.clone();
        for _ in 0..140 {
            attacked.step(tick, grid).unwrap();
            if attacked.player_health.vitals().hp() < 100 {
                break;
            }
        }
        assert!(attacked.player_health.vitals().hp() < 100);
        assert_eq!(attacked.counter_streak(), 0);

        let mut synced = game.clone();
        for hp in [100, 99] {
            synced
                .sync_campaign_snapshot(synced.player.position(), hp, true, &[(pos, 42, true)])
                .unwrap();
            assert_eq!(synced.counter_streak(), if hp == 100 { 3 } else { 0 });
        }
        let hidden = input(STEP, false, &[], None);
        for _ in 0..359 {
            game.step(hidden, grid).unwrap();
        }
        assert_eq!(game.counter_streak(), 3);
        game.step(hidden, grid).unwrap();
        assert_eq!(game.counter_streak(), 0);
    }

    #[test]
    fn parry_motion_uses_only_simulation_time_and_preserves_aim() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let tick = input(STEP, false, &senses, None);
        let mut game = runtime(Vec2::new(10.5, 10.));
        game.step(tick, grid).unwrap();
        game.step(input(0.2, false, &senses, None), grid).unwrap();
        game.press_parry();
        game.step(tick, grid).unwrap();
        let mut coarse = game.clone();
        for _ in 0..6 {
            game.step(tick, grid).unwrap();
        }
        coarse
            .step(input(0.05, false, &senses, None), grid)
            .unwrap();
        let guard = game.parry_motion();
        assert!((guard[0] - 1.).abs() < 1e-5 && guard[1] == 0.);
        assert!((coarse.parry_motion()[0] - guard[0]).abs() < 1e-5);
        assert_eq!(game.parry_motion(), guard);
        game.press_parry();
        assert_eq!(game.step(tick, grid).unwrap().damage.len(), 1);
        let mut last = game.parry_motion();
        for n in 1..=24 {
            assert!(game.step(tick, grid).unwrap().damage.is_empty());
            let now = game.parry_motion();
            assert!(now[0] <= last[0] && now[0] >= 0.);
            assert!((0.0..=1.0).contains(&now[1]));
            if n <= 6 {
                assert!(now[1] > last[1]);
            } else {
                assert!(now[1] < last[1]);
            }
            last = now;
        }
        assert_eq!(last, [0.; 2]);
        assert_eq!(game.player.yaw_radians(), 0.);
        assert_eq!(game.player.pitch_radians(), 0.);
    }

    #[test]
    fn parry_miss_does_not_cancel_a_ranged_attack() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        let tick = input(STEP, false, &senses, None);
        let pos = Vec2::new(10., 5.);
        let mut game = runtime(pos);
        game.enemies[0].brain = EnemyBrain::new(
            7,
            pos,
            EnemyConfig {
                attack_style: EnemyAttackStyle::Projectile,
                attack_range: 8.,
                ..Default::default()
            },
        )
        .unwrap();
        game.step(tick, grid).unwrap();
        game.step(input(0.2, false, &senses, None), grid).unwrap();
        assert_eq!(game.enemies[0].brain.mode(), EnemyMode::WindingUp);
        assert_eq!(game.parry_status(), 0);
        game.press_parry();
        game.step(tick, grid).unwrap();
        let mut incoming = 0;
        for n in 1..=48 {
            let frame = game.step(tick, grid).unwrap();
            for hit in frame.damage {
                assert_eq!(hit.event.kind, FpsDamageKind::EnemyProjectile);
                incoming += 1;
            }
            let [guard, strike] = game.parry_motion();
            assert_eq!(guard, 0.);
            assert!((-1.0..=0.0).contains(&strike));
            if n == 6 {
                assert!(strike < -0.99);
            }
            if n >= 24 {
                assert_eq!(strike, 0.);
            }
        }
        assert_eq!(incoming, 1);
    }

    #[test]
    fn simultaneous_melee_parries_only_one_stable_attacker() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [7, 3].map(|enemy_id| FpsEnemySense {
            enemy_id,
            player_visible: true,
            ..Default::default()
        });
        let tick = input(STEP, false, &senses, None);
        for reversed in [false, true] {
            let mut game = runtime(Vec2::new(10.5, 10.0));
            game.enemies.push(
                FpsEnemyUnit::new(
                    EnemyBrain::new(3, Vec2::new(9.5, 10.0), EnemyConfig::default()).unwrap(),
                    FpsTargetState::new(3, CharacterVitals::new(40, 40)),
                    0.4,
                    0.68,
                    0.8,
                )
                .unwrap(),
            );
            if reversed {
                game.enemies.reverse();
            }
            game.step(tick, grid).unwrap();
            game.step(input(0.245, false, &senses, None), grid).unwrap();
            game.press_parry();
            let frame = game.step(tick, grid).unwrap();
            assert_eq!(frame.damage.len(), 1);
            assert_eq!(frame.damage[0].event.source_id, 7);
            assert_eq!(game.parry_status(), 4);
            game.press_parry();
            let counter = game.step(tick, grid).unwrap();
            assert_eq!(counter.damage.len(), 1);
            assert_eq!(counter.damage[0].event.target_id, 3);
        }
    }

    #[test]
    fn missed_parry_exposes_player_and_recovery_cannot_buffer_input() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let tick = input(STEP, false, &senses, None);
        let mut game = runtime(Vec2::new(10.5, 10.0));
        game.step(tick, grid).unwrap();
        game.press_parry();
        game.step(tick, grid).unwrap();
        for _ in 0..54 {
            assert_eq!(game.parry_status(), 5);
            game.press_parry();
            game.step(tick, grid).unwrap();
        }
        assert_eq!(game.parry_status(), 0);
        assert_eq!(game.player_health().vitals().hp(), 88);
    }

    #[test]
    fn counter_expires_and_cannot_hit_through_cover() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..Default::default()
        }];
        let tick = input(STEP, false, &senses, None);
        let mut game = runtime(Vec2::new(10.5, 10.0));
        game.step(tick, grid).unwrap();
        game.step(input(0.2, false, &senses, None), grid).unwrap();
        game.press_parry();
        game.step(tick, grid).unwrap();
        let mut hidden = game.clone();
        hidden.press_parry();
        let blocked = hidden.step(input(STEP, false, &[], None), grid).unwrap();
        assert!(blocked.damage.is_empty());
        assert_eq!(hidden.parry_status(), 0);
        hidden.step(tick, grid).unwrap();
        assert_eq!(hidden.parry_motion()[1], 0.);
        let mut dead = game.clone();
        dead.press_parry();
        dead.sync_campaign_snapshot(
            dead.player.position(),
            100,
            true,
            &[(Vec2::new(10.5, 10.), 0, false)],
        )
        .unwrap();
        assert!(dead.step(tick, grid).unwrap().damage.is_empty());
        assert_eq!(dead.parry_motion(), [0.; 2]);
        for _ in 0..35 {
            game.step(tick, grid).unwrap();
        }
        assert_eq!(game.parry_status(), 4);
        game.press_parry();
        assert!(game.step(tick, grid).unwrap().damage.is_empty());
        assert_eq!(game.parry_status(), 0);
        game.step(tick, grid).unwrap();
        assert_eq!(game.parry_motion(), [0.; 2]);
    }

    #[test]
    fn earthen_armor_drink_reduces_real_melee_damage_and_expires() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let mut armored = runtime(Vec2::new(10.5, 10.0));
        assert_eq!(
            armored.start_exotic_drink(ExoticDrinkKind::EarthenArmor, 2, 2),
            Err(UseError::InvalidBinding)
        );
        assert_eq!(
            armored.start_earthen_armor(2, 2, 31),
            Err(UseError::InvalidBinding)
        );
        let canceled = armored.start_earthen_armor(2, 2, 30).unwrap();
        assert!(armored.cancel_identify_scroll(canceled));
        assert_eq!(armored.barkskin_level(), 0);
        let token = armored.start_earthen_armor(2, 2, 30).unwrap();
        for _ in 0..59 {
            armored.step(input(STEP, false, &[], None), grid).unwrap();
            assert_eq!(armored.barkskin_level(), 0);
        }
        armored.step(input(STEP, false, &[], None), grid).unwrap();
        assert_eq!(armored.barkskin_level(), 12);
        assert_eq!(armored.exotic_drink_receipt().unwrap().remaining_count, 1);
        assert!(armored.acknowledge_scroll_receipt(token));
        let words = armored.player_effect_snapshot();
        let mut unarmored = armored.clone();
        unarmored
            .restore_player_effect_snapshot(
                &words[..FpsRuntime::MAGICAL_SIGHT_EFFECT_SNAPSHOT_WORDS],
            )
            .unwrap();
        assert_eq!(unarmored.barkskin_level(), 0);
        armored.restore_player_effect_snapshot(&words).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        for game in [&mut armored, &mut unarmored] {
            game.step(input(0.01, false, &senses, None), grid).unwrap();
            game.player_status_effects
                .apply(EnemyStatusEffect::Vulnerable);
        }
        let protected_hit = armored
            .step(input(0.25, false, &senses, None), grid)
            .unwrap();
        let normal_hit = unarmored
            .step(input(0.25, false, &senses, None), grid)
            .unwrap();
        assert_eq!(
            protected_hit.damage[0].event.kind,
            FpsDamageKind::EnemyMelee
        );
        assert_eq!(
            protected_hit.damage[0].event.damage,
            normal_hit.damage[0].event.damage
        );
        assert!(protected_hit.player_hp > normal_hit.player_hp);
        for kind in [
            FpsDamageKind::EnemyMagicBolt,
            FpsDamageKind::Poison,
            FpsDamageKind::Burning,
            FpsDamageKind::PlayerPulse,
        ] {
            assert_eq!(
                armored.physical_armor_reduction(FpsDamageEvent {
                    source_id: 7,
                    target_id: 1,
                    damage: 12,
                    kind
                }),
                0
            );
        }
        armored.barkskin.advance(600.0);
        assert_eq!(armored.barkskin_level(), 0);
    }

    #[test]
    fn challenge_confirmation_protects_native_hits_and_expires_outside() {
        let map = open_collision();
        let grid = dungeon_core::grid::Grid::new(20, 20).unwrap();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let passable: Vec<_> = map.iter().map(|&wall| !wall).collect();
        let avoid = [false; 400];
        let terrain = || ChallengeTerrain {
            grid,
            depth: 5,
            blocking: &map,
            passable: &passable,
            avoid: &avoid,
        };
        let mut game = runtime(Vec2::new(10.5, 10.0));
        let canceled = game
            .start_exotic_scroll(ExoticScrollKind::Challenge, 14, 2, 10)
            .unwrap();
        assert!(!game.confirm_challenge(canceled, terrain()));
        assert!(game.cancel_identify_scroll(canceled));
        assert!(!game.confirm_challenge(canceled, terrain()));
        let token = game
            .start_exotic_scroll(ExoticScrollKind::Challenge, 14, 2, 10)
            .unwrap();
        for _ in 0..60 {
            game.step(input(STEP, false, &[], None), collision).unwrap();
        }
        assert!(game.exotic_scroll_receipt().is_some());
        assert_eq!(game.challenge_remaining(), 0.0);
        let mut control = game.clone();
        assert!(game.confirm_challenge(token, terrain()));
        let origin = collision.cell_at(game.player.position()).unwrap();
        assert!(game.challenge_protects(origin));
        assert_eq!(game.challenge_cells().len(), 9);
        assert_eq!(
            game.enemies[0].brain.last_known_target(),
            Some(game.player.position())
        );
        assert!(!game.confirm_challenge(token, terrain()));
        assert_eq!(game.challenge_remaining(), 100.0);
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        // Re-share an identical damage roll and attack pose between the
        // protected and control fixtures; only the arena differs on contact.
        control.enemies = game.enemies.clone();
        for subject in [&mut game, &mut control] {
            subject
                .step(input(0.01, false, &senses, None), collision)
                .unwrap();
        }
        let protected = game
            .step(input(0.25, false, &senses, None), collision)
            .unwrap();
        let unprotected = control
            .step(input(0.25, false, &senses, None), collision)
            .unwrap();
        assert!(protected.player_hp > unprotected.player_hp);
        assert_eq!(protected.damage[0].event.kind, FpsDamageKind::EnemyMelee);
        assert_eq!(unprotected.damage[0].event.kind, FpsDamageKind::EnemyMelee);
        assert!(!game.challenge_protects(0));
        game.reconcile_challenge_position(0);
        assert_eq!(game.challenge_remaining(), 0.0);
        assert!(game.challenge_cells().is_empty());
    }

    #[test]
    fn enemy_attack_event_damages_the_player_on_the_same_fixed_step() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(10.5, 10.0));
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let telegraph = game
            .step(input(0.01, false, &senses, None), collision)
            .unwrap();
        assert!(telegraph.damage.is_empty());
        assert_eq!(telegraph.enemies[0].brain.mode, EnemyMode::WindingUp);

        let attack = game
            .step(input(0.25, false, &senses, None), collision)
            .unwrap();
        assert_eq!(attack.damage.len(), 1);
        assert_eq!(attack.damage[0].event.source_id, 7);
        assert_eq!(attack.damage[0].event.target_id, 1);
        assert_eq!(attack.damage[0].event.kind, FpsDamageKind::EnemyMelee);
        assert_eq!(attack.player_hp, 88);
        assert!(attack.player_alive);
    }

    #[test]
    fn dm100_magic_bolt_telegraphs_then_damages_from_ranged_distance() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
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
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 16.0), config).unwrap();
        let health = FpsTargetState::new(7, CharacterVitals::new(40, 40));
        // The enemy volume reaches the calibrated 1.36-unit horizontal eye line.
        let enemy = FpsEnemyUnit::new(brain, health, 0.4, 0.68, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let telegraph = game
            .step(input(0.01, false, &senses, None), collision)
            .unwrap();
        assert!(telegraph.damage.is_empty());
        assert_eq!(telegraph.enemies[0].brain.mode, EnemyMode::WindingUp);
        assert_eq!(telegraph.player_hp, 100);

        let charging = game
            .step(input(0.90, false, &senses, None), collision)
            .unwrap();
        assert!(charging.damage.is_empty());
        assert_eq!(charging.player_hp, 100);

        let fired = game
            .step(input(0.12, false, &senses, None), collision)
            .unwrap();
        assert_eq!(fired.damage.len(), 1);
        assert_eq!(fired.damage[0].event.source_id, 7);
        assert_eq!(fired.damage[0].event.target_id, 1);
        assert_eq!(fired.damage[0].event.kind, FpsDamageKind::EnemyMagicBolt);
        assert_eq!(fired.damage[0].event.damage, 7);
        assert_eq!(fired.player_hp, 93);
    }

    fn runtime_with_active_projectile() -> FpsRuntime {
        let mut game = runtime(Vec2::new(10.0, 14.0));
        game.enemy_projectiles
            .spawn_directed(DirectedProjectileShot {
                source_id: 7,
                origin: Vec3::new(5.5, 5.5, 0.8),
                target: Vec3::new(5.5, 15.5, 0.8),
                damage: 1,
                max_distance: 10.0,
                speed: 4.0,
                on_hit_status_effect: None,
            })
            .unwrap();
        game
    }

    #[test]
    fn buffered_steps_reuse_storage_and_discard_rejected_motion() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime_with_active_projectile();
        let mut reference = game.clone();
        let mut buffers = FpsStepBuffers::default();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            ..FpsEnemySense::default()
        }];
        let mut request = input(STEP, false, &senses, None);
        request.controls.move_forward = 1.0;
        let mut previous = None;
        for tick in 0..24 {
            let projectiles = buffers.staged_projectiles.as_ptr();
            let targets = buffers.hitboxes.as_ptr();
            let actors = buffers.staged_enemies.as_ptr();
            let frames = buffers.enemy_frames.as_ptr();
            let visuals = buffers.projectile_frames.as_ptr();
            if tick == 5 {
                let mut invalid = request;
                invalid.controls.look_delta_y = 12.0;
                invalid.player_defense_roll_multiplier = f32::NAN;
                assert!(game.step_with_buffers(invalid, grid, &mut buffers).is_err());
                assert_eq!(game, reference);
            }
            let frame = game.step_with_buffers(request, grid, &mut buffers).unwrap();
            assert_eq!(frame, reference.step(request, grid).unwrap());
            assert_eq!(game, reference);
            if tick >= 2 {
                assert_eq!(game.projectiles().len(), 1);
                assert_eq!(game.projectiles().as_ptr(), projectiles);
                assert_eq!(buffers.hitboxes.as_ptr(), targets);
                assert_eq!(game.enemies().as_ptr(), actors);
                assert_eq!(frame.enemies.as_ptr(), frames);
                assert_eq!(frame.projectiles.as_ptr(), visuals);
                assert_eq!(frame.projectiles, game.projectiles());
            }
            if let Some(old) = previous.replace(frame) {
                buffers.recycle(old);
            }
        }

        let visuals = buffers.projectile_frames.as_ptr();
        let mut empty = runtime(Vec2::new(10.0, 14.0));
        let quiet = empty
            .step_with_buffers(request, grid, &mut buffers)
            .unwrap();
        assert!(quiet.projectiles.is_empty());
        assert_eq!(quiet.projectiles.as_ptr(), visuals);
    }

    #[test]
    fn recycled_feedback_clears_old_events_and_keeps_the_allocation() {
        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        let quiet = input(0.01, false, &senses, None);
        let hit = input(0.25, false, &senses, None);
        let mut reference = runtime(Vec2::new(10.5, 10.0));
        let expected_quiet = reference.step(quiet, grid).unwrap();
        let expected_hit = reference.step(hit, grid).unwrap();
        assert!(expected_quiet.damage.is_empty());
        assert_eq!(expected_hit.damage.len(), 1);

        let mut buffers = FpsStepBuffers::default();
        let mut storage = None;
        for _ in 0..3 {
            let mut game = runtime(Vec2::new(10.5, 10.0));
            for (request, expected) in [(quiet, &expected_quiet), (hit, &expected_hit)] {
                let frame = game.step_with_buffers(request, grid, &mut buffers).unwrap();
                assert_eq!(&frame, expected);
                if let Some(ptr) = storage {
                    assert_eq!(frame.damage.as_ptr(), ptr);
                }
                if !frame.damage.is_empty() {
                    storage = Some(frame.damage.as_ptr());
                }
                buffers.recycle(frame);
            }
        }
    }

    #[test]
    #[ignore = "CPU benchmark of fixed-step presentation buffer reuse"]
    fn step_buffers_bench() {
        use std::hint::black_box;
        use std::time::{Duration, Instant};

        let map = open_collision();
        let grid = GridCollision::new(20, 20, &map).unwrap();
        let initial = runtime_with_active_projectile();
        let request = input(STEP, false, &[], None);
        let measure = |reuse: bool| {
            let mut total = Duration::ZERO;
            let mut buffers = FpsStepBuffers::default();
            for _ in 0..500 {
                let mut game = initial.clone();
                let mut previous = None;
                let start = Instant::now();
                for _ in 0..120 {
                    let frame = game.step_with_buffers(request, grid, &mut buffers).unwrap();
                    black_box(&frame);
                    if let Some(old) = previous.replace(frame) {
                        // Both variants recycle all other scratch storage.
                        buffers.recycle(old);
                        if !reuse {
                            buffers.projectile_frames = Vec::new();
                            buffers.damage = Vec::new();
                        }
                    }
                }
                total += start.elapsed();
                assert_eq!(game.projectiles().len(), 1);
            }
            total
        };
        let mut discard = [Duration::ZERO; 5];
        let mut reuse = [Duration::ZERO; 5];
        for (round, (a, b)) in discard.iter_mut().zip(&mut reuse).enumerate() {
            if round % 2 == 0 {
                *a = measure(false);
                *b = measure(true);
            } else {
                *b = measure(true);
                *a = measure(false);
            }
        }
        discard.sort_unstable();
        reuse.sort_unstable();
        eprintln!(
            "60k fixed steps, one active projectile, median of 5: discard {:?}, recycle {:?}",
            discard[2], reuse[2]
        );
    }

    #[test]
    fn invalid_world_occlusion_rolls_back_movement_weapon_and_ai() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let before = game.clone();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let error = game
            .step(input(STEP, true, &senses, Some(0.0)), collision)
            .unwrap_err();

        assert_eq!(
            error,
            FpsRuntimeError::Combat(CombatError::Hitscan(
                crate::hitscan::HitscanError::InvalidOcclusionDistance
            ))
        );
        assert_eq!(game, before);
    }

    #[test]
    fn rejects_unknown_and_duplicate_perception_entries() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(10.0, 13.0));
        let unknown = [FpsEnemySense {
            enemy_id: 99,
            player_visible: true,
            magic_bolt_path_clear: true,
            noise: None,
        }];
        assert_eq!(
            game.step(input(STEP, false, &unknown, None), collision),
            Err(FpsRuntimeError::UnknownEnemySense { enemy_id: 99 })
        );

        let duplicate = [
            FpsEnemySense {
                enemy_id: 7,
                player_visible: true,
                magic_bolt_path_clear: true,
                noise: None,
            },
            FpsEnemySense {
                enemy_id: 7,
                player_visible: false,
                magic_bolt_path_clear: true,
                noise: None,
            },
        ];
        assert_eq!(
            game.step(input(STEP, false, &duplicate, None), collision),
            Err(FpsRuntimeError::DuplicateEnemySense { enemy_id: 7 })
        );
    }

    #[test]
    fn constructor_rejects_mismatched_or_duplicate_entity_ids() {
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 13.0), EnemyConfig::default()).unwrap();
        let wrong_health = FpsTargetState::new(8, CharacterVitals::new(40, 40));

        assert!(matches!(
            FpsEnemyUnit::new(brain, wrong_health, 0.4, 0.5, 0.8),
            Err(FpsRuntimeError::EnemyHealthIdMismatch {
                enemy_id: 7,
                health_id: 8
            })
        ));

        let duplicate_brain =
            EnemyBrain::new(1, Vec2::new(10.0, 13.0), EnemyConfig::default()).unwrap();
        let duplicate_enemy = FpsEnemyUnit::new(
            duplicate_brain,
            FpsTargetState::new(1, CharacterVitals::new(40, 40)),
            0.4,
            0.5,
            0.8,
        )
        .unwrap();
        assert_eq!(
            FpsRuntime::new(player, player_health, weapon, COMBAT, vec![duplicate_enemy]),
            Err(FpsRuntimeError::DuplicateEntityId { entity_id: 1 })
        );
    }

    #[test]
    fn dead_enemy_starts_out_of_the_projectile_target_set() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let brain = EnemyBrain::new(7, Vec2::new(10.0, 13.0), EnemyConfig::default()).unwrap();
        let dead_health = FpsTargetState::new(7, CharacterVitals::new(0, 40));
        let enemy = FpsEnemyUnit::new(brain, dead_health, 0.4, 0.5, 0.8).unwrap();
        let mut game = FpsRuntime::new(player, player_health, weapon, COMBAT, vec![enemy]).unwrap();

        let frame = game.step(input(STEP, true, &[], None), collision).unwrap();

        assert!(frame.shot.is_none());
        assert_eq!(frame.weapon.magazine, 2);
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Dead);
        assert!(!frame.enemies[0].alive);
    }

    #[test]
    fn player_movement_is_part_of_the_same_fixed_step_runtime() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(15.0, 15.0));
        let mut frame_input = input(STEP, false, &[], None);
        frame_input.controls = ControlInput {
            move_forward: 1.0,
            ..ControlInput::default()
        };

        let frame = game.step(frame_input, collision).unwrap();

        assert!(frame.player_position.y > 10.0);
        assert_eq!(frame.player_position, game.player_controller().position());
    }

    #[test]
    fn visible_enemy_alerts_hidden_allies_through_rust_noise_network() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let player =
            PlayerController::new(Vec2::new(10.0, 10.0), 0.0, ControllerConfig::default()).unwrap();
        let player_health = FpsTargetState::new(1, CharacterVitals::new(100, 100));
        let weapon = WeaponState::new(AK47_GAMEPLAY_PROFILE, 3, 30).unwrap();
        let spotter = FpsEnemyUnit::new(
            EnemyBrain::new(7, Vec2::new(10.0, 8.0), EnemyConfig::default()).unwrap(),
            FpsTargetState::new(7, CharacterVitals::new(40, 40)),
            0.4,
            0.68,
            0.8,
        )
        .unwrap();
        let ally = FpsEnemyUnit::new(
            EnemyBrain::new(8, Vec2::new(11.0, 6.5), EnemyConfig::default()).unwrap(),
            FpsTargetState::new(8, CharacterVitals::new(40, 40)),
            0.4,
            0.68,
            0.8,
        )
        .unwrap();
        let mut game =
            FpsRuntime::new(player, player_health, weapon, COMBAT, vec![spotter, ally]).unwrap();
        let senses = [
            FpsEnemySense {
                enemy_id: 7,
                player_visible: true,
                magic_bolt_path_clear: true,
                noise: None,
            },
            FpsEnemySense {
                enemy_id: 8,
                player_visible: false,
                magic_bolt_path_clear: false,
                noise: None,
            },
        ];

        let mut reordered = game.clone();
        let mut sparse = game.clone();
        let frame = game
            .step(input(STEP, false, &senses, None), collision)
            .unwrap();
        let reversed = [senses[1], senses[0]];
        let reordered_frame = reordered
            .step(input(STEP, false, &reversed, None), collision)
            .unwrap();
        let sparse_frame = sparse
            .step(input(STEP, false, &senses[..1], None), collision)
            .unwrap();
        assert_eq!(frame, reordered_frame);
        assert_eq!(frame, sparse_frame);
        assert_eq!(game, reordered);
        assert_eq!(game, sparse);
        assert_eq!(frame.enemies[0].brain.mode, EnemyMode::Chasing);
        assert_eq!(frame.enemies[1].brain.mode, EnemyMode::Investigating);
        assert_eq!(
            frame.enemies[1].brain.target_position,
            Some(Vec2::new(10.0, 8.0))
        );
    }

    #[test]
    fn sprint_footsteps_alert_hidden_enemies_while_walking_remains_quieter() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut walking_game = runtime(Vec2::new(10.0, 7.0));
        let mut sprinting_game = runtime(Vec2::new(10.0, 7.0));

        let mut walking_input = input(0.25, false, &[], None);
        walking_input.controls = ControlInput {
            move_forward: 1.0,
            sprint: false,
            ..ControlInput::default()
        };
        let mut sprinting_input = walking_input;
        sprinting_input.controls.sprint = true;

        let walking = walking_game.step(walking_input, collision).unwrap();
        let sprinting = sprinting_game.step(sprinting_input, collision).unwrap();

        assert_eq!(walking.enemies[0].brain.mode, EnemyMode::Idle);
        assert_eq!(sprinting.enemies[0].brain.mode, EnemyMode::Investigating);
        assert_eq!(
            sprinting.enemies[0].brain.target_position,
            Some(sprinting.player_position)
        );
    }

    #[test]
    fn runtime_uses_weapon_reload_and_fire_timers_from_fixed_steps() {
        let map = open_collision();
        let collision = GridCollision::new(20, 20, &map).unwrap();
        let mut game = runtime(Vec2::new(10.0, 13.0));
        game.start_reload().unwrap();
        let senses = [FpsEnemySense {
            enemy_id: 7,
            player_visible: false,
            magic_bolt_path_clear: true,
            noise: None,
        }];

        let frame = game
            .step(input(STEP, true, &senses, None), collision)
            .unwrap();
        assert!(frame.weapon.reloading);
        assert!(frame.weapon.shot.is_none());
        assert_eq!(frame.weapon.magazine, 3);
    }
}
