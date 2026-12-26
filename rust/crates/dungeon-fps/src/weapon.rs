//! Real-time weapon timers and recoil state. Values are game-balance units.

/// WF516 retains the original slot-zero balance and save identifier: sharp per-shot impulse, sustained automatic
/// climb and a deliberately damped return to the sight line.
pub const AK102_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 30,
    rounds_per_minute: 600,
    reload_seconds: 2.1,
    // Normalized AI hearing stimulus for one report; this never fabricates audio.
    report_loudness: 0.88,
    recoil_per_shot: 0.075,
    max_recoil: 0.42,
    recoil_recovery_per_second: 0.60,
    semi_automatic: false,
    pellets_per_shot: 1,
    spread_radians: 0.002,
    shell_by_shell_reload: false,
};

/// Saiga-12 semi-automatic shotgun with a detachable 8-round magazine.
/// Each trigger press emits a compact pellet cone; reloading swaps the magazine.
pub const SAIGA12_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 8,
    rounds_per_minute: 180,
    reload_seconds: 2.3,
    // The heavier shotgun report carries farther than the rifle report.
    report_loudness: 1.0,
    recoil_per_shot: 0.18,
    max_recoil: 0.72,
    recoil_recovery_per_second: 0.52,
    semi_automatic: true,
    pellets_per_shot: 8,
    spread_radians: 0.092,
    shell_by_shell_reload: false,
};

/// Джек Потрошитель. Allow the whole 32-frame Fire + Pump sequence at 30 Hz
/// to finish before another input can spend a round.
pub const JACK_THE_RIPPER_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 6,
    rounds_per_minute: 56,
    reload_seconds: 0.5,
    report_loudness: 1.0,
    recoil_per_shot: 0.22,
    max_recoil: 0.72,
    recoil_recovery_per_second: 0.52,
    semi_automatic: true,
    pellets_per_shot: 10,
    spread_radians: 0.10,
    shell_by_shell_reload: true,
};

/// Fictional game-balance profiles for the imported sidearms and marksman rifle.
/// These are not physical measurements.
pub const MAKAROV_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 8,
    rounds_per_minute: 240,
    reload_seconds: 1.5,
    report_loudness: 0.64,
    recoil_per_shot: 0.065,
    max_recoil: 0.32,
    recoil_recovery_per_second: 0.75,
    semi_automatic: true,
    pellets_per_shot: 1,
    spread_radians: 0.006,
    shell_by_shell_reload: false,
};

pub const DESERT_EAGLE_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 7,
    rounds_per_minute: 150,
    reload_seconds: 1.9,
    report_loudness: 0.95,
    recoil_per_shot: 0.20,
    max_recoil: 0.64,
    recoil_recovery_per_second: 0.58,
    semi_automatic: true,
    pellets_per_shot: 1,
    spread_radians: 0.004,
    shell_by_shell_reload: false,
};

pub const MK14_GAMEPLAY_PROFILE: WeaponSpec = WeaponSpec {
    magazine_capacity: 20,
    rounds_per_minute: 300,
    reload_seconds: 2.5,
    report_loudness: 0.94,
    recoil_per_shot: 0.12,
    max_recoil: 0.50,
    recoil_recovery_per_second: 0.64,
    semi_automatic: true,
    pellets_per_shot: 1,
    spread_radians: 0.002,
    shell_by_shell_reload: false,
};

/// Compatibility name retained for existing AK-pattern callers.
pub const AK47_GAMEPLAY_PROFILE: WeaponSpec = AK102_GAMEPLAY_PROFILE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponSpec {
    pub magazine_capacity: u16,
    pub rounds_per_minute: u16,
    pub reload_seconds: f32,
    /// Normalized AI hearing intensity for one report, in [0, 1].
    pub report_loudness: f32,
    /// Abstract camera/weapon kick in radians, not a real-world measurement.
    pub recoil_per_shot: f32,
    pub max_recoil: f32,
    pub recoil_recovery_per_second: f32,
    /// Semi-auto weapons fire once per trigger press; automatic weapons repeat while held.
    pub semi_automatic: bool,
    /// Number of pellets emitted by one shot (1 for ordinary rifles).
    pub pellets_per_shot: u8,
    /// Maximum angular radius of a deterministic pellet cone in radians.
    pub spread_radians: f32,
    /// Reload inserts one round per reload_seconds rather than swapping a full magazine.
    pub shell_by_shell_reload: bool,
}

impl WeaponSpec {
    pub fn validate(self) -> Result<(), WeaponError> {
        if self.magazine_capacity == 0
            || self.rounds_per_minute == 0
            || !self.reload_seconds.is_finite()
            || self.reload_seconds <= 0.0
            || !self.report_loudness.is_finite()
            || !(0.0..=1.0).contains(&self.report_loudness)
            || !self.recoil_per_shot.is_finite()
            || self.recoil_per_shot < 0.0
            || !self.max_recoil.is_finite()
            || self.max_recoil < self.recoil_per_shot
            || !self.recoil_recovery_per_second.is_finite()
            || self.recoil_recovery_per_second < 0.0
            || self.pellets_per_shot == 0
            || !self.spread_radians.is_finite()
            || self.spread_radians < 0.0
            || self.spread_radians > 0.5
        {
            return Err(WeaponError::InvalidSpecification);
        }
        Ok(())
    }

