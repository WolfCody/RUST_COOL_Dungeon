# Rust migration and pseudo-3D direction

> Status: incremental Rust migration with tested host-side algorithm ports. The game runtime and pseudo-3D renderer have not yet been ported wholesale.

## Goals

- Move at least 75% of maintained production logic to Rust, measured by production source lines of code (SLOC).
- Preserve recognizable grid-based roguelike gameplay, save data, content, and supported platform behavior during the transition.
- Keep the game playable after every migration milestone; avoid an all-at-once rewrite.
- Introduce pseudo-3D as an optional visual presentation layer while retaining the existing tile/grid simulation as the source of truth.
- Give the fork its own humorous, chaotic identity without obscuring upstream attribution.

## Verified repository status — 2026-12-09

The fork is a Gradle-based Shattered Pixel Dungeon derivative. Android and desktop still launch the legacy Java game; the unused iOS launcher has been retired from this fork. Rust is not yet the authoritative application runtime, and no Java gameplay subsystem has been removed.

### Production-SLOC measurement

The latest successful full Rust workflow, for the code merged as commit 6d0a651acad365b8140d3697fb15b35d67650b34, reported:

| Metric | SLOC |
|---|---:|
| Rust production source | 1,028 |
| Non-Rust production source | 166,103 |
| Total eligible source | 167,131 |
| Rust share | **0.62%** |
| Target | **75.00%** |
| Remaining gap | **74.38 percentage points** |

Reproduce it with:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only source lines in maintained production roots. It excludes tests, inline Rust cfg(test) modules, generated/build output, vendored dependencies, assets, translations, and documentation. Keep the same filters for every comparison.

The 75% target is **not yet reached**. This measured 0.62% is an early algorithm foundation, not a nearly completed rewrite.

### Rust code currently present

- **dungeon-core:** safe boolean-array helpers, deterministic math, PointI/PointF/RectI geometry, checked grid coordinates and neighbours, generic distance maps, and recursive shadowcasting field-of-view.
- **dungeon-pathfinding:** deterministic eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite movement limits, blocked-start support, and getStepBack retreat selection.

The duplicate full pathfinding module previously added to dungeon-core was removed. Keep dungeon-pathfinding as the sole path/retreat API; dungeon-core owns shared grid primitives and the generic grid-distance utility.

The latest successful Rust workflow passed formatting, **39 unit tests** (27 in dungeon-core and 12 in dungeon-pathfinding), Clippy with warnings denied, and the SLOC inventory.

**Still outstanding:** Java parity fixtures for the PathFinder and ShadowCaster ports; migrating the entity-specific Level field-of-view rules; wiring Rust operations into the application runtime; save compatibility; and Android and desktop build/smoke tests.

## Target architecture

Expand the Cargo workspace incrementally. Suggested boundaries:

| Crate | Responsibility |
| --- | --- |
| dungeon-core | Grid/world model, entities, stats, turn rules, combat, deterministic simulation |
| dungeon-pathfinding | Distance fields, path and retreat selection, navigation helpers |
| dungeon-content | Typed content definitions, registries and data validation |
| dungeon-save | Versioned serialization and compatibility adapters for existing saves |
| dungeon-render | Rendering abstraction, sprites, layers, camera and pseudo-3D projection |
| dungeon-platform | Narrow boundary for input, files, audio, lifecycle and device services |
| dungeon-app | Application orchestration and platform entry points |

The first two crates exist. The remaining rows describe planned boundaries, not crates already implemented.

Keep platform-specific APIs behind small interfaces. Rust should own gameplay rules and shared systems; Java/Gradle should initially remain as a compatibility shell for platform startup and APIs that have not yet been replaced. Avoid a large Java-to-Rust bridge for every tiny method.

## Migration sequence

