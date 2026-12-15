// SPDX-License-Identifier: GPL-3.0-or-later
//! Session-local Surface experiment (#633). Run with --example grocery_lab.
//! No changes to generated terrain or campaign state. Only the eight shop
//! shelves participate. A cell index doubles as a stable session object ID.
pub use crate::destruction::Change as VehicleImpact;
use crate::destruction::{Breakable as Panel, Contact, Material, Stage as Shelf};
use crate::fragments::Debris;
pub use crate::fragments::{DEBRIS_CAPACITY, DEBRIS_STRIDE};
use crate::surface_town::{GROCERY_SHELVES, WIDTH};

struct Shop {
    panels: [Panel; GROCERY_SHELVES.len()],
    debris: Debris,
    // One ordered debug input stream. Never rewind the watermark on reset.
    last_event: Option<u64>,
}

impl Shop {
    fn new() -> Self {
        Self {
            panels: GROCERY_SHELVES.map(|cell| {
                Panel::new(
                    cell,
                    if cell == GROCERY_SHELVES[6] {
                        Material::WoodenCrate
                    } else {
                        Material::DisplayShelf
                    },
                )
            }),
            debris: Debris::default(),
            last_event: None,
        }
    }

    fn hit(&mut self, event: u64, cell: usize) -> bool {
        self.apply_hit(event, cell, Contact::Hit) != VehicleImpact::Unchanged
    }

    fn apply_hit(&mut self, event: u64, cell: usize, contact: Contact) -> VehicleImpact {
        if self.last_event.is_some_and(|old| event <= old) {
            return VehicleImpact::Unchanged;
        }
        self.last_event = Some(event);
        let Some(panel) = self.panels.iter_mut().find(|p| p.cell == cell) else {
            return VehicleImpact::Unchanged;
        };
        let change = panel.apply(contact);
        if change == VehicleImpact::Unchanged {
            return change;
        }
        let dent = change == VehicleImpact::Dented;
        let x = cell % WIDTH;
        let towards_aisle = if x == 11 { 1.0 } else { -1.0 };
        self.debris
            .burst_shelf(cell, [x, cell / WIDTH], towards_aisle, dent);
        change
    }

    fn tick(&mut self, solid: &[bool]) {
        self.debris.tick(|x, y| {
            !(11..14).contains(&x)
                || !(69..79).contains(&y)
                || solid.get(x + WIDTH * y).copied().unwrap_or(false)
        });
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
        self.debris = Debris::default();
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
        self.tick_world(&[]);
    }

    /// One 120 Hz step. The title lab uses just the room bounds.
    pub fn tick_world(&mut self, solid: &[bool]) {
        self.shop.tick(solid);
    }

    /// Write complete records only: world XYZ, yaw, half extent and material.
    /// Kind 0 is wood; 1, 2 and 3 are red, green and gold products.
    pub fn write_debris(&self, out: &mut [f32], alpha: f32) -> usize {
        self.shop.debris.write(out, alpha)
    }
    /// Live Surface and the touch lab share a single ordered action stream.
    pub fn hit_cell(&mut self, cell: usize) -> bool {
        self.event = self.event.saturating_add(1);
        self.shop.hit(self.event, cell)
    }
    /// Lab only. Call once on contact entry with the positive closing speed
    /// along the contact normal (m/s), before resolving the vehicle collision.
    /// Match SurfaceVehicle's minimum impact speed. A harder impact skips
    /// the dent so there is just one revision and one burst of fragments.
    /// The caller owns the collision grid and must remove only Cleared cells.
    pub fn vehicle_contact(&mut self, cell: usize, closing_mps: f32) -> VehicleImpact {
        self.event = self.event.saturating_add(1);
        self.shop
            .apply_hit(self.event, cell, Contact::Vehicle(closing_mps))
    }

    /// Restore only the eight stable panel states, never debris, input or audio.
    /// Reserved values and cells no longer backed by a shelf start intact.
    pub fn from_saved(mask: u16, mut available: impl FnMut(usize) -> bool) -> Self {
        let mut shop = Self::reset();
        for (i, panel) in shop.shop.panels.iter_mut().enumerate() {
            if available(panel.cell) {
                panel.state = match (mask >> (2 * i)) & 3 {
                    1 => Shelf::Dented,
                    2 => Shelf::Gone,
                    _ => Shelf::Intact,
                };
            }
        }
        shop
    }