    pub fn fire_interval_seconds(self) -> Result<f32, WeaponError> {
        self.validate()?;
        Ok(60.0 / f32::from(self.rounds_per_minute))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeaponInput {
    pub trigger_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponState {
    spec: WeaponSpec,
    magazine: u16,
    reserve: u16,
    fire_cooldown: f32,
    reload_remaining: Option<f32>,
    trigger_was_held: bool,
    recoil: f32,
    viewmodel_kick: f32,
    viewmodel_kick_velocity: f32,
    recoil_pitch: f32,
    recoil_pitch_velocity: f32,
    recoil_yaw: f32,
    recoil_yaw_velocity: f32,
    recoil_roll: f32,
    shot_sequence: u64,
    /// Normalized thermal load in [0, 1]; entirely simulation-owned.
    heat: f32,
    /// Forced cooling lockout after sustained fire.
    overheat_remaining: f32,
    jammed: bool,
    jam_clear_remaining: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotEvent {
    pub magazine_after: u16,
    pub recoil_after: f32,
    /// Per-shot camera impulse, consumed once by the Android presentation layer.
    pub camera_pitch_kick: f32,
    /// Deterministic left/right compensation for the current shot in the burst.
    pub camera_yaw_kick: f32,
    /// Pellet count for the combat resolver (1 for a conventional rifle).
    pub pellet_count: u8,
    /// Angular spread radius for pellet rays.
    pub spread_radians: f32,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct WeaponFrame {
    pub shot: Option<ShotEvent>,
    pub reloaded_rounds: u16,
    pub reload_finished: bool,
    pub magazine: u16,
    pub reserve: u16,
    pub recoil: f32,
    /// Camera-space vertical kick, positive pitches the aim upward.
    pub recoil_pitch: f32,
    /// Camera-space horizontal kick, positive yaws the aim to the right.
    pub recoil_yaw: f32,
    /// Small roll component for the handheld bodycam/weapon silhouette.
    pub recoil_roll: f32,
    /// Normalized reload animation progress in [0, 1].
    pub reload_progress: f32,
    pub reloading: bool,
    pub empty: bool,
    /// Normalized barrel/receiver heat in [0, 1].
    pub heat: f32,
    /// True while thermal protection prevents firing.
    pub overheated: bool,
    /// Normalized progress through the forced cooling lockout.
    pub overheat_progress: f32,
    /// A heat-induced cycling stoppage that must be cleared with the reload action.
    pub jammed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponError {
    InvalidSpecification,
    InvalidDelta,
    MagazineExceedsCapacity { loaded: u16, capacity: u16 },
    AlreadyReloading,
    MagazineFull,
    NoReserveAmmo,
}

impl WeaponState {
    pub fn new(spec: WeaponSpec, magazine: u16, reserve: u16) -> Result<Self, WeaponError> {
        spec.validate()?;
        if magazine > spec.magazine_capacity {
            return Err(WeaponError::MagazineExceedsCapacity {
                loaded: magazine,
                capacity: spec.magazine_capacity,
            });
        }
        Ok(Self {
            spec,
            magazine,
            reserve,
            fire_cooldown: 0.0,
            reload_remaining: None,
            trigger_was_held: false,
            recoil: 0.0,
            viewmodel_kick: 0.0,
            viewmodel_kick_velocity: 0.0,
            recoil_pitch: 0.0,
            recoil_pitch_velocity: 0.0,
            recoil_yaw: 0.0,
            recoil_yaw_velocity: 0.0,
            recoil_roll: 0.0,
            shot_sequence: 0,
            heat: 0.0,
            overheat_remaining: 0.0,
            jammed: false,
            jam_clear_remaining: None,
        })
    }

    /// Rebuild the weapon at a scene boundary without carrying an in-flight
    /// trigger, reload, recoil or cooldown into the next scene.
    pub fn with_saved_ammo(self, magazine: u16, reserve: u16) -> Result<Self, WeaponError> {
        Self::new(self.spec, magazine, reserve)
    }

    pub const fn magazine(self) -> u16 {
        self.magazine
    }

    pub const fn reserve(self) -> u16 {
        self.reserve
    }

    /// AI hearing strength for the currently equipped weapon's report.
    pub const fn report_loudness(self) -> f32 {
        self.spec.report_loudness
    }

    /// Add field-supply ammunition to the active weapon without overflowing
    /// the reserve or changing the infinite-ammo sentinel.
    pub fn add_reserve_ammo(&mut self, amount: u16) -> u16 {
        const RESERVE_CAPACITY: u16 = 300;
        if amount == 0 || self.reserve >= RESERVE_CAPACITY {
            return 0;
        }
        let added = amount.min(RESERVE_CAPACITY - self.reserve);
        self.reserve += added;
        added
    }

    pub const fn recoil(self) -> f32 {
        self.recoil
    }

    /// Short-lived visual recoil; never changes the aim ray or damage.
    pub const fn viewmodel_kick(self) -> f32 {
        self.viewmodel_kick
    }

    /// Jack's spread follows successful shots in this slot, independent of frame
    /// time, cooldown ticks, empty presses and changes to the active slot.
    pub(crate) fn jack_spread_seed(&self) -> Option<u64> {
        (self.spec == JACK_THE_RIPPER_GAMEPLAY_PROFILE).then_some(self.shot_sequence)
    }

    /// Time since the current shot, frozen with this slot when unequipped.
    pub fn cycle_elapsed(self) -> Option<f32> {
        (self.fire_cooldown > f32::EPSILON)
            .then(|| (60.0 / f32::from(self.spec.rounds_per_minute) - self.fire_cooldown).max(0.0))
    }

    pub const fn heat(self) -> f32 {
        self.heat
    }

    pub const fn is_overheated(self) -> bool {
        self.overheat_remaining > 0.0
    }

    pub const fn is_jammed(self) -> bool {
        self.jammed
    }

    /// Current pose when resuming a holstered weapon. A completed reload's
    /// one-frame endpoint is emitted only by the tick that completed it.
    pub fn reload_progress(self) -> f32 {
        self.reload_remaining
            .map(|remaining| (1.0 - remaining / self.spec.reload_seconds).clamp(0.0, 1.0))
            .unwrap_or_else(|| {
                self.jam_clear_remaining
                    .map(|remaining| (1.0 - remaining / 0.55) * 0.25)
                    .unwrap_or(0.0)
            })
    }

    pub const fn is_reloading(self) -> bool {
        self.reload_remaining.is_some() || self.jam_clear_remaining.is_some()
    }

    /// Begin a reload. Ammo is transferred only after the full reload timer.
    pub fn start_reload(&mut self) -> Result<(), WeaponError> {
        if self.reload_remaining.is_some() || self.jam_clear_remaining.is_some() {
            return Err(WeaponError::AlreadyReloading);
        }
        if self.jammed {
            self.jam_clear_remaining = Some(0.55);
            return Ok(());
        }
        if self.magazine >= self.spec.magazine_capacity {
            return Err(WeaponError::MagazineFull);
        }
        if self.reserve == 0 {
            return Err(WeaponError::NoReserveAmmo);
        }
        self.reload_remaining = Some(self.spec.reload_seconds);
        Ok(())
    }

    fn apply_camera_kick(&mut self) -> (f32, f32) {
        // A tuned, deterministic AK-style impulse pattern. Small alternating
        // horizontal corrections keep automatic fire readable instead of
        // applying a constant unbounded drift.
        const YAW_PATTERN: [f32; 8] = [
            0.0018, -0.0028, 0.0022, -0.0032, 0.0015, -0.0024, 0.0028, -0.0016,
        ];
        const PITCH_STEP: f32 = 0.017;
        const ROLL_STEP: f32 = 0.0022;
        // A firm, immediate first-person kick; the controller's damped recoil
        // spring settles it between shots rather than snapping the camera back.
        // Game feel: keep the rifle's upward screen motion below the shotgun's.
        let camera_pitch_impulse = if self.spec.semi_automatic {
            0.064
        } else {
            // Ease into a supported burst. The trigger can be released without
            // resetting shot_sequence (also used by the heat/jam roll).
            0.013
                + 0.004
                    * ((self.recoil - self.spec.recoil_per_shot) / self.spec.max_recoil.max(0.001))
                        .clamp(0., 1.)
        };
        let yaw_scale = if self.spec.semi_automatic { 2.8 } else { 1.35 };
        let pattern = YAW_PATTERN[(self.shot_sequence as usize) % YAW_PATTERN.len()];
        self.shot_sequence = self.shot_sequence.wrapping_add(1);
        self.recoil_pitch = (self.recoil_pitch + PITCH_STEP).min(0.22);
        self.recoil_pitch_velocity += 1.15;
        self.recoil_yaw = (self.recoil_yaw + pattern).clamp(-0.075, 0.075);
        self.recoil_yaw_velocity += pattern.signum() * 0.20;
        self.recoil_roll = (self.recoil_roll + pattern.signum() * ROLL_STEP).clamp(-0.035, 0.035);
        (camera_pitch_impulse, pattern * yaw_scale)
    }

    fn advance_viewmodel_spring(&mut self, delta_seconds: f32) {
        // Critically damped-ish, fixed-step weapon inertia (separate from aim).
        const OMEGA: f32 = 21.0;
        const DAMPING: f32 = 0.86;
        self.viewmodel_kick_velocity += (-OMEGA * OMEGA * self.viewmodel_kick
            - 2.0 * DAMPING * OMEGA * self.viewmodel_kick_velocity)
            * delta_seconds;
        self.viewmodel_kick =
            (self.viewmodel_kick + self.viewmodel_kick_velocity * delta_seconds).clamp(0.0, 1.0);
        if self.viewmodel_kick < 0.0001 {
            self.viewmodel_kick = 0.0;
            self.viewmodel_kick_velocity = 0.0;
        }
    }

    fn advance_camera_spring(&mut self, delta_seconds: f32) {
        // Semi-implicit damped spring, stable at the runtime's 120 Hz step.
        const OMEGA: f32 = 15.0;
        const DAMPING_RATIO: f32 = 0.88;
        let damping = 2.0 * DAMPING_RATIO * OMEGA;
        let spring = OMEGA * OMEGA;

        self.recoil_pitch_velocity +=
            (-spring * self.recoil_pitch - damping * self.recoil_pitch_velocity) * delta_seconds;
        self.recoil_pitch += self.recoil_pitch_velocity * delta_seconds;
        self.recoil_pitch = self.recoil_pitch.clamp(0.0, 0.22);

        self.recoil_yaw_velocity +=
            (-spring * self.recoil_yaw - damping * self.recoil_yaw_velocity) * delta_seconds;
        self.recoil_yaw += self.recoil_yaw_velocity * delta_seconds;
        self.recoil_yaw = self.recoil_yaw.clamp(-0.075, 0.075);

        self.recoil_roll = (self.recoil_yaw * 0.46).clamp(-0.035, 0.035);
        if self.recoil_pitch.abs() < 0.000_01 && self.recoil_pitch_velocity.abs() < 0.000_1 {
            self.recoil_pitch = 0.0;
            self.recoil_pitch_velocity = 0.0;
        }
        if self.recoil_yaw.abs() < 0.000_01 && self.recoil_yaw_velocity.abs() < 0.000_1 {
            self.recoil_yaw = 0.0;
            self.recoil_yaw_velocity = 0.0;
            self.recoil_roll = 0.0;
        }
    }

    /// Update timers and process a held trigger. Call from each fixed step.
    pub fn advance(
        &mut self,
        delta_seconds: f32,
        input: WeaponInput,
    ) -> Result<WeaponFrame, WeaponError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(WeaponError::InvalidDelta);
        }

        self.fire_cooldown = (self.fire_cooldown - delta_seconds).max(0.0);
        self.recoil = (self.recoil - self.spec.recoil_recovery_per_second * delta_seconds).max(0.0);
        self.advance_camera_spring(delta_seconds);
        self.advance_viewmodel_spring(delta_seconds);

        // Heat is deterministic and advances on the same fixed step as firing.
        // Rifle bursts accumulate heat faster than passive cooling; the Saiga's
        // larger per-shot impulse reflects its slower cadence and heavier action.
        const HEAT_LIMIT: f32 = 1.0;
        const LOCKOUT_SECONDS: f32 = 1.65;
        let (heat_per_shot, cooling_per_second) = if self.spec.semi_automatic {
            (0.235, 0.34)
        } else {
            // A cold automatic rifle must finish one full game magazine.
            (0.052, 0.24)
        };
        self.heat = (self.heat - cooling_per_second * delta_seconds).max(0.0);
        self.overheat_remaining = (self.overheat_remaining - delta_seconds).max(0.0);

        // A queued top-up waits for the shot animation. Holding the previous
        // press must not cancel it, nor should a tap during the locked cycle.
        let trigger_edge = input.trigger_held && !self.trigger_was_held;
        let wait_for_cycle = self.spec.shell_by_shell_reload && self.cycle_elapsed().is_some();
        if self.spec.shell_by_shell_reload
            && self.reload_remaining.is_some()
            && trigger_edge
            && !wait_for_cycle
            && self.magazine > 0
        {
            self.reload_remaining = None;
        }

        let mut reload_finished = false;
        let mut reloaded_rounds = 0;
        if let Some(remaining) = self.jam_clear_remaining {
            let updated = remaining - delta_seconds;
            if updated <= 0.0 {
                self.jam_clear_remaining = None;
                self.jammed = false;
                if self.magazine < self.spec.magazine_capacity && self.reserve > 0 {
                    self.reload_remaining = Some(self.spec.reload_seconds);
                } else {
                    reload_finished = true;
                }
            } else {
                self.jam_clear_remaining = Some(updated);
            }
        }
        if let Some(remaining) = self.reload_remaining.filter(|_| !wait_for_cycle) {
            let updated = remaining - delta_seconds;
            if updated <= 0.0 {
                if self.spec.shell_by_shell_reload {
                    if self.magazine < self.spec.magazine_capacity && self.reserve > 0 {
                        self.magazine += 1;
                        reloaded_rounds = 1;
                        if self.reserve != u16::MAX {
                            self.reserve -= 1;
                        }
                    }
                    if self.magazine >= self.spec.magazine_capacity || self.reserve == 0 {
                        self.reload_remaining = None;
                        reload_finished = true;
                    } else {
                        self.reload_remaining = Some(self.spec.reload_seconds);
                    }
                } else {
                    let missing = self.spec.magazine_capacity - self.magazine;
                    reloaded_rounds = missing.min(self.reserve);
                    self.magazine += reloaded_rounds;
                    // u16::MAX is the explicit unlimited-reserve sentinel used by
                    // the Wolf Operator FPS loadout. Reloads never consume it.
                    if self.reserve != u16::MAX {
                        self.reserve -= reloaded_rounds;
                    }
                    self.reload_remaining = None;
                    reload_finished = true;
                }
            } else {
                self.reload_remaining = Some(updated);
            }
        }

        let reload_progress = if reload_finished {
            1.0
        } else {
            self.reload_progress()
        };

        let trigger_ready = input.trigger_held
            && (!self.spec.semi_automatic || trigger_edge)
            && self.reload_remaining.is_none()
            && self.jam_clear_remaining.is_none()
            && !self.jammed
            && self.fire_cooldown <= f32::EPSILON
            && self.overheat_remaining <= 0.0
            && self.magazine > 0;
        let shot = if trigger_ready {
            self.magazine -= 1;
            self.fire_cooldown = self.spec.fire_interval_seconds()?;
            self.recoil = (self.recoil + self.spec.recoil_per_shot).min(self.spec.max_recoil);
            // Individual sidearm presentation: this affects only the rendered
            // weapon spring, not the camera kick, aim ray, spread or damage.
            let impulse = if self.spec == MAKAROV_GAMEPLAY_PROFILE {
                0.36
            } else if self.spec == DESERT_EAGLE_GAMEPLAY_PROFILE {
                0.82
            } else if self.spec.semi_automatic {
                0.62
            } else {
                0.19
            };
            self.viewmodel_kick = (self.viewmodel_kick + impulse).min(1.0);
            self.viewmodel_kick_velocity = self.viewmodel_kick_velocity.max(-0.5);
            self.heat = (self.heat + heat_per_shot).min(HEAT_LIMIT);
            if self.heat >= HEAT_LIMIT {
                self.overheat_remaining = LOCKOUT_SECONDS;
            }
            let (camera_pitch_kick, camera_yaw_kick) = self.apply_camera_kick();
            let jam_probability = ((self.heat - 0.72) * 0.22).clamp(0.0, 0.06);
            let jam_heat_threshold = if self.spec.semi_automatic { 0.72 } else { 0.90 };
            if self.heat >= jam_heat_threshold
                && deterministic_roll(self.shot_sequence) < jam_probability
            {
                self.jammed = true;
            }
            Some(ShotEvent {
                magazine_after: self.magazine,
                recoil_after: self.recoil,
                camera_pitch_kick,
                camera_yaw_kick,
                pellet_count: self.spec.pellets_per_shot,
                spread_radians: self.spec.spread_radians,
            })
        } else {
            None
        };
        self.trigger_was_held = input.trigger_held;

        Ok(WeaponFrame {
            shot,
            reloaded_rounds,
            reload_finished,
            magazine: self.magazine,
            reserve: self.reserve,
            recoil: self.recoil,
            recoil_pitch: self.recoil_pitch,
            recoil_yaw: self.recoil_yaw,
            recoil_roll: self.recoil_roll,
            reload_progress,
            reloading: self.reload_remaining.is_some() || self.jam_clear_remaining.is_some(),
            empty: self.magazine == 0,
            heat: self.heat,
            overheated: self.overheat_remaining > 0.0,
            overheat_progress: if self.overheat_remaining > 0.0 {
                (1.0 - self.overheat_remaining / LOCKOUT_SECONDS).clamp(0.0, 1.0)
            } else {
                0.0
            },
            jammed: self.jammed,
        })
    }
}

/// Stable per-shot pseudo-random value in [0, 1), independent of platform RNGs.
pub(crate) fn deterministic_roll(sequence: u64) -> f32 {
    let mut value = sequence ^ 0x9E37_79B9_7F4A_7C15;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value >> 40) as f32 / 16_777_216.0
}

impl core::fmt::Display for WeaponError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidSpecification => f.write_str("invalid weapon gameplay specification"),
            Self::InvalidDelta => f.write_str("weapon delta must be finite and positive"),
            Self::MagazineExceedsCapacity { loaded, capacity } => {
                write!(f, "magazine has {loaded} rounds; capacity is {capacity}")
            }
            Self::AlreadyReloading => f.write_str("weapon is already reloading"),
            Self::MagazineFull => f.write_str("magazine is already full"),
            Self::NoReserveAmmo => f.write_str("no reserve ammunition remains"),
        }
    }
}

