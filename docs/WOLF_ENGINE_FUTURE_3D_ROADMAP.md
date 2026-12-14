# Wolf Engine — future native 3D roadmap

**Recorded:** 2026-12-14  
**Status:** Owner-approved direction to investigate; individual implementations, dependencies, numeric tuning and release gates remain experimental.  
**Immediate priority:** stability and bug fixes in the existing game. Large engine work is a separate track; no requirement to remove 2D now.

## 1. Vision

Evolve Wolf Haven from a hybrid Shattered Pixel Dungeon campaign / Rust FPS into a self-contained, Android-first hardcore 3D game on its own Rust engine. Reward aggressive, skilled play and meaningful risk rather than frustrating controls or technical instability. Keep the retro-horror/bodycam aesthetic, procedural dungeon exploration, town, quests, vehicles and the owner's wolf viewmodel identity. Preserve working features and save compatibility throughout the migration.

## 2. Baseline and boundaries

- The current Rust workspace contains seven crates: dungeon-core, dungeon-pathfinding, dungeon-render, dungeon-fps, dungeon-android, dungeon-audio and dungeon-audio-android. Extend working systems rather than replacing them blindly.
- Rust owns much of the FPS simulation, geometry generation, movement, projectile queries, AI and audio. Java/LibGDX still owns campaign behavior and GLES context/buffer lifecycle. Preserve one graphics context.
- The current map is largely a single XY grid with floor/ceiling heights and stair profiles. The inn's upper floor uses a separate map slice, not overlapping physical floors.
- World geometry is revisioned; door panels already update separately, but other terrain changes can rebuild the entire mesh.
- Read [AGENTS.md](../AGENTS.md), [renderer roadmap](FPS_3D_RENDERER_CONTEXT_AND_ROADMAP.md), [migration notes](RUST_MIGRATION.md), [experimental features](EXPERIMENTAL_FUTURE_FPS_FEATURES.md), [2D/3D persistence](2D_3D_CAMPAIGN_PERSISTENCE_AND_FPS_REGRESSION_TASK.md) and [jump/chasm design](FPS_JUMP_AND_CHASM.md) before implementation. Verify actual source and CI; older documents may describe historical branches.

## 3. Engine development tracks

