// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic Wolf Haven geometry with stable, width-preserving save indices.

pub const WIDTH: usize = 25;
pub const HEIGHT: usize = 181;
pub const PREVIOUS_HEIGHT: usize = 155;
pub const HIGHLAND_START: usize = PREVIOUS_HEIGHT - 1;
pub const COTTAGE_DOOR: usize = 10 + 168 * WIDTH;
pub const OVERLOOK_CELL: usize = 2 + 174 * WIDTH;

pub const fn modern_height(height: usize) -> bool {
    matches!(height, PREVIOUS_HEIGHT | HEIGHT)
}
pub const LEGACY_INN_HEIGHT: usize = 63;
pub const LARGE_COURT_HEIGHT: usize = 51;
pub const LEGACY_HEIGHT: usize = 19;
pub const SMALL_COURT_HEIGHT: usize = 31;
pub const GATE: usize = 12 + 17 * WIDTH;
/// Calendar is supplied by the Android device in its local time zone.
/// The single active campaign sets this snapshot before the town mesh and atlas load.
static FESTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub const fn holiday_date(month: i32, day: i32) -> bool {
    matches!((month, day), (12, 1..=31) | (1, 1..=15))
}

pub fn set_holiday_date(month: i32, day: i32) -> bool {
    let active = holiday_date(month, day);
    FESTIVE.store(active, std::sync::atomic::Ordering::Release);
    active
}

pub fn festive() -> bool {
    FESTIVE.load(std::sync::atomic::Ordering::Acquire)
}

/// Paired primary and spare spots for each tavern guest, leaving the axes open.
pub const NEW_YEAR_GUESTS: [usize; 12] = [
    10 + 8 * WIDTH,
    10 + 7 * WIDTH,
    14 + 8 * WIDTH,
    14 + 7 * WIDTH,
    10 + 10 * WIDTH,
    9 + 10 * WIDTH,
    14 + 10 * WIDTH,
    15 + 10 * WIDTH,
    11 + 7 * WIDTH,
    10 + 11 * WIDTH,
    13 + 7 * WIDTH,
    14 + 11 * WIDTH,
];

// A courtyard off the main route; do not obstruct the gate, doors or fountain.
pub const DZEK_CELLS: [usize; 6] = [
    15 + 15 * WIDTH,
    9 + 15 * WIDTH,
    15 + 14 * WIDTH,
    9 + 14 * WIDTH,
    15 + 13 * WIDTH,
    9 + 13 * WIDTH,
];

// The FPS map has one interchangeable cell layer at each XY coordinate.
// Keep the upper storey in a sealed map slice and link the two actual stairs.
const INN_FIRST_COLUMN: usize = 13;
const INN_LAST_COLUMN: usize = 23;
pub const INN_FIRST_ROW: usize = 52;
pub const INN_LAST_ROW: usize = 61;
pub const INN_GROUND_STAIR: usize = 20 + 15 * WIDTH;
pub const INN_GROUND_ARRIVAL: usize = 20 + 14 * WIDTH;
pub const INN_UPPER_STAIR: usize = 18 + 60 * WIDTH;
pub const INN_UPPER_ARRIVAL: usize = 18 + 59 * WIDTH;
pub const INN_GUEST_DOOR: usize = 16 + 58 * WIDTH;
pub const INN_WIDOW_DOOR: usize = 20 + 58 * WIDTH;
pub const INN_GUEST_BED: usize = 14 + 54 * WIDTH;
pub const INN_WIDOW_BED: usize = 22 + 54 * WIDTH;
pub const INN_GUEST_STOOL: usize = 14 + 56 * WIDTH;
pub const INN_WIDOW_CHEST: usize = 22 + 56 * WIDTH;
pub const INN_WIDOW_CELL: usize = 20 + 55 * WIDTH;
pub const INN_LIVING_GHOST_CELL: usize = 21 + 56 * WIDTH;

