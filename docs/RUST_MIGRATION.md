# Rust migration roadmap

## Current state

RUST COOL Dungeon is a fan-made fork derived from Shattered Pixel Dungeon. The application still uses the existing Gradle Java runtime. Shared gameplay remains primarily in core, framework utilities remain in SPD-classes, and Android/desktop are the maintained launchers. The unused iOS launcher has been retired from this fork.

The Rust workspace now has a fourth crate, `dungeon-fps`, for the new real-time first-person game runtime. The legacy `dungeon-core`, `dungeon-pathfinding`, and `dungeon-render` modules are still primarily platform-independent kernels; the Java application remains authoritative until runtime adapters switch callers. The new FPS crate is not yet connected to the application.

- **dungeon-core:** safe BArray-style boolean operations; deterministic math; PointI/PointF/RectI geometry; checked grid primitives; Java-compatible RNG and nested random streams; recursive ShadowCaster; Level-level visibility composition; Ballistica projectile tracing and collision rules; actor turn scheduler; timed/counter/shield buff state; character HP/HT/deathMarked state; hit resolution; armor/weapon combat arithmetic; incoming damage processing; firearm state; Mob.chooseEnemy target selection and platform-independent Mob state decisions; shared Blob field evolution and compact snapshots; fire/freezing cell precedence and gas-effect gates; room geometry, graph connections, free-space and angle placement; character movement, interaction, Ally Warp and Vertigo decisions; RegularLevel room-count and mob-limit policies, mob/respawn/destination cell eligibility, item-count and scheduled-loot floor rules; recursive inventory/bag storage, stack merging and equipment iteration.
- **dungeon-pathfinding:** legacy-ordered eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite distance limits, occupied-start handling, retreat/step-back behavior, and the Mob cached-path/approach policy.
- **dungeon-render:** existing oblique 2.5D projection, inverse ground-plane mapping and stable draw ordering. This remains math only, not the first-person renderer.
- **dungeon-fps:** bounded fixed-step clock, continuous horizontal controller with wall collision/slide, yaw/pitch mouse-look, first-person aim-ray generation, automatic-fire cadence, reload timers and recoil recovery. This is an initial simulation foundation; collision raycasting, damage/hit volumes, enemies and the app adapter are not implemented yet.

The Rust modules build and run on the host and are covered by unit tests. They are **not yet the authoritative game runtime**. No Java gameplay implementation has been removed. A parallel Rust implementation is not considered a migrated subsystem until real production callers use it and Java/Rust parity is demonstrated.

## Verified production-SLOC baseline

