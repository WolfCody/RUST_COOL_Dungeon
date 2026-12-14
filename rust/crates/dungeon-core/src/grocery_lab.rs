// SPDX-License-Identifier: GPL-3.0-or-later
//! Session-local Surface experiment (#633). Run with --example grocery_lab.
//! No changes to generated terrain or campaign state. Only the eight shop
//! shelves participate. A cell index doubles as a stable session object ID.
use crate::surface_town::{GROCERY_SHELVES, WIDTH};

pub const DEBRIS_CAPACITY: usize = 24;
pub const DEBRIS_STRIDE: usize = 6;
const DT: f32 = 1.0 / 120.0;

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
    kind: u8,
    size: f32,
    // Position in metres plus yaw. Keep angle unwrapped across interpolation.
    previous: [f32; 4],
    pose: [f32; 4],
    velocity: [f32; 4],
}

impl Chip {
    fn eject(cell: usize, dent: bool, i: usize) -> Self {
        let x = cell % WIDTH;
        let y = cell / WIDTH;
        let towards_aisle = if x == 11 { 1.0 } else { -1.0 };
        let row = (i / 3) as f32;
        let column = (i % 3) as f32 - 1.0;
        let variant = ((cell + i * 7) % 11) as f32;
        // A dent sheds the top row into the aisle. On collapse the cell
        // itself is already passable, so fragments can start inside it.
        let pose = [
            x as f32 + 0.5 + towards_aisle * if dent { 0.62 } else { 0.29 - row * 0.22 },
            y as f32 + 0.5 + column * 0.3,
            if dent { 1.48 } else { 0.26 + row * 0.42 },
            variant * 0.7,
        ];
        Self {
            origin: cell,
            remaining: 192 + i as u8 * 6,
            kind: if !dent && i % 2 == 0 {
                0
            } else {
                1 + ((cell + i) % 3) as u8
            },
            size: 0.046 + variant * 0.002,
            previous: pose,
            pose,
            velocity: [
                towards_aisle * (0.9 + variant * 0.19),
                column * 1.4 + 0.12 * (variant - 5.0),
                1.2 + variant * 0.16,
                towards_aisle * (variant * 1.8 - 8.0),
            ],
        }
    }

    fn tick(&mut self, solid: &[bool]) {
        if self.remaining == 0 {
            return;
        }
        self.remaining -= 1;
        self.previous = self.pose;
        if self.velocity == [0.; 4] {
            return;
        }
        // The circumscribed XY radius encloses the rotating box. Sweep
        // each leading face to the first blocked grid plane; slide on the
        // other axis. Never write debris into the campaign collision grid.
        let radius = self.size * std::f32::consts::SQRT_2;
        for axis in 0..2 {
            let speed = self.velocity[axis];
            if speed == 0.0 {
                continue;
            }
            let sign = speed.signum();
            let face = self.pose[axis] + sign * radius;
            let mut next = face + speed * DT;
            let mut cell = face.floor() as i32;
            let end = next.floor() as i32;
            while cell != end {
                cell += sign as i32;
                let other = self.pose[1 - axis];
                let mut span = (other - radius).floor() as i32..=(other + radius).floor() as i32;
                if span.any(|cross| {
                    let (x, y) = if axis == 0 {
                        (cell, cross)
                    } else {
                        (cross, cell)
                    };
                    !(11..14).contains(&x)
                        || !(69..79).contains(&y)
                        || solid
                            .get(x as usize + WIDTH * y as usize)
                            .copied()
                            .unwrap_or(false)
                }) {
                    next = cell as f32 + if sign > 0. { -0.0001 } else { 1.0001 };
                    self.velocity[axis] *= -0.43;
                    self.velocity[3] *= -0.7;
                    break;
                }
            }
            self.pose[axis] = next - sign * radius;
        }
        self.velocity[2] -= 9.81 * DT;
        self.pose[2] += self.velocity[2] * DT;
        self.pose[3] += self.velocity[3] * DT;
        let half_height = if self.kind == 0 {
            self.size * 0.28
        } else {
            self.size
        };
        if self.pose[2] <= half_height {
            self.pose[2] = half_height;
            if self.velocity[2] > -0.75 {
                self.velocity = [0.; 4];
            } else {
                self.velocity[2] *= -0.38;
                for axis in [0, 1, 3] {
                    self.velocity[axis] *= 0.61;
                }
            }
        }
    }
}

/// Caller can invalidate exactly one cell after a lab vehicle contact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VehicleImpact {
    Unchanged,
    Dented,
    Cleared,
}