pub const INN_CELLS: [usize; 9] = [
    INN_GROUND_STAIR,
    INN_GROUND_ARRIVAL,
    INN_UPPER_STAIR,
    INN_UPPER_ARRIVAL,
    INN_WIDOW_CELL,
    INN_LIVING_GHOST_CELL,
    INN_GUEST_REST_CELL,
    INN_GUEST_DOOR,
    INN_WIDOW_DOOR,
];
pub const INN_GUEST_REST_CELL: usize = 16 + 55 * WIDTH;
// Entry-point order for nativeInnElevations; the legacy actors and bridge
// share these Rust-authored elevations instead of independently guessing Z.
pub const INN_FLOOR: f32 = 3.0;
pub const INN_CEILING: f32 = 5.8;
pub const INN_STAIR_RISE: f32 = 0.075;
pub const GROCER_CELL: usize = 13 + 69 * WIDTH;
pub const GROCER_FALLBACK: usize = 11 + 69 * WIDTH;
pub const GROCERY_DOOR: usize = 12 + 68 * WIDTH;
/// Row-major panel IDs for the session-local Surface shelf overlay.
pub const GROCERY_SHELVES: [usize; 8] = [
    11 + 71 * WIDTH,
    13 + 71 * WIDTH,
    11 + 72 * WIDTH,
    13 + 72 * WIDTH,
    11 + 74 * WIDTH,
    13 + 74 * WIDTH,
    11 + 75 * WIDTH,
    13 + 75 * WIDTH,
];

/// The upper floor and its enclosing walls occupy a sealed slice east
/// of the through road. All the new streets stay at ground level.
pub fn upper_inn_cells() -> impl Iterator<Item = usize> {
    (INN_FIRST_ROW..=INN_LAST_ROW)
        .flat_map(|y| (INN_FIRST_COLUMN..=INN_LAST_COLUMN).map(move |x| x + y * WIDTH))
}

/// Upper rooms are on a separate physical slice, not a roof visible on the street.
pub const fn is_upper_inn_cell(cell: usize) -> bool {
    let x = cell % WIDTH;
    let y = cell / WIDTH;
    x >= INN_FIRST_COLUMN && x <= INN_LAST_COLUMN && y >= INN_FIRST_ROW && y <= INN_LAST_ROW
}

/// Keep native mesh detection, collision and the campaign snapshot in agreement.
pub const fn surface_car_row(width: usize, height: usize) -> Option<usize> {
    if width != WIDTH {
        return None;
    }
    match height {
        LEGACY_HEIGHT => Some(4),
        SMALL_COURT_HEIGHT | LARGE_COURT_HEIGHT | LEGACY_INN_HEIGHT | PREVIOUS_HEIGHT | HEIGHT => {
            Some(22)
        }
        _ => None,
    }
}

/// Java supplies its serialized terrain IDs instead of duplicating that enum.
#[derive(Clone, Copy)]
pub struct TownTiles {
    pub wall: i32,
    pub ground: i32,
    pub grass: i32,
    pub paving: i32,
    pub indoors: i32,
    pub door: i32,
    pub statue: i32,
    pub shelf: i32,
    pub barricade: i32,
    pub water: i32,
    pub exit: i32,
}

fn fill(layout: &mut [i32], (x0, y0): (usize, usize), (x1, y1): (usize, usize), tile: i32) {
    for y in y0..=y1 {
        layout[y * WIDTH + x0..=y * WIDTH + x1].fill(tile);
    }
}

fn building(
    map: &mut [i32],
    (x0, y0): (usize, usize),
    (x1, y1): (usize, usize),
    (door_x, door_y): (usize, usize),
    tiles: TownTiles,
) {
    fill(map, (x0, y0), (x1, y1), tiles.wall);
    fill(map, (x0 + 1, y0 + 1), (x1 - 1, y1 - 1), tiles.indoors);
    map[door_x + door_y * WIDTH] = tiles.door;
}

