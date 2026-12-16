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
}

impl TryFrom<u8> for ExoticScrollKind {
    type Error = UseError;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            1 => Ok(Self::Divination),
            2 => Ok(Self::Foresight),
            3 => Ok(Self::Passage),
            4 => Ok(Self::MysticalEnergy),
            _ => Err(UseError::Unsupported),
        }
    }
}

impl ExoticScrollKind {
    /// Return to the first floor of the previous completed region at a boss
    /// boundary, or this region otherwise. Floor zero leads to the dungeon.
    pub fn passage_destination(self, depth: i32) -> Option<i32> {
        (self == Self::Passage && (0..=26).contains(&depth))
            .then(|| 1 + (depth.saturating_sub(2).max(0) / 5) * 5)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExoticScrollReceipt {
    pub token: u64,
    pub kind: ExoticScrollKind,
    pub remaining_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PendingExoticScroll {
    pub reservation: Reservation,
    pub kind: ExoticScrollKind,
}

impl FpsRuntime {
    pub fn start_exotic_scroll(
        &mut self,
        kind: ExoticScrollKind,
        visual_label: u8,
        count: u16,
        seed: u64,
    ) -> Result<u64, UseError> {
        if !self.player_health.vitals().is_alive() {
            return Err(UseError::Dead);
        }
        if self.player_blindness_remaining > 0.0 {
            return Err(UseError::Unsupported);
        }
        if self.hands_busy()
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
        self.pending_exotic_scroll = Some(PendingExoticScroll { reservation, kind });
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
            self.player_health
                .status_effects_mut()
                .clear(StatusKind::Invisibility);
            if pending.kind == ExoticScrollKind::MysticalEnergy {
                self.artifact_recharge.refresh();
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
        for depth in 0..=26 {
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
