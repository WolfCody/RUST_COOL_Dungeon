# Rust migration roadmap

## Verified status — 2026-12-09

The fork remains a Gradle-based, multi-platform Shattered Pixel Dungeon derivative. Its application runtime is still primarily Java. Android, desktop, and iOS have **not** been switched to Rust, and no legacy Java gameplay implementation has been removed.

The current source inventory contains:

- **1,324 Java source files**
- **6 Rust source files**
- Rust workspace: `rust/Cargo.toml`
- Rust crates: `dungeon-core` and `dungeon-pathfinding`

File counts are inventory information only; they do not measure the percentage of production logic migrated.

### Reproducible production-SLOC baseline

Run the repository's scanner with:

```sh
python3 tools/rust_migration_metrics.py
```

The latest verified master workflow on commit `82e2371a8d95a3a0275e73c4468840aa95297825` completed successfully and reported:

| Metric | Production SLOC |
|---|---:|
| Rust | 705 |
| Non-Rust (currently Java) | 166,103 |
| Total eligible source | 166,808 |
| Rust share | **0.42%** |
| Target | **75.00%** |
| Remaining gap | **74.58 percentage points** |

Formula:

```
Rust share = Rust production SLOC / (Rust production SLOC + non-Rust production SLOC) * 100
```

The scanner counts non-empty, non-comment-only lines in maintained production roots: `rust`, `core/src`, `SPD-classes/src`, `android/src`, `desktop/src`, `ios/src`, and `services`. It excludes inline Rust unit tests, other tests, generated code, build output, vendored dependencies, assets, translations, and documentation. Use the same roots and exclusions for every report.

The 75% target is **not yet achieved**. The reported Rust libraries are not yet the authoritative logic used by the running game, so this number must not be described as runtime migration completion.

## What is implemented in Rust

### `dungeon-core`

- Safe slice-based equivalents of legacy boolean-array helpers.
- Deterministic math helpers.
- Integer and floating-point geometry primitives: `PointI`, `PointF`, and `RectI`.
- A checked row-major tile grid with four-way/eight-way connectivity, stable neighbour order, and distance-map support.

### `dungeon-pathfinding`

- Eight-neighbour distance maps.
- Shortest-path reconstruction and first-step lookup.
- Finite movement-distance limits.
- Explicit dimensions, coordinate, and passability validation.
- Legacy-compatible neighbour ordering, diagonal movement rules, and support for an actor starting on a blocked/occupied tile.

The duplicate pathfinding implementation previously present inside `dungeon-core` has been removed. Keep one authoritative pathfinding implementation rather than allowing two crates to drift. Full legacy API parity is still pending: `PathFinder.getStepBack` and its passability-mutation behavior have not yet been ported.

The Rust crates are standalone libraries; the Java application does not yet call them.

## CI status

The latest master workflow passed all Rust checks:

- `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`
- `cargo test --manifest-path rust/Cargo.toml --workspace --all-targets`
- `cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings`
- `python3 tools/rust_migration_metrics.py`

There are currently **28 Rust unit tests**: 20 in `dungeon-core` and 8 in `dungeon-pathfinding`.

A green Rust workspace workflow does not prove that Android, desktop, or iOS is integrated, or that the legacy Gradle application builds and runs. Platform build and runtime smoke tests remain separate gates.

## Migration principles

1. Keep the game playable after every milestone.
2. Port cohesive subsystems, not arbitrary files or mechanically translated lines.
3. Preserve observable behavior with golden fixtures and parity tests against the legacy implementation.
4. Keep simulation state independent from rendering and platform APIs.
5. Define versioned serialization contracts before migrating save-game ownership.
6. Do not delete Java code while any caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream notices, and attribution.

## Phased plan

| Phase | Scope | Required exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | Source roots, SLOC report, platform build status, save format and package map recorded |
| 1 | Rust foundation, utilities, geometry and grid | Rust workspace checks pass; helper, geometry, and grid tests pass |
| 2 | Pathfinding and visibility | Remaining PathFinder API (including step-back), line of sight, and field-of-view match legacy fixtures |
| 3 | Simulation foundations | Coordinate ownership, deterministic RNG, actor IDs, turn queue, and events have stable Rust APIs |
| 4 | Gameplay rules | Combat, buffs, status effects, inventory, and item behavior pass parity tests |
| 5 | Dungeon generation and persistence | Generated-level fixtures match; old saves round-trip without data loss |
| 6 | Rendering and platform boundary | Rendering consumes immutable Rust-owned snapshots; Android, desktop, and iOS builds remain functional |
| 7 | Runtime cutover and legacy retirement | Application uses Rust-owned gameplay; Java is removed only after all callers and platform checks pass |
| 8 | 75% gate | At least 75% Rust production SLOC; required tests, save compatibility, and platform builds pass |

## Next migration slice

Continue the remaining legacy pathfinding API, starting with `getStepBack` and exact passability mutation semantics. Add golden fixtures captured from the existing Java `PathFinder` for tie-breaking, blocked destinations, occupied starts, distance limits, and map borders. Then port line of sight and field-of-view with deterministic tests.

After those algorithmic parity checks, introduce and test a narrow Java/Rust runtime boundary. Do not create a JNI call for every tile operation: move complete, cohesive computations across the boundary and keep hot loops within Rust.

Subsequent work should move deterministic RNG, turn scheduling, actors, combat, inventory, dungeon generation, and versioned persistence into Rust-owned modules. Only then should rendering and platform APIs be migrated, with Android, desktop, and iOS compatibility gates.

## Pseudo-3D direction

Pseudo-3D is a separate, optional rendering project. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat, and saves remain grid-based. A future renderer may project the grid into an oblique/2.5D view with tile elevation, depth sorting, wall occlusion, shadows, and lightweight lighting. It must not modify logical tile occupancy or input targeting.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md). The concept is documentation only; no pseudo-3D renderer has been implemented.

## Licensing and attribution

This repository is derived from Shattered Pixel Dungeon. Preserve its license, copyright notices, attribution, and source-distribution obligations. Review `LICENSE.txt` before distributing binaries or modified source.
