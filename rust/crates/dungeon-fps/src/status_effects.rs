//! Fixed-step, allocation-free real-time status effects for FPS actors.
//! Campaign debuff slots retain their existing ABI; these effects are additive.

/// Upper bound on a single effect duration, in simulation seconds.
pub const MAX_STATUS_SECONDS: f32 = 600.0;
/// Version followed by remaining time, pulse phase, potency and source per kind.
pub const STATUS_SNAPSHOT_WORDS: usize = 21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StatusKind {
    Burning = 0,
    Poison = 1,
    Haste = 2,
    Invisibility = 3,
    Slow = 4,
}

impl StatusKind {
    pub const ALL: [Self; 5] = [
        Self::Burning,
        Self::Poison,
        Self::Haste,
        Self::Invisibility,
        Self::Slow,
    ];

    pub const fn bit(self) -> u8 {
        1 << (self as u8)
    }

    const fn periodic(self) -> bool {
        matches!(self, Self::Burning | Self::Poison)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusError {
    InvalidDuration,
    InvalidPotency,
    InvalidDelta,
    InvalidSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ActiveStatus {
    remaining: f64,
    elapsed_to_pulse: f64,
    potency: u16,
    source_id: u64,
}

/// One or more accumulated one-second damage pulses from a single effect.
/// Large steps are bounded by the maximum effect duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusPulse {
    pub kind: StatusKind,
    pub source_id: u64,
    pub damage: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatusEffects {
    slots: [Option<ActiveStatus>; 5],
}

impl StatusEffects {
    /// Refresh, do not stack: retain pulse phase, the longer duration and the
    /// strongest potency. A weaker refresh does not steal damage attribution.
    /// Non-damaging effects use zero potency and fixed balance modifiers.
    pub fn apply(
        &mut self,
        kind: StatusKind,
        duration_seconds: f32,
        potency: u16,
        source_id: u64,
    ) -> Result<(), StatusError> {
        if !duration_seconds.is_finite()
            || duration_seconds <= 0.0
            || duration_seconds > MAX_STATUS_SECONDS
        {
            return Err(StatusError::InvalidDuration);
        }
        if kind.periodic() != (potency > 0) {
            return Err(StatusError::InvalidPotency);
        }
        let slot = &mut self.slots[kind as usize];
        let remaining = f64::from(duration_seconds);
        if let Some(active) = slot {
            active.remaining = active.remaining.max(remaining);
            if potency >= active.potency {
                active.potency = potency;
                active.source_id = source_id;
            }
        } else {
            *slot = Some(ActiveStatus {
                remaining,
                elapsed_to_pulse: 0.0,
                potency,
                source_id,
            });
        }
        Ok(())
    }

    /// Lossless snapshot, including the fractional periodic damage phase.
    pub fn snapshot(&self) -> [u64; STATUS_SNAPSHOT_WORDS] {
        let mut words = [0; STATUS_SNAPSHOT_WORDS];
        words[0] = 1;
        for kind in StatusKind::ALL {
            if let Some(active) = self.slots[kind as usize] {
                let offset = 1 + kind as usize * 4;
                words[offset] = active.remaining.to_bits();
                words[offset + 1] = active.elapsed_to_pulse.to_bits();
                words[offset + 2] = u64::from(active.potency);
                words[offset + 3] = active.source_id;
            }
        }
        words
    }

    pub fn restore(words: [u64; STATUS_SNAPSHOT_WORDS]) -> Result<Self, StatusError> {
        if words[0] != 1 {
            return Err(StatusError::InvalidSnapshot);
        }
        let mut effects = Self::default();
        for kind in StatusKind::ALL {
            let offset = 1 + kind as usize * 4;
            if words[offset..offset + 4] == [0; 4] {
                continue;
            }
            let remaining = f64::from_bits(words[offset]);
            let elapsed_to_pulse = f64::from_bits(words[offset + 1]);
            let potency =
                u16::try_from(words[offset + 2]).map_err(|_| StatusError::InvalidSnapshot)?;
            if !remaining.is_finite()
                || remaining <= 0.0
                || remaining > f64::from(MAX_STATUS_SECONDS)
                || !(0.0..1.0).contains(&elapsed_to_pulse)
                || kind.periodic() != (potency > 0)
                || (!kind.periodic() && elapsed_to_pulse != 0.0)
            {
                return Err(StatusError::InvalidSnapshot);
            }
            effects.slots[kind as usize] = Some(ActiveStatus {
                remaining,
                elapsed_to_pulse,
                potency,
                source_id: words[offset + 3],
            });
        }
        Ok(effects)
    }

    pub fn clear(&mut self, kind: StatusKind) {
        self.slots[kind as usize] = None;
    }

    pub fn clear_all(&mut self) {
        *self = Self::default();
    }

    pub fn remaining_seconds(&self, kind: StatusKind) -> f32 {
        self.slots[kind as usize].map_or(0.0, |active| active.remaining as f32)
    }

    pub fn is_active(&self, kind: StatusKind) -> bool {
        self.slots[kind as usize].is_some()
    }

    /// Compact HUD flags; discriminants must remain stable when extending.
    pub fn flags(&self) -> u8 {
        StatusKind::ALL
            .into_iter()
            .filter(|kind| self.is_active(*kind))
            .fold(0, |flags, kind| flags | kind.bit())
    }

    pub fn movement_multiplier(&self) -> f32 {
        let haste = if self.is_active(StatusKind::Haste) {
            1.35
        } else {
            1.0
        };
        let slow = if self.is_active(StatusKind::Slow) {
            0.65
        } else {
            1.0
        };
        haste * slow
    }

    /// Advance only by accepted simulation time. No heap allocations, no wall
    /// clock, and no damage pulses after expiry. Burn precedes poison.
    pub fn advance(&mut self, delta_seconds: f32) -> Result<[Option<StatusPulse>; 2], StatusError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(StatusError::InvalidDelta);
        }
        let mut pulses = [None; 2];
        if delta_seconds == 0.0 {
            return Ok(pulses);
        }
        let delta = f64::from(delta_seconds);
        for kind in StatusKind::ALL {
            let slot = &mut self.slots[kind as usize];
            let Some(active) = slot else {
                continue;
            };
            let elapsed = delta.min(active.remaining);
            active.remaining = (active.remaining - elapsed).max(0.0);
            if kind.periodic() {
                active.elapsed_to_pulse += elapsed;
                let count = active.elapsed_to_pulse.floor() as u16;
                active.elapsed_to_pulse -= f64::from(count);
                if count > 0 {
                    pulses[kind as usize] = Some(StatusPulse {
                        kind,
                        source_id: active.source_id,
                        damage: active.potency.saturating_mul(count),
                    });
                }
            }
            if active.remaining == 0.0 {
                *slot = None;
            }
        }
        Ok(pulses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_preserves_phase_and_rejects_corruption() {
        let mut effects = StatusEffects::default();
        effects.apply(StatusKind::Poison, 4.0, 3, u64::MAX).unwrap();
        effects.apply(StatusKind::Haste, 2.0, 0, 42).unwrap();
        effects.advance(0.75).unwrap();
        let mut restored = StatusEffects::restore(effects.snapshot()).unwrap();
        assert_eq!(restored, effects);
        assert_eq!(restored.advance(0.25), effects.advance(0.25));
        assert_eq!(restored, effects);
        let mut words = restored.snapshot();
        words[1 + StatusKind::Poison as usize * 4] = f64::NAN.to_bits();
        assert_eq!(
            StatusEffects::restore(words),
            Err(StatusError::InvalidSnapshot)
        );
        words = restored.snapshot();
        words[0] = 999;
        assert_eq!(
            StatusEffects::restore(words),
            Err(StatusError::InvalidSnapshot)
        );
    }

    #[test]
    fn fixed_steps_emit_only_full_seconds_before_expiry() {
        let mut effects = StatusEffects::default();
        effects.apply(StatusKind::Burning, 2.5, 3, 7).unwrap();
        let mut damage = 0;
        for _ in 0..360 {
            if let Some(pulse) = effects.advance(1.0 / 120.0).unwrap()[0] {
                assert_eq!(pulse.source_id, 7);
                damage += pulse.damage;
            }
        }
        assert_eq!(damage, 6);
        assert_eq!(effects.flags(), 0);
    }

    #[test]
    fn refreshing_does_not_reset_cadence_or_steal_stronger_source() {
        let mut effects = StatusEffects::default();
        effects.apply(StatusKind::Poison, 2.0, 4, 11).unwrap();
        assert_eq!(effects.advance(0.75).unwrap(), [None; 2]);
        effects.apply(StatusKind::Poison, 3.0, 1, 12).unwrap();
        let pulse = effects.advance(0.25).unwrap()[1].unwrap();
        assert_eq!((pulse.damage, pulse.source_id), (4, 11));
        assert_eq!(effects.remaining_seconds(StatusKind::Poison), 2.75);
    }

    #[test]
    fn simultaneous_effects_have_independent_flags_and_timers() {
        let mut effects = StatusEffects::default();
        effects.apply(StatusKind::Haste, 2.0, 0, 1).unwrap();
        effects.apply(StatusKind::Slow, 1.0, 0, 2).unwrap();
        effects.apply(StatusKind::Invisibility, 0.5, 0, 1).unwrap();
        assert!((effects.movement_multiplier() - 1.35 * 0.65).abs() < 0.001);
        effects.advance(0.5).unwrap();
        assert!(!effects.is_active(StatusKind::Invisibility));
        effects.advance(0.5).unwrap();
        assert_eq!(effects.flags(), StatusKind::Haste.bit());
        assert_eq!(effects.movement_multiplier(), 1.35);
    }

    #[test]
    fn invalid_input_is_atomic_and_large_steps_are_bounded() {
        let mut effects = StatusEffects::default();
        effects.apply(StatusKind::Burning, 2.0, 5, 1).unwrap();
        let before = effects;
        assert_eq!(
            effects.apply(StatusKind::Burning, f32::NAN, 5, 1),
            Err(StatusError::InvalidDuration)
        );
        assert_eq!(
            effects.apply(StatusKind::Haste, 1.0, 5, 1),
            Err(StatusError::InvalidPotency)
        );
        assert_eq!(effects.advance(-1.0), Err(StatusError::InvalidDelta));
        assert_eq!(effects, before);
        assert_eq!(effects.advance(f32::MAX).unwrap()[0].unwrap().damage, 10);
        assert_eq!(effects.flags(), 0);
    }
}
