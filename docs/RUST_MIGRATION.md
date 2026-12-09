# Rust migration roadmap

## Verified status — 2026-12-09

The fork remains a Gradle-based, multi-platform Shattered Pixel Dungeon derivative. The application runtime is still primarily Java. Android, desktop, and iOS continue to launch the legacy Java game; the Rust crates are not yet wired into those platform runtimes, and no Java gameplay implementation has been removed.

Current source-file inventory:

- **1,324 Java source files**
- **7 Rust source files**
- Rust workspace: `rust/Cargo.toml`
- Crates: `dungeon-core` and `dungeon-pathfinding`

File counts are inventory information only and must not be used as a migration percentage.

## Measured production-SLOC baseline

The current master commit `6d0a651acad365b8140d3697fb15b35d67650b34` passed the complete Rust workflow. Its reproducible source-line report is:

| Measure | Production SLOC |
|---|---:|
| Rust | 1,028 |
| Non-Rust (currently Java) | 166,103 |
| Total eligible source | 167,131 |
| Rust share | **0.62%** |
| Target | **75.00%** |
| Remaining gap | **74.38 percentage points** |

Formula:

```text
Rust share = Rust production SLOC / (Rust production SLOC + non-Rust production SLOC) * 100
```

Reproduce the report from the repository root:

```sh
python3 tools/rust_migration_metrics.py
```

The scanner counts non-empty, non-comment-only source lines in maintained production roots: `rust`, `core/src`, `SPD-classes/src`, `android/src`, `desktop/src`, `ios/src`, and `services`. It excludes tests (including inline Rust `#[cfg(test)]` modules), generated code, build output, vendored dependencies, assets, translations, and documentation. Keep the same roots and exclusions in every report.

The 75% goal is **not yet achieved**. This SLOC number measures maintained production source, not how much of the game currently executes through Rust. Until the runtime boundary is integrated, the existing Java implementations remain authoritative.

## Current Rust modules

### `dungeon-core`

- Safe slice-based equivalents of legacy boolean-array helpers.
- Deterministic math helpers.
- Integer and floating-point geometry primitives: `PointI`, `PointF`, and `RectI`.
- Checked row-major grid model, four-way/eight-way connectivity, stable neighbour ordering, and grid distance support.
- Recursive eight-octant shadowcasting field-of-view:
  - blocking cells remain visible and hide cells behind them;
  - view distance is clamped to the legacy maximum of 20;
  - out-of-bounds map space is treated as opaque for safe deterministic edge handling.

### `dungeon-pathfinding`

- Eight-neighbour distance maps with optional distance limits.
- Shortest-path reconstruction and first-step lookup.
- Legacy-order neighbour traversal and diagonal movement behavior.
- Support for an actor whose current/start tile is marked non-passable.
- Initial port of legacy `PathFinder.getStepBack`:
  - selects a retreat step toward a requested escape-distance ring;
  - preserves the `canApproachFromPos` restriction;
  - when that restriction is disabled, intentionally marks cells closer to the threat as impassable in the caller-provided map;
  - validates the map and coordinates before applying this mutation.

The Rust pathfinder uses checked dimensions, coordinates, buffer lengths, and distance arithmetic. The port has unit coverage, but exact parity against captured Java golden fixtures is still required before replacing Java callers.

## CI and tests

The latest master run [Rust checks #48365811896](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48365811896) completed successfully. All steps passed:

- `cargo fmt` formatting check;
- Rust workspace tests;
- Clippy with warnings denied;
- production-SLOC report.

The workspace has **39 passing unit tests**: 27 in `dungeon-core` and 12 in `dungeon-pathfinding`.

A green host-side Rust workflow does not prove Android, desktop, or iOS integration. Existing Gradle builds, device launches, gameplay smoke tests, and save compatibility remain separate release gates.

## Migration principles

1. Keep the existing game playable after each migration milestone.
2. Port cohesive subsystems instead of mechanically translating arbitrary files.
3. Preserve observable behavior with deterministic fixtures and parity tests against the legacy implementation.
4. Keep simulation state independent from rendering and platform APIs.
5. Define versioned serialization contracts before migrating save ownership.
6. Do not delete Java code while any caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream copyright notices, and attribution.

## Remaining migration plan

| Phase | Scope | Required exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | Source roots, SLOC report, platform build status, save format and package map recorded |
| 1 | Rust foundation, utilities, geometry, grid and initial navigation | Workspace checks and deterministic unit tests pass |
| 2 | Pathfinding and visibility parity | `PathFinder` and `ShadowCaster` golden fixtures match, including edge cases and tie-breaking |
| 3 | Simulation foundations | Deterministic RNG, actor IDs, turn queue, events and state ownership have stable Rust APIs |
| 4 | Gameplay rules | Combat, buffs, status effects, inventory and item behavior pass parity tests |
| 5 | Dungeon generation and persistence | Generated-level fixtures match; existing saves round-trip without data loss |
| 6 | Rendering and platform boundary | Renderer consumes immutable Rust-owned snapshots; Android, desktop and iOS builds remain functional |
| 7 | Runtime cutover and legacy retirement | App uses Rust-owned gameplay; Java is removed only after callers, tests and platform checks pass |
| 8 | 75% gate | At least 75% Rust production SLOC and all required tests, save checks and platform builds pass |

### Next engineering steps

1. Capture reference outputs from the current Java `PathFinder` and `ShadowCaster` for deterministic maps. Cover route tie-breaking, blocked goals, occupied starts, `getStepBack` mutation behavior, FOV octants, walls, range limits, and map borders.
2. Compare Rust output byte-for-byte/cell-for-cell with those fixtures and correct any behavior differences before switching callers.
3. Port deterministic random generation and turn scheduling as isolated Rust subsystems.
4. Introduce a narrow runtime boundary for complete operations, avoiding per-cell/per-method JNI calls.
5. Migrate actors, combat, status effects, inventory, dungeon generation, and persistence with save compatibility fixtures.
6. Retire Java implementations only after all callers use Rust and Android, desktop, and iOS smoke tests pass.

## Pseudo-3D direction

Pseudo-3D is a separate, optional rendering project. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat, and saves remain grid-based. A future renderer may project the grid into an oblique/2.5D view with tile elevation, depth sorting, wall occlusion, shadows, and lightweight lighting. It must not modify logical tile occupancy or input targeting.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md). This is a design proposal only; no pseudo-3D renderer has been implemented.

## Licensing and attribution

This repository is derived from Shattered Pixel Dungeon. Preserve its license, copyright notices, attribution, and source-distribution obligations. Review `LICENSE.txt` before distributing binaries or modified source.
