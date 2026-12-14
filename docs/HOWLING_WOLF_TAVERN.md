# Howling Wolf tavern

## Bottles to go

In 2D or 3D, select a drink at the bar once per bottle. The menu stays open and shows both stack counts. Ale costs 10 gold and lasts 35 seconds. Green Wolf costs 20 gold and lasts 25 seconds. Each kind occupies one backpack slot. A failed collection leaves your gold untouched. The backpack keeps both stacks when you save or change floors.

Use **Drink** in 2D, **PACK / USE** in 3D, or a quick slot to open one bottle. The effect makes the camera and aim sway. Its timer runs only during FPS simulation. While it lasts you can keep buying bottles. Trying to drink again leaves your stack and timer intact.

## Darts in 3D

Stand directly in front of the board on the south wall and face it. Tap **Darts** or press **G**. Tap the marked button or press **Enter** once to lock the horizontal position and again to throw at the moving height. Each round lasts three throws. Gold dots mark the hits. The inner scoring ring triples the sector, the outer ring doubles it and the two bulls award 25 or 50. A miss scores zero. Replay immediately or leave with the exit button or **Esc**. No purchase is required.

The Rust module `rust/crates/dungeon-android/src/tavern.rs` owns prices, effect timing, board coordinates, aim and scoring. Only the temporary round buffer resets on exit. The Java campaign persists items and remaining effect ticks through the existing save format.

## Original layout and artwork

- New towns gain a fifth interior row (5×5 instead of 5×4), without changing map dimensions, the gate, original doorway, residents' preferred cells or motor court.
- Existing towns retain saved geometry; the old crate cell becomes a compact counter. A 19/31-row migrated town keeps its original northern layout.
- Rust static opaque geometry: counter segments, mugs, a tipped mug, traditional 20-sector dartboard, and three framed 40×40 indexed renditions of owner-supplied WolfCody artwork: Dzek (green border within the artwork), Winter Wolf, and Moon Wolf. The dartboard and Dzek panel hang on the actual south wall, while the two other panels hang on the east wall. Two amber lanterns on the west wall now illuminate the room through the town lightmap. No new collisions on existing saves.
- The supplied bartender reference collage is not included; its source and redistribution rights are not established. The indexed owner art is stored in `rust/crates/dungeon-render/src/world_mesh/owner_art.rs`, with no separate image files or external requests.

## Validation

Run `cargo test --manifest-path rust/Cargo.toml -p dungeon-android tavern::`. On device, check the board on both old and expanded layouts. Buy several bottles with a running effect, save and reload, then use one after the timer expires. Fill the pack and verify that a new kind fails without a debit while an existing kind still stacks.
