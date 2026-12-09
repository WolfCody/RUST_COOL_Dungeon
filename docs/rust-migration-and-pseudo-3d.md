# Rust migration and pseudo-3D direction

> Status: architecture proposal and incremental migration roadmap. The renderer and gameplay have not yet been ported wholesale.

## Goals

- Move at least 75% of maintained production logic to Rust, measured by production source lines of code (SLOC).
- Preserve recognizable grid-based roguelike gameplay, save data, content, and supported platform behaviour during the transition.
- Keep the game playable after every migration milestone; avoid an all-at-once rewrite.
- Introduce pseudo-3D as an optional visual presentation layer while retaining the existing tile/grid simulation as the source of truth.
- Give the fork its own humorous, chaotic identity without obscuring upstream attribution.

## Verified repository status — 2026-12-09

The upstream starting snapshot is Shattered Pixel Dungeon 4.0.3. The fork remains a Gradle-based Java application. Android, desktop, and iOS still launch the legacy Java game; Rust has not yet replaced the application's gameplay runtime, and no Java gameplay implementation has been removed.

The current source inventory contains **1,324 Java files and 7 Rust files**. File counts are inventory information only and are not a migration percentage.

### Production-SLOC measurement

The current master commit `6d0a651acad365b8140d3697fb15b35d67650b34` passed the full Rust GitHub Actions workflow. The verified inventory is:

| Metric | SLOC |
|---|---:|
| Rust production source | 1,028 |
| Non-Rust production source (currently Java) | 166,103 |
| Total eligible source | 167,131 |
| Rust share | **0.62%** |
| Target | **75.00%** |
| Remaining gap | **74.38 percentage points** |

Run `python3 tools/rust_migration_metrics.py` to reproduce the report. The scanner counts non-empty, non-comment-only source lines in maintained production roots. It excludes tests (including inline Rust test modules), generated/build output, vendored dependencies, assets, translations, and documentation. Keep the same filters on every comparison.

The 75% target is **not yet achieved**. A Rust library compiling on the host does not mean that the game currently executes that subsystem through Rust.

### Rust implementation snapshot

- `dungeon-core`: safe boolean-array helpers, deterministic math, integer/floating-point geometry (`PointI`, `PointF`, `RectI`), checked row-major grid primitives, and recursive eight-octant shadowcasting field-of-view.
- `dungeon-pathfinding`: legacy-ordered distance maps, shortest paths, first-step lookup, finite movement limits, blocked-start handling, and the initial `PathFinder.getStepBack` retreat port.

The step-back port preserves the requested escape-distance ring and the legacy `canApproachFromPos=false` behavior that mutates the passability buffer to prevent approaching the threat. It validates coordinates and buffer sizes before mutation.

The shadowcasting port keeps the blocking tile visible while hiding cells behind it, preserves the legacy distance-two corner-fill exception, and clamps view radius to 20. Out-of-bounds map cells are treated as opaque for safe deterministic edge handling.

The current Rust workspace has **39 passing unit tests** (27 in `dungeon-core`, 12 in `dungeon-pathfinding`). The latest master workflow passed formatting, all tests, Clippy with warnings denied, and the production-SLOC report.

**Runtime integration is still outstanding.** Gradle, Android, desktop, and iOS continue to use the Java runtime. The Rust crates are standalone and not yet called by the application. Golden parity fixtures against the exact Java `PathFinder` and `ShadowCaster` behavior are still required before switching callers.

## Target architecture

Create and expand a Cargo workspace incrementally. Suggested crate boundaries:

| Crate | Responsibility |
| --- | --- |
| dungeon-core | Grid/world model, entities, stats, turn rules, combat, deterministic simulation |
| dungeon-pathfinding | Distance fields, field of view, pathfinding and navigation helpers |
| dungeon-content | Typed content definitions, registries and data validation |
| dungeon-save | Versioned serialization and compatibility adapters for existing saves |
| dungeon-render | Rendering abstraction, sprites, layers, camera and pseudo-3D projection |
| dungeon-platform | Narrow boundary for input, files, audio, lifecycle and device services |
| dungeon-app | Application orchestration and platform entry points |

Keep platform-specific APIs behind small interfaces. Rust should own gameplay rules and shared systems; Java/Gradle should initially remain only as a compatibility shell for platform startup and APIs that have not yet been replaced. Avoid a large Java-to-Rust bridge for every tiny method.

## Migration sequence