The latest successful Rust workflow is [run #48398352682](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48398352682), on `main0` commit `1e83ecb0e9c0a406322f39e96c7803f2fbb212df`. Formatting, all workspace tests, Clippy with warnings denied, and the production source-line inventory passed.

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 7,600 |
| Non-Rust production SLOC | 165,776 |
| Total eligible production SLOC | 173,376 |
| Rust share | **4.38%** |
| Interim milestone | **75.00%** |
| Long-term target | **100.00%** |
| Gap to interim milestone | **70.62 percentage points** |

The workflow ran **299 Rust tests**: 253 in dungeon-core, 17 in dungeon-fps, 23 in dungeon-pathfinding, and 6 in dungeon-render. All passed. The same workflow also completed `cargo fmt`, Clippy with `-D warnings`, and the SLOC inventory successfully.

The inventory is the measured baseline for the validated FPS foundation, not evidence that the Rust runtime has replaced Java. The SLOC migration scanner intentionally counts `rust/` but excludes `standalone/`, which is a separate clean-room package rather than a port of the inherited runtime. File counts are descriptive only; they are **not** a migration percentage.

Reproduce the SLOC report from the repository root:

~~~
python3 tools/rust_migration_metrics.py
~~~

The scanner counts non-empty, non-comment-only production lines in the maintained roots: rust, core/src, SPD-classes/src, android/src, desktop/src, and services. It excludes generated code, build output, vendored dependencies, tests, assets, translations, documentation, and inline Rust test modules marked with cfg(test). Keep the same roots and exclusions when comparing future reports.

## What has been ported

| Subsystem | Rust implementation | Remaining work |
|---|---|---|
| Utilities | Boolean-array helpers and deterministic math | Full call-site inventory, parity fixtures, runtime boundary |
| Geometry/grid | Point/rectangle helpers and checked row-major grid operations | Replace Java geometry/grid callers after parity tests |
| RNG | Java-compatible deterministic RNG and nested generator stack | Route actual game generation and combat through Rust |
| Navigation | PathFinder distance maps, shortest routes, first-step and retreat behavior | More golden fixtures and live runtime integration |
| Shadowcasting | Recursive eight-octant ShadowCaster, including range/rounding rules | Compare complete masks against Java golden maps |
| Level visibility | Blindness/shadows, grass transparency for Warden/SoiledFist/GnollGeomancer, shrouding smoke, rounded discoverable regions, Spirit Hawk Eagle Eye, MindVision, MagicalSight, Cleric/non-Cleric Divine Sense, Awareness, character/heap awareness, shared ally vision, revealed areas, and newly seen heaps | Wire the snapshot adapter to real Level/Char/Buff state; compare full masks on representative levels |
| Projectiles | Ballistica line rasterization, collision ordering, soft-solid handling, Level.insideMap outer-ring exclusion and Java-compatible single-cell fallback when the source is on the border | Integrate actual projectile/effect callers and broaden Java golden fixtures |
| Turn scheduling | Canonical scheduler with actor IDs, priorities, delayed scheduling and time compaction | Connect Actor registration/actions, buff scheduling, scene lifecycle and the real game loop |
| Buffs/shields | Buff state, timed detach, counters, shield priorities and damage absorption | Attach to Char, implement class-specific effects, UI and save-bundle integration |
| Character combat | Hit-roll/RNG order, armor/weapon formulas, CharacterVitals, LifeLink share calculation, ordered damage modifiers, immunity/resistance, Champion ceilings, flat reductions, shields and HP/deathMarked result; Hero.attackSkill, Hero.defenseSkill, Hero.damageRoll and Hero.drRoll numeric rules | Connect real Char/Hero callers; move live ring/equipment/talent/buff lookup, random rolls/procs, LifeLink traversal, riposte callbacks, death hooks and save migration |
| Firearms | Typed firearm profile, magazine/reload/recoil state and tile-based shot resolution | Add game content/entities, balancing, UI, persistence and gameplay integration |
| Blob fields | Shared Blob volume, active-area tracking, Java-order diffusion, solid-cell blocking, border exclusion, double-buffer evolution and compact start/length/value snapshot model | Port concrete gas/fire/blob subclasses, terrain effects, cell-flag updates, Actor scheduling and Bundle adapter; add Java golden-map fixtures |
| Elemental Blob effects | Shared Blob fields; fire/freezing precedence; ToxicGas depth-scaled damage and active-cell immunity gate; ParalyticGas active-cell gate and legacy 10-unit duration | Connect cell callbacks to character/buff/terrain adapters and verify full Java golden fixtures |
| Inventory and bags | Recursive bag containers, item stacking/similarity, equipment slots and iteration order, lost-inventory rules, bag cycle prevention and item lookup | Integrate actual Item/Bag/Belongings callers, activation/quickslots, content IDs and Bundle/save compatibility; add Java golden fixtures |
| Room layout | Inclusive room bounds, interior/edge checks, reciprocal neighbour graph, connection limits, entrance/exit rules, door ordering/type changes and legacy Bundle values | Integrate with real level-generation callers and save/load adapters; add full generator golden fixtures |
| Room placement | Builder.findFreeSpace, room-angle calculations and Builder.placeRoom positioning/connection flow; Java rounding and RNG tie/dimension decisions injected through callbacks | Verify placement against full Java generated-layout fixtures and connect the runtime Builder adapter |
| Regular level rules | Room-count adjustments, first-floor and large-floor mob limits, mob/respawn/destination cell predicates, base item count, Dried Rose petals, cached-ration schedule/cap, guide-page chance, lore target floors and spyglass loot truncation | Connect to Java-compatible RNG and room/item adapters; add seeded full-floor golden fixtures and runtime caller integration |
| Regular builder | `setupRooms` classification, weighted room duplication, stable deduplication, two shuffles, jitter and main-path budget; `createBranches` candidate selection, connector creation, retries, branchability rolls and rollback | Connect concrete room subtype descriptors and Java RNG adapter; finish tunnel integration and validate complete seeded generation fixtures |
| Character movement | Chebyshev adjacency, Ally Warp range/priority, interaction eligibility, Vertigo rerolls and previous-position semantics | Connect Char/Level callers, occupancy updates, movement animation, doors, teleport effects and turn spending through one runtime boundary |
| Mob AI target selection | `Mob.chooseEnemy` forced Dread/Terror, aggression, current-target retarget rules, Amok tiers, Ally/Enemy candidate filters, Charm exclusion, canAttack/distance/hero tie-break and AfterImage selection | Connect real Actor/Level/Buff/FOV/PathFinder data; reproduce the temporary Java HashSet iteration order and verify Java/Rust target-choice fixtures before switching callers |
| Mob AI state behavior | Decision kernel for Sleeping, Wandering, Hunting, Investigating, Fleeing and Passive; classic/stealth detection formulas; recent-attacker replacement, large-mob side-step requests and stealth waypoint cycling | Wire Actor/Level/Buff/RNG/pathfinding/scheduler adapters; add Java-vs-Rust golden fixtures for every state and stealth override; switch Mob.act callers only after Android/desktop parity tests |
| Mob path policy | `Mob.getCloser` cached-path reuse/retargeting, path-tail adjustment, adjacent-step handling, blocked-first-step repair in legacy neighbour order, and Hunting/Investigating character-ignoring route selection | Connect actual `Dungeon.findPassable` snapshots, mob-specific passability and movement callbacks; compare full path/cache decisions against Java fixtures before switching callers |
| Pseudo-3D | Projection/inverse mapping and stable draw-order math in dungeon-render | Actual renderer, elevation snapshots, wall occlusion, lighting, pointer mapping and performance tests |

There must be one canonical implementation for each subsystem. Hero combat numeric calculations live in `dungeon-core/hero_combat.rs`; Mob path-cache policy lives in `dungeon-pathfinding/mob_pathing.rs`. The actor scheduler is dungeon-core/scheduler.rs; shadowcasting is dungeon-core/shadow_casting.rs; Level visibility composition is dungeon-core/visibility.rs; projectile tracing is dungeon-core/ballistics.rs; character health/damage is dungeon-core/character_damage.rs; Mob target selection is dungeon-core/mob_ai.rs; room graph rules are dungeon-core/room_layout.rs; room free-space/angle/placeRoom helpers are dungeon-core/room_placement.rs; RegularBuilder setup and branch creation are dungeon-core/regular_builder.rs; RegularLevel generation decisions are dungeon-core/regular_level.rs; shared field simulation is dungeon-core/blobs.rs; elemental cell decisions are dungeon-core/blob_effects.rs; movement predicates are dungeon-core/movement.rs. Duplicate implementations have been removed during integration.

## Migration principles

1. Keep the game playable after every milestone.
2. Port cohesive subsystems; do not mechanically translate Java syntax into Rust.
3. Preserve deterministic behavior with Java/Rust golden fixtures and parity tests.
4. Keep simulation state separate from rendering, localization, storage and platform APIs.
5. Define versioned serialization contracts before moving save ownership.
6. Do not delete legacy code while any production caller still depends on it.
7. Keep Rust safe by default; isolate and justify any future unsafe code.
8. Preserve GPL-3.0-or-later terms, upstream notices and attribution.

## Phased plan

| Phase | Scope | Current status / exit criteria |
|---|---|---|
| 0 | Inventory and reproducible baseline | SLOC scanner and Rust CI exist; Android/desktop Gradle baseline and app smoke tests still need separate recorded checks |
| 1 | Utilities, geometry, grid, pathfinding and RNG | Pure Rust implementations and host tests exist; Java golden fixtures and runtime call-site migration remain |
| 2 | Visibility and projectiles | ShadowCaster, Level-level FOV composition and Ballistica are ported; full Java golden-map coverage and runtime use remain |
| 3 | Actor scheduling and buffs | Canonical scheduler, buff timers/counters and shield processing exist; actual Actor/Char ownership and action-loop integration remain |
| 4 | Character/combat | Hit resolution, equipment arithmetic, damage/health kernels, and deterministic movement/interaction decisions exist; class modifiers and live runtime integration remain |
| 5 | Items and content | Move item behavior, equipment, inventory operations and content registries behind explicit Rust APIs; retain legacy IDs |
| 6 | Dungeon generation and persistence | Port level generation and versioned save models; round-trip existing saves without data loss |
| 7 | Rendering and platform boundary | Connect Rust-owned world snapshots to rendering; verify pseudo-3D and classic 2D on Android and desktop |
| 8 | Legacy retirement and 100% gate | 100% Rust production SLOC; all in-scope callers switched; parity tests, save compatibility, platform builds and smoke tests pass |

## Current FPS migration slice

The new target is not a turn-based game with a faster scheduler. The first real-time Rust slice is `rust/crates/dungeon-fps/`: fixed-step timing, continuous movement, mouse-look, aim-ray generation and real-time automatic-fire/reload/recoil state. It has unit tests in each module. CI verification is required before merge. The next FPS slices are world-space collision/raycasting, hit volumes and damage events, continuously updated enemy behavior, a first-person renderer and the platform input/runtime adapter.

Do not port `Actor.act()`, `Actor.spend()` or the `Hero` tile-action loop as-is into the FPS runtime. Those are legacy turn-based mechanics. Migrate reusable content, room generation, items and persistence through separate neutral specifications and adapters. Keep the Java compatibility runtime until each production caller is switched and verified.

## Next migration slice

The next priority is **runtime integration**, not another isolated utility crate. Pure Rust kernels now exist for hit resolution, damage, health state, visibility, pathfinding, shared blob fields, elemental blob decisions, room layout/placement, RegularBuilder setup/branch creation, inventory/bags, character movement, Mob target selection and Mob state decisions; the application still uses Java. The next milestone should create a narrow, versioned boundary for one complete subsystem and switch actual production callers. For generation, use the descriptor/callback boundary in `regular_builder.rs` to finish tunnel integration and replace the Java builder only after seeded layout fixtures match.

Recommended sequence:

1. Define a versioned runtime adapter for one complete subsystem, with stable character IDs, tile positions, health state and action events.
2. Add Java/Rust golden fixtures for movement legality, Mob target choices and HashSet tie ordering, Mob cached-path repair/retargeting, Hero attack/defense/damage calculations (including Java float order and RNG inputs), blob diffusion, fire/freezing interactions, gas damage, inventory stacking/iteration, room placement/connections, line of sight, hit resolution and damage outcomes.
3. Connect complete operations across one coarse-grained boundary. Avoid a JNI crossing for every small calculation.
4. Switch one production caller path at a time, retaining the Java implementation as a rollback adapter until parity and Android/desktop smoke tests pass.
5. Then connect the new inventory/bag model to real Item/Belongings callers, then move remaining item behavior and dungeon generation/save state; these are still major sources of maintained production logic needed to reach 100%.

The existing character_damage module deliberately leaves class/buff lookup, random AntiMagic/ArcaneArmor rolls, LifeLink target traversal, bleed conversion, proc callbacks, death hooks, UI and Bundle persistence in the application adapter. The Mob target-selection and state-behavior modules likewise consume resolved Actor/Level/Buff/FOV/PathFinder/RNG facts and return decisions; they do not own live registries, scheduler calls, sprite effects or save state. The Java Mob callers remain authoritative until adapters and golden fixtures prove full parity.

## Runtime integration gates

Host-side Rust CI is necessary but insufficient. Every subsystem migration must separately demonstrate:

- real production callers invoke the Rust implementation through a documented boundary;
- deterministic Java/Rust fixture parity for the migrated rules;
- no competing source of truth remains active;
- old save files load and round-trip without data loss;
- Android and desktop Gradle builds succeed;
- app-launch smoke tests pass on supported platforms;
- the production-SLOC report is regenerated on the merged commit.

Do not count a Rust reimplementation as a migrated subsystem until its production callers use it. Do not report 100% until the same measured SLOC scope and all runtime gates agree.

## Build and quality gates

The GitHub Actions Rust workflow runs:

- cargo fmt --manifest-path rust/Cargo.toml --all -- --check;
- cargo test --manifest-path rust/Cargo.toml --workspace --all-targets;
- cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings;
- python3 tools/rust_migration_metrics.py.

These are host-side Rust checks. Android and desktop Gradle builds, device/emulator smoke tests, rendering performance, save compatibility and runtime integration remain separate release gates.

## Pseudo-3D direction

Pseudo-3D is an optional 2.5D rendering presentation. The authoritative world remains a 2D integer grid; movement, collision, line of sight, pathfinding, turn scheduling, combat and saves remain tile-based. The current Rust projection crate provides projection and inverse-mapping mathematics, not a finished renderer.

A future renderer may add tile elevation, stable depth sorting, wall occlusion, shadows, lighting and input mapping. Keep the classic 2D renderer available as fallback and prove that both render modes select the same logical cells and gameplay actions.

See PSEUDO_3D_DESIGN.md for the projection contract, rendering pipeline, prototype milestones and acceptance tests.