| Track | Proposed capability | Initial proof |
| --- | --- | --- |
| Spatial world | Chunked meshes, frustum culling, streaming, spatial indexing, local rebuilds and revisions | Compare small region updates with full world rebuilds |
| Vertical geometry | Multiple surfaces per XY, genuine stacked floors, basements, bridges, balconies, shafts, stairs, elevators | Small isolated two-storey test map |
| Physics | Bounded dynamic bodies, contacts, moving platforms, vehicles and physical props | Deterministic platform and prop tests |
| Destruction | Stable object IDs, material/state transitions, independent prop meshes, bounded debris, later structural support graphs | Opt-in Surface grocery prop experiment ([issue #633](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/633)) |
| Graphics | Better lighting, shadows, fog, reflections, optional day/night cycle, GPU/CPU budgets | Profile on Android; scalable quality settings |
| Asset pipeline | OBJ/MTL preservation, glTF/GLB and skeletal animation exploration, cached meshes, wolf hand poses | One imported model with correct materials and transforms |
| Audio | Spatial sound, occlusion, environmental acoustics and lifecycle safety | Reuse current Rust audio crates; compare against baseline |
| Concurrency | Bounded worker jobs for mesh preparation, navigation, baking and resource decoding | Main-thread deterministic state commits; stale-result rejection |
| Diagnostics | CPU/GPU frame times, allocations, memory, JNI volume, mesh uploads, thermal behavior | Reproducible p50/p95/p99 measurements at identical settings |
| Game core | Rust-owned entities, world generation, inventory, quests, NPCs, shops, combat and saves | Migrate one vertical slice with legacy parity |

Candidate modules (provisional, not a mandate): world_chunks, spatial_index, vertical_world, dynamic_collision, moving_platform, elevator, destruction, materials, debris, structural, resource_jobs, profiler, entity_state and save_migration.

## 4. Elevators and true vertical traversal

Elevators are a flagship experiment. Start with one fictional test building on Surface, then consider hotel, archive, underground laboratories, mines and other future locations. The goal is real movement through a shaft, not a disguised floor teleport. The existing legacy staircase/inn layout remains unchanged until the new representation proves safe.

### First prototype

- Two vertically overlapping walkable floors, one shaft, one elevator cabin/platform with stable ID and bounded travel.
- Rust owns the state machine: idle at landing, opening, doors open, closing, moving, arriving and fault/stopped. Requests are debounced and queued; one authoritative fixed-step clock drives movement.
- Cabin carries grounded actors consistently using platform displacement. Camera interpolation must follow that displacement; collision must agree with the rendered platform and doors. Boarding, exiting and jump interactions must not cause clipping, tunneling or unintended fall transitions.
- Doors cannot open away from a valid landing; movement is inhibited while doors are open; obstructed doors reopen or stop. Shaft boundaries, safe recovery, and existing chasm logic are explicit. No permanent trapping on save/load, pause/resume or mode changes.
- The prototype is isolated and opt-in, with debug reset and no campaign progression dependency. Use a separate revisioned dynamic mesh rather than rebuilding the city each tick. Android forwards button intent and presents Rust state only.
- Later ideas: call buttons, floor selection, audio/lighting feedback, freight elevators, power outages as fictional gameplay, and enemy navigation between landings. These are optional follow-ups, not part of MVP.

### Verification

Test calls from both floors, repeated requests, door obstruction, boarding at rest, carrying actors, jumping, collision at shaft edges, camera stability at 30/60/120 FPS input traces, interruption, app background/resume, reset and save/load policy. Verify no regressions in stairs, falling, town travel or legacy save indices. Measure frame spikes and JNI traffic on the target Android device.

## 5. Hardcore combat direction — WOLF RAGE (working name)

Inspired by ULTRAKILL's aggressive risk/reward philosophy, not a copy of its assets or exact mechanics. In-game melee uses the equipped weapon to parry a telegraphed enemy attack, opening a short counterattack opportunity. Successful timing is deterministic, not randomly defeated by RPG stats. Failure creates vulnerability; movement remains responsive. Explore perfect parry rewards, limited health recovery, optional projectile reflection, and chains against enemies only after a reliable melee MVP. Use readable audio/visual cues, optional haptics and restrained hit-stop; keep mobile controls accessible.

Previous discussion suggested 180 ms parry window, 80 ms perfect window, 1.5x/2x counterattack, up to 5% health reward and 450 ms recovery penalty. These are untested tuning hypotheses, not approved balance. Reuse existing enemy windup/stagger and fixed-step systems; preserve weapon/ammo/inventory behavior, boss progression and damage event ownership. Add deterministic regression tests for timing boundaries, duplicate input, cooldown, interrupted attack, multiple opponents and variable render cadence.

## 6. Destructible environment

Begin with opt-in decorative props in the fictional Surface grocery, preserving merchants, quests, exits and normal gameplay. Independent meshes and bounded cosmetic debris precede chunk-level geometry changes. Synchronize rendering, collision, visibility and navigation; use stable identities and atomic state updates. Later experiments may investigate authored partial fractures, wall sections and simplified support graphs. Full arbitrary fracture and structural collapse are separate research questions, not guaranteed mobile capabilities. See issue #633 for the detailed acceptance criteria.

## 7. Technology exploration (not dependency approval)

- Rayon or a small bounded worker pool for independent data tasks.
- Rapier 3D as a candidate for dynamic-body experiments; retain simple existing controller/collision if faster and safer.
- hecs or existing entity storage; benchmark before migrating.
- glTF/GLB for asset import and animation workflows.
- wgpu/Vulkan only as isolated future backend investigations; current GLES3 stays supported. Vulkan is not automatically faster, and a new backend is not a prerequisite for native 3D gameplay.

Review Android ABI/API compatibility, workspace MSRV, dependency licenses, build size, determinism and profiling before adoption. Avoid a big-bang rewrite.

## 8. Migration gates

1. **Stability first:** fix FPS crashes, frame pacing, quest/boss pickups, inventory and chasm regressions; Rust and Android CI plus physical-device checks.
2. **Modular foundations:** spatial indexing, chunk mesh revisions, diagnostics, bounded jobs, vertical geometry and moving-platform experiments behind flags.
3. **Gameplay parity:** all intended quests, items, bosses, shops, floor transitions, seed generation and saves available reliably in 3D; maintain regression fixtures and old-save migration.
4. **3D-first:** make 3D the preferred/default experience only after parity and usability validation. Keep 2D fallback while necessary.
5. **Native game state:** incrementally migrate remaining Java campaign ownership to Rust, eliminating duplicated state through versioned contracts. Java/Android remains the thin platform and graphics host where beneficial.
6. **Standalone Wolf Engine:** decide whether to retire 2D only after verified parity, stable Android performance, recoverable saves, and explicit owner approval. Review inherited licenses and asset attribution; a rewrite does not erase upstream obligations.

## 9. Engineering rules for every stage

Rust-first, small independent PRs, no placeholders in enabled gameplay, no breaking stable save indices or JNI contracts without a versioned migration. Experimental flags default off. Profile before/after on the same device/settings; do not claim device performance from CI alone. Run cargo check, cargo test and Android builds; add failure-path and determinism tests. Prefer correctness and predictable frame time over feature count. Do not merge unverified engine experiments into the stable branch.

This roadmap captures the owner's future direction and the design discussion on 2026-12-14. It does not assert that elevators, destruction, parrying, chunk streaming or the full Rust migration have already been implemented.
