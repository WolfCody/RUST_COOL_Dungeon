# Rust migration roadmap

## Current repository baseline

The initial Rust foundation was added in commit 89dc46e (2026-12-09). A recursive Git tree inspection at that revision found:

- 1,324 Java source files;
- 3 Rust source files (lib.rs, math.rs, and bool_array.rs);
- one Cargo workspace containing one crate, dungeon-core.

The Rust crate is currently platform-independent and is not yet called by the Java/Gradle application. The legacy Java implementation remains authoritative at runtime; no Java implementation has been deleted. The initial Rust modules provide tested equivalents of selected GameMath and BArray helpers.

The next migration slice adds row-major grid primitives and breadth-first pathfinding in Rust. These are testable foundations, not yet a replacement for the legacy PathFinder used by the game.

**The 75% target has not been reached.** A file-count ratio is not a valid measure of migration progress, and production SLOC has not yet been measured. Do not report a Rust percentage until the same reproducible counter has measured all in-scope production files on the same commit, excluding tests, generated code, vendored code, assets, documentation, and build scripts.

## Target

**Migration goal: at least 75% of in-scope production logic implemented in Rust.**

Use this formula:

Rust share = Rust production SLOC / (Rust production SLOC + remaining non-Rust production SLOC) * 100

Report both numerator and denominator. Keep platform launchers and unavoidable operating-system integration as thin adapters. Move the gameplay model, turn scheduler, dungeon generation, pathfinding, combat rules, inventory, status effects, and deterministic simulation into Rust.

## Migration rules

1. Keep the existing game playable at every milestone.
2. Port one cohesive subsystem at a time; do not perform a blind Java-to-Rust text translation.
3. Define stable data types and serialization contracts before moving save-game logic.
4. Add parity tests comparing legacy and Rust behavior for deterministic inputs.
5. Keep rendering and platform adapters separate from gameplay rules.
6. Do not remove a Java implementation until every caller has moved and platform builds pass.
7. Keep the Rust core safe by default; any future unsafe code requires a documented, measured reason and isolated review.
8. Preserve GPL-3.0-or-later licensing and required upstream notices and attribution.

## Suggested phases

| Phase | Scope | Exit criteria |
|---|---|---|
| 0 | Inventory and build reproducibility | Source inventory recorded; legacy build can be reproduced |
| 1 | Pure utility primitives | Rust workspace builds; unit and parity tests pass |
| 2 | Grid, geometry, pathfinding, deterministic RNG | Golden tests match legacy behavior; Rust API is consumed by a real caller |
| 3 | Turn scheduler, actors, buffs, combat | Simulation parity tests pass |
| 4 | Dungeon generation, items, levels, persistence | Save/load compatibility and generation tests pass |
| 5 | Rendering-facing models and event boundary | Platform clients consume Rust-owned state |
| 6 | Remove migrated Java logic | No stale callers; Android/desktop/iOS builds verified |
| 7 | 75% target audit | Reproducible SLOC report shows at least 75% Rust |

## Current Rust surface

- math: elapsed-time acceleration and inclusive value gating, based on GameMath.
- bool_array: safe slice-based boolean operations and integer predicates, based on BArray.
- grid: validated row-major dimensions, coordinate/index conversion, and stable 4/8-way neighbor enumeration.
- pathfinding: multi-source breadth-first distance maps and deterministic shortest paths.

The grid/pathfinding module is a pure Rust implementation with unit tests. It does not yet replace the Java pathfinder in the running game. The Java code must remain until an integration boundary exists and parity has been verified.

## Integration plan

1. Establish pure Rust APIs and test them without platform dependencies.
2. Add golden fixtures for representative legacy game maps and movement rules.
3. Introduce a narrow, versioned application boundary between platform code and Rust-owned gameplay state.
4. Move one complete gameplay subsystem at a time behind that boundary.
5. Switch callers to Rust and compare behavior on Android and desktop before deleting the matching Java implementation.
6. Repeat until the measured production-SLOC target is reached.

The first runtime integration must be deliberately small. Avoid a JNI call for every tiny utility operation; expose cohesive subsystem operations and keep Android, desktop, and iOS adapters thin.

## Quality gates

For each migration pull request:

- Run cargo fmt --all -- --check.
- Run cargo clippy --workspace --all-targets -- -D warnings.
- Run all Rust unit, integration, and property tests.
- Build affected Gradle targets while their platform layers remain supported.
- Test existing save/load fixtures and verify no data loss.
- Record changed modules, remaining Java responsibilities, the measured Rust SLOC share, and known limitations.
- Do not merge with failing required checks or unreviewed save-format changes.
