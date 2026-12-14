// SPDX-License-Identifier: GPL-3.0-or-later
fn main() -> Result<(), dungeon_fps::clock::ClockError> {
    dungeon_fps::counter_lab::demo()
}

#[test]
fn demo_runs() -> Result<(), dungeon_fps::clock::ClockError> {
    main()
}
