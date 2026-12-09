# Rust migration roadmap

## Current state

The fork is a Gradle-based, multi-platform Shattered Pixel Dungeon derivative. Shared gameplay and platform launchers are still primarily Java: core gameplay lives in core, framework utilities live in SPD-classes, and the Android and desktop launchers remain in their existing Gradle projects; the unused iOS launcher has been retired from this fork.

The Rust workspace under rust/ now contains two platform-independent crates:

- **dungeon-core:** GameMath speed/gate equivalents, safe BArray slice operations, PointI/PointF/RectI geometry, checked row-major grid primitives, eight-neighbour distance maps, and recursive ShadowCaster field-of-view.
- **dungeon-pathfinding:** legacy-ordered eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite distance limits, blocked-start handling, and the retreat/step-back operation.

The Rust modules have host-side tests, but they are not yet the authoritative game runtime. No 75% completion claim is made. Legacy Java code must remain until Rust callers are integrated and behavior parity is demonstrated against fixtures and supported platforms.

**Runtime integration is not complete.** Gradle, Android, and desktop still launch and run the legacy Java game. No Java gameplay implementation has been removed. A Rust crate compiling in CI does not mean the corresponding subsystem is already running through Rust in the application.

## Verified production-SLOC baseline

The latest successful full Rust workflow on 2026-12-09, for the code merged as commit 6d0a651acad365b8140d3697fb15b35d67650b34, reported:

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 1,028 |
| Non-Rust production SLOC | 166,103 |
| Total eligible production SLOC | 167,131 |
| Rust share | **0.62%** |
| Target | **75.00%** |
| Remaining gap | **74.38 percentage points** |

This is a source-line measurement, not a file-count estimate. Reproduce it from the repository root:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only lines in maintained production roots: rust, core/src, SPD-classes/src, android/src, desktop/src, and services. It excludes generated code, build output, vendored dependencies, tests, assets, translations, documentation, and inline Rust test modules marked with cfg(test). Keep these roots and exclusions stable when comparing future reports.

The goal remains at least 75% of maintained production source lines in Rust. Every progress report should include Rust SLOC, non-Rust SLOC, total eligible SLOC, and the measured percentage. Platform-specific launchers still count as non-Rust until they are migrated or explicitly excluded by a documented scope decision.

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

| Phase | Scope | Current status / exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | SLOC tool and CI report exist; Gradle/platform baseline still needs to be recorded. |
| 1 | Utility, geometry, grid and pathfinding foundations | Rust implementations and unit tests exist; full Java parity fixtures and runtime integration remain. |
| 2 | Visibility and line of sight | Recursive shadowcasting is ported; compare full output against Java fixtures and port the Level-level visibility rules. |
| 3 | Simulation foundations | Coordinate ownership, deterministic RNG, actor IDs, turn queue and events need stable Rust APIs and parity tests. |
| 4 | Gameplay rules | Move combat, buffs, status effects, inventory and item behavior with deterministic parity tests. |
| 5 | Dungeon generation and persistence | Match generated-level fixtures and round-trip existing saves without data loss. |
| 6 | Rendering and platform boundary | Rendering consumes immutable Rust-owned snapshots; Android and desktop builds remain functional. |
| 7 | Legacy retirement and 75% gate | At least 75% Rust production SLOC, all required tests, save compatibility and platform builds pass. |

## Next migration slice

1. **Create golden fixtures from the existing Java implementations.** For PathFinder, cover distance maps, route tie-breaking, blocked destinations, occupied starts, finite limits, and getStepBack retreat behavior. For ShadowCaster, cover open rooms, walls, corners, narrow corridors, map edges, and distances from 0 to the legacy maximum.
2. **Port the Level-level visibility composition.** The Java Level.updateFieldOfView pipeline also applies blindness/shadows, grass transparency for specific classes, smoke blocking, MindVision/MagicalSight, allies, and other entity rules. The new Rust ShadowCaster only ports the geometric field-of-view algorithm; those gameplay rules are not yet migrated.
3. **Introduce a narrow runtime boundary.** Call whole Rust subsystem operations from the game rather than crossing JNI for every tiny helper. Keep Java callers until the Rust path is proven on real levels.
4. **Move the deterministic simulation foundations.** Port RNG, actor identity, turn scheduling, and event ordering before combat, items, buffs, and dungeon generation.
5. **Retire Java subsystem-by-subsystem.** Remove old Java logic only after all callers use the Rust implementation and parity tests pass.

The dedicated dungeon-pathfinding crate is the single path/retreat implementation. dungeon-core retains generic grid primitives and a basic distance-map facility; do not reintroduce a second full PathFinder module in dungeon-core.

## Build and quality gates

The Rust GitHub Actions workflow checks:

- cargo fmt --all -- --check;
- cargo test --workspace --all-targets;
- cargo clippy --workspace --all-targets -- -D warnings;
- the production-SLOC migration inventory.

The latest successful full run passed formatting, **39 Rust tests** (27 in dungeon-core and 12 in dungeon-pathfinding), Clippy with warnings denied, and the SLOC report. These are host-side Rust checks. Android and desktop Gradle builds, app launch smoke tests, and save compatibility are still separate gates and must not be inferred from the host workflow.

## Pseudo-3D direction

Pseudo-3D is a separate, optional rendering project. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat, and saves remain grid-based. A future renderer may project the grid into an oblique/2.5D view with tile elevation, depth sorting, wall occlusion, shadows, and lightweight lighting. It must not modify logical tile occupancy or input targeting.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md) for the projection contract, rendering pipeline, prototype milestones, and acceptance tests. The concept is documentation only until a tested renderer prototype is implemented.


## Newly added implementation slices

The Rust workspace now has two additional host-side components:

- dungeon-core firearms: immutable game-balance profile, magazine/reserve
  accounting, fixed-tick fire cadence, timed reload, recoil accumulation and
  recovery, range validation, damage falloff, and collision-aware shot tracing
  through the existing Ballistica implementation.
- dungeon-render: isolated oblique projection, inverse ground-plane mapping,
  elevation offsets, and stable depth sorting. It has no GPU or platform
  dependency.

These are tested foundations, not yet wired into the running LibGDX app. The
next implementation step is a narrow runtime command/event adapter and one
playable firearm item, followed by Android and desktop smoke tests. Do not
describe shooting as live gameplay until those checks pass.

The first firearm profile is called AK47_PROTOTYPE. Its values are fictional
roguelike balance units, not real-world firearm specifications. The AK-47
reference asset and its license checklist are in ASSET_ATTRIBUTION.md; the
reported author, triangle count, and CC BY-NC terms remain unverified until the
source page and license are checked.

## Pseudo-3D asset and visual rollout

Start with pre-rendered 8-direction sprite atlases from a legally cleared
source model. The atlas should include idle, aim, firing, and reload states,
with stable pivots and muzzle/magazine socket metadata. Use sprite animations
for recoil, bolt cues, muzzle flash, shell ejection, and tracers. A lightweight
glTF/GLB layer is a later option after Rust owns the state boundary and a
renderer adapter is proven. Do not introduce a new graphics backend into the
current LibGDX runtime solely for one weapon.

The Buckshot Roulette reference is limited to broad retro-3D presentation
techniques such as low-resolution textures, dithering/posterization, muted
industrial palette, gritty materials, and harsh localized lighting. Do not
reuse its game content or assets. Keep tactical target readability and the
flat 2D fallback.
