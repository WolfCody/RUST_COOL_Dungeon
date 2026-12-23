// SPDX-License-Identifier: GPL-3.0-or-later
//! The campaign and isolated LAB share a walkable arena and spawn location.
//! Stairs are ordinary walkable cells. The encounter seal controls their use.
pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 30;
pub const SPAWN: (usize, usize) = (15, 10);
pub const EXIT: (usize, usize) = (15, 27);
pub const CELLS: usize = WIDTH * HEIGHT;
pub const BELL_APPROACH_END: f32 = 0.44;
pub const BELL_PLANT_CONTACT: f32 = 0.64;
pub const BELL_DRAW_SOUND: f32 = 0.72;
pub const BELL_RECLAIM_CONTACT: f32 = 0.69;
pub const DUEL_WEAPON_ALTAR: [f32; 2] = [WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5];
pub const ENTRY_CELL: usize = SPAWN.0 + WIDTH * SPAWN.1;
pub const EXIT_CELL: usize = EXIT.0 + WIDTH * EXIT.1;

/// Shared contact geometry for the phase-II amulet spell. Render the same
/// annulus that the authoritative encounter tests (meters from Dzek).
pub const CROWN_INNER_RADIUS: f32 = 2.1;
pub const CROWN_OUTER_RADIUS: f32 = 5.6;
pub const CROWN_CONTACT: f32 = 0.55;
pub const CRESCENT_CONTACT: f32 = 0.62;
/// Phase III's dual crescent sweeps a distinct wider frontal sector.
/// The warning floor and the actual contact use precisely this geometry.
pub const DUAL_CRESCENT_REACH: f32 = 3.45;
pub const DUAL_CRESCENT_HALF_ANGLE: f32 = 1.55;
/// Radial blade-and-magic reprisal, shared by combat and its red ground tell.
pub const CLAW_REACH: f32 = 13.;
pub const CLAW_LANES: [f32; 3] = [-1.8, 0., 1.8];
pub const CLAW_HALF_WIDTH: f32 = 0.46;
pub const CLAW_CONTACT: f32 = 0.40;
/// Eclipse Fang projects the edge of the sword into a widening lane.
pub const FANG_REACH: f32 = 11.5;
pub const FANG_CONTACT: f32 = 0.48;
pub fn fang_half_width(along: f32) -> f32 {
    0.38 + along * 0.16
}

pub const FALL_RADIUS: f32 = 3.65;
pub const FALL_CONTACT: f32 = 0.50;
pub const SPIN_RADIUS: f32 = 3.15;
pub const SPIN_CONTACT: f32 = 0.50;

/// The watch cross consists of two finite strips. The reaping cut covers
/// a sector in front of the knight. Shared by hit tests and ground markings.
pub const CROSS_REACH: f32 = 10.;
pub const CROSS_BAR: f32 = 4.1;
pub const CROSS_SPAN: f32 = 4.65;
pub const CROSS_HALF: f32 = 0.68;
pub const CROSS_CONTACT: f32 = 0.40;
pub const REAP_REACH: f32 = 3.95;
pub const REAP_HALF_ANGLE: f32 = 1.93;
pub const REAP_CONTACT: f32 = 0.56;

pub fn solid(cell: usize) -> bool {
    let (x, y) = (cell % WIDTH, cell / WIDTH);
    x == 0 || x == WIDTH - 1 || y == 0 || y >= HEIGHT - 1
}

/// Campaign terrain IDs from Terrain.java.
pub fn terrain() -> [i32; CELLS] {
    std::array::from_fn(|i| match i {
        ENTRY_CELL => 7,
        EXIT_CELL => 8,
        _ if solid(i) => 4,
        _ => 1,
    })
}

/// Both weapons use the same palm space. Add the extended arm and the
/// player's collision radius only for the horizontal gameplay envelope.
pub const DUEL_SCALE: f32 = 0.85;
pub const DUEL_TIP: f32 = 1.60449;
pub const DUEL_REACH: f32 = DUEL_TIP * DUEL_SCALE + 0.76 + 0.30;

pub fn leads_with_katana(phase: i32, action: i32) -> bool {
    phase == 2 || (phase >= 3 && !matches!(action, 10 | 11 | 18 | 19 | 45 | 46 | 55 | 56))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stairs_link_the_same_open_court_used_by_lab() {
        let map = terrain();
        assert_eq!(map[ENTRY_CELL], 7);
        assert_eq!(map[EXIT_CELL], 8);
        assert_eq!(
            map.iter().filter(|&&tile| tile == 7 || tile == 8).count(),
            2
        );
        assert_eq!(
            map.iter().filter(|&&tile| tile == 4).count(),
            2 * (WIDTH + HEIGHT - 2)
        );
        for (cell, &tile) in map.iter().enumerate() {
            assert_eq!(tile == 4, solid(cell));
        }
        assert!((ENTRY_CELL..=EXIT_CELL).step_by(WIDTH).all(|i| !solid(i)));
    }
}
