# Rust migration roadmap

## Current state

The fork is a Gradle-based, multi-platform Shattered Pixel Dungeon derivative. The existing application is still primarily Java: shared gameplay lives in core, framework utilities and rendering support live in SPD-classes, and platform launchers live in android, desktop, and ios.

The Rust workspace under rust/ currently contains two platform-independent crates:

- **dungeon-core:** GameMath speed/gate helpers, safe BArray-style boolean operations, integer/floating-point geometry, checked grid coordinates, neighbour enumeration, distance maps, and a general shortest-path API.
- **dungeon-pathfinding:** a legacy-oriented eight-neighbour PathFinder port with stable traversal order, distance maps, shortest routes, first-step lookup, finite distance limits, and blocked-start handling.

There is currently some overlap between the general pathfinding API in dungeon-core and the dedicated dungeon-pathfinding crate. Consolidate those responsibilities after golden tests define the exact legacy behaviour; do not maintain two competing runtime authorities.

**Runtime integration is not complete.** The Rust crates are host-buildable and tested, but Gradle, Android, desktop, and iOS still launch and run the legacy Java game. No Java gameplay implementation has been removed. A crate compiling in CI does not mean the corresponding game subsystem is already running through Rust.

## Verified production-SLOC baseline

The GitHub Actions migration inventory completed successfully for commit ed5a9c93ab85f208187fcfd83fa6e8d46fcba949 on 2026-12-09:

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 831 |
| Non-Rust production SLOC | 166,103 |
| Total eligible production SLOC | 166,934 |
| Rust share | **0.50%** |
| Target | **75.00%** |
| Remaining gap | 74.50 percentage points |

The recursive source-tree inventory at this snapshot contained 1,324 Java files and 7 Rust files. File counts are descriptive only; they are not a migration percentage.

The scanner counts non-empty, non-comment-only production source lines in the maintained roots: rust, core/src, SPD-classes/src, android/src, desktop/src, ios/src, and services. It excludes generated code, build output, vendored dependencies, tests, assets, translations, and documentation. Inline Rust #[cfg(test)] modules are excluded from Rust production SLOC.

Reproduce the report from the repository root:

~~~
python3 tools/rust_migration_metrics.py
~~~

Formula:

~~~
Rust share = Rust production SLOC / (Rust production SLOC + non-Rust production SLOC) * 100
~~~

Always report both numerator and denominator. This ratio measures maintained source volume only; runtime ownership, behaviour parity, save compatibility, and supported-platform builds remain separate migration gates.

## Migration principles

1. Keep the game playable after every milestone.
2. Port one cohesive subsystem at a time; avoid blind Java-to-Rust text translation.
3. Preserve gameplay rules and deterministic behaviour with golden/parity tests.
4. Keep simulation state independent from rendering and platform APIs.
5. Define versioned serialization contracts before migrating save-game ownership.
6. Do not delete legacy code while any caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream notices, and attribution.

## Phased plan

| Phase | Scope | Required exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | Source roots, SLOC report, platform build status, save format and package map recorded |
| 1 | Utility and grid primitives | Rust workspace checks pass; deterministic helper and grid tests pass |
| 2 | Pathfinding and visibility | One canonical pathfinding API matches legacy distance maps, routes, tie-breaking, limits, and edge cases; line of sight and field of view match fixtures |
| 3 | Simulation foundations | Coordinate ownership, deterministic RNG, actor IDs, turn queue, and events have stable Rust APIs |
| 4 | Gameplay rules | Combat, buffs, status effects, inventory, and item behaviour pass parity tests |
| 5 | Dungeon generation and persistence | Generated-level fixtures match; old saves round-trip without data loss |
| 6 | Rendering and platform boundary | Rendering consumes immutable Rust-owned snapshots; platform builds remain functional |
| 7 | Legacy retirement and 75% gate | At least 75% Rust production SLOC; required tests, save compatibility, and platform builds pass |

## Next migration slice

1. Consolidate the overlapping grid/pathfinding helpers behind one canonical API.
2. Capture golden fixtures from the original Java PathFinder for route tie-breaking, blocked targets, occupied starts, finite movement limits, and border handling.
3. Port line-of-sight and field-of-view algorithms, then compare outputs against the Java implementation.
4. Move to deterministic random generation and the turn scheduler before tackling combat, status effects, items, and level generation.
5. Introduce a narrow runtime boundary so the game calls complete Rust subsystem operations rather than crossing JNI for each tiny helper.

Do not remove the Java implementation until the new Rust API is called by the real game, parity fixtures pass, and platform smoke tests confirm the behaviour.

## Build and quality gates

The Rust GitHub Actions workflow runs on Rust changes and checks:

- cargo fmt --manifest-path rust/Cargo.toml --all -- --check;
- cargo test --manifest-path rust/Cargo.toml --workspace --all-targets;
- cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings;
- python3 tools/rust_migration_metrics.py.

Until each legacy platform has a Rust integration, continue checking the existing Gradle targets on changes that affect shared Java code or platform startup. Do not claim a platform is migrated based only on a crate compiling on the host.

## Pseudo-3D direction

Pseudo-3D is a separate, optional rendering project. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat, and saves remain grid-based. A future renderer may project the grid into an oblique/2.5D view with tile elevation, depth sorting, wall occlusion, shadows, and lightweight lighting. It must not modify logical tile occupancy or input targeting.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md) for the projection contract, rendering pipeline, prototype milestones, and acceptance tests. The concept is documentation only until a tested renderer prototype is implemented.