pub fn new_town(tiles: TownTiles) -> Vec<i32> {
    let mut map = vec![tiles.wall; WIDTH * HEIGHT];
    fill(&mut map, (1, 1), (23, LARGE_COURT_HEIGHT - 2), tiles.ground);

    // Keep the original north buildings and saved-cell coordinates.
    building(&mut map, (2, 2), (8, 7), (5, 7), tiles);
    building(&mut map, (16, 2), (22, 7), (19, 7), tiles);
    building(&mut map, (2, 11), (8, 16), (5, 11), tiles);
    building(&mut map, (16, 11), (22, 17), (19, 11), tiles);
    fill(&mut map, (3, 3), (7, 3), tiles.paving);
    map[3 + 4 * WIDTH] = tiles.statue;
    map[7 + 4 * WIDTH] = tiles.statue;
    fill(&mut map, (17, 3), (21, 3), tiles.shelf);
    map[17 + 5 * WIDTH] = tiles.shelf;
    map[21 + 5 * WIDTH] = tiles.shelf;
    map[3 + 14 * WIDTH] = tiles.barricade;
    map[7 + 14 * WIDTH] = tiles.barricade;
    for x in [17, 19, 21] {
        map[x + 13 * WIDTH] = tiles.paving;
        map[x + 15 * WIDTH] = tiles.paving;
    }
    map[17 + 14 * WIDTH] = tiles.statue;
    map[21 + 14 * WIDTH] = tiles.statue;
    map[21 + 12 * WIDTH] = tiles.paving;
    map[17 + 12 * WIDTH] = tiles.barricade;
    // New maps only: a two-cell counter in the extra southern row.
    fill(&mut map, (20, 16), (21, 16), tiles.barricade);
    fill(&mut map, (12, 11), (12, 16), tiles.paving);
    fill(&mut map, (5, 8), (10, 8), tiles.paving);
    fill(&mut map, (14, 8), (19, 8), tiles.paving);
    fill(&mut map, (5, 10), (10, 10), tiles.paving);
    fill(&mut map, (14, 10), (19, 10), tiles.paving);
    fill(&mut map, (11, 8), (13, 10), tiles.water);
    map[12 + 9 * WIDTH] = tiles.statue;
    fill(&mut map, (2, 8), (4, 9), tiles.grass);
    fill(&mut map, (20, 8), (22, 9), tiles.grass);
    map[10 + 3 * WIDTH] = tiles.statue;
    map[14 + 3 * WIDTH] = tiles.statue;
    map[GATE] = tiles.exit;

    // 21x30, three times the original 21x10 envelope. The broad south
    // turnaround and the lanes on both sides of the landscaped island
    // make a complete loop with generous clearance away from shop doors.
    fill(&mut map, (2, 19), (22, 48), tiles.paving);
    fill(&mut map, (1, 19), (1, 49), tiles.grass);
    fill(&mut map, (23, 19), (23, 49), tiles.grass);
    fill(&mut map, (2, 49), (22, 49), tiles.grass);
    fill(&mut map, (10, 34), (14, 42), tiles.grass);
    map[12 + 35 * WIDTH] = tiles.statue;
    map[12 + 40 * WIDTH] = tiles.statue;
    map[INN_GROUND_STAIR] = tiles.paving;
    append_inn(&mut map, tiles);
    append_south_district(&mut map, tiles);
    append_highlands(&mut map, tiles);
    map
}

fn append_south_district(map: &mut [i32], tiles: TownTiles) {
    // Keep the north circuit. A ten-cell bypass west of the inn lets
    // vehicles reach the long straight without entering either room.
    fill(map, (2, 49), (11, 63), tiles.paving);
    fill(map, (1, 64), (23, PREVIOUS_HEIGHT - 2), tiles.grass);
    fill(map, (2, 64), (22, PREVIOUS_HEIGHT - 3), tiles.paving);
    for (start, end) in [(84, 99), (108, 128)] {
        fill(map, (10, start), (14, end), tiles.grass);
    }
    for y in [87, 96, 112, 124] {
        map[12 + y * WIDTH] = tiles.statue;
    }
    for y in [68, 82, 96, 110, 124, 138] {
        for x in [2, 22] {
            map[x + y * WIDTH] = tiles.statue;
        }
    }

    // Pyaterochka. Customers reach the till from the central aisle;
    // neither the shelves nor the clerk block the only exit.
    building(map, (10, 68), (14, 79), (12, 68), tiles);
    for y in [71, 72, 74, 75] {
        for x in [11, 13] {
            map[x + y * WIDTH] = tiles.shelf;
        }
    }
    map[13 + 70 * WIDTH] = tiles.barricade;
}

