//! Direct exotic identities never participate in the standard scroll label map.
use super::{FpsRuntime, RuneFx, RuneTint, StatusKind, TacticalAction, UseError};
use crate::tactical_slot::{Item, ItemKind, Reservation};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ExoticScrollKind {
    Divination = 1,
    Foresight = 2,
    Passage = 3,
    MysticalEnergy = 4,
    PrismaticImage = 5,
    PsionicBlast = 6,
    AntiMagic = 7,
    Dread = 8,
    Enchantment = 9,
    Metamorphosis = 10,
    Challenge = 11,
    SirensSong = 12,
}

impl TryFrom<u8> for ExoticScrollKind {
    type Error = UseError;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            1 => Ok(Self::Divination),
            2 => Ok(Self::Foresight),
            3 => Ok(Self::Passage),
            4 => Ok(Self::MysticalEnergy),
            5 => Ok(Self::PrismaticImage),
            6 => Ok(Self::PsionicBlast),
            7 => Ok(Self::AntiMagic),
            8 => Ok(Self::Dread),
            9 => Ok(Self::Enchantment),
            10 => Ok(Self::Metamorphosis),
            11 => Ok(Self::Challenge),
            12 => Ok(Self::SirensSong),
            _ => Err(UseError::Unsupported),
        }
    }
}

impl ExoticScrollKind {
    /// Return to the first floor of the previous completed region at a boss
    /// boundary, or this region otherwise. Floor zero leads to the dungeon.
    pub fn passage_destination(self, depth: i32) -> Option<i32> {
        (self == Self::Passage && (0..=27).contains(&depth))
            .then(|| 1 + (depth.saturating_sub(2).max(0) / 5) * 5)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExoticScrollReceipt {
    pub token: u64,
    pub kind: ExoticScrollKind,
    pub remaining_count: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PsionicResistance {
    pub(super) enemy: [f32; 32],
    pub(super) immune_to_blindness: [bool; 32],
    pub(super) self_damage: f32,
    pub(super) armor_seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PendingExoticScroll {
    pub reservation: Reservation,
    pub kind: ExoticScrollKind,
    pub psionic: Option<PsionicResistance>,
}

impl FpsRuntime {
    pub fn start_exotic_scroll(
        &mut self,
        kind: ExoticScrollKind,
        visual_label: u8,
        count: u16,
        seed: u64,
    ) -> Result<u64, UseError> {
        if kind == ExoticScrollKind::PsionicBlast {
            return Err(UseError::InvalidBinding);
        }
        self.start_exotic_scroll_inner(kind, visual_label, count, seed, None)
    }

    /// Capture campaign resistance once when the player confirms the cast.
    /// Entries follow the same stable actor order as the native roster.
    pub fn start_psionic_scroll(
        &mut self,
        visual_label: u8,
        count: u16,
        seed: u64,
        resistances: &[f32],
    ) -> Result<u64, UseError> {
        if resistances.len() != self.enemies.len() * 2 + 1
            || self.enemies.len() > 32
            || resistances.iter().any(|value| !(0.0..=1.0).contains(value))
        {
            return Err(UseError::InvalidBinding);
        }
        let mut enemy = [0.0; 32];
        let mut immune_to_blindness = [false; 32];
        for (index, pair) in resistances[1..].chunks_exact(2).enumerate() {
            enemy[index] = pair[0];
            immune_to_blindness[index] = pair[1] == 1.0;
        }
        self.start_exotic_scroll_inner(
            ExoticScrollKind::PsionicBlast,
            visual_label,
            count,
            seed,
            Some(PsionicResistance {
                enemy,
                immune_to_blindness,
                self_damage: resistances[0],
                armor_seed: seed,
            }),
        )
    }

    fn start_exotic_scroll_inner(
        &mut self,
        kind: ExoticScrollKind,
        visual_label: u8,
        count: u16,
        seed: u64,
        psionic: Option<PsionicResistance>,
    ) -> Result<u64, UseError> {
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.player_blindness_remaining > 0.0 || self.anti_magic_remaining > 0.0 {
            return Err(UseError::Unsupported);
        }
        if self.red_moon_cinematic()
            || self.hands_busy()
            || self.lullaby.drowsy_seconds() > 0.0
            || self.has_consumable_receipt()
            || self.weapon.is_reloading()
            || self.blade_action_busy()
        {
            return Err(UseError::CastBusy);
        }
        if !(12..24).contains(&visual_label) || count == 0 {
            return Err(UseError::InvalidBinding);
        }
        let mut slot = self.tactical_slot;
        slot.sync(&[Item {
            id: 1,
            kind: ItemKind::Scroll,
            count,
        }])?;
        let reservation = slot.begin(TacticalAction::Read)?;
        self.tactical_slot = slot;
        self.consumable_catalog = None;
        self.pending_exotic_scroll = Some(PendingExoticScroll {
            reservation,
            kind,
            psionic: psionic.map(|mut profile| {
                profile.armor_seed ^= reservation.token.rotate_left(23);
                profile
            }),
        });
        // Keep the unrecognised scroll's tint; never reveal its direct kind in the animation.
        self.rune_fx = Some(RuneFx::new(seed, RuneTint::Ember).with_appearance(visual_label));
        Ok(reservation.token)
    }

    pub const fn exotic_scroll_receipt(&self) -> Option<ExoticScrollReceipt> {
        self.exotic_scroll_receipt
    }

    pub(super) fn finish_exotic_scroll(&mut self) {
        let Some(pending) = self.pending_exotic_scroll.take() else {
            return;
        };
        if let Ok(item) = self.tactical_slot.commit(pending.reservation.token) {
            // Challenge needs the Java owner's exact-item receipt before it
            // may reveal the player, challenge mobs or change the arena.
            if pending.kind == ExoticScrollKind::Challenge {
                self.challenge_receipt_used = false;
            } else if pending.kind != ExoticScrollKind::SirensSong {
                self.player_health
                    .status_effects_mut()
                    .clear(StatusKind::Invisibility);
            }
            if pending.kind == ExoticScrollKind::MysticalEnergy {
                self.artifact_recharge.refresh();
            }
            if pending.kind == ExoticScrollKind::AntiMagic {
                self.start_anti_magic();
            }
            self.exotic_scroll_receipt = Some(ExoticScrollReceipt {
                token: pending.reservation.token,
                kind: pending.kind,
                remaining_count: item.count,
            });
        } else {
            self.cancel_uncommitted_cast();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passage_targets_the_original_campaign_region_entry() {
        for depth in 0..=27 {
            let legacy = (depth - 1 - (depth - 2) % 5).max(1);
            assert_eq!(
                ExoticScrollKind::Passage.passage_destination(depth),
                Some(legacy)
            );
        }
        assert_eq!(ExoticScrollKind::Passage.passage_destination(-1), None);
        assert_eq!(
            ExoticScrollKind::Passage.passage_destination(i32::MAX),
            None
        );
        assert_eq!(ExoticScrollKind::Divination.passage_destination(8), None);
    }
}
