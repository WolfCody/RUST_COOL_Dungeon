# Rust migration roadmap

## Current baseline

The fork starts from the Shattered Pixel Dungeon 4.0.3 codebase. The current tree contains approximately 1,324 Java source files and no Rust source files. The application is a multi-platform Gradle project with shared gameplay code in core, rendering/input utilities in SPD-classes, and Android, desktop, and iOS launchers.

The first Rust slice is an independent, platform-neutral crate under rust/crates/dungeon-core. It ports small deterministic utility behavior from the legacy GameMath and BArray helpers and adds unit tests. The legacy Java classes remain in place until a Rust consumer is integrated and parity is demonstrated; this avoids breaking existing platform builds.

## Target

**Migration goal: at least 75% of in-scope production logic implemented in Rust.**

The percentage must be measured honestly, not inferred from the number of Rust files. The metric will use production source lines of code (SLOC), excluding generated code, vendored dependencies, assets, documentation, build scripts, and tests. The report must show both:
- Rust production SLOC;
- remaining non-Rust production SLOC;
- Rust share = Rust SLOC / (Rust SLOC + non-Rust production SLOC).

Platform-specific launchers and unavoidable OS integration can remain thin platform adapters. The gameplay model, turn scheduler, dungeon generation, pathfinding, combat rules, inventory, status effects, and deterministic simulation should move into Rust.

## Migration rules

1. Keep the existing game playable at every milestone.
2. Port one cohesive subsystem at a time; do not perform a blind Java-to-Rust text translation.
3. Define stable data types and serialization contracts before moving save-game logic.
4. Add parity tests that compare old and new behavior for deterministic inputs.
5. Keep rendering and platform adapters separate from gameplay rules.
6. Do not remove a Java implementation until all callers have moved and platform builds pass.
7. Keep the Rust core safe by default; any future unsafe code requires a documented, measured reason and isolated review.
8. Preserve GPL-3.0-or-later licensing and retain required upstream notices and attribution.

## Suggested phases

| Phase | Scope | Exit criteria |
|---|---|---|
| 0 | Inventory, baseline, build reproducibility | Source inventory and baseline builds recorded |
| 1 | Pure utility primitives | Rust workspace builds; unit and parity tests pass |
| 2 | Grid, geometry, pathfinding, deterministic RNG | Golden tests match legacy behavior |
| 3 | Turn scheduler, actors, buffs, combat | Simulation parity tests pass |
| 4 | Dungeon generation, items, levels, persistence | Save/load compatibility and generation tests pass |
| 5 | Rendering-facing models and event boundary | Platform clients consume Rust-owned state |
| 6 | Remove migrated Java logic | No stale callers; Android/desktop/iOS builds verified |
| 7 | 75% target audit | Reproducible SLOC report shows >=75% Rust |

## First migration slice

- GameMath.speed and GameMath.gate are represented in dungeon_core::math.
- BArray boolean and integer-mask helpers are represented in dungeon_core::bool_array.
- The Rust versions use explicit elapsed time and caller-owned output slices.
- Length and range errors are explicit instead of relying on Java array bounds failures.

This is a foundation, not a claim that the project is already 75% Rust. The initial Rust share remains small until major gameplay subsystems are migrated and integrated.