fn append_highlands(map: &mut [i32], tiles: TownTiles) {
    // The original road ends at a broad pedestrian terrace. Keep its entire
    // previous interior untouched, including every actor/heap/save index.
    fill(map, (8, HIGHLAND_START), (16, HIGHLAND_START), tiles.paving);
    fill(map, (1, 155), (23, HEIGHT - 2), tiles.grass);
    fill(map, (8, 155), (16, 161), tiles.paving);
    fill(map, (7, 162), (17, 164), tiles.paving);
    fill(map, (11, 165), (13, 175), tiles.paving);
    fill(map, (2, 173), (13, 176), tiles.paving);
    // An isolated timber cottage with a hearth, east-facing entry and
    // west-facing porch. The broad overlook remains clear for the view.
    building(map, (5, 165), (10, 171), (10, 168), tiles);
    map[6 + 166 * WIDTH] = tiles.barricade;
    fill(map, (2, 165), (4, 171), tiles.paving);
    map[7 + 170 * WIDTH] = tiles.barricade;
    map[3 + 174 * WIDTH] = tiles.barricade;
    // Small garden and sitting stones, outside all routes.
    for (x, y) in [(18, 165), (20, 170), (19, 176)] {
        map[x + y * WIDTH] = tiles.statue;
    }
    dice_house(map, tiles);
}

fn dice_house(map: &mut [i32], t: TownTiles) {
    building(map, (17, 156), (23, 162), (20, 162), t);
    fill(map, (18, 163), (20, 163), t.paving);
    for x in [18, 22] {
        map[x + 159 * WIDTH] = t.barricade;
    }
}

/// A separate random stream per accepted wager. Never advance dungeon RNG.
pub fn dice_round(seed: i64, round: i64, gold: i32, choice: i32) -> Option<(i32, i32)> {
    use crate::rng::{scramble_seed, JavaRandom};
    const STAKE: i32 = 5;
    if !(0..i64::MAX).contains(&round)
        || !(0..=1).contains(&choice)
        || !(STAKE..=i32::MAX - STAKE).contains(&gold)
    {
        return None;
    }
    let mut rng = JavaRandom::new(scramble_seed(
        seed ^ round.wrapping_mul(0x6a09e667f3bcc909) ^ 0x44494345,
    ));
    let face = 1 + rng.next_i32_bound(6);
    let won = (face > 3) == (choice == 1);
    Some((face, gold + if won { STAKE } else { -STAKE }))
}

fn append_inn(map: &mut [i32], tiles: TownTiles) {
    // Two bedrooms off one common landing. Their partition reaches the corridor
    // wall; no side passage joins the rooms or connects to the motor court.
    fill(map, (14, 53), (17, 57), tiles.indoors);
    fill(map, (19, 53), (22, 57), tiles.indoors);
    fill(map, (14, 59), (22, 60), tiles.indoors);
    map[INN_GUEST_DOOR] = tiles.door;
    map[INN_WIDOW_DOOR] = tiles.door;
    map[INN_UPPER_STAIR] = tiles.paving;

    for cell in [
        INN_GUEST_BED,
        INN_WIDOW_BED,
        INN_GUEST_STOOL,
        INN_WIDOW_CHEST,
    ] {
        map[cell] = tiles.barricade;
    }
}