    pub fn mask(&self) -> u16 {
        let mut mask = 0;
        for (i, panel) in self.shop.panels.iter().enumerate() {
            mask |= (panel.state as u16) << (2 * i);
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
        out[2] = self.shop.debris.len() as i32;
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
                    let chips = shop.debris.count_from(cell);
                    println!(
                        "{p:?} visible={} occludes={} passable={} chips={chips}",
                        p.visible(),
                        p.blocks_sight(),
                        p.traversable()
                    );
                }
            }
        }
        shop.tick(&[]);
    }
    println!("reset={}", shop.reset(&[]));

    let mut drive = TouchShop::reset();
    for speed in [0.5, 1.25, 5.4] {
        let result = drive.vehicle_contact(GROCERY_SHELVES[0], speed);
        println!(
            "vehicle {speed} m/s: {result:?}, mask={:#06x}",
            drive.mask()
        );
        drive.tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_town::{GROCERY_DOOR, GROCER_CELL, GROCER_FALLBACK};

    #[test]
    fn vehicle_contacts_preserve_shared_shelf_state() {
        let mut lab = TouchShop::reset();
        let cell = GROCERY_SHELVES[0];
        for speed in [f32::NAN, f32::INFINITY, -8., 0., 1.24] {
            assert_eq!(lab.vehicle_contact(cell, speed), VehicleImpact::Unchanged);
        }
        assert_eq!(
            lab.vehicle_contact(GROCERY_DOOR, 9.),
            VehicleImpact::Unchanged
        );
        assert_eq!(lab.mask(), 0);
        assert_eq!(lab.vehicle_contact(cell, 1.25), VehicleImpact::Dented);
        assert!(lab.shop.panels[0].blocks_sight());
        assert_eq!(lab.mask(), 1);
        assert!(lab.hit_cell(cell));
        assert_eq!(lab.mask(), 2);
        assert_eq!(lab.vehicle_contact(cell, 9.), VehicleImpact::Unchanged);
        assert_eq!(lab.frame()[2], 12);
    }

    #[test]
    fn hard_contact_emits_one_burst_and_round_trips_without_debris() {
        let mut lab = TouchShop::reset();
        let cell = GROCERY_SHELVES[1];
        assert_eq!(lab.vehicle_contact(cell, 5.4), VehicleImpact::Cleared);
        assert_eq!(lab.shop.panels[1].revision, 1);
        assert_eq!(lab.frame()[2], 9);
        assert_eq!(lab.mask(), 2 << 2);
        let restored = TouchShop::from_saved(lab.mask(), |_| true);
        assert!(restored.shop.panels[1].traversable());
        assert_eq!(restored.frame()[2], 0);
        assert_eq!(restored.mask(), lab.mask());
    }

    #[test]
    #[ignore = "CPU microbenchmark for vehicle contacts"]
    fn vehicle_contact_bench() {
        use std::hint::black_box;
        let start = std::time::Instant::now();
        for _ in 0..10_000 {
            let mut lab = TouchShop::reset();
            for cell in GROCERY_SHELVES {
                black_box(lab.vehicle_contact(black_box(cell), 6.));
                lab.tick();
            }
            black_box(&lab);
        }
        eprintln!(
            "10k resets with eight contacts and eight ticks: {:?}",
            start.elapsed()
        );
    }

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
        assert!(s.debris.is_empty());
    }

    #[test]
    fn debris_moves_into_aisle_and_interpolates_whole_records() {
        let mut shop = TouchShop::reset();
        let mut out = [-9.; 6 * DEBRIS_STRIDE + 1];
        assert!(shop.hit_cell(GROCERY_SHELVES[0]));
        assert!(shop.hit_cell(GROCERY_SHELVES[1]));
        shop.tick_world(&[]);
        assert_eq!(shop.write_debris(&mut out, 0.), 6);
        let start = out;
        assert_eq!(shop.write_debris(&mut out, 1.), 6);
        let end = out;
        assert!(end[0] > start[0]);
        assert!(end[18] < start[18]);
        assert_eq!(shop.write_debris(&mut out[..11], 0.5), 1);
        assert_eq!(&out[6..], &end[6..]);
        for i in 0..4 {
            assert!((out[i] - (start[i] + end[i]) * 0.5).abs() < 0.00001);
        }
        assert_eq!(shop.write_debris(&mut out, f32::NAN), 6);
        assert_eq!(out, start);
    }

    #[test]
    fn every_v1_save_mask_restores_stable_cells_without_replaying_fragments() {
        for saved in 0..=u16::MAX {
            let restored = TouchShop::from_saved(saved, |_| true);
            let mut expected = 0;
            for (index, &cell) in GROCERY_SHELVES.iter().enumerate() {
                let code = (saved >> (index * 2)) & 3;
                let value = if code == 3 { 0 } else { code };
                expected |= value << (index * 2);
                let panel = &restored.shop.panels[index];
                assert_eq!(panel.cell, cell);
                assert_eq!(panel.stage() as u16, value);
                assert_eq!(panel.traversable(), value == 2);
            }
            assert_eq!(restored.mask(), expected);
            assert!(restored.shop.debris.is_empty());
        }
    }

    #[test]
    fn saturation_and_expiry_do_not_affect_navigation() {
        for hz in [30, 60, 120] {
            let mut s = Shop::new();
            for i in 0..16 {
                assert!(s.hit(i as u64, s.panels[i / 2].cell));
            }
            assert_eq!(s.debris.len(), DEBRIS_CAPACITY);
            for _ in 0..2 * hz {
                for _ in 0..120 / hz {
                    s.tick(&[]);
                }
            }
            assert!(s.debris.is_empty());
            assert!(s.panels.iter().all(Panel::traversable));
        }
    }
}
