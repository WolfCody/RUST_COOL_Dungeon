# Current Rust migration and pseudo-3D direction

> This file is an index to the canonical specifications. Older text in its Git history proposed optional isometric rendering and turn-based gameplay; those proposals are superseded and must not be used for new implementation work.

## Binding project decisions

- **Platform:** Android only. Do not restore the removed desktop or iOS application targets.
- **Game:** real-time first-person FPS, not a faster turn-based roguelike. Player movement, looking, aiming, firing, reloading and enemy combat run continuously.
- **Visuals:** gritty retro-horror pseudo-3D in the broad visual spirit of *Buckshot Roulette*: low-poly forms, industrial materials, strong localized light/shadow and restrained retro post-processing. Use original or properly licensed content; do not copy protected game assets.
- **Rendering:** perspective first-person camera, Rust DDA wall queries, depth-aware world rendering and a separate 3D firearm viewmodel. Oblique projection is reserved for minimap/debug use.
- **Rust migration:** reach at least 75% of maintained production SLOC as the interim milestone and 100% as the final goal. Measure with `tools/rust_migration_metrics.py`; do not treat file counts or disconnected parallel implementations as migrated code.
- **AK-47:** the Astrien Sketchfab Low Poly AK-47 is an external candidate only. It is not committed or integrated; verify its exact CC BY-NC terms and compatibility before downloading, converting or bundling it.

- Reach the requested 75% interim Rust production-SLOC milestone, then move 100% of maintained production source lines to Rust.
- Preserve recognizable grid-based roguelike gameplay, save data, content, and supported platform behavior during the transition.
- Keep the game playable after every migration milestone; avoid an all-at-once rewrite.
- Introduce pseudo-3D as an optional visual presentation layer while retaining the existing tile/grid simulation as the source of truth.
- Give the fork its own humorous, chaotic identity without obscuring upstream attribution.

## Verified repository status — 2026-12-10

## Non-negotiable engineering constraints

The fork is a Gradle-based Shattered Pixel Dungeon derivative. Android and desktop still launch the legacy Java game. The unused iOS launcher has been retired from this fork. Rust is not yet the authoritative application runtime, and no Java gameplay subsystem has been removed.

### Production-SLOC measurement

The latest successful full Rust workflow is [run #48398352682](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48398352682), on `main0` code commit `1e83ecb0e9c0a406322f39e96c7803f2fbb212df`. The current `main0` head is `1e83ecb0e9c0a406322f39e96c7803f2fbb212df`; commits after the validated code snapshot changed only migration documentation and Rust formatting. Formatting, all workspace tests, Clippy with warnings denied, and the production source-line inventory passed.

| Metric | SLOC |
|---|---:|
| Rust production source | 7,600 |
| Non-Rust production source | 165,776 |
| Total eligible source | 173,376 |
| Rust share | **4.38%** |
| Interim milestone | **75.00%** |
| Gap to interim milestone | **70.62 percentage points** |
| Final completion target | **100.00%** |
| Remaining gap to final target | **95.62 percentage points** |

Reproduce it with:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only source lines in maintained production roots. It excludes tests, inline Rust cfg(test) modules, generated/build output, vendored dependencies, assets, translations, and documentation. Keep the same filters for every comparison.

The current tree has **43 Rust source files and 1,322 Java source files** (35 under `rust/`, 8 under the separate `standalone/` workspace). The migration SLOC scanner excludes `standalone/` because it is an independent package, not a port of the inherited runtime; file counts are only an inventory, not a progress measure. The duplicate unexported `ballistica.rs` implementation was removed; `ballistics.rs` is the single canonical projectile-tracing implementation.

The 75% interim milestone and 100% final migration target are both **not yet reached**. The current 4.38% represents tested algorithm kernels, not a completed runtime migration.

### Rust code currently present

- **dungeon-core:** platform-independent kernels for deterministic RNG, geometry/grid, visibility, projectiles, actor scheduling, buffs, Hero attack/defense/damage calculations, combat/health, firearms, Blob fields and elemental effects, room layout/placement, RegularBuilder setup/branch creation, recursive inventory/bags, character movement, Mob.chooseEnemy target selection and platform-independent Mob state decisions. See [RUST_MIGRATION.md](RUST_MIGRATION.md) for the full module inventory and remaining adapter work.
- **dungeon-pathfinding:** deterministic eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite movement limits, blocked-start support, getStepBack retreat selection, and the cached Mob.getCloser route policy.

The duplicate full pathfinding module previously added to dungeon-core was removed. Keep dungeon-pathfinding as the sole path/retreat API; dungeon-core owns shared grid primitives and the generic grid-distance utility.

The latest successful Rust migration workflow passed formatting, **299 unit tests** (253 in dungeon-core, 17 in dungeon-fps, 23 in dungeon-pathfinding, and 6 in dungeon-render), Clippy with warnings denied, and the SLOC inventory.

**Still outstanding:** Java parity fixtures for PathFinder, ShadowCaster, Ballistica, Mob target-selection/HashSet tie ordering, Mob state-machine transitions and stealth detection formulas, Mob path-cache decisions, and Hero combat calculations; wiring Rust operations into the application runtime (including real Actor/Level/Buff/RNG/PathFinder and Hero equipment/buff snapshots); save compatibility; and Android and desktop build/smoke tests.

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

The first three crates exist. The remaining rows describe planned boundaries, not crates already implemented.

A separate `standalone/` Apache-2.0 clean-room package is also under development. It now has grid-based dungeon generation, pathfinding, a playable turn loop, a basic actor/combat model and deterministic enemy response rules. Its dedicated workflow passed formatting, all **46 tests**, and Clippy with warnings denied ([run #48388275194](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48388275194)). It is not part of the legacy-runtime SLOC numerator or denominator.

Keep platform-specific APIs behind small interfaces. Rust should own gameplay rules and shared systems; Java/Gradle should initially remain as a compatibility shell for platform startup and APIs that have not yet been replaced. Avoid a large Java-to-Rust bridge for every tiny method.

## Migration sequence

1. Inventory and baseline: map Java packages, public APIs, platform dependencies, save formats, rendering calls, and tests. Record baseline SLOC and platform build status.
2. Rust foundation: maintain the workspace, formatting/lint/test CI, error types, deterministic RNG interface, coordinate types, and a small tested grid model.
3. Pure algorithms: port isolated deterministic helpers, geometry, grid traversal, distance calculations, pathfinding/retreat, and field-of-view. Compare outputs against legacy fixtures and property tests.
4. Gameplay core: move turn resolution, actor state, combat calculations, status effects, item rules, and level simulation into Rust modules. Keep a narrow adapter while old Java callers still exist.
5. Persistence and content: implement versioned Rust save models and explicit import/export compatibility tests. Never silently discard unknown fields or overwrite a user's save during migration.
6. Rendering and platform boundary: port reusable rendering/math pieces after the game core is stable. Preserve Android and desktop behavior with platform-specific smoke tests.
7. Remove legacy implementation: delete Java gameplay modules only when their Rust replacements are integrated, tests pass, and all callers have migrated.
8. 100% gate: require 100% Rust production SLOC, passing tests, platform builds, save compatibility checks, and no critical gameplay regressions before calling the target achieved.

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