/// Preserve every saved index. The new road cuts through the original
/// boundary and (for 63-row towns) unused solid rock west of the inn.
pub fn extend_legacy_town(previous: &[i32], tiles: TownTiles) -> Option<Vec<i32>> {
    if previous.len() == WIDTH * HEIGHT {
        // Only upgrade an untouched east garden. Preserve user-edited maps.
        if previous[GATE] != tiles.exit {
            return None;
        }
        for y in 156..=163 {
            let range = if y == 163 { 18..=20 } else { 17..=23 };
            for x in range {
                let expected = if (x, y) == (18, 160) {
                    tiles.statue
                } else {
                    tiles.grass
                };
                if previous[x + y * WIDTH] != expected {
                    return None;
                }
            }
        }
        let mut map = previous.to_vec();
        dice_house(&mut map, tiles);
        return Some(map);
    }
    let height = match previous.len() {
        n if n == WIDTH * LEGACY_HEIGHT => LEGACY_HEIGHT,
        n if n == WIDTH * SMALL_COURT_HEIGHT => SMALL_COURT_HEIGHT,
        n if n == WIDTH * LARGE_COURT_HEIGHT => LARGE_COURT_HEIGHT,
        n if n == WIDTH * LEGACY_INN_HEIGHT => LEGACY_INN_HEIGHT,
        n if n == WIDTH * PREVIOUS_HEIGHT => PREVIOUS_HEIGHT,
        _ => return None,
    };
    if previous[GATE] != tiles.exit
        || previous[..WIDTH].iter().any(|&tile| tile != tiles.wall)
        || previous[previous.len() - WIDTH..]
            .iter()
            .any(|&tile| tile != tiles.wall)
        || (0..height).any(|y| {
            previous[y * WIDTH] != tiles.wall || previous[(y + 1) * WIDTH - 1] != tiles.wall
        })
    {
        return None;
    }

    let mut expanded = new_town(tiles);
    expanded[..previous.len()].copy_from_slice(previous);
    if height == PREVIOUS_HEIGHT {
        fill(
            &mut expanded,
            (8, height - 1),
            (16, height - 1),
            tiles.paving,
        );
    } else if height >= LARGE_COURT_HEIGHT {
        // Reject a modified rock strip rather than replacing saved content.
        for y in LARGE_COURT_HEIGHT - 1..height {
            if previous[y * WIDTH + 2..=y * WIDTH + 11]
                .iter()
                .any(|&tile| tile != tiles.wall)
            {
                return None;
            }
        }
        fill(
            &mut expanded,
            (2, LARGE_COURT_HEIGHT - 1),
            (11, height - 1),
            tiles.paving,
        );
    } else {
        let (left, right) = if height == LEGACY_HEIGHT {
            (9, 15)
        } else {
            (3, 21)
        };
        fill(
            &mut expanded,
            (left, height - 1),
            (right, height - 1),
            tiles.paving,
        );
    }
    Some(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles() -> TownTiles {
        TownTiles {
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
        }
    }

    #[test]
    fn winter_calendar_includes_both_endpoints() {
        for (month, day) in [(12, 1), (12, 31), (1, 1), (1, 7), (1, 15)] {
            assert!(holiday_date(month, day));
        }
        for (month, day) in [(11, 30), (1, 16), (2, 1), (12, 0), (12, 32)] {
            assert!(!holiday_date(month, day));
        }
    }

    #[test]
    fn holiday_guests_have_distinct_dry_spots_off_the_main_paths() {
        let t = tiles();
        let map = new_town(t);
        for (i, &cell) in NEW_YEAR_GUESTS.iter().enumerate() {
            assert!(!NEW_YEAR_GUESTS[..i].contains(&cell));
            assert!(map[cell] == t.paving || map[cell] == t.ground);
            assert_ne!(cell % WIDTH, 12);
            assert_ne!(cell / WIDTH, 9);
        }
    }

    #[test]
    fn dice_house_upgrade_and_fair_payouts() {
        let t = tiles();
        let map = new_town(t);
        let mut old = map.clone();
        fill(&mut old, (17, 156), (23, 162), t.grass);
        fill(&mut old, (18, 163), (20, 163), t.grass);
        old[18 + 160 * WIDTH] = t.statue;
        assert_eq!(extend_legacy_town(&old, t).unwrap(), map);
        assert!(extend_legacy_town(&map, t).is_none());
        old[20 + 158 * WIDTH] = t.water;
        assert!(extend_legacy_town(&old, t).is_none());
        let mut faces = [0; 6];
        for n in 0..6000 {
            let (face, low) = dice_round(72, n, 5, 0).unwrap();
            let (same, high) = dice_round(72, n, 5, 1).unwrap();
            assert_eq!(face, same);
            assert_eq!(low + high, 10);
            assert_eq!(low == 10, face <= 3);
            faces[face as usize - 1] += 1;
        }
        assert!(faces.iter().all(|&x| (850..1150).contains(&x)));
        for (gold, choice) in [(4, 0), (i32::MAX, 1), (5, 2)] {
            assert!(dice_round(72, 0, gold, choice).is_none());
        }
    }

    #[test]
    fn car_rows_are_specific_to_exact_town_map_sizes() {
        assert_eq!(surface_car_row(WIDTH, LEGACY_HEIGHT), Some(4));
        assert_eq!(surface_car_row(WIDTH, SMALL_COURT_HEIGHT), Some(22));
        assert_eq!(surface_car_row(WIDTH, LARGE_COURT_HEIGHT), Some(22));
        assert_eq!(surface_car_row(WIDTH, LEGACY_INN_HEIGHT), Some(22));
        assert_eq!(surface_car_row(WIDTH, HEIGHT), Some(22));
        assert_eq!(surface_car_row(WIDTH, 50), None);
        assert_eq!(surface_car_row(WIDTH - 1, HEIGHT), None);
    }

    #[test]
    fn free_knight_waits_on_ground_outside_gate_and_doorways() {
        let t = tiles();
        let map = new_town(t);
        for cell in DZEK_CELLS {
            assert_ne!(cell, GATE);
            assert!(cell < WIDTH * LEGACY_HEIGHT);
            assert_eq!(map[cell], t.ground);
        }
    }

    #[test]
    fn mountain_extension_keeps_old_map_and_opens_only_the_new_terrace() {
        let t = tiles();
        let map = new_town(t);
        let mut old = map[..WIDTH * PREVIOUS_HEIGHT].to_vec();
        old[(PREVIOUS_HEIGHT - 1) * WIDTH..].fill(t.wall);
        old[85] = t.barricade;
        let extended = extend_legacy_town(&old, t).unwrap();
        assert_eq!(
            &extended[..(PREVIOUS_HEIGHT - 1) * WIDTH],
            &old[..(PREVIOUS_HEIGHT - 1) * WIDTH]
        );
        assert_eq!(extended[COTTAGE_DOOR], t.door);
        assert_eq!(extended[OVERLOOK_CELL], t.paving);
        for y in 0..HEIGHT {
            assert_eq!(extended[y * WIDTH], t.wall);
            assert_eq!(extended[(y + 1) * WIDTH - 1], t.wall);
        }
        assert!(extended[(HEIGHT - 1) * WIDTH..]
            .iter()
            .all(|&v| v == t.wall));
        let mut reached = vec![false; extended.len()];
        let mut work = vec![GATE];
        reached[GATE] = true;
        while let Some(c) = work.pop() {
            for n in [c - 1, c + 1, c - WIDTH, c + WIDTH] {
                if !reached[n]
                    && [t.ground, t.grass, t.paving, t.indoors, t.door].contains(&extended[n])
                {
                    reached[n] = true;
                    work.push(n);
                }
            }
        }
        assert!(reached[COTTAGE_DOOR] && reached[OVERLOOK_CELL]);
        assert!(reached[COTTAGE_DOOR - 1]);
        old[(PREVIOUS_HEIGHT - 1) * WIDTH + 12] = t.barricade;
        assert!(extend_legacy_town(&old, t).is_none());
    }

    #[test]
    fn new_tavern_has_extra_row_and_clear_entrance() {
        let t = tiles();
        let map = new_town(t);
        assert_eq!(map[19 + 11 * WIDTH], t.door);
        for y in 12..=16 {
            assert_ne!(map[19 + y * WIDTH], t.wall);
            assert_ne!(map[19 + y * WIDTH], t.barricade);
        }
        for x in 16..=22 {
            assert_eq!(map[x + 17 * WIDTH], t.wall);
        }
        for x in 20..=21 {
            assert_eq!(map[x + 16 * WIDTH], t.barricade);
        }
        assert_eq!(map[GATE], t.exit);
        assert_eq!(map[23 + 17 * WIDTH], t.ground);
        assert_eq!(map[15 + 17 * WIDTH], t.ground);
    }

    #[test]
    fn court_has_clear_loop_gate_and_original_parking() {
        let tiles = tiles();
        let map = new_town(tiles);
        assert_eq!(map.len(), WIDTH * HEIGHT);
        assert_eq!(map[GATE], tiles.exit);
        assert_eq!((48 - 19 + 1) * (22 - 2 + 1), 3 * 21 * 10);
        for y in 22..=23 {
            assert_eq!(&map[y * WIDTH + 10..y * WIDTH + 14], &[tiles.paving; 4]);
        }
        // Four-cell clearance around an entire rectangular driving line.
        for y in 26..=47 {
            for x in 4..=20 {
                if !(29..=44).contains(&y) || x <= 7 || x >= 17 {
                    assert_eq!(map[y * WIDTH + x], tiles.paving);
                }
            }
        }
        assert_eq!(map[35 * WIDTH + 12], tiles.statue);
        assert!(map[(HEIGHT - 1) * WIDTH..]
            .iter()
            .all(|&tile| tile == tiles.wall));
    }

    #[test]
    fn inn_has_exactly_two_independently_accessible_rooms_and_a_sealed_landing() {
        let t = tiles();
        let map = new_town(t);
        assert_eq!(map[INN_GROUND_STAIR], t.paving);
        assert_eq!(map[INN_GROUND_ARRIVAL], t.indoors);
        assert_eq!(map[INN_UPPER_STAIR], t.paving);
        assert_eq!(map[INN_UPPER_ARRIVAL], t.indoors);
        assert_eq!(map[INN_LIVING_GHOST_CELL], t.indoors);
        assert_eq!(map[INN_WIDOW_CELL], t.indoors);
        assert_eq!(map[INN_GUEST_REST_CELL], t.indoors);
        for cell in upper_inn_cells() {
            if matches!(cell % WIDTH, 13 | 23)
                || matches!(cell / WIDTH, INN_FIRST_ROW | INN_LAST_ROW)
            {
                assert_eq!(map[cell], t.wall);
            }
        }
        assert_eq!(map[INN_GUEST_DOOR], t.door);
        assert_eq!(map[INN_WIDOW_DOOR], t.door);
        assert_eq!(
            upper_inn_cells()
                .filter(|&cell| map[cell] == t.door)
                .count(),
            2
        );
        for y in 52..=58 {
            assert_eq!(map[18 + y * WIDTH], t.wall);
        }
        for (door, target) in [
            (INN_GUEST_DOOR, INN_GUEST_REST_CELL),
            (INN_WIDOW_DOOR, INN_WIDOW_CELL),
        ] {
            // Main approach: landing → common hall → each doorway → its room.
            let x = target % WIDTH;
            assert_eq!(door % WIDTH, x);
            for y in target / WIDTH..=60 {
                let cell = x + y * WIDTH;
                assert_eq!(map[cell], if cell == door { t.door } else { t.indoors });
            }
        }
        for x in 14..=22 {
            assert_eq!(map[x + 59 * WIDTH], t.indoors);
        }
    }

    #[test]
    fn road_reaches_the_grocery_and_never_enters_the_upper_storey() {
        let t = tiles();
        let map = new_town(t);
        assert_eq!(map[GROCERY_DOOR], t.door);
        assert_eq!(map[GROCER_CELL], t.indoors);
        assert_eq!(map[GROCER_FALLBACK], t.indoors);
        assert_eq!(map[GROCER_CELL + WIDTH], t.barricade);
        for y in 22..=151 {
            assert_eq!(&map[y * WIDTH + 4..=y * WIDTH + 9], &[t.paving; 6]);
        }
        for y in 64..=151 {
            assert_eq!(&map[y * WIDTH + 15..=y * WIDTH + 21], &[t.paving; 7]);
        }
        // Simulate four-way grid movement with the parked car and clerk
        // treated as obstacles and the shop door open.
        let mut reached = vec![false; map.len()];
        let mut work = vec![GATE];
        reached[GATE] = true;
        while let Some(cell) = work.pop() {
            for next in [cell - 1, cell + 1, cell - WIDTH, cell + WIDTH] {
                let parked =
                    (10..14).contains(&(next % WIDTH)) && (22..24).contains(&(next / WIDTH));
                if !reached[next]
                    && !parked
                    && next != GROCER_CELL
                    && [t.ground, t.paving, t.indoors, t.grass, t.door].contains(&map[next])
                {
                    reached[next] = true;
                    work.push(next);
                }
            }
        }
        assert!(reached[INN_GROUND_STAIR]);
        assert!(reached[GROCER_CELL - 1]);
        assert!(reached[12 + 78 * WIDTH]);
        assert!(reached[12 + 151 * WIDTH]);
        assert!(upper_inn_cells().all(|cell| !reached[cell]));
    }

    #[test]
    fn larger_saves_keep_every_edit_except_the_verified_wall_passage() {
        let t = tiles();
        for height in [LARGE_COURT_HEIGHT, LEGACY_INN_HEIGHT] {
            let mut previous = new_town(t)[..WIDTH * height].to_vec();
            fill(&mut previous, (2, 50), (11, height - 1), t.wall);
            previous[85] = t.barricade;
            previous[INN_GROUND_STAIR] = t.indoors;
            if height == LEGACY_INN_HEIGHT {
                previous[INN_GUEST_DOOR] = t.indoors;
            }
            let expanded = extend_legacy_town(&previous, t).expect("known court or inn layout");
            for (cell, &old) in previous.iter().enumerate() {
                if cell / WIDTH >= 50 && (2..=11).contains(&(cell % WIDTH)) {
                    assert_eq!(expanded[cell], t.paving);
                } else {
                    assert_eq!(expanded[cell], old);
                }
            }
            assert_eq!(expanded[INN_UPPER_STAIR], t.paving);
            assert_eq!(expanded[GROCERY_DOOR], t.door);
            assert_eq!(expanded.len(), WIDTH * HEIGHT);
            previous[6 + 50 * WIDTH] = t.barricade;
            assert!(extend_legacy_town(&previous, t).is_none());
        }
    }

    #[test]
    fn old_towns_extend_without_replacing_modified_interior_or_shifting_cells() {
        let tiles = tiles();
        for height in [LEGACY_HEIGHT, SMALL_COURT_HEIGHT] {
            let mut previous = new_town(tiles)[..WIDTH * height].to_vec();
            previous[(height - 1) * WIDTH..].fill(tiles.wall);
            previous[85] = tiles.barricade;
            let expanded = extend_legacy_town(&previous, tiles).expect("known legacy town");
            assert_eq!(
                &expanded[..(height - 1) * WIDTH],
                &previous[..(height - 1) * WIDTH]
            );
            assert_eq!(expanded[(height - 1) * WIDTH + 12], tiles.paving);
            assert_eq!(expanded[(height - 1) * WIDTH + 1], tiles.wall);
            assert_eq!(expanded[45 * WIDTH + 19], tiles.paving);
            previous[(height - 1) * WIDTH + 12] = tiles.barricade;
            assert!(extend_legacy_town(&previous, tiles).is_none());
        }
        assert!(extend_legacy_town(&[0; WIDTH * 25], tiles).is_none());
    }
}
