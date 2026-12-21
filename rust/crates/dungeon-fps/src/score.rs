// SPDX-License-Identifier: GPL-3.0-or-later
//! Stream choice and baseline mix follow the committed campaign snapshot.
use crate::red_moon_boss::RedMoonBoss;

// Cue indices match the Android streaming table. Town keeps its own spatial jukebox.
const MOON_THRESHOLD: i32 = 32;
fn floor_score(depth: i32, branch: i32) -> i32 {
    const MAIN: [i32; 28] = [
        0,
        1,
        13,
        14,
        15,
        16,
        4,
        17,
        18,
        19,
        20,
        5,
        21,
        22,
        23,
        24,
        6,
        25,
        26,
        27,
        28,
        7,
        29,
        30,
        31,
        8,
        MOON_THRESHOLD,
        9,
    ];
    match depth {
        11..=15 if branch != 0 => [33, 34, 10, 35, 36][(depth - 11) as usize],
        _ => MAIN[depth.clamp(0, 27) as usize],
    }
}

pub fn cue(
    alive: bool,
    boss: Option<&RedMoonBoss>,
    court: bool,
    depth: i32,
    branch: i32,
    size: (usize, usize),
) -> i32 {
    if !alive {
        return 0;
    }
    match boss {
        Some(boss) if boss.action == 1 || boss.hp == 0 => MOON_THRESHOLD,
        Some(boss) if boss.phase() >= 2 => 3,
        Some(_) => 2,
        None if court => MOON_THRESHOLD,
        None if depth == 0 && size == (20, 18) => 11,
        None if depth > 0 => floor_score(depth, branch),
        _ => 0,
    }
}

pub fn gain(cue: i32) -> f32 {
    match cue {
        1 | 4 | 7 | 10 => 0.43,
        2 | 6 | 8 => 0.40,
        3 => 0.49,
        5 | 9 => 0.45,
        12 => 0.27,
        11..=36 => 0.38,
        _ => 0.,
    }
}

#[test]
fn stream_mix_and_silence() {
    assert_eq!(cue(false, None, true, 26, 0, (20, 18)), 0);
    assert_eq!(cue(true, None, true, 26, 0, (20, 18)), 32);
    assert_eq!(cue(true, None, false, 0, 0, (20, 18)), 11);
    assert_eq!(cue(true, None, false, 0, 0, (64, 64)), 0);
    assert_eq!(gain(0), 0.);
    assert_eq!(gain(37), 0.);
    assert_eq!(gain(3), 0.49);
    assert_eq!(gain(12), 0.27);
    for id in 1..=36 {
        assert!((0.27..=0.49).contains(&gain(id)));
    }
}

#[test]
fn floor_playlist() {
    let mut seen = std::collections::BTreeSet::new();
    assert_eq!(floor_score(0, 0), 0);
    for cue in (1..=27)
        .map(|d| floor_score(d, 0))
        .chain((11..=15).map(|d| floor_score(d, 1)))
    {
        assert!(
            (1..=36).contains(&cue) && seen.insert(cue),
            "duplicate or missing cue {cue}"
        );
    }
    assert_eq!(floor_score(13, 1), 10);
    assert_eq!(floor_score(25, 0), 8);
}
