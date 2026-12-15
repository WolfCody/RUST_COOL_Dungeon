// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-object damage state. The owning world decides which cells participate,
//! how to persist them and which collision/visibility layers to invalidate.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Material {
    DisplayShelf,
    WoodenCrate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Stage {
    Intact = 0,
    Dented = 1,
    Gone = 2,
}

#[derive(Clone, Copy, Debug)]
pub enum Contact {
    Hit,
    /// Speed along the contact normal, in metres per second.
    Vehicle(f32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    Unchanged,
    Dented,
    Cleared,
}

#[derive(Debug)]
pub struct Breakable {
    pub cell: usize,
    material: Material,
    pub(crate) state: Stage,
    pub(crate) revision: u64,
}

impl Breakable {
    pub fn new(cell: usize, material: Material) -> Self {
        Self {
            cell,
            material,
            state: Stage::Intact,
            revision: 0,
        }
    }

    pub fn stage(&self) -> Stage {
        self.state
    }

    pub fn visible(&self) -> bool {
        self.state != Stage::Gone
    }

    pub fn blocks_sight(&self) -> bool {
        self.visible()
    }

    pub fn traversable(&self) -> bool {
        !self.visible()
    }

    /// One discrete contact. Only Cleared permits removing a collision cell.
    /// A hard impact skips the intermediate stage and emits a single change.
    pub fn apply(&mut self, contact: Contact) -> Change {
        if self.traversable() {
            return Change::Unchanged;
        }
        let collapse = match contact {
            Contact::Hit => false,
            Contact::Vehicle(speed) => {
                if !speed.is_finite() || speed < 1.25 {
                    return Change::Unchanged;
                }
                let threshold = match self.material {
                    Material::DisplayShelf => 5.4,
                    Material::WoodenCrate => 4.5,
                };
                speed >= threshold
            }
        };
        self.revision = self.revision.wrapping_add(1);
        if collapse || self.state == Stage::Dented {
            self.state = Stage::Gone;
            Change::Cleared
        } else {
            self.state = Stage::Dented;
            Change::Dented
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_materials_share_one_transition_contract() {
        let mut shelf = Breakable::new(1, Material::DisplayShelf);
        let mut wood = Breakable::new(2, Material::WoodenCrate);
        for v in [f32::NAN, f32::INFINITY, -10., 0., 1.24] {
            assert_eq!(wood.apply(Contact::Vehicle(v)), Change::Unchanged);
        }
        assert_eq!(wood.revision, 0);
        assert_eq!(wood.apply(Contact::Vehicle(4.5)), Change::Cleared);
        assert_eq!(wood.apply(Contact::Hit), Change::Unchanged);
        assert!(wood.traversable() && !wood.visible());
        assert_eq!(wood.revision, 1);
        assert_eq!(shelf.apply(Contact::Vehicle(4.5)), Change::Dented);
        assert!(shelf.blocks_sight() && !shelf.traversable());
        assert_eq!(shelf.apply(Contact::Hit), Change::Cleared);
        assert_eq!(shelf.revision, 2);
    }
}