impl std::error::Error for WeaponError {}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 120.0;

    fn weapon() -> WeaponState {
        WeaponState::new(AK47_GAMEPLAY_PROFILE, 30, 60).unwrap()
    }

    #[test]
    fn shotgun_report_has_a_larger_ai_hearing_signature_than_the_rifle() {
        let rifle = WeaponState::new(AK102_GAMEPLAY_PROFILE, 30, 90).unwrap();
        let shotgun = WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 8, 32).unwrap();
        assert!(shotgun.report_loudness() > rifle.report_loudness());
        assert!((0.0..=1.0).contains(&rifle.report_loudness()));
        assert!((0.0..=1.0).contains(&shotgun.report_loudness()));
    }

    #[test]
    fn trigger_fires_immediately_then_obeys_real_time_cadence() {
        let mut gun = weapon();
        let first = gun
            .advance(1.0 / 120.0, WeaponInput { trigger_held: true })
            .unwrap();
        let shot = first.shot.expect("the first held-trigger step fires");
        assert_eq!(first.magazine, 29);
        assert!((shot.camera_pitch_kick - 0.013).abs() < f32::EPSILON);
        assert!(shot.camera_yaw_kick.is_finite());
        assert!(shot.camera_yaw_kick.abs() <= 0.009);

        let mut later_shots = 0;
        for _ in 0..24 {
            let frame = gun
                .advance(1.0 / 120.0, WeaponInput { trigger_held: true })
                .unwrap();
            later_shots += u32::from(frame.shot.is_some());
        }
        assert_eq!(later_shots, 2);
        assert_eq!(gun.magazine(), 27);
    }

    #[test]
    fn ak_burst_stays_controlled_and_settles_before_next_tap() {
        let mut ak = weapon();
        let mut peak = 0_f32;
        for _ in 0..240 {
            if let Some(shot) = ak
                .advance(STEP, WeaponInput { trigger_held: true })
                .unwrap()
                .shot
            {
                peak = peak.max(shot.camera_pitch_kick);
                assert!(shot.camera_yaw_kick.abs() < 0.0045);
            }
        }
        assert!(peak > 0.013 && peak <= 0.017);
        for _ in 0..120 {
            ak.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert_eq!(
            ak.advance(STEP, WeaponInput { trigger_held: true })
                .unwrap()
                .shot
                .unwrap()
                .camera_pitch_kick,
            0.013
        );
    }

    #[test]
    fn cold_rifle_can_empty_a_full_magazine_without_interruption() {
        let mut gun = weapon();
        let mut shots = 0;
        for _ in 0..600 {
            let frame = gun
                .advance(STEP, WeaponInput { trigger_held: true })
                .unwrap();
            assert!(!frame.overheated && !frame.jammed);
            shots += u32::from(frame.shot.is_some());
            if frame.empty {
                break;
            }
        }
        assert_eq!(shots, 30);
        assert_eq!(gun.magazine(), 0);
        assert_eq!(gun.reserve(), 60);
    }

    #[test]
    fn sustained_fire_triggers_a_thermal_lockout_and_cooling_restores_fire() {
        let mut gun = weapon();
        // Start already hot; a fresh magazine alone is no longer enough.
        gun.heat = 0.98;
        let mut lockout_seen = false;
        for _ in 0..600 {
            let frame = gun
                .advance(STEP, WeaponInput { trigger_held: true })
                .unwrap();
            if frame.overheated {
                lockout_seen = true;
                // The shot that reaches the thermal limit is valid; subsequent
                // trigger steps must be blocked until the cooling lockout ends.
                assert!(frame.shot.is_some());
                assert!(frame.heat <= 1.0);
                let blocked = gun
                    .advance(STEP, WeaponInput { trigger_held: true })
                    .unwrap();
                assert!(blocked.shot.is_none());
                assert!(blocked.overheated);
                break;
            }
        }
        assert!(
            lockout_seen,
            "automatic fire must eventually heat-lock the weapon"
        );
        for _ in 0..240 {
            let frame = gun.advance(STEP, WeaponInput::default()).unwrap();
            if !frame.overheated {
                assert!(frame.heat < 1.0);
                let resumed = gun
                    .advance(STEP, WeaponInput { trigger_held: true })
                    .unwrap();
                assert!(resumed.shot.is_some(), "weapon must fire after cooling");
                return;
            }
        }
        panic!("thermal lockout did not clear within its bounded duration");
    }

    #[test]
    fn jack_cycle_requires_a_new_press_after_both_clips() {
        let mut gun = WeaponState::new(JACK_THE_RIPPER_GAMEPLAY_PROFILE, 6, 36).unwrap();
        let press = WeaponInput { trigger_held: true };
        let first = gun.advance(STEP, press).unwrap().shot.unwrap();
        assert_eq!(first.pellet_count, 10);
        assert_eq!(gun.cycle_elapsed(), Some(0.0));
        for tick in 1..128 {
            let input = WeaponInput {
                trigger_held: tick % 2 == 1,
            };
            assert!(gun.advance(STEP, input).unwrap().shot.is_none());
        }
        for _ in 0..30 {
            assert!(gun.advance(STEP, press).unwrap().shot.is_none());
        }
        assert_eq!(gun.cycle_elapsed(), None);
        gun.advance(STEP, WeaponInput::default()).unwrap();
        assert_eq!(
            gun.advance(STEP, press)
                .unwrap()
                .shot
                .unwrap()
                .magazine_after,
            4
        );
    }

    #[test]
    fn jack_queues_reload_then_spends_only_completed_rounds() {
        let mut gun = WeaponState::new(JACK_THE_RIPPER_GAMEPLAY_PROFILE, 3, 2).unwrap();
        let press = WeaponInput { trigger_held: true };
        gun.advance(STEP, press).unwrap();
        gun.start_reload().unwrap();
        for _ in 0..128 {
            let frame = gun.advance(STEP, press).unwrap();
            assert!(frame.reloading && frame.shot.is_none());
            assert_eq!((frame.magazine, frame.reserve), (2, 2));
        }
        for _ in 0..65 {
            gun.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert_eq!((gun.magazine(), gun.reserve()), (3, 1));
        let interrupt = gun.advance(STEP, press).unwrap();
        assert!(interrupt.shot.is_some() && !interrupt.reloading);
        assert_eq!((interrupt.magazine, interrupt.reserve), (2, 1));

        let mut empty = WeaponState::new(JACK_THE_RIPPER_GAMEPLAY_PROFILE, 0, 2).unwrap();
        empty.start_reload().unwrap();
        for _ in 0..125 {
            empty.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert_eq!((empty.magazine(), empty.reserve()), (2, 0));
        assert!(!empty.is_reloading());
    }

    #[test]
    fn saiga12_is_semi_automatic_and_fires_once_per_trigger_press() {
        let mut gun = WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 8, 40).unwrap();
        let first = gun
            .advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        let shot = first.shot.expect("first press fires");
        assert_eq!(shot.pellet_count, 8);
        assert!((shot.spread_radians - 0.092).abs() < f32::EPSILON);

        for _ in 0..48 {
            let held = gun
                .advance(STEP, WeaponInput { trigger_held: true })
                .unwrap();
            assert!(held.shot.is_none(), "semi-auto must not repeat while held");
        }

        gun.advance(0.5, WeaponInput::default()).unwrap();
        let second = gun
            .advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(
            second.shot.is_some(),
            "a new press after release fires again"
        );
        assert_eq!(gun.magazine(), 6);
    }

    #[test]
    fn saiga12_reloads_its_detachable_eight_round_magazine() {
        let mut gun = WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 5, 5).unwrap();
        gun.start_reload().unwrap();

        for _ in 0..277 {
            gun.advance(STEP, WeaponInput::default()).unwrap();
        }

        assert_eq!(gun.magazine(), 8);
        assert_eq!(gun.reserve(), 2);
        assert!(!gun.is_reloading());
    }

    #[test]
    fn reload_completes_after_elapsed_seconds_and_transfers_only_available_ammo() {
        let mut gun = WeaponState::new(AK47_GAMEPLAY_PROFILE, 28, 3).unwrap();
        gun.start_reload().unwrap();
        for _ in 0..253 {
            gun.advance(1.0 / 120.0, WeaponInput::default()).unwrap();
        }
        assert_eq!(gun.magazine(), 30);
        assert_eq!(gun.reserve(), 1);
        assert!(!gun.is_reloading());
    }

    #[test]
    fn unlimited_reserve_survives_repeated_full_magazine_reloads() {
        let mut gun = WeaponState::new(AK102_GAMEPLAY_PROFILE, 30, u16::MAX).unwrap();

        for _ in 0..3 {
            // Fire one round, then complete a normal reload.
            let fired = gun
                .advance(1.0 / 120.0, WeaponInput { trigger_held: true })
                .unwrap();
            assert!(fired.shot.is_some());
            gun.start_reload().unwrap();
            for _ in 0..253 {
                gun.advance(1.0 / 120.0, WeaponInput::default()).unwrap();
            }
            assert_eq!(gun.magazine(), 30);
            assert_eq!(gun.reserve(), u16::MAX);
        }
    }

    #[test]
    fn reload_progress_tracks_the_physical_reload_timeline() {
        let mut gun = WeaponState::new(AK47_GAMEPLAY_PROFILE, 10, 20).unwrap();
        gun.start_reload().unwrap();

        let quarter = gun.advance(0.525, WeaponInput::default()).unwrap();
        assert!((quarter.reload_progress - 0.25).abs() < 0.001);
        assert!(quarter.reloading);

        let half = gun.advance(0.525, WeaponInput::default()).unwrap();
        assert!((half.reload_progress - 0.5).abs() < 0.001);

        let finished = gun.advance(1.06, WeaponInput::default()).unwrap();
        assert_eq!(finished.reload_progress, 1.0);
        assert!(finished.reload_finished);
        assert!(!finished.reloading);

        let idle = gun.advance(1.0 / 120.0, WeaponInput::default()).unwrap();
        assert_eq!(idle.reload_progress, 0.0);
    }

    #[test]
    fn reload_blocks_fire_until_complete() {
        let mut gun = WeaponState::new(AK47_GAMEPLAY_PROFILE, 10, 10).unwrap();
        gun.start_reload().unwrap();
        let frame = gun
            .advance(1.0 / 120.0, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(frame.shot.is_none());
        assert!(frame.reloading);
    }

    #[test]
    fn empty_magazine_does_not_fire() {
        let mut gun = WeaponState::new(AK47_GAMEPLAY_PROFILE, 0, 10).unwrap();
        let frame = gun
            .advance(1.0 / 120.0, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(frame.shot.is_none());
        assert!(frame.empty);
    }

    #[test]
    fn visible_kick_is_immediate_heavier_on_saiga_and_recovers() {
        let mut ak = weapon();
        assert_eq!(ak.viewmodel_kick(), 0.0);
        ak.advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        let first = ak.viewmodel_kick();
        assert!((first - 0.19).abs() < f32::EPSILON);
        for _ in 0..100 {
            ak.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert!(ak.viewmodel_kick() < first * 0.1);
        let mut saiga = WeaponState::new(SAIGA12_GAMEPLAY_PROFILE, 8, 40).unwrap();
        saiga
            .advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(saiga.viewmodel_kick() > first);
    }

    #[test]
    fn pistol_viewmodel_feedback_is_distinct_and_recovers_without_changing_camera_kick() {
        let mut pm = WeaponState::new(MAKAROV_GAMEPLAY_PROFILE, 8, 16).unwrap();
        let mut deagle = WeaponState::new(DESERT_EAGLE_GAMEPLAY_PROFILE, 7, 14).unwrap();
        let mut mk14 = WeaponState::new(MK14_GAMEPLAY_PROFILE, 20, 40).unwrap();
        let input = WeaponInput { trigger_held: true };
        let pm_shot = pm.advance(STEP, input).unwrap().shot.unwrap();
        let deagle_shot = deagle.advance(STEP, input).unwrap().shot.unwrap();
        let mk14_shot = mk14.advance(STEP, input).unwrap().shot.unwrap();

        assert!((pm.viewmodel_kick() - 0.36).abs() < f32::EPSILON);
        assert!((deagle.viewmodel_kick() - 0.82).abs() < f32::EPSILON);
        assert!((mk14.viewmodel_kick() - 0.62).abs() < f32::EPSILON);
        assert_eq!(pm_shot.camera_pitch_kick, mk14_shot.camera_pitch_kick);
        assert_eq!(deagle_shot.camera_pitch_kick, mk14_shot.camera_pitch_kick);
        assert_eq!(pm_shot.camera_yaw_kick, mk14_shot.camera_yaw_kick);
        assert_eq!(deagle_shot.camera_yaw_kick, mk14_shot.camera_yaw_kick);
        for _ in 0..100 {
            pm.advance(STEP, WeaponInput::default()).unwrap();
            deagle.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert!(pm.viewmodel_kick() < 0.036);
        assert!(deagle.viewmodel_kick() < 0.082);
        assert_eq!(pm.magazine(), 7);
        assert_eq!(deagle.magazine(), 6);
    }

    #[test]
    fn recoil_is_accumulated_and_recovers_with_time() {
        let mut gun = weapon();
        gun.advance(1.0 / 120.0, WeaponInput { trigger_held: true })
            .unwrap();
        let before = gun.recoil();
        for _ in 0..120 {
            gun.advance(1.0 / 120.0, WeaponInput::default()).unwrap();
        }
        assert!(gun.recoil() < before);
    }

    #[test]
    fn hot_weapon_can_stoppage_and_reload_action_clears_it() {
        let mut gun = weapon();
        gun.heat = 1.0;
        gun.shot_sequence = 9;
        let fired = gun
            .advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(fired.shot.is_some());
        assert!(fired.jammed);
        assert!(fired.overheated);

        gun.start_reload().unwrap();
        assert!(gun.is_reloading());
        for _ in 0..70 {
            gun.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert!(!gun.jammed);
        assert!(
            gun.is_reloading(),
            "clearing the stoppage should resume reload"
        );

        for _ in 0..300 {
            gun.advance(STEP, WeaponInput::default()).unwrap();
        }
        assert!(!gun.is_reloading());
        assert!(!gun.is_overheated());
        let resumed = gun
            .advance(STEP, WeaponInput { trigger_held: true })
            .unwrap();
        assert!(resumed.shot.is_some());
    }

    #[test]
    fn jammed_weapon_cannot_fire_or_consume_rounds() {
        let mut gun = weapon();
        gun.jammed = true;
        let magazine = gun.magazine();
        for _ in 0..20 {
            let frame = gun
                .advance(STEP, WeaponInput { trigger_held: true })
                .unwrap();
            assert!(frame.shot.is_none());
            assert!(frame.jammed);
        }
        assert_eq!(gun.magazine(), magazine);
    }

    #[test]
    fn validates_magazine_and_reload_inputs() {
        assert!(matches!(
            WeaponState::new(AK47_GAMEPLAY_PROFILE, 31, 0),
            Err(WeaponError::MagazineExceedsCapacity { .. })
        ));
        let mut gun = weapon();
        assert_eq!(gun.start_reload(), Err(WeaponError::MagazineFull));
        assert_eq!(
            gun.advance(0.0, WeaponInput::default()),
            Err(WeaponError::InvalidDelta)
        );
    }
}
