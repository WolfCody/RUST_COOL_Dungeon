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
    pub(crate) target: Option<Appearance>,
    pub(crate) seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseError {
    Slot(SlotError),
    InvalidBinding,
    Unsupported,
    Dead,
    EffectRejected,
    InvalidTarget,
    TargetRequired,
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

/// Campaign identities are indexed by the saved Generator.Category.POTION order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DrinkEffect {
    Heal,
    Strength,
    Experience,
    Status(StatusKind, f32, u16),
    Timer(PotionTimer, f32),
}

/// Ordered snapshot slots; preserve this order when extending the format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionTimer {
    MindVision = 0,
    Levitation = 1,
    Paralysis = 2,
    Purity = 3,
    Confusion = 4,
}

impl PotionTimer {
    pub const COUNT: usize = 5;
}

pub(crate) fn drink_effect(identity: Identity) -> Option<DrinkEffect> {
    use DrinkEffect::*;
    use PotionTimer::*;
    if identity.family != Family::Potion {
        return None;
    }
    Some(match identity.code {
        0 => Strength,
        1 => Heal,
        2 => Timer(MindVision, 20.0),
        3 => Status(StatusKind::Slow, 5.0, 0),
        4 => Status(StatusKind::Burning, 4.0, 3),
        5 => Status(StatusKind::Poison, 6.0, 2),
        6 => Status(StatusKind::Haste, 8.0, 0),
        7 => Status(StatusKind::Invisibility, 10.0, 0),
        8 => Timer(Levitation, 20.0),
        9 => Timer(Paralysis, 3.0),
        10 => Timer(Purity, 20.0),
        11 => Experience,
        _ => return None,
    })
}

/// Supported ordinary throwable potions. Resolve from the saved identity,
/// never from the randomized bottle color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionImpact {
    Frost,
    Flame,
    Toxic,
}

impl PotionImpact {
    pub fn from_identity(identity: Identity) -> Option<Self> {
        if identity.family != Family::Potion {
            return None;
        }
        match identity.code {
            3 => Some(Self::Frost),
            4 => Some(Self::Flame),
            5 => Some(Self::Toxic),
            _ => None,
        }
    }

    pub const fn status(self) -> (StatusKind, f32, u16) {
        match self {
            Self::Frost => (StatusKind::Slow, 3.0, 0),
            Self::Flame => (StatusKind::Burning, 3.0, 3),
            Self::Toxic => (StatusKind::Poison, 4.0, 2),
        }
    }

    pub const fn radius(self) -> f32 {
        match self {
            Self::Frost => 1.7,
            Self::Flame => 1.8,
            Self::Toxic => 2.3,
        }
    }

    pub const fn area_ticks(self) -> u16 {
        match self {
            Self::Frost => 90,
            Self::Flame => 180,
            Self::Toxic => 360,
        }
    }

    pub const fn tint(self) -> [f32; 3] {
        match self {
            Self::Frost => [0.52, 0.83, 1.0],
            Self::Flame => [1.0, 0.35, 0.08],
            Self::Toxic => [0.43, 0.72, 0.25],
        }
    }
}

#[cfg(test)]
mod impact_tests {
    use super::*;

    #[test]
    fn only_supported_potions_have_a_throw_payload() {
        for code in 0..12 {
            let identity = Identity {
                family: Family::Potion,
                code,
            };
            assert_eq!(
                PotionImpact::from_identity(identity).is_some(),
                (3..=5).contains(&code)
            );
        }
        assert_eq!(
            PotionImpact::from_identity(Identity {
                family: Family::Scroll,
                code: 4,
            }),
            None
        );
    }
}
