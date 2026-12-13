# Howling Wolf tavern — first art pass

- New towns gain a fifth interior row (5×5 instead of 5×4), without changing map dimensions, the gate, original doorway, residents' preferred cells or motor court.
- Existing towns retain saved geometry; the old crate cell becomes a compact counter. A 19/31-row migrated town keeps its original northern layout.
- Rust static opaque geometry: counter segments, mugs, a tipped mug, traditional 20-sector dartboard, and three framed 40×40 indexed renditions of owner-supplied WolfCody artwork: Dzek (green border within the artwork), Winter Wolf, and Moon Wolf. The dartboard and Dzek panel hang on the actual south wall, while the two other panels hang on the east wall. Two amber-colored decorative lanterns hang on the west wall; they do not emit dynamic light. No new collisions on existing saves.
- The runaway mug joke is localized in the existing 2D purchase feedback and FPS menu. Existing prices and effects remain unchanged.
- The supplied bartender reference collage is not included; its source and redistribution rights are not established. The indexed owner art is stored in `rust/crates/dungeon-render/src/world_mesh/owner_art.rs`, with no separate image files or external requests.

## Not implemented yet
A timed sliding/falling mug animation, playable darts/scoring, additional cultural references, and the exact collage texture if redistribution rights can be established. No claim of real device testing.

## Validation
Run Rust format, tests, Clippy and Android build. Check old/new saves, doorway clearance, all six resident cells, bartender interaction, 2D/FPS switching, counter joins and wall art visibility; confirm no changes to car routes, drink transaction, or dungeon furniture.