1. Inventory and baseline: map Java packages, public APIs, platform dependencies, save formats, rendering calls, and tests. Record baseline SLOC and platform build status.
2. Rust foundation: maintain a workspace, formatting/lint/test CI, error types, deterministic RNG interface, coordinate types, and a small tested grid model.
3. Pure algorithms: port isolated deterministic helpers, geometry, grid traversal, distance calculations, field-of-view primitives, and pathfinding. Compare outputs against legacy fixtures and property tests.
4. Gameplay core: move turn resolution, actor state, combat calculations, status effects, item rules, and level simulation into Rust modules. Keep a narrow adapter while old Java callers still exist.
5. Persistence and content: implement versioned Rust save models and explicit import/export compatibility tests. Never silently discard unknown fields or overwrite a user's save during migration.
6. Rendering and platform boundary: port reusable rendering/math pieces after the game core is stable. Preserve Android, desktop, and iOS behavior with platform-specific smoke tests.
7. Remove legacy implementation: delete Java gameplay modules only when their Rust replacements are integrated, tests pass, and all callers have migrated.
8. 75% gate: require at least 75% Rust production SLOC, passing tests, platform builds, save compatibility checks, and no critical gameplay regressions before calling the target achieved.

Each port should be a behavior-preserving replacement, not a mechanical line-by-line translation. Keep golden fixtures from the legacy implementation and compare deterministic outcomes.

## Pseudo-3D concept (planned, not implemented)

The proposed visual direction is **2.5D pseudo-3D**, not a full 3D simulation. The familiar dungeon grid remains authoritative for movement, combat, collision, targeting, and saves. A renderer projects that grid into a more spatial view.

### Visual model

- Oblique/isometric projection: render each logical cell as a diamond or skewed tile using configurable camera and tile dimensions.
- Tile elevation: add a small height value for raised platforms, stairs, pits, walls, and decorative geometry.
- Layered sprites: separate floor, low obstacles, actors, tall objects, overhead effects, and foreground occluders.
- Depth sorting: sort drawable objects by projected foot point, with stable tie-breakers so actors do not flicker when crossing.
- Occlusion: walls and tall props may cover part of an actor; preserve readable silhouettes and fade a wall when it hides the player.
- Lighting and shadows: use inexpensive projected shadows, ambient tint, and optional local light masks. Keep a 2D fallback for low-end devices.
- Camera: support pan and zoom, and optionally a small rotation; do not change tactical tile selection.
- Animation: retain sprite-based character animation; add height offsets and impact cues rather than requiring 3D models.

### Rendering pipeline

1. Read the current grid and visible-cell set from the simulation.
2. Convert cell coordinates plus elevation into screen coordinates.
3. Build draw commands for floors, walls, actors, objects, and effects.
4. Sort commands using depth and layer rules.
5. Apply lighting, shadows, and occlusion.
6. Draw UI separately in screen space so menus and text remain crisp and accessible.

A renderer interface should accept immutable world snapshots and produce draw commands. It must not mutate gameplay state. The first prototype should render a small test room with a floor grid, walls of different heights, one actor, a shadow, and a wall that correctly occludes the actor.

See the [pseudo-3D design note](PSEUDO_3D_DESIGN.md) for the visual model, coordinate contract, prototype milestones, and acceptance tests.

## Compatibility and rollout

- Keep the original 2D renderer available behind a graphics setting until the new renderer is proven.
- Do not change tile-based pathfinding, hit detection, or save semantics to imitate 3D geometry.
- Make pseudo-3D opt-in during development; collect performance data on representative Android devices before enabling it by default.
- Add screenshot/golden-image tests for projection, depth sorting, and occlusion, plus gameplay tests proving that the same tile actions occur in both render modes.

## Mod identity

The working identity and proposed absurd-humour gameplay ideas are recorded in [the mod concept](MOD_CONCEPT.md). These are design proposals, not implemented features.

## Quality gates

For each migration pull request:
- Run cargo fmt --all -- --check and cargo clippy --workspace --all-targets -- -D warnings.
- Run all Rust unit, integration, and property tests.
- Build the affected legacy Gradle targets until their platform layers are retired.
- Test save/load with existing fixtures and verify no data loss.
- Record changed modules, remaining Java responsibilities, Rust production SLOC share, and known limitations.
- Do not merge with failing required CI or unreviewed save-format changes.

## Licensing and attribution

This repository is derived from Shattered Pixel Dungeon. Preserve the existing license, copyright notices, attribution, and applicable source-distribution obligations when porting or adapting code. Review LICENSE.txt before distributing binaries or a modified source release. A Rust rewrite does not automatically remove obligations attached to derivative work.
