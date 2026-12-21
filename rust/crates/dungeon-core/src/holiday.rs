// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign events. Dates use the player's local Gregorian calendar.
//! Discriminants follow Holiday.java and are part of the JNI contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Holiday {
    None,
    Lunar,
    AprilFools,
    Easter,
    Pride,
    ShatteredBirthday,
    Halloween,
    DungeonBirthday,
    Winter,
    NewYear,
}

// First day of the lunar year as a January-based ordinal, 2020 through 2100.
const LUNAR: [i32; 81] = [
    25, 43, 32, 22, 41, 29, 48, 37, 26, 44, 34, 23, 42, 31, 50, 39, 28, 46, 35, 24, 43, 32, 22, 41,
    30, 48, 37, 26, 45, 33, 23, 42, 32, 50, 39, 28, 46, 35, 24, 43, 33, 21, 40, 29, 48, 36, 26, 45,
    34, 23, 42, 31, 50, 38, 27, 46, 36, 24, 43, 33, 22, 40, 29, 48, 37, 26, 45, 34, 24, 41, 30, 49,
    38, 27, 46, 36, 25, 43, 32, 21, 40,
];

fn easter(year: i32) -> i32 {
    // Anonymous Gregorian computus. Return the ordinal in a non-leap year.
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - b / 4 - g + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    h + l - 7 * m + 81
}

pub fn for_date(year: i32, ordinal: i32, leap: bool) -> Holiday {
    use Holiday::*;
    if year < 1 || !(1..=365 + i32::from(leap)).contains(&ordinal) {
        return None;
    }
    // Both moving events start four days early and last seven days.
    let lunar = LUNAR.get((year - 2020) as usize).copied().unwrap_or(36);
    if (lunar - 4..=lunar + 2).contains(&ordinal) {
        return Lunar;
    }
    if ordinal <= 2 {
        return NewYear;
    }
    // All remaining events occur after February.
    match ordinal - i32::from(leap) {
        91 => AprilFools,
        day @ 76..=117 if (-4..=2).contains(&(day - easter(year))) => Easter,
        175..=181 => Pride,
        213..=219 => ShatteredBirthday,
        297..=304 => Halloween,
        335..=341 => DungeonBirthday,
        349..=360 => Winter,
        361..=365 => NewYear,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_events_and_overrides() {
        assert_eq!(for_date(2026, 48, false), Holiday::Lunar);
        assert_eq!(for_date(2024, 91, true), Holiday::Easter);
        assert_eq!(for_date(2024, 92, true), Holiday::AprilFools);
        assert_eq!(for_date(2024, 93, true), Holiday::Easter);
        assert_eq!(for_date(2024, 94, true), Holiday::None);
        assert_eq!(for_date(2024, 366, true), Holiday::NewYear);
        assert_eq!(for_date(2025, 366, false), Holiday::None);
    }
}
