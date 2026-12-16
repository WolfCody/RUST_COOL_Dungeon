//! Authoritative real-time quick-use transactions for a bounded potion subset.
//! Campaign adapters must import the saved mapping and apply consumption receipts
//! to the durable inventory. Unsupported items are never silently consumed.

use crate::identification::{Appearance, Family, IdentificationBook, Identity};
use crate::status_effects::StatusKind;
use crate::tactical_slot::{Item, ItemKind, Reservation, SlotError, TacticalSlot, CAPACITY};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub item: Item,
    pub appearance: Appearance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub item_id: u64,
    pub remaining_count: u16,
    pub revealed: Appearance,
    pub identity: Identity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollReceipt {
    pub token: u64,
    pub consumed: Receipt,
    pub identified: Appearance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingScroll {
    pub(crate) reservation: Reservation,
    pub(crate) source: Appearance,
    pub(crate) identity: Identity,
    pub(crate) target: Appearance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseError {
    Slot(SlotError),
    InvalidBinding,
    Unsupported,
    Dead,
    EffectRejected,
    InvalidTarget,
    CastBusy,
}

impl From<SlotError> for UseError {
    fn from(value: SlotError) -> Self {
        Self::Slot(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Catalog {
    pub(crate) book: IdentificationBook,
    entries: [Option<Entry>; CAPACITY],
}

impl Catalog {
    pub(crate) fn bind(
        slot: &mut TacticalSlot,
        book: IdentificationBook,
        entries: &[Entry],
    ) -> Result<Self, UseError> {
        if entries.len() > CAPACITY {
            return Err(UseError::InvalidBinding);
        }
        let mut items = [Item {
            id: 0,
            kind: ItemKind::Potion,
            count: 0,
        }; CAPACITY];
        let mut bound = [None; CAPACITY];
        for (i, entry) in entries.iter().enumerate() {
            let family = match entry.item.kind {
                ItemKind::Potion => Family::Potion,
                ItemKind::Scroll => Family::Scroll,
            };
            if entry.appearance.family != family || book.resolve(entry.appearance).is_none() {
                return Err(UseError::InvalidBinding);
            }
            items[i] = entry.item;
            bound[i] = Some(*entry);
        }
        slot.sync(&items[..entries.len()])?;
        Ok(Self {
            book,
            entries: bound,
        })
    }

    pub(crate) fn appearance(&self, id: u64) -> Option<Appearance> {
        self.entries
            .iter()
            .flatten()
            .find(|entry| entry.item.id == id)
            .map(|entry| entry.appearance)
    }
}

/// FPS-specific provisional balance; unsupported legacy behaviors remain gated.
/// Codes match Generator.Category.POTION.classes. Healing and challenge rules,
/// thrown-area effects, levitation and other complex potions need their own
/// adapters rather than silently inheriting incompatible turn-based semantics.
pub(crate) fn drink_effect(identity: Identity) -> Option<(StatusKind, f32, u16)> {
    if identity.family != Family::Potion {
        return None;
    }
    match identity.code {
        3 => Some((StatusKind::Slow, 5.0, 0)),
        4 => Some((StatusKind::Burning, 4.0, 3)),
        5 => Some((StatusKind::Poison, 6.0, 2)),
        6 => Some((StatusKind::Haste, 8.0, 0)),
        7 => Some((StatusKind::Invisibility, 10.0, 0)),
        _ => None,
    }
}
