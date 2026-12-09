# Rust migration roadmap

## Current state

The fork is derived from Shattered Pixel Dungeon and still uses the original Gradle application as its runtime. Shared gameplay and platform launchers are primarily Java: gameplay is in \`core\`, framework utilities are in \`SPD-classes\`, and the maintained launchers are Android and desktop. The unused iOS launcher has been retired from this fork.

The Rust workspace contains three platform-independent crates:

- **\`dungeon-core\`:** safe BArray-style slice operations; deterministic math helpers; PointI/PointF/RectI geometry; checked grid primitives; Java-compatible deterministic RNG; recursive ShadowCaster field-of-view; canonical Ballistica projectile tracing and collision selection; deterministic actor turn scheduling; base buff/timed-buff/counter-buff state; shield absorption and shield-priority processing; character hit resolution with Java-compatible random consumption; armor/weapon combat arithmetic; firearm state and balance logic.
- **\`dungeon-pathfinding\`:** legacy-ordered eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite distance limits, occupied-start handling, and retreat/step-back behavior.
- **\`dungeon-render\`:** oblique 2.5D projection, inverse ground-plane mapping, and stable draw-order helpers. It is rendering mathematics only; it does not yet issue graphics commands or replace the Java renderer.

The Rust modules are host-buildable and covered by unit tests. They are **not yet the authoritative game runtime**. No Java gameplay implementation has been removed. A Rust crate compiling in CI does not mean that the game is executing the corresponding subsystem through Rust.

## Verified production-SLOC baseline

The latest successful full Rust workflow ran on 2026-12-09 for main0 commit \`25dcb86654997e51269cf525fa15a76a899f2273\` (workflow run [#96](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48376998819)). It completed formatting, tests, Clippy with warnings denied, and the production source-line inventory.

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 2,754 |
| Non-Rust production SLOC | 165,776 |
| Total eligible production SLOC | 168,530 |
| Rust share | **1.63%** |
| Target | **75.00%** |
| Remaining gap | **73.37 percentage points** |

The workflow ran **108 Rust tests**: 90 in \`dungeon-core\`, 12 in \`dungeon-pathfinding\`, and 6 in \`dungeon-render\`. All passed. The SLOC report measures source volume; it does not certify runtime integration or gameplay parity.

Reproduce the report from the repository root:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only production lines in the maintained roots: \`rust\`, \`core/src\`, \`SPD-classes/src\`, \`android/src\`, \`desktop/src\`, and \`services\`. It excludes generated code, build output, vendored dependencies, tests, assets, translations, documentation, and inline Rust test modules marked with \`#[cfg(test)]\`. Keep these roots and exclusions stable when comparing future reports.

The same snapshot contains 1,322 Java source files and 17 Rust source files. File counts are inventory information only; they are **not** a migration percentage.

## What has been ported so far

| Subsystem | Rust implementation | Remaining work |
|---|---|---|
| Common utilities | Boolean-array helpers and deterministic math | Full Java call-site inventory and parity fixtures |
| Geometry/grid | Point/rectangle helpers and checked row-major grid operations | Replace Java geometry/grid callers after parity tests |
| Deterministic random | Java-compatible RNG and state handling | Route real game generation/combat through the Rust RNG |
| Navigation | PathFinder distance maps, routes, first-step and retreat | Golden fixtures for edge cases and live runtime integration |
| Visibility | Recursive ShadowCaster geometry | Port Level-level composition: smoke, grass, blindness, special senses, allies and entity rules |
| Projectiles | Ballistica full ray, collision priority and playable-map bounds | Game-call integration and broader Java golden fixtures |
| Turn scheduling | Canonical \`dungeon-core::scheduler\` with stable IDs and priorities | Connect actor registration/actions, buffs, time compaction and scene lifecycle to the game loop |
| Buffs/shields | Buff metadata, timed detach, counters, shield state and shield damage priority | Integrate attachment to \`Char\`, class-specific effects, UI, save bundles and combat hooks |\n| Character combat | \`hit_resolution\` preserves hit-roll/RNG order; \`combat_math\` contains armor/weapon arithmetic; \`damage\` ports LifeLink sharing, ordered modifiers, immunity/resistance, Champion ceilings, AntiMagic reductions, shields and the HP/deathMarked result | Connect the adapter to \`Char\`; port class/buff lookup, random procs, LifeLink target traversal, death callbacks and versioned save integration |
| Firearms | Typed firearm specification, magazine/reload/recoil state and shot resolution | Add game content/entities, balancing, UI, persistence and Android gameplay integration |
| Pseudo-3D | Projection/inverse mapping and draw-order math in \`dungeon-render\` | Actual renderer, elevation/world snapshots, depth occlusion, lighting, input mapping and performance tests |

A second partial actor scheduler was introduced by parallel work and has been removed. The single canonical scheduler is \`dungeon-core::scheduler\`. Likewise, the single exported shadowcasting implementation is \`shadow_casting.rs\`, and projectile tracing is implemented in \`ballistics.rs\`.

## Migration principles

1. Keep the game playable after every milestone.
2. Port one cohesive subsystem at a time; do not mechanically translate Java syntax into Rust.
3. Preserve deterministic gameplay behavior with golden fixtures and parity tests.
4. Keep simulation state separate from rendering, localization, storage and platform APIs.
5. Define versioned serialization contracts before moving save ownership.
6. Do not delete legacy code while any caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream notices and attribution.

## Phased plan

| Phase | Scope | Current status / exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | SLOC scanner and Rust CI exist; Android/desktop Gradle baseline and app smoke tests still need their own recorded checks. |
| 1 | Utilities, geometry, grid, pathfinding and RNG | Pure Rust implementations and host tests exist; Java golden fixtures and runtime call-site migration remain. |
| 2 | Visibility and projectile rules | ShadowCaster and Ballistica geometry are ported; Level-level visibility composition and complete Java parity fixtures remain. |
| 3 | Actor scheduling and buff foundations | Canonical scheduler, timed/counter buff state and shield processing are ported; actual Actor/Char ownership and action-loop integration remain. |
| 4 | Character/combat rules | Next major target: character state, movement legality, hit/damage resolution, armor/resistance and status interaction. Requires deterministic parity fixtures before switching callers. |
| 5 | Items and content | Move item behavior, equipment, inventory operations and registries behind explicit Rust APIs; retain old saves and content IDs. |
| 6 | Dungeon generation and persistence | Port level generation and versioned save models; round-trip existing save fixtures without data loss. |
| 7 | Rendering and platform boundary | Connect Rust-owned world snapshots to rendering; verify pseudo-3D and classic 2D on Android and desktop. |
| 8 | Legacy retirement and 75% gate | At least 75% Rust production SLOC, all in-scope callers switched, save compatibility, parity tests, platform builds and smoke tests pass. |

## Next migration slice

The current character/combat slice has pure Rust kernels for hit resolution, armor/weapon arithmetic, and the deterministic incoming-damage pipeline. The next step is to map the remaining Java \`Char\` responsibilities and callers, then port character identity/state and movement rules behind explicit adapters:

1. Character identity and tile position, with checked grid access.
2. Port remaining character health transitions and status/property logic; retain the Java Bundle format until a versioned round-trip adapter exists.
3. Connect the Rust hit/damage kernels to the game loop with deterministic Java/Rust fixtures.
4. Port movement/occupancy legality and interaction with pathfinding/line of sight.
5. Port mob/hero-specific combat modifiers after their source conditions are explicitly mapped.

Create golden fixtures from Java before changing any caller. Keep visual feedback, actor scheduling callbacks, localization, sprite state and bundle persistence in adapters until their interfaces are explicitly defined. Do not delete the Java \`Char\` class as part of a first-pass port.

After the character/combat model, move inventory/equipment and dungeon generation/save state. Those are larger sources of maintained production code and are needed to move the migration percentage meaningfully toward 75%.

## Runtime integration gates

Passing host-side Rust CI is necessary but not sufficient. Every subsystem migration must separately demonstrate:

- the game actually invokes the Rust implementation through a narrow, documented boundary;
- deterministic Java/Rust fixture parity for the migrated rules;
- no duplicate source of truth during the transition;
- old save files load and round-trip without data loss;
- Android and desktop Gradle builds succeed;
- app-launch smoke tests pass on supported platforms;
- the production-SLOC report is regenerated on the merged commit.

Do not count a parallel Rust reimplementation as a migrated subsystem until its production callers use it. Do not report 75% until the same measured SLOC scope and all runtime gates agree.

## Build and quality gates

The GitHub Actions Rust workflow runs:

- \`cargo fmt --manifest-path rust/Cargo.toml --all -- --check\`;
- \`cargo test --manifest-path rust/Cargo.toml --workspace --all-targets\`;
- \`cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings\`;
- \`python3 tools/rust_migration_metrics.py\`.

These checks are host-side Rust validation. Android and desktop Gradle builds, device/emulator smoke tests, rendering performance, save compatibility and runtime integration remain separate release gates.

## Pseudo-3D direction

Pseudo-3D is an optional 2.5D rendering presentation. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat and saves remain tile-based. The existing Rust projection crate provides projection and inverse-mapping mathematics, not a finished renderer.

The intended renderer may add tile elevation, stable depth sorting, wall occlusion, shadows, lighting and input mapping. Keep the classic 2D renderer available as fallback and prove that both render modes select the same logical cells and gameplay actions.

See [Pseudo-3D rendering concept](PSEUDO_3D_DESIGN.md) for the projection contract, rendering pipeline, prototype milestones and acceptance tests.
