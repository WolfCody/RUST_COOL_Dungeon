# Rust migration roadmap

## Current state

The fork is a Gradle-based, multi-platform Shattered Pixel Dungeon derivative. The legacy application is still primarily Java: shared gameplay lives in `core`, framework utilities and rendering support live in `SPD-classes`, and platform launchers live in `android`, `desktop`, and `ios`.

The Rust workspace under `rust/` now contains two platform-independent crates:

- `dungeon-core`: `GameMath.speed` and `GameMath.gate` equivalents; safe slice-based `BArray` boolean operations; `PointI`, `PointF`, and `RectI` geometry; checked row-major tile-grid coordinates and eight-neighbour distance maps.
- `dungeon-pathfinding`: legacy-ordered eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite distance limits, and blocked-start handling.

These modules are the beginning of the migration, not a replacement for the Java game. The Rust crates have host-side tests, but they are not yet the authoritative runtime implementation. No 75% completion claim is made, and legacy Java code must remain until Rust callers are integrated and behavior parity is demonstrated on game fixtures and supported platforms.

## Target and measurement

**Goal: at least 75% of maintained production source lines implemented in Rust.**

Measure source lines rather than counting files or relying on GitHub's language estimate. The reproducible inventory is:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only lines in the maintained production roots: `rust`, `core/src`, `SPD-classes/src`, `android/src`, `desktop/src`, `ios/src`, and `services`. It excludes generated code, build output, vendored dependencies, tests, assets, translations, and documentation. Inline Rust `#[cfg(test)]` modules are excluded from production SLOC. Keep the same roots and exclusions for every report.

~~~text
Rust share = Rust production SLOC / (Rust production SLOC + non-Rust production SLOC) * 100
~~~

**Measured baseline on 2026-12-09:** 705 Rust production SLOC, 166,103 non-Rust production SLOC, 166,808 total eligible SLOC, or **0.42% Rust**. The remaining gap to the 75% target is 74.58 percentage points. This snapshot follows removal of a duplicate pathfinding implementation; the lower count reflects deduplication, not a regression in the retained implementation.

Every progress report should include Rust SLOC, non-Rust SLOC, total eligible SLOC, and the resulting percentage. Platform-specific launchers and unavoidable operating-system integration may remain as thin adapters, but they still count in the non-Rust denominator until the project explicitly defines a narrower in-scope production boundary.

## Migration principles

1. Keep the game playable after every milestone.
2. Port one cohesive subsystem at a time; avoid blind Java-to-Rust text translation.
3. Preserve gameplay rules and deterministic behavior with golden/parity tests.
4. Keep simulation state independent from rendering and platform APIs.
5. Define versioned serialization contracts before migrating save-game ownership.
6. Do not delete legacy code while any caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream notices, and attribution.

## Phased plan

| Phase | Scope | Required exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | Source roots, SLOC report, platform build status, save format and package map recorded |
| 1 | Utility, geometry, grid and pathfinding foundations | Rust workspace checks pass; helper, geometry, grid and pathfinding tests pass |
| 2 | Visibility and line of sight | Field-of-view and visibility results match legacy golden fixtures |
| 3 | Simulation foundations | Coordinate ownership, deterministic RNG, actor IDs, turn queue and events have stable Rust APIs |
| 4 | Gameplay rules | Combat, buffs, status effects, inventory and item behavior pass parity tests |
| 5 | Dungeon generation and persistence | Generated-level fixtures match; old saves round-trip without data loss |
| 6 | Rendering and platform boundary | Rendering consumes immutable Rust-owned snapshots; platform builds remain functional |
| 7 | Legacy retirement and 75% gate | At least 75% Rust production SLOC; required tests, save compatibility, and platform builds pass |

### Next migration slice

The dedicated `dungeon-pathfinding` crate now contains the initial Rust port of the legacy PathFinder distance-map, shortest-path, and first-step APIs. Before replacing Java callers, add golden fixtures captured from the legacy implementation for tie-breaking, blocked destinations, occupied starts, movement limits, and map borders. The next isolated algorithmic slice is line of sight and field of view. After the fixtures pass, introduce a narrow runtime boundary so complete pathfinding operations can be called from the game without a per-cell JNI bridge.

## Build and quality gates

The Rust checks GitHub Actions workflow runs on Rust changes and checks:

- `cargo fmt --all -- --check`;
- `cargo test --workspace --all-targets`;
- `cargo clippy --workspace --all-targets -- -D warnings`;
- the source-line migration inventory.

The Rust workspace checks passed on the current migration baseline: formatting, 28 unit tests (20 in `dungeon-core` and 8 in `dungeon-pathfinding`), Clippy with warnings denied, and the source-line report. Until each legacy platform has a Rust integration, continue checking the existing Gradle targets on changes that affect shared Java code or platform startup. Do not claim a platform is migrated based only on a crate compiling on the host.

## Pseudo-3D direction

Pseudo-3D is a separate, optional rendering project. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat, and saves remain grid-based. A future renderer may project the grid into an oblique/2.5D view with tile elevation, depth sorting, wall occlusion, shadows, and lightweight lighting. It must not modify logical tile occupancy or input targeting.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md) for the visual model, render pipeline, prototype milestones, and performance safeguards. The concept is documentation only until a tested renderer prototype is implemented.