struct Shop {
    panels: [Panel; GROCERY_SHELVES.len()],
    chips: [Chip; DEBRIS_CAPACITY],
    next_chip: usize,
    // One ordered debug input stream. Never rewind the watermark on reset.
    last_event: Option<u64>,
}

impl Shop {
    fn new() -> Self {
        Self {
            panels: GROCERY_SHELVES.map(|cell| Panel {
                cell,
                state: Shelf::Intact,
                revision: 0,
            }),
            chips: [Chip::default(); DEBRIS_CAPACITY],
            next_chip: 0,
            last_event: None,
        }
    }

    fn hit(&mut self, event: u64, cell: usize) -> bool {
        self.apply_hit(event, cell, false)
    }

    fn apply_hit(&mut self, event: u64, cell: usize, collapse: bool) -> bool {
        if self.last_event.is_some_and(|old| event <= old) {
            return false;
        }
        self.last_event = Some(event);
        let Some(panel) = self.panels.iter_mut().find(|p| p.cell == cell) else {
            return false;
        };
        panel.state = match panel.state {
            Shelf::Intact if collapse => Shelf::Gone,
            Shelf::Intact => Shelf::Dented,
            Shelf::Dented => Shelf::Gone,
            Shelf::Gone => return false,
        };
        panel.revision = panel.revision.wrapping_add(1);
        let dent = panel.visible();
        // Recycle the oldest effect first, so a burst never hides a new hit.
        for i in 0..if dent { 3 } else { 9 } {
            self.chips[self.next_chip] = Chip::eject(cell, dent, i);
            self.next_chip = (self.next_chip + 1) % DEBRIS_CAPACITY;
        }
        true
    }

    fn tick(&mut self, solid: &[bool]) {
        for chip in &mut self.chips {
            chip.tick(solid);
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
        self.next_chip = 0;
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
        let t = if alpha.is_finite() {
            alpha.clamp(0., 1.)
        } else {
            0.
        };
        let mut count = 0;
        for (record, chip) in out
            .chunks_exact_mut(DEBRIS_STRIDE)
            .zip(self.shop.chips.iter().filter(|chip| chip.remaining > 0))
        {
            for (axis, value) in record[..4].iter_mut().enumerate() {
                *value = chip.previous[axis] + t * (chip.pose[axis] - chip.previous[axis]);
            }
            record[4] = chip.size;
            record[5] = chip.kind as f32;
            count += 1;
        }
        count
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
        if !closing_mps.is_finite() || closing_mps < 1.25 {
            return VehicleImpact::Unchanged;
        }
        self.event = self.event.saturating_add(1);
        if !self.shop.apply_hit(self.event, cell, closing_mps >= 5.4) {
            return VehicleImpact::Unchanged;
        }
        if self
            .shop
            .panels
            .iter()
            .any(|p| p.cell == cell && p.visible())
        {
            VehicleImpact::Dented
        } else {
            VehicleImpact::Cleared
        }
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
        assert!(s.chips.iter().all(|c| c.remaining == 0));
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
    fn swept_face_stops_at_first_wall_and_gravity_settles_after_bounce() {
        let mut solid = vec![false; WIDTH * 80];
        solid[GROCERY_SHELVES[1]] = true;
        let mut chip = Chip::eject(GROCERY_SHELVES[0], true, 1);
        chip.velocity[0] = 350.;
        chip.tick(&solid);
        assert!(chip.velocity[0] < 0.);
        assert!((12.89..13.).contains(&chip.pose[0]));
        chip.velocity[0] = 1.;
        let mut bounced = false;
        for _ in 0..190 {
            let falling = chip.velocity[2] < 0.;
            chip.tick(&solid);
            bounced |= falling && chip.velocity[2] > 0.;
            assert!(chip.pose[2] >= chip.size);
        }
        assert!(bounced);
        assert_eq!(chip.pose[2], chip.size);
        assert_eq!(chip.velocity, [0.; 4]);
    }

    #[test]
    fn saturation_and_expiry_do_not_affect_navigation() {
        for hz in [30, 60, 120] {
            let mut s = Shop::new();
            for i in 0..16 {
                assert!(s.hit(i as u64, s.panels[i / 2].cell));
            }
            assert!(s.chips.iter().all(|c| c.remaining > 0));
            for _ in 0..2 * hz {
                for _ in 0..120 / hz {
                    s.tick(&[]);
                }
            }
            assert!(s.chips.iter().all(|c| c.remaining == 0));
            assert!(s.panels.iter().all(Panel::traversable));
        }
    }
}
