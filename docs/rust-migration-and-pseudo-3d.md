# Rust migration and pseudo-3D direction

> Status: architecture proposal and incremental migration roadmap. The renderer and gameplay have not yet been ported wholesale.

## Goals

- Move at least 75% of maintained production logic to Rust, measured by production source lines of code (SLOC).
- Preserve recognizable grid-based roguelike gameplay, save data, content, and supported platform behavior during the transition.
- Keep the game playable after every migration milestone; avoid an all-at-once rewrite.
- Introduce pseudo-3D as an optional visual presentation layer while retaining the existing tile/grid simulation as the source of truth.
- Give the fork its own humorous, chaotic identity without obscuring upstream attribution.

## Repository baseline

The project is derived from Shattered Pixel Dungeon 4.0.3 and remains a multi-platform Gradle application. The initial migration commit contained 1,324 Java source files and three Rust source files in one dungeon-core crate. The Rust crate is platform-independent and is not yet consumed by the running Java application. The next migration slice adds Rust grid and pathfinding primitives, but the legacy Java pathfinder remains active until a real integration boundary and parity tests exist.

The 75% target is not yet achieved. Use the dedicated [Rust migration roadmap](RUST_MIGRATION.md) for exact status, measurement rules, phases, and exit criteria.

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

1. **Inventory and baseline.** Map Java packages, public APIs, platform dependencies, save formats, rendering calls, and tests. Record baseline SLOC and platform build status.
2. **Rust foundation.** Maintain a workspace, formatting/lint/test CI, error types, deterministic RNG interface, coordinate types, and a small tested grid model.
3. **Pure algorithms.** Port isolated deterministic helpers: geometry, grid traversal, distance calculations, field-of-view primitives, and pathfinding. Compare outputs against the legacy implementation with fixtures and property tests.
4. **Gameplay core.** Move turn resolution, actor state, combat calculations, status effects, item rules, and level simulation into Rust modules. Keep a narrow adapter while old Java callers still exist.
5. **Persistence and content.** Implement versioned Rust save models and explicit import/export compatibility tests. Never silently discard unknown fields or overwrite a user's save during migration.
6. **Rendering and platform boundary.** Port reusable rendering/math pieces after the game core is stable. Preserve Android, desktop, and iOS behavior with platform-specific smoke tests.
7. **Remove legacy implementation.** Delete Java gameplay modules only when their Rust replacements are integrated, tests pass, and all callers have migrated.
8. **75% gate.** Require at least 75% Rust production SLOC, passing tests, platform builds, save compatibility checks, and no critical gameplay regressions before calling the target achieved.

Each port should be a behavior-preserving replacement, not a mechanical line-by-line translation. Keep golden fixtures from the legacy implementation and compare deterministic outcomes.

## Pseudo-3D concept (planned, not implemented)

The proposed visual direction is **2.5D pseudo-3D**, not a full 3D simulation. The familiar dungeon grid remains authoritative for movement, combat, collision, targeting, and saves. A renderer projects that grid into a more spatial view.

### Visual model

- **Oblique/isometric projection:** render each logical cell as a diamond or skewed tile using a configurable camera angle and tile dimensions.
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

See [the separate pseudo-3D design note](PSEUDO_3D_DESIGN.md) for visual experiments and prototype milestones.

### Compatibility and rollout

- Keep the original 2D renderer available behind a graphics setting until the new renderer is proven.
- Do not change tile-based pathfinding, hit detection, or save semantics to imitate 3D geometry.
- Make pseudo-3D opt-in during development; collect performance data on representative Android devices before enabling it by default.
- Add screenshot/golden-image tests for projection, depth sorting, and occlusion, plus gameplay tests proving that the same tile actions occur in both render modes.

## Mod identity

The working identity and proposed absurd-humor gameplay ideas are recorded in [the mod concept](MOD_CONCEPT.md). These ideas are proposals until implemented and tested in the game.

## Quality gates

For each migration pull request:

- Run cargo fmt --all -- --check and cargo clippy --workspace --all-targets -- -D warnings.
- Run all Rust unit, integration, and property tests.
- Build the affected legacy Gradle targets until their platform layers are retired.
- Test save/load with existing fixtures and verify no data loss.
- Record changed modules, remaining Java responsibilities, Rust production SLOC share, and known limitations.
- Do not merge a milestone with failing required CI or unreviewed save-format changes.

## Licensing and attribution

This repository is derived from Shattered Pixel Dungeon. Preserve the existing license, copyright notices, attribution, and applicable source-distribution obligations when porting or adapting code. Review LICENSE.txt before distributing binaries or a modified source release. A Rust rewrite does not automatically remove obligations attached to derivative work.
