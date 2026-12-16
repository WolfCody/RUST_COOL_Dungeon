//! Bounded quick-use mirror of the campaign inventory. Selection never
//! consumes an item. Only a successful reservation commit debits the mirror.

pub const CAPACITY: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Potion,
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub kind: ItemKind,
    pub count: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Drink,
    Throw,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation {
    pub token: u64,
    pub item: Item,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    InvalidSnapshot,
    Busy,
    Empty,
    WrongAction,
    StaleToken,
    TokenExhausted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TacticalSlot {
    entries: [Option<Item>; CAPACITY],
    selected: usize,
    pending: Option<Reservation>,
    last_token: u64,
}

impl TacticalSlot {
    /// Import the durable campaign inventory atomically; keep selection by ID.
    pub fn sync(&mut self, items: &[Item]) -> Result<(), SlotError> {
        if self.pending.is_some() {
            return Err(SlotError::Busy);
        }
        if items.len() > CAPACITY
            || items.iter().enumerate().any(|(i, item)| {
                item.id == 0
                    || item.count == 0
                    || items[..i].iter().any(|previous| previous.id == item.id)
            })
        {
            return Err(SlotError::InvalidSnapshot);
        }
        let previous = self.selected().map(|item| item.id);
        self.entries = [None; CAPACITY];
        for (entry, item) in self.entries.iter_mut().zip(items) {
            *entry = Some(*item);
        }
        self.selected = items
            .iter()
            .position(|item| Some(item.id) == previous)
            .unwrap_or(0);
        Ok(())
    }

    pub const fn entries(&self) -> &[Option<Item>; CAPACITY] {
        &self.entries
    }

    pub fn selected(&self) -> Option<Item> {
        self.entries[self.selected]
    }

    pub fn select(&mut self, index: usize) -> Result<(), SlotError> {
        if self.entries.get(index).copied().flatten().is_none() {
            return Err(SlotError::Empty);
        }
        self.selected = index;
        Ok(())
    }

    pub fn cycle(&mut self, forward: bool) -> Option<Item> {
        for offset in 1..=CAPACITY {
            let index = if forward {
                (self.selected + offset) % CAPACITY
            } else {
                (self.selected + CAPACITY - offset) % CAPACITY
            };
            if self.entries[index].is_some() {
                self.selected = index;
                return self.selected();
            }
        }
        None
    }

    pub fn begin_default(&mut self) -> Result<Reservation, SlotError> {
        let item = self.selected().ok_or(SlotError::Empty)?;
        self.begin(match item.kind {
            ItemKind::Potion => Action::Drink,
            ItemKind::Scroll => Action::Read,
        })
    }

    pub fn begin(&mut self, action: Action) -> Result<Reservation, SlotError> {
        if self.pending.is_some() {
            return Err(SlotError::Busy);
        }
        let item = self.selected().ok_or(SlotError::Empty)?;
        if !matches!(
            (item.kind, action),
            (ItemKind::Potion, Action::Drink | Action::Throw) | (ItemKind::Scroll, Action::Read)
        ) {
            return Err(SlotError::WrongAction);
        }
        self.last_token = self
            .last_token
            .checked_add(1)
            .ok_or(SlotError::TokenExhausted)?;
        let reservation = Reservation {
            token: self.last_token,
            item,
            action,
        };
        self.pending = Some(reservation);
        Ok(reservation)
    }

    pub const fn pending(&self) -> Option<Reservation> {
        self.pending
    }

    /// Consume the original reserved ID exactly once, even after a swipe.
    pub fn commit(&mut self, token: u64) -> Result<Item, SlotError> {
        let pending = self
            .pending
            .filter(|pending| pending.token == token)
            .ok_or(SlotError::StaleToken)?;
        let index = self
            .entries
            .iter()
            .position(|entry| entry.is_some_and(|item| item.id == pending.item.id))
            .ok_or(SlotError::InvalidSnapshot)?;
        let mut item = pending.item;
        item.count -= 1;
        self.entries[index] = (item.count > 0).then_some(item);
        self.pending = None;
        if self.selected().is_none() {
            self.cycle(true);
        }
        Ok(item)
    }

    pub fn cancel(&mut self, token: u64) -> Result<(), SlotError> {
        if self.pending.map(|pending| pending.token) != Some(token) {
            return Err(SlotError::StaleToken);
        }
        self.cancel_pending();
        Ok(())
    }

    pub fn cancel_pending(&mut self) {
        self.pending = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Use,
    Previous,
    Next,
    Throw,
    Wheel,
    Cancel,
}

/// Deltas are in units of button width, positive Y down. Classify on release.
pub fn classify_gesture(seconds: f32, dx: f32, dy: f32) -> Gesture {
    if !seconds.is_finite() || seconds < 0.0 || !dx.is_finite() || !dy.is_finite() {
        return Gesture::Cancel;
    }
    if dy <= -0.40 && -dy > dx.abs() {
        return Gesture::Throw;
    }
    if dx.abs() >= 0.40 && dx.abs() > dy.abs() {
        return if dx > 0.0 {
            Gesture::Next
        } else {
            Gesture::Previous
        };
    }
    if dx.abs().max(dy.abs()) < 0.15 {
        if seconds >= 0.30 {
            Gesture::Wheel
        } else {
            Gesture::Use
        }
    } else {
        Gesture::Cancel
    }
}

/// Resolve a quick-slot gesture against a presentation mask without spending
/// inventory. Non-item slots never become a use target. The adapter may open
/// a wheel or forward a selected item to the authoritative transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickDecision {
    Cancel,
    Wheel,
    ThrowUnavailable,
    Select(u8),
    Use(u8),
}

pub fn quick_decision(seconds: f32, dx: f32, dy: f32, mask: u8, selected: u8) -> QuickDecision {
    if mask == 0 {
        return QuickDecision::Cancel;
    }
    let selected = if selected < 8 && mask & (1 << selected) != 0 {
        selected
    } else {
        mask.trailing_zeros() as u8
    };
    match classify_gesture(seconds, dx, dy) {
        Gesture::Cancel => QuickDecision::Cancel,
        Gesture::Wheel => QuickDecision::Wheel,
        Gesture::Throw => QuickDecision::ThrowUnavailable,
        Gesture::Use => QuickDecision::Use(selected),
        gesture => {
            for offset in 1..=8 {
                let index = if gesture == Gesture::Next {
                    (selected + offset) % 8
                } else {
                    (selected + 8 - offset) % 8
                };
                if mask & (1 << index) != 0 {
                    return QuickDecision::Select(index);
                }
            }
            QuickDecision::Cancel
        }
    }
}

/// Hit-test occupied slots in screen-height units relative to the wheel center.
pub fn wheel_choice(mask: u8, x: f32, y: f32) -> Option<u8> {
    if mask == 0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let count = mask.count_ones() as f32;
    let mut rank = 0;
    for index in 0..8 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let angle = core::f32::consts::TAU * rank as f32 / count - core::f32::consts::FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
        let dx = x - cos * 0.22;
        let dy = y - sin * 0.22;
        if (-0.075..0.075).contains(&dx) && (-0.075..0.075).contains(&dy) {
            return Some(index);
        }
        rank += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const POTION: Item = Item {
        id: 1,
        kind: ItemKind::Potion,
        count: 2,
    };
    const SCROLL: Item = Item {
        id: 2,
        kind: ItemKind::Scroll,
        count: 1,
    };

    #[test]
    fn selection_and_reservation_follow_id() {
        let mut slot = TacticalSlot::default();
        slot.sync(&[POTION, SCROLL]).unwrap();
        slot.select(1).unwrap();
        slot.sync(&[SCROLL, POTION]).unwrap();
        assert_eq!(slot.selected(), Some(SCROLL));
        let read = slot.begin_default().unwrap();
        assert_eq!(read.action, Action::Read);
        assert_eq!(slot.begin_default(), Err(SlotError::Busy));
        slot.cycle(true);
        assert_eq!(slot.selected(), Some(POTION));
        assert_eq!(slot.commit(read.token).unwrap().count, 0);
        assert_eq!(slot.commit(read.token), Err(SlotError::StaleToken));
        assert_eq!(slot.selected(), Some(POTION));
    }

    #[test]
    fn invalid_sync_and_cancel_are_atomic() {
        let mut slot = TacticalSlot::default();
        slot.sync(&[SCROLL]).unwrap();
        let before = slot;
        assert_eq!(
            slot.sync(&[POTION, POTION]),
            Err(SlotError::InvalidSnapshot)
        );
        assert_eq!(slot, before);
        assert_eq!(slot.begin(Action::Throw), Err(SlotError::WrongAction));
        let read = slot.begin_default().unwrap();
        assert_eq!(slot.sync(&[]), Err(SlotError::Busy));
        slot.cancel(read.token).unwrap();
        assert_eq!(slot.selected(), Some(SCROLL));
        assert_eq!(slot.commit(read.token), Err(SlotError::StaleToken));
        assert_ne!(slot.begin_default().unwrap().token, read.token);
    }

    #[test]
    fn quick_decisions_skip_empty_slots_and_never_use_on_hold() {
        let mask = 0b0010_1001;
        assert_eq!(
            quick_decision(0.1, 0.0, 0.0, mask, 9),
            QuickDecision::Use(0)
        );
        assert_eq!(
            quick_decision(0.1, 0.5, 0.0, mask, 0),
            QuickDecision::Select(3)
        );
        assert_eq!(
            quick_decision(0.1, -0.5, 0.0, mask, 0),
            QuickDecision::Select(5)
        );
        assert_eq!(quick_decision(0.4, 0.0, 0.0, mask, 3), QuickDecision::Wheel);
        assert_eq!(
            quick_decision(0.1, 0.0, -0.7, mask, 3),
            QuickDecision::ThrowUnavailable
        );
        assert_eq!(quick_decision(0.1, 0.0, 0.0, 0, 0), QuickDecision::Cancel);
    }

    #[test]
    fn virtual_field_slot_is_reachable_without_overwriting_saved_slots() {
        let mask = 0b1000_0001;
        assert_eq!(
            quick_decision(0.1, 0.5, 0.0, mask, 0),
            QuickDecision::Select(7)
        );
        assert_eq!(
            quick_decision(0.1, 0.0, 0.0, mask, 7),
            QuickDecision::Use(7)
        );
        assert_eq!(wheel_choice(mask, 0.0, 0.22), Some(7));
        assert_eq!(
            quick_decision(0.1, 0.0, 0.0, 1, 7),
            QuickDecision::Use(0)
        );
        assert_eq!(
            quick_decision(0.1, 0.0, 0.0, 128, 0),
            QuickDecision::Use(7)
        );
    }

    #[test]
    fn sparse_wheel_and_slow_swipes() {
        let mask = 0b0010_1001;
        assert_eq!(wheel_choice(mask, 0.0, -0.22), Some(0));
        assert_eq!(wheel_choice(mask, 0.19, 0.11), Some(3));
        assert_eq!(wheel_choice(mask, -0.19, 0.11), Some(5));
        assert_eq!(wheel_choice(mask, 0.0, 0.0), None);
        assert_eq!(wheel_choice(0, 0.0, -0.22), None);
        assert_eq!(wheel_choice(mask, f32::NAN, 0.0), None);
        assert_eq!(classify_gesture(0.4, 0.6, 0.0), Gesture::Next);
        assert_eq!(classify_gesture(0.4, 0.0, -0.6), Gesture::Throw);
        assert_eq!(classify_gesture(0.4, 0.2, 0.2), Gesture::Cancel);
        assert_eq!(classify_gesture(0.3, 0.0, 0.0), Gesture::Wheel);
    }

    #[test]
    fn gestures_do_not_turn_swipes_into_use() {
        assert_eq!(classify_gesture(0.1, 0.01, 0.02), Gesture::Use);
        assert_eq!(classify_gesture(0.1, -0.6, 0.0), Gesture::Previous);
        assert_eq!(classify_gesture(0.1, 0.0, -0.6), Gesture::Throw);
        assert_eq!(classify_gesture(0.5, 0.0, 0.0), Gesture::Wheel);
        assert_eq!(classify_gesture(0.1, 0.2, 0.2), Gesture::Cancel);
        assert_eq!(classify_gesture(f32::NAN, 0.0, 0.0), Gesture::Cancel);
    }
}
