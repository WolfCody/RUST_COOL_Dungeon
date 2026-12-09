# Rust migration roadmap

## Goal

Move at least 75% of maintained production logic to Rust, measured by production source lines of code (SLOC), while keeping the Shattered Pixel Dungeon fork playable at every milestone. This is a staged migration, not a claim that the current game is already Rust-based.

## Current snapshot — 2026-12-09

The repository started from the Shattered Pixel Dungeon 4.0.3 Gradle/Java codebase. Before the current phase-2 work, the fork had 1,324 Java source files and 3 Rust source files. Phase 2 adds one Rust geometry module and one Rust pathfinding module: the current inventory is 1,324 Java files and 5 Rust files. File counts are not a valid percentage of migrated logic.

The workspace lives under `rust/` and currently contains:

| Crate | Current responsibility | Runtime status |
| --- | --- | --- |
| `dungeon-core` | Boolean-array helpers, deterministic math, `PointI`, `PointF`, and `RectI` | Standalone Rust library; not yet called by the game |
| `dungeon-pathfinding` | Eight-neighbour distance maps, shortest paths, and first-step lookup | Standalone Rust library; not yet called by the game |

The pathfinding port keeps the legacy neighbour ordering and diagonal traversal behavior. It also permits an occupied start tile to be used as the origin of a route. The legacy retreat routine (`getStepBack`) and the remaining PathFinder API are still pending.

No Java implementation has been removed. The existing Gradle applications still use the Java game and platform modules. The Rust changes are additive until a stable application integration boundary and parity checks exist.

## Measuring the 75% target

Use production SLOC, not file counts or GitHub language-bar percentages:

```
Rust share = Rust production SLOC / (Rust production SLOC + non-Rust production SLOC) * 100
```

Exclude tests, generated code, vendored dependencies, build output, resources/assets, translations, documentation, and build scripts. Count only maintained application source code. Publish both numerator and denominator with the branch and tool version used. Rust modules that are not yet integrated into the running application must be reported separately and must not be used to imply that the game runtime has migrated.

## Migration rules

1. Keep the game playable after every milestone.
2. Port cohesive subsystems, not arbitrary files or mechanically translated lines.
3. Preserve observable behavior using golden fixtures and parity tests.
4. Define save-data and serialization contracts before migrating persistence.
5. Keep graphics, input, audio, files, and lifecycle APIs behind narrow platform adapters.
6. Retain Java implementations until all callers use the Rust replacement and platform builds pass.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0 licensing, upstream copyright notices, and required attribution.

## Planned phases

| Phase | Scope | Exit criteria |
| --- | --- | --- |
| 0 | Inventory, source baseline, build reproducibility | Source inventory and platform build baselines recorded |
| 1 | Rust workspace and utility primitives | Workspace format, tests, and lint checks pass |
| 2 | Geometry, grid, distance maps, pathfinding | Rust tests and legacy behavior fixtures pass; runtime integration plan reviewed |
| 3 | Field of view, deterministic RNG, graph traversal | Golden tests match legacy behavior |
| 4 | Turn scheduler, actors, combat, buffs, item rules | Simulation parity tests pass |
| 5 | Dungeon generation, content registries, persistence | Existing save compatibility and generation tests pass |
| 6 | Rendering-facing models and platform boundary | Application consumes Rust-owned state through a narrow adapter |
| 7 | Remove migrated Java logic | No stale callers; Android, desktop, and iOS builds verified |
| 8 | 75% audit | Reproducible production-SLOC report shows at least 75% Rust |

## Next engineering steps

- Complete the remaining PathFinder API, especially retreat/escape behavior and its passability mutation contract.
- Add parity fixtures generated from deterministic legacy maps.
- Port field-of-view and grid traversal as separate tested algorithms.
- Introduce explicit deterministic RNG state before moving generation or combat code.
- Design and test the Java/Rust application boundary before wiring Rust into Gradle.
- Keep the optional pseudo-3D renderer in its own crate; do not let projection alter logical tile positions or combat rules.

## Validation

The repository now has a GitHub Actions workflow that checks Rust formatting, workspace tests, and Clippy. Platform builds and save-compatibility checks remain required before any runtime migration or Java removal. A green Rust-only workflow does not prove the Android, desktop, or iOS application is integrated.

## Licensing

This repository is derived from Shattered Pixel Dungeon. Preserve its license, copyright notices, attribution, and source-distribution obligations. See `LICENSE.txt` before distributing binaries or modified source.
