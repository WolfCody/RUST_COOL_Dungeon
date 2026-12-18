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
    pub stolen: bool,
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

/// Direct exotic identities are a separate protocol, not standard potion
/// appearance labels. Unknown codes never bind or consume a stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ExoticDrinkKind {
    CorrosiveGas = 13,
    Stamina = 1,
    Mastery = 2,
    AquaticRejuvenation = 3,
    FeatherFall = 4,
    Might = 5,
    HoneyedHealing = 6,
    Cleansing = 7,
    MagicalSight = 8,
    EarthenArmor = 9,
    ArcaneArmor = 10,
    DivineInspiration = 11,
    Shielding = 12,
    IcyTouch = 14,
}

impl TryFrom<u8> for ExoticDrinkKind {
    type Error = UseError;

    fn try_from(code: u8) -> Result<Self, UseError> {
        match code {
            1 => Ok(Self::Stamina),
            2 => Ok(Self::Mastery),
            3 => Ok(Self::AquaticRejuvenation),
            4 => Ok(Self::FeatherFall),
            5 => Ok(Self::Might),
            6 => Ok(Self::HoneyedHealing),
            7 => Ok(Self::Cleansing),
            8 => Ok(Self::MagicalSight),
            9 => Ok(Self::EarthenArmor),
            10 => Ok(Self::ArcaneArmor),
            11 => Ok(Self::DivineInspiration),
            12 => Ok(Self::Shielding),
            13 => Ok(Self::CorrosiveGas),
            14 => Ok(Self::IcyTouch),
            _ => Err(UseError::Unsupported),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExoticDrinkReceipt {
    pub token: u64,
    pub kind: ExoticDrinkKind,
    pub remaining_count: u16,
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

/// Throwable payloads. Ordinary ones resolve from the saved identity, never
/// from the randomized bottle color. Corrosive uses its disjoint typed entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionImpact {
    Corrosive,
    Frost,
    Flame,
    Toxic,
    Confusion,
    Paralysis,
    Purity,
    Splash,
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
            8 => Some(Self::Confusion),
            9 => Some(Self::Paralysis),
            10 => Some(Self::Purity),
            0..=2 | 6 | 7 | 11 => Some(Self::Splash),
            _ => None,
        }
    }

    pub(crate) const fn field_effect(self) -> Option<DrinkEffect> {
        use DrinkEffect::{Status, Timer};
        Some(match self {
            Self::Frost => Status(StatusKind::Slow, 3.0, 0),
            Self::Flame => Status(StatusKind::Burning, 3.0, 3),
            Self::Toxic => Status(StatusKind::Poison, 4.0, 2),
            Self::Confusion => Timer(PotionTimer::Confusion, 3.0),
            Self::Paralysis => Timer(PotionTimer::Paralysis, 2.5),
            Self::Splash | Self::Purity | Self::Corrosive => return None,
        })
    }

    pub const fn radius(self) -> f32 {
        match self {
            Self::Frost => 1.7,
            Self::Flame => 1.8,
            Self::Toxic => 2.3,
            Self::Corrosive => 2.0,
            Self::Confusion | Self::Paralysis => 2.1,
            Self::Purity => 3.0,
            Self::Splash => 0.65,
        }
    }

    pub const fn area_ticks(self) -> u16 {
        match self {
            Self::Frost => 90,
            Self::Flame => 180,
            Self::Toxic => 360,
            Self::Confusion | Self::Paralysis => 360,
            Self::Purity | Self::Splash | Self::Corrosive => 24,
        }
    }

    pub const fn tint(self) -> [f32; 3] {
        match self {
            Self::Frost => [0.52, 0.83, 1.0],
            Self::Flame => [1.0, 0.35, 0.08],
            Self::Toxic => [0.43, 0.72, 0.25],
            Self::Corrosive => [0.92, 0.52, 0.18],
            Self::Confusion => [0.64, 0.38, 0.83],
            Self::Paralysis => [0.95, 0.77, 0.23],
            Self::Purity => [0.63, 0.90, 0.97],
            Self::Splash => [0.76, 0.83, 0.89],
        }
    }
}

#[cfg(test)]
mod impact_tests {
    use super::*;

    #[test]
    fn every_standard_potion_has_a_throw_payload() {
        for code in 0..12 {
            let identity = Identity {
                family: Family::Potion,
                code,
            };
            assert!(PotionImpact::from_identity(identity).is_some());
            if matches!(code, 0..=2 | 6 | 7 | 11) {
                assert_eq!(
                    PotionImpact::from_identity(identity),
                    Some(PotionImpact::Splash)
                );
            }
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
