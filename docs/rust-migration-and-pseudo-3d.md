# Rust migration and pseudo-3D direction

> Status: architecture proposal and incremental migration roadmap. The renderer and gameplay have not yet been ported wholesale.

## Goals

- Move at least 75% of maintained production logic to Rust, measured by production source lines of code (SLOC).
- Preserve recognizable grid-based roguelike gameplay, save data, content, and supported platform behaviour during the transition.
- Keep the game playable after every migration milestone; avoid an all-at-once rewrite.
- Introduce pseudo-3D as an optional visual presentation layer while retaining the existing tile/grid simulation as the source of truth.
- Give the fork its own humorous, chaotic identity without obscuring upstream attribution.

## Repository baseline

The upstream starting snapshot is Shattered Pixel Dungeon 4.0.3, whose application logic is primarily Java and whose platform builds are driven by Gradle. The fork is migrating incrementally rather than replacing the runnable game in one risky rewrite.

### Verified fork snapshot — 2026-12-09

The source tree contains 1,324 Java files and 7 Rust files. The production-SLOC workflow measured 831 Rust SLOC and 166,103 non-Rust SLOC (166,934 total), or **0.50% Rust**. The 75% target is not yet achieved. These are baseline measurements, not a runtime migration claim.

The current Rust workspace contains:
- dungeon-core: boolean-array helpers, deterministic math helpers, integer/floating-point geometry, checked grid primitives, and a general grid pathfinding API.
- dungeon-pathfinding: a dedicated legacy-oriented eight-neighbour distance-map, shortest-path, and first-step API.

The two pathfinding APIs overlap and should be consolidated after golden fixtures pin down the legacy behaviour.

**Runtime integration is not complete.** Gradle, Android, desktop, and iOS still launch and run the legacy Java game. No Java source has been removed. Do not describe the game as 75% Rust until Rust owns and is used by the corresponding production runtime logic.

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
3. Pure algorithms: port geometry, grid traversal, distance calculations, field-of-view primitives, and pathfinding. Compare outputs against legacy fixtures and property tests.
4. Gameplay core: move turn resolution, actor state, combat calculations, status effects, item rules, and level simulation into Rust modules. Keep a narrow adapter while old Java callers still exist.
5. Persistence and content: implement versioned Rust save models and explicit import/export compatibility tests. Never silently discard unknown fields or overwrite a user's save during migration.
6. Rendering and platform boundary: port reusable rendering/math pieces after the game core is stable. Preserve Android, desktop, and iOS behaviour with platform-specific smoke tests.
7. Remove legacy implementation: delete Java gameplay modules only when their Rust replacements are integrated, tests pass, and all callers have migrated.
8. 75% gate: require at least 75% Rust production SLOC, passing tests, platform builds, save compatibility checks, and no critical gameplay regressions before calling the target achieved.

## Pseudo-3D concept (planned, not implemented)

The proposed visual direction is **2.5D pseudo-3D**, not a full 3D simulation. The familiar dungeon grid remains authoritative for movement, combat, collision, targeting, and saves. A renderer projects that grid into a more spatial view.

The current [pseudo-3D design note](PSEUDO_3D_DESIGN.md) specifies an oblique/isometric projection, tile elevation, projected shadows, batched wall faces, stable depth sorting by actor foot point, wall occlusion, inverse pointer mapping, and a classic 2D fallback.

### Rendering pipeline

1. Read the current grid and visible-cell set from the simulation.
2. Convert cell coordinates plus elevation into screen coordinates.
3. Build draw commands for floors, walls, actors, objects, and effects.
4. Sort commands using depth and layer rules.
5. Apply lighting, shadows, and occlusion.
6. Draw UI separately in screen space so menus and text remain crisp and accessible.

A renderer interface should accept immutable world snapshots and produce draw commands. It must not mutate gameplay state. The first prototype should render a small test room with floor tiles, walls of different heights, one actor, a shadow, and a wall that correctly occludes the actor.

## Mod identity

The working identity and proposed absurd-humour gameplay ideas are recorded in [the mod concept](MOD_CONCEPT.md). These are design proposals, not implemented features.

## Quality gates

For each migration pull request:

- Run cargo fmt, cargo test, and cargo clippy for the entire workspace.
- Run the production-SLOC inventory and record the measured Rust share.
- Build the affected legacy Gradle targets until their platform layers are retired.
- Test save/load with existing fixtures and verify no data loss.
- Record changed modules, remaining Java responsibilities, Rust production SLOC share, and known limitations.
- Do not merge with failing required CI or unreviewed save-format changes.

## Licensing and attribution

This repository is derived from Shattered Pixel Dungeon. Preserve the existing license, copyright notices, attribution, and applicable source-distribution obligations when porting or adapting code. Review LICENSE.txt before distributing binaries or a modified source release. A Rust rewrite does not automatically remove obligations attached to derivative work.
