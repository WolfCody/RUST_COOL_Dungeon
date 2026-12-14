// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated Surface experiment (#633). Run with --example grocery_lab.
//! No changes to generated terrain or campaign state. Only the eight shop
//! shelves participate. A cell index doubles as a stable session object ID.
use crate::surface_town::{new_town, TownTiles, GROCERY_SHELVES};

const TILES: TownTiles = TownTiles {
    wall: 0,
    ground: 1,
    grass: 2,
    paving: 3,
    indoors: 4,
    door: 5,
    statue: 6,
    shelf: 7,
    barricade: 8,
    water: 9,
    exit: 10,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Shelf {
    Intact = 0,
    Dented = 1,
    Gone = 2,
}

#[derive(Debug)]
struct Panel {
    cell: usize,
    state: Shelf,
    revision: u64,
}

// One snapshot per prop. Geometry, sight and movement consume the same
// occupancy. A dent changes the appearance but never the blocker.
impl Panel {
    fn visible(&self) -> bool {
        self.state != Shelf::Gone
    }
    fn blocks_sight(&self) -> bool {
        self.visible()
    }
    fn traversable(&self) -> bool {
        !self.visible()
    }
}

#[derive(Clone, Copy, Default)]
struct Chip {
    origin: usize,
    remaining: u8,
}

struct Shop {
    panels: Vec<Panel>,
    chips: [Chip; 64],
    // One ordered debug input stream. Never rewind the watermark on reset.
    last_event: Option<u64>,
}

impl Shop {
    fn new() -> Self {
        let map = new_town(TILES);
        let panels = GROCERY_SHELVES
            .into_iter()
            .filter(|&cell| map.get(cell) == Some(&TILES.shelf))
            .map(|cell| Panel {
                cell,
                state: Shelf::Intact,
                revision: 0,
            })
            .collect();
        Self {
            panels,
            chips: [Chip::default(); 64],
            last_event: None,
        }
    }

    fn hit(&mut self, event: u64, cell: usize) -> bool {
        if self.last_event.is_some_and(|old| event <= old) {
            return false;
        }
        self.last_event = Some(event);
        let Some(panel) = self.panels.iter_mut().find(|p| p.cell == cell) else {
            return false;
        };
        panel.state = match panel.state {
            Shelf::Intact => Shelf::Dented,
            Shelf::Dented => Shelf::Gone,
            Shelf::Gone => return false,
        };
        panel.revision = panel.revision.wrapping_add(1);
        let budget = if panel.visible() { 3 } else { 9 };
        for (i, chip) in self
            .chips
            .iter_mut()
            .filter(|c| c.remaining == 0)
            .take(budget)
            .enumerate()
        {
            *chip = Chip {
                origin: cell,
                remaining: 48 + i as u8 * 4,
            };
        }
        true
    }

    fn tick(&mut self) {
        for chip in &mut self.chips {
            chip.remaining = chip.remaining.saturating_sub(1);
        }
    }

    // Refuse the entire reset if restoring even one shelf would trap an actor.
    fn reset(&mut self, occupied: &[usize]) -> bool {
        if self
            .panels
            .iter()
            .any(|p| p.traversable() && occupied.contains(&p.cell))
        {
            return false;
        }
        for p in &mut self.panels {
            if p.state != Shelf::Intact {
                p.state = Shelf::Intact;
                p.revision = p.revision.wrapping_add(1);
            }
        }
        self.chips.fill(Chip::default());
        true
    }
}

pub struct TouchShop {
    shop: Shop,
    selected: usize,
    event: u64,
}
impl TouchShop {
    pub fn reset() -> Self {
        Self {
            shop: Shop::new(),
            selected: 0,
            event: 0,
        }
    }
    pub fn tick(&mut self) {
        self.shop.tick();
    }
    /// Live Surface and the touch lab share a single ordered action stream.
    pub fn hit_cell(&mut self, cell: usize) -> bool {
        self.event = self.event.saturating_add(1);
        self.shop.hit(self.event, cell)
    }
    pub fn mask(&self) -> u16 {
        let mut mask = 0;
        for panel in &self.shop.panels {
            if let Some(i) = GROCERY_SHELVES.iter().position(|&cell| cell == panel.cell) {
                mask |= (panel.state as u16) << (2 * i);
            }
        }
        mask
    }
    pub fn press(&mut self, button: i32) {
        let count = self.shop.panels.len();
        if count == 0 {
            return;
        }
        match button {
            1 => self.selected = (self.selected + count - 1) % count,
            2 => {
                self.hit_cell(self.shop.panels[self.selected].cell);
            }
            3 => self.selected = (self.selected + 1) % count,
            _ => (),
        }
    }
    /// Status, selected shelf, active chips, then one state per authored shelf.
    pub fn frame(&self) -> [i32; 11] {
        let mut out = [-1; 11];
        out[0] = 3;
        out[1] = self.selected as i32;
        out[2] = self.shop.chips.iter().filter(|c| c.remaining > 0).count() as i32;
        for (state, panel) in out[3..].iter_mut().zip(&self.shop.panels) {
            *state = match panel.state {
                Shelf::Intact => 0,
                Shelf::Dented => 1,
                Shelf::Gone => 2,
            };
        }
        if let Some(&status) = out.get(3 + self.selected).filter(|v| **v >= 0) {
            out[0] = status;
        }
        out
    }
}

/// Command-line smoke test for the same simulation as the title screen.
pub fn demo() {
    let mut shop = Shop::new();
    for tick in 0..120 {
        if tick % 2 == 0 && tick < 32 {
            let index = tick / 4;
            if let Some(cell) = shop.panels.get(index).map(|p| p.cell) {
                if shop.hit(tick as u64, cell) {
                    let p = &shop.panels[index];
                    let chips = shop
                        .chips
                        .iter()
                        .filter(|c| c.origin == cell && c.remaining != 0)
                        .count();
                    println!(
                        "{p:?} visible={} occludes={} passable={} chips={chips}",
                        p.visible(),
                        p.blocks_sight(),
                        p.traversable()
                    );
                }
            }
        }
        shop.tick();
    }
    println!("reset={}", shop.reset(&[]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_town::{GROCERY_DOOR, GROCER_CELL, GROCER_FALLBACK};

    #[test]
    fn only_authored_shelves_change_and_duplicates_are_safe() {
        let mut s = Shop::new();
        assert_eq!(s.panels.len(), 8);
        for (id, cell) in [
            GROCERY_DOOR,
            GROCER_CELL,
            GROCER_FALLBACK,
            GROCER_CELL + crate::surface_town::WIDTH,
            17 + 3 * crate::surface_town::WIDTH,
            usize::MAX,
        ]
        .into_iter()
        .enumerate()
        {
            assert!(!s.hit(id as u64, cell));
        }
        let cell = s.panels[0].cell;
        assert!(s.hit(10, cell));
        assert!(!s.hit(10, cell));
        assert!(s.panels[0].blocks_sight() && !s.panels[0].traversable());
        assert!(s.hit(11, cell));
        assert!(!s.hit(12, cell));
        assert!(!s.panels[0].blocks_sight() && s.panels[0].traversable());
        assert_eq!(s.panels[0].revision, 2);
        assert!(s.panels[1..].iter().all(|p| p.revision == 0));
        assert!(!s.reset(&[cell]));
        assert!(!s.panels[0].visible());
        assert!(s.reset(&[]));
        assert!(s.reset(&[]));
        assert!(!s.hit(11, cell));
        assert_eq!(s.panels[0].revision, 3);
        assert!(s.panels[0].visible() && !s.panels[0].traversable());
        assert!(s.chips.iter().all(|c| c.remaining == 0));
    }

    #[test]
    fn saturation_and_expiry_do_not_affect_navigation() {
        for hz in [30, 60, 120] {
            let mut s = Shop::new();
            for i in 0..16 {
                assert!(s.hit(i as u64, s.panels[i / 2].cell));
            }
            assert!(s.chips.iter().all(|c| c.remaining > 0));
            for _ in 0..hz {
                for _ in 0..120 / hz {
                    s.tick();
                }
            }
            assert!(s.chips.iter().all(|c| c.remaining == 0));
            assert!(s.panels.iter().all(Panel::traversable));
        }
    }
}