1. Inventory and baseline: map Java packages, public APIs, platform dependencies, save formats, rendering calls, and tests. Record baseline SLOC and platform build status.
2. Rust foundation: maintain the workspace, formatting/lint/test CI, error types, deterministic RNG interface, coordinate types, and a small tested grid model.
3. Pure algorithms: port isolated deterministic helpers, geometry, grid traversal, distance calculations, pathfinding/retreat, and field-of-view. Compare outputs against legacy fixtures and property tests.
4. Gameplay core: move turn resolution, actor state, combat calculations, status effects, item rules, and level simulation into Rust modules. Keep a narrow adapter while old Java callers still exist.
5. Persistence and content: implement versioned Rust save models and explicit import/export compatibility tests. Never silently discard unknown fields or overwrite a user's save during migration.
6. Rendering and platform boundary: port reusable rendering/math pieces after the game core is stable. Preserve Android and desktop behavior with platform-specific smoke tests.
7. Remove legacy implementation: delete Java gameplay modules only when their Rust replacements are integrated, tests pass, and all callers have migrated.
8. 75% gate: require at least 75% Rust production SLOC, passing tests, platform builds, save compatibility checks, and no critical gameplay regressions before calling the target achieved.

Each port should be a behavior-preserving replacement, not a mechanical line-by-line translation. Keep golden fixtures from the legacy implementation and compare deterministic outcomes.

## Pseudo-3D concept (planned, not implemented)

The proposed visual direction is **2.5D pseudo-3D**, not a full 3D simulation. The familiar dungeon grid remains authoritative for movement, combat, collision, targeting, and saves. A renderer projects that grid into a more spatial view.

### Visual model

- **Oblique/isometric projection:** render each logical cell as a diamond or skewed tile using configurable camera and tile dimensions.
- **Tile elevation:** add a small height value for raised platforms, stairs, pits, walls, and decorative geometry.
- **Layered sprites:** separate floor, low obstacles, actors, tall objects, overhead effects, and foreground occluders.
- **Depth sorting:** sort drawable objects by projected foot point, with stable tie-breakers so actors do not flicker when crossing.
- **Occlusion:** walls and tall props may cover part of an actor; preserve readable silhouettes and fade a wall when it hides the player.
- **Lighting and shadows:** use inexpensive projected shadows, ambient tint, and optional local light masks. Keep a 2D fallback for low-end devices.
- **Camera:** support pan and zoom, and optionally a small rotation; do not change tactical tile selection.
- **Animation:** retain sprite-based character animation; add height offsets and impact cues rather than requiring 3D models.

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


## Firearm vertical slice — first Rust gameplay system

The workspace includes an initial deterministic firearm system in
dungeon-core. It tracks magazine and reserve ammunition, reload timers,
fire-rate cooldown, recoverable recoil, tile range, distance-based game damage,
and collision-aware trajectories delegated to the existing Ballistica logic.
The AK47_PROTOTYPE profile uses fictional game-balance values only.

The Rust code currently has host-side tests but is not yet called by the running
Gradle/LibGDX application. A playable item still requires a narrow runtime
command/event adapter, item registration, UI/input integration, and Android
and desktop smoke tests. No Java firing path is removed before that parity and
runtime gate is met.

## Pseudo-3D weapon pipeline and art direction

The first rendering path is an 8-direction, pre-rendered sprite atlas with
consistent pivots, muzzle and magazine sockets, and separate idle/aim/fire/
reload frames. A future lightweight glTF/GLB layer can be evaluated after
renderer ownership moves behind a stable Rust boundary.

The desired retro look uses original low-poly shapes, low-resolution nearest-
filtered textures, muted industrial colors, harsh spotlights, broad shadows,
and optional dithering/posterization/grain. Buckshot Roulette is a high-level
style reference only: no copying its scenes, UI, characters, props, audio,
screenshots, textures, or other game assets. The classic 2D renderer remains
available.

The proposed Low Poly AK-47 reference, owner-supplied Astrien/4.8k-triangle/
CC BY-NC metadata, and mandatory source verification / GPL compatibility gate
are documented in ASSET_ATTRIBUTION.md. The raw asset and all derivatives stay
outside the repository and releases until legal clearance is complete.
