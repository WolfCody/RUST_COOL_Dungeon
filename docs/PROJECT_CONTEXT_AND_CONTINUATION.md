# Project Context and Continuation Guide

> **READ THIS FIRST before continuing autonomous work.** This is the durable project hand-off document. It records the product direction, architecture boundaries, verified implementation state, important PR history, known limitations and next work. Update this file whenever a major subsystem changes or a milestone is verified. Do not rely on an old chat transcript as the source of truth.

**State snapshot:** 2026-12-10  
**Reference branch:** `main0`  
**Reference commit when this snapshot was written:** `e098b916541c964aecaf6f70d15f7ae4f8effe0b`  
**Target platform:** Android only  
**Primary implementation direction:** Rust-owned real-time FPS simulation with a GLES3 renderer hosted by the existing Android/LibGDX application.

The live branch may advance after this snapshot. Always fetch the current `main0` head and current CI runs before making code changes.

Owner-proposed experimental features (not implemented or scheduled): [Experimental future FPS features](EXPERIMENTAL_FUTURE_FPS_FEATURES.md). Consult these after current stability and migration priorities; they do not supersede the continuation plan.

---

## 1. Product direction and non-negotiable goals

RUST COOL Dungeon is an independent fan-made Android game project evolving from a Shattered Pixel Dungeon codebase into a fast, hardcore, real-time first-person dungeon shooter.

The intended experience includes:

- Continuous first-person movement and aiming; no turn-based player/enemy action queue in the FPS mode.
- Bodycam-like camera motion, perspective, a shared radial fisheye lens treatment, restrained retro-horror post-processing and tactile weapon feedback.
- A coherent low-poly 3D world containing original terrain materials, props, item piles, chests, enemies and bosses.
- Preservation of the original campaign identity: seed, depth, branch, generated map, progression and recognizable gameplay content.
- Recovery and migration of the original game's content systems: enemy families and unique abilities, bosses, items, traps, plants, blobs, special rooms, transitions, loot and campaign interactions.
- Rust-first gameplay implementation. The interim Rust production SLOC goal is at least 75%; the final goal is 100% of maintained production SLOC except clearly documented unavoidable Android/platform glue.

Do not equate a high Rust SLOC percentage or a successful compile with a completed migration. A subsystem counts as migrated only when the Android production path actually uses the Rust implementation and behavior/parity tests pass.

The project must remain buildable and playable after each milestone. Prefer complete, well-defined vertical slices and preserve rollback boundaries until parity is verified.

## 2. Critical architecture decision: preserve the original seeded campaign

**Never regenerate a campaign floor merely to display it in 3D.** The active original Java `Dungeon` and `Level` remain the source of truth for the existing campaign until Rust generation has proven exact parity.

The established path is:

1. The original campaign generator creates the floor using its existing seed and Java-compatible random stream.
2. `FpsLevelSnapshot.captureCurrentFloor()` reads the already-generated active floor. It copies the tile IDs and collision mask and captures the campaign identity (`Dungeon.seed`, `Dungeon.depth`, `Dungeon.branch`), player cell/health, selected live mobs, item heaps and backpack data.
3. `RustFpsBridge` transfers the snapshot once to `dungeon-android`.
4. The Rust runtime creates the collision/raycast state and builds a cached `WorldMesh` from the copied original tile IDs.
5. `FpsGpuRenderer` uploads the Rust vertex stream to GPU meshes and renders the world using a perspective camera and depth buffer.
6. When the player exits FPS mode, selected player/mob state is synchronized back to the original campaign objects. Killed original mobs must still complete through their original death hooks (including XP, loot and badges).
7. On a floor transition, the original `InterlevelScene` generates the next floor. The one-shot FPS hand-off flag is consumed after generation and the new floor is snapshotted into FPS mode again.

This is a **seed-preserving adapter**, not yet a Rust replacement for all dungeon generation.

### Seed semantics

- `dungeon-core::dungeon_seed` ports the seed-code conversion/formatting and Java-compatible text-hash rules. These methods have Android JNI callers through `DungeonSeed`.
- Parsing and formatting a seed is not the same as porting the complete floor generator.
- Do not replace the Java generator until deterministic golden fixtures prove parity for the same seed, depth, branch and challenge flags: room graph/bounds, tile map, doors/transitions, traps/plants/blobs/custom tiles, mob classes/positions, generated loot and final RNG stream state.
- The fastest safe conversion is to mesh the existing `Level.map` directly. Do not roll a second RNG stream to build the visual copy.

### Floor identity and Chasm/fall hand-off

Each live `FpsLevelSnapshot` now retains the exact generated Java `Level` object it captured, in addition to `Dungeon.seed`, `Dungeon.depth` and `Dungeon.branch`. Before refreshing tile, collision, Mob or Heap data, `isCurrentFloor()` checks object identity and all three campaign identity fields. A same-sized next floor is never accepted as an update to the old Rust session.

When the original `Chasm.heroFall()` requests `InterlevelScene.Mode.FALL`, it notifies the active campaign FPS scene. The old Rust session is handed off without restoring the player's pre-fall position, the original `InterlevelScene` still owns fall damage/destination/seed progression and floor load, and its existing one-shot transition hook starts a fresh FPS snapshot after the next original floor is ready.

Walking and enemy pathing still treat pits as blocked. The deliberate [FPS jump and chasm hand-off](FPS_JUMP_AND_CHASM.md) uses a separate airborne capsule, preserves original landing effects, and never enables ordinary walking into the void.


### Current world conversion boundary

- `dungeon-render::world_mesh::build_grid_mesh` generates triangle geometry for floors, ceilings, walls/boundaries, height transitions, chasms and selected low-poly tile props.
- Original terrain IDs and collision flags remain authoritative for gameplay.
- The current campaign adapter supplies uniform walkable floor/ceiling heights (documented baseline: floor 0.0, ceiling 2.8). Chasms and selected special tiles have distinct presentation, but complete stair/ramp/multi-storey elevation metadata and matching collision/AI/physics are not done.
- The cached world mesh is re-uploaded when its revision changes, not transferred in full every frame.

Detailed specification: [Seed Preservation and 3D Levels](SEED_PRESERVATION_AND_3D_LEVELS.md).

### Surface driving branch

See [the Wolf Haven court](SURFACE_MOTOR_COURT.md) and [the vehicle controller](SURFACE_VEHICLE_DRIVING.md). This separate, non-combat surface session does not regenerate dungeon floors or change campaign progression. Surface layout, steering, collisions, camera, vehicle mesh and engine sound are Rust-owned; Java presents localized touch controls and forwards platform input/audio lifecycle.

## 3. Runtime and renderer ownership

### Rust gameplay/runtime ownership

The FPS session in `rust/crates/dungeon-android/src/fps_runtime.rs` owns the real-time session state and calls into the Rust gameplay/render crates. The established design includes:

- Bounded fixed-step simulation (120 Hz) for continuous player/enemy movement.
- Grid collision, camera yaw/pitch, aim rays and movement/bodycam presentation state.
- Weapon cadence, ammo, reload/bolt timing, recoil and muzzle-flash events.
- Hitscan and occlusion using the Rust grid DDA query.
- Enemy perception/continuous behavior, attack timing and health/damage updates.
- Rust-owned field inventory snapshot/state and flashlight toggle.
- World mesh generation, revision tracking and the GPU-ready viewmodel/world data.

The Rust simulation is the authority while an FPS session is active. The legacy campaign still owns the original floor generation, long-term campaign/save state, original actor objects and legacy callbacks until those systems are deliberately migrated.

### Android / LibGDX responsibilities

The active Android renderer runs inside the application's existing LibGDX EGL context. Do not create a competing EGL context or independently own the Android Surface from JNI.

The current division is:

- Java/LibGDX owns Android lifecycle, input collection, HUD/widgets and the GLES3 command backend.
- `FpsGpuRenderer.java` configures cameras, GPU meshes, depth/culling state, framebuffer/post-process and submits draw calls.
- Rust produces authoritative simulation state and model/world vertex data through coarse-grained JNI calls.
- The static world mesh is copied/uploaded on creation and only refreshed on a world-mesh revision change.
- The world and enemy meshes render with perspective/depth. The foreground AK/Black-Wolf-arm viewmodel uses its own pass: preserve depth testing and disable back-face culling only for that close foreground pass when needed by mixed source winding.
- The retro fisheye/post-process is shared by the rendered world and viewmodel; HUD overlays remain sharp.

**Important:** the GLES3 renderer is real and integrated, but GL command submission is still Java/LibGDX. Do not describe the renderer as a fully Rust-native GLES backend. Moving GL commands into Rust is a separate later milestone.

Detailed specification: [GPU Renderer Design](GPU_RENDERER_DESIGN.md).

## 4. DDA rule: gameplay raycaster stays

The old CPU DDA *screen-column presentation path* has been replaced by the active GLES3 perspective/depth renderer.

The Rust DDA query in `dungeon-render::raycast` is still required for gameplay: hitscan, wall occlusion and line-of-sight. It must not be deleted as part of presentation cleanup.

Only retire a legacy method when no active production caller uses it. Before removing any JNI method, search all Java/Kotlin/Rust call sites and tests. Never remove collision, LOS or hitscan math just because the renderer no longer draws DDA columns.

## 5. Camera, weapon and audio baseline

- The AK-102 and Saiga-12 viewmodels use independent low-poly OBJ assets. Their receiver, bolt and magazine parts are animated separately; the imported Black Wolf camo sleeves/forearms/paws and the under-handguard tactical flashlight share the same model transform. The former unverified third-party firearm OBJ/MTL/GLB asset was removed from the Android asset tree.
- The rifle, Black Wolf arms and light must share the same camera/model transform. The bodycam composition is lower-right/lower-centre and exposes the weapon's broad side; avoid an edge-on rifle.
- The Rust flashlight state drives a directional light cone whose position/direction should follow the mounted lamp lens and local axis.
- Movement bob should follow actual post-collision velocity. Camera sway/roll/impact are presentation signals and must not change movement, collision or hitscan.
- Keep the established retro low-resolution target, fog, palette quantization, dithering/grain, vignette/scanlines and fisheye coherent. Do not casually change its look while fixing viewmodel integration.
- The weapon audio path has a native optional Android backend with a LibGDX fallback. Keep API-level/device fallback behavior intact when changing audio.

The precise visual framing still requires physical Android-device confirmation; CI compilation cannot verify how the model looks on the user's phone.

## 6. Enemy and boss content: what 23 archetypes mean

The source inventory contains **77 concrete ordinary/variant/quest/boss Mob candidate classes** outside the `npcs/` subtree, and the current Java adapter explicitly maps all 77 into **23 low-poly visual archetype IDs**. The exact class-to-ID table and counting scope are recorded in [Mob Archetype Coverage](MOB_ARCHETYPE_COVERAGE.md). This is source-name registry coverage, not proof that every unique behavior or model is restored.

The current mappings cover families including:

1. Rats and similar small beasts.
2. Snakes.
3. Gnolls and variants.
4. Crabs.
5. Bats.
6. Bees.
7. Brutes, armored statues and golems.
8. Skeletons, wraiths and ghouls.
9. DM-series machines.
10. Slimes, Goo and acidic variants.
11. Mimics.
12. Piranhas.
13. Scorpions.
14. Eyes and floating wisps.
15. Thieves and bandits.
16. Elementals.
17. Necromancers, shamans and warlocks.
18. Guards, monks, seniors and succubi.
19. Fungal/rot creatures.
20. Crystal guardians, spires, pylons and statues.
21. Demons and tormented spirits.
22. Named bosses (Dwarf King, Tengu, Yog and Yog fists).
23. Swarms and spinners.

The stable mapping is in `FpsLevelSnapshot.enemyVisualKind(Mob)`; Rust consumes the numeric visual kind and uses compact procedural low-poly proxies.

**A visual archetype is not a restored original enemy implementation.** Most of these are proxy meshes/profile families, not imported unique models, skeletal animation or complete per-class scripts. Unique boss phases, ranged attacks, summons, status effects, defenses, resistances, movement rules and death behavior still need an explicit per-class migration plan.

### Current safety bounds and synchronization

- At most 32 living enemy mobs are transferred to one FPS session. The adapter selects the nearest candidates to the hero/spawn cell; unselected actors remain in the original campaign.
- Up to 64 visible item heaps are snapshotted.
- The Java snapshot retains original `Mob` references in the same order as the Rust enemy snapshot. Preserve this stable ordering/identity contract.
- The scene now reconciles player/selected-mob positions and HP with original campaign objects during the active FPS session and before leaving. Rust-caused deaths use original campaign death hooks. Do not silently delete original actors or bypass loot/XP.
- Original cell-entry effects are invoked through `Level.occupyCell(hero)`; this is not a full port of all turn-based actor/buff ticks.
- Unknown or modded mob classes must keep a generic fallback; never drop them due to an unmapped class name.

**Next enemy work:** first build a complete registry/inventory of every concrete original Mob class and its key behavior (movement, target selection, attack types/range, wind-up, cooldown, status effects, summons, immunities, drops, boss stages). Then implement distinct Rust profiles/abilities and Java/Rust golden fixtures. Improve visual silhouettes/meshes/animation independently from gameplay so presentation work does not substitute for behavior migration.

### Live original cell-entry callbacks (merged PR #388)

The FPS scene now tracks the continuous player movement segment and visits each newly crossed tile cell. For every newly entered cell it invokes the original Java `Level.occupyCell(hero)` callback instead of reimplementing the legacy cell-effect rules in Rust.

This reuses the original campaign logic for tile-entry effects such as traps, plants, webs, water/grass interactions, wells and doors. After callbacks, the adapter copies the current original `Level.map`, collision flags, player HP/position, selected Mob references and nearby item heaps back into the Rust FPS session through one coarse-grained JNI campaign-snapshot operation. A changed map/collision snapshot rebuilds the cached Rust WorldMesh and increments the mesh revision; Android only re-uploads the changed geometry.

Before invoking a legacy callback, Rust-owned player and selected-mob state is copied into the original campaign actors. Rust-killed original mobs are finalized through `Mob.die(hero)`, preserving normal XP, loot, badge and death callbacks. The stable original `Mob[]` reference order is retained across the synchronization boundary.

Explicit limits:
- The callback restoration is driven by cell entry. It does not recreate every original per-turn `Actor.act()`, buff tick, hunger/regen tick, or all campaign scheduler behavior in FPS mode.
- The FPS actor snapshot remains bounded to the original selected 32 Mob references and 64 visible heap records. New mobs spawned after session creation are not automatically added to the stable Rust actor registry yet.
- The original Java Level remains authoritative for tile effects and campaign progression. This does not port every trap/plant/blob/item implementation to Rust, nor does it replace the Java seed generator.
- Device-level play testing is still required for traps that teleport/fall/transition the Hero, chained cell effects, and boss/quest interactions.

## 7. Items, props and original gameplay features

Current state and boundaries:

- The world mesh supports original terrain IDs plus selected materials for grass, water, embers, traps, entrances/exits, pedestals and wells. Some passable pedestal/well tiles have low-poly geometry without changing collision.
- Up to 64 campaign heaps are snapshotted as compact records and rendered as low-poly props/piles/chests/remains.
- The Rust FPS session has an `Inventory`/field-pack model and receives a snapshot of the active campaign backpack.
- The backpack is currently a session copy/adapter, not a complete bidirectional campaign inventory replacement. Do not claim that picking up, buying, using, equipping, dropping and saving every original item works in FPS mode.
- Heaps/chests need interaction callbacks into original or migrated item/action logic. Traps, plants, blobs, doors, quest objects, special-room puzzles, ranged effects and boss mechanics must be ported in coherent subsystems.
- Preserve unknown item IDs and legacy save fields during future versioned-save work. Never silently discard save data.

A useful migration sequence is: snapshot schema → Rust data model → interaction/action command → original campaign callback or verified Rust equivalent → save/parity tests → only then retire the old caller.

## 8. Important source files and where to look

| File | Responsibility |
|---|---|
| `core/.../fps/FpsLevelSnapshot.java` | Read-only capture of live campaign level, seed/depth/branch, mob/item/backpack snapshots and visual mob mapping |
| `core/.../utils/RustFpsBridge.java` | Java/JNI contract, one frame step, world mesh transfer/revision and Rust session lifecycle |
| `core/.../scenes/RustFpsScene.java` | FPS scene lifecycle, touch input/HUD, campaign hand-off and sync back |
| `core/.../scenes/InterlevelScene.java` | Original next-floor generation and one-shot transition back into FPS mode |
| `core/.../scenes/FpsGpuRenderer.java` | LibGDX GLES3 cameras, meshes, depth, post-process, enemy/item/viewmodel draw calls |
| `core/.../utils/DungeonSeed.java` | Public seed conversion API; native Rust implementation is behind JNI |
| `rust/crates/dungeon-android/src/fps_runtime.rs` | Android FPS session, frame snapshot, JNI runtime and world mesh ownership |
| `rust/crates/dungeon-render/src/world_mesh.rs` | Grid-to-triangle world geometry and tile materials/props |
| `rust/crates/dungeon-render/src/raycast.rs` | Gameplay DDA queries; retain for hitscan/occlusion/LOS |
| `rust/crates/dungeon-render/src/viewmodel.rs` | Low-poly weapon viewmodel mesh processing and animation data |
| `docs/SEED_PRESERVATION_AND_3D_LEVELS.md` | Seed/campaign/3D bridge specification |
| `docs/GPU_RENDERER_DESIGN.md` | GLES3 renderer contract and rendering limitations |
| `docs/RUST_MIGRATION.md` | Rust migration scope, source metrics and parity gates |
| `docs/VISUAL_STYLE_GUIDE.md` | Mandatory art direction |
| `docs/ASSET_ATTRIBUTION.md` | Asset provenance/licensing status |

The paths above omit the common package prefix for readability; use repository search if a path changes.

## 9. Recent important PR history

These PRs describe the implementation sequence and should be reviewed before recreating work:

- [PR #366 — Android GLES3 perspective world renderer](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/366): cached Rust tile mesh, floor/ceiling/boundary geometry, perspective/depth rendering, procedural low-poly enemies and model-space weapon/wolf-paw GPU mesh.
- [PR #368 — bodycam horizontal camera offset](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/368): sends the Rust camera offset along camera-right to keep world and viewmodel aligned.
- [PR #369 — AK-102 bodycam, flashlight and backpack](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/369): black weapon finish, attached paws, light and initial Rust inventory snapshot/UI.
- [PR #370 — integrated bodycam/flashlight/backpack follow-up](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/370): follow-up integration.
- [PR #374 — expose AK-102 side profile](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/374): adjust viewmodel yaw so the broad side remains visible.
- [PR #375 — Rust FPS bridge reconciliation](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/375): unify flashlight and backpack state contract, one frame-step JNI flow and renderer structure.
- [PR #377 — unify AK-102 transform and restore viewmodel draw](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/377): reconcile bodycam pose and GPU draw path.
- [PR #376 — latest AK-102/backpack reconciliation](https://github.com/WolfCody/RUST_COOL_Dungeon/pull/376): reconcile the current scene/renderer/JNI contract and preserve restored terrain/vault mappings.

These PRs were merged into `main0` as of the snapshot date. Confirm exact merge commits and current branch history before assuming any old PR branch is still a safe base. Do not merge stale branches or overwrite newer `main0` changes.

## 10. Validation gates

Run from repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
./gradlew :android:assembleDebug
```

CI workflows currently include Rust checks (format, workspace tests, Clippy and migration metrics) and Android debug APK build (JDK/SDK/NDK, Rust Android targets, JNI libraries and APK verification).

**Status at the reference snapshot:** Rust CI run #710 on `e098b916541c964aecaf6f70d15f7ae4f8effe0b` failed at `cargo fmt --check`; tests/Clippy/metrics were skipped after that failure. The reported formatting diff was a trailing comma after a block-valued match arm in `rust/crates/dungeon-render/src/viewmodel.rs` near the `MeshPart::Paws | MeshPart::Flashlight` arm. Android build run #532 for the same commit was still in progress when checked. Do not report this baseline as green. Re-query Actions for the newest head and confirm every gate on the exact candidate commit.

CI does not replace physical-device checks. Still required:
- Verify AK-102 bodycam framing, Black Wolf arm attachment, muzzle placement and light cone on the target Android phone.
- Verify campaign seed/depth/branch and level transitions across multiple floors.
- Exercise enemy combat/death synchronization and ensure original XP/loot callbacks fire.
- Exercise heaps/backpack and verify no campaign item/save loss.
- Profile frame time, thermal behavior, memory and battery on low/mid-tier Android devices.

## 11. Ordered continuation plan

Proceed autonomously in small, independently verifiable commits/PRs. Do not stop for approval between routine technical milestones, but do not merge unverified changes or make destructive changes to `main0`.

### Stage A — Stabilize the current renderer/runtime baseline
1. Fetch latest `main0`, PRs, branch heads and Actions. Use the current branch head, not the reference SHA above.
2. Fix formatting and compilation errors exactly, without masking lints or weakening CI.
3. Verify the single `RustFpsBridge.step()`/JNI contract and the 551-float frame-state layout (or update this document when the ABI intentionally changes).
4. Verify one active GLES3 draw path for world, enemies, items and foreground weapon. Remove only truly unused presentation APIs; preserve gameplay DDA.
5. Run Rust format/tests/Clippy/metrics and Android APK build. Reconcile any newly discovered CI issue before broad feature additions.

### Stage B — Make seed-preserving 3D campaign levels complete
1. Add stable, versioned level snapshot records for per-cell floor/ceiling elevation, water/pit/grass, doors, traps, plants, blobs, heaps, custom tilemaps and room/region material identifiers.
2. Add deterministic golden fixtures keyed by seed/depth/branch/challenge flags. Verify that a renderer change does not change the original map or campaign identity.
3. Implement real height-aware mesh, collision and navigation as one feature (not cosmetic mesh-only offsets). Support stairs, ramps, bridges, chasms and vertical transitions.
4. Add actual material/prop geometry for all original terrain/room categories, keeping original tile IDs and action semantics authoritative.
5. Verify repeated entry/exit and next-floor transition; never reroll a seed to create the 3D mesh.

### Stage C — Restore enemy/boss gameplay and presentation
1. Inventory every concrete ordinary, variant, quest and boss Mob class in the Java source.
2. Build a registry with stable IDs and explicit unknown-class fallback; do not rely only on loose simple-name substring checks.
3. Port behavior in groups: locomotion/navigation, perception/target selection, melee/ranged attacks, telegraphs/cooldowns, shields/resistances, status effects, summons and death/loot semantics.
4. Add per-class Java/Rust golden tests and campaign synchronization tests.
5. Replace generic visual proxies progressively with distinct low-poly silhouettes, imported/rigged models and animation where useful. Bosses require unique silhouettes and their gameplay phases, not merely the heavy profile.
6. Preserve the 32-enemy transport bound until scaling, identity mapping and frame-time tests justify a versioned larger capacity.

### Stage D — Restore all campaign features

See [FPS campaign pickup and the key journal](FPS_CAMPAIGN_PICKUP.md) before touching quest pickups or boss exits.
1. Interact with heap/chest props through real action commands and the original campaign callbacks or verified Rust item logic.
2. Port traps, plants, blobs, doors, secret/special rooms, quest logic, environment damage and status effects.
3. Connect pickups, inventory stacking, use/equip/drop, containers, shops and save persistence with versioned schemas.
4. Test every transfer path for no duplication/loss, stable item identity and backward-compatible saves.

### Stage E — Rust migration and visual/performance polish
1. Continue cohesive Rust production migrations behind coarse-grained JNI boundaries.
2. Recalculate production SLOC with `tools/rust_migration_metrics.py` on each reported milestone.
3. Keep Java only for Android lifecycle/LibGDX/platform APIs and compatibility adapters that have documented active callers.
4. Consider a Rust GLES command backend only after the current Java/LibGDX GLES3 baseline is stable.
5. Profile on real Android hardware before increasing resolution, light count, particles or mesh budgets.
6. Recheck licensing/provenance for every redistributed model/audio asset before release.

## 12. Working rules for future contributors/agents

- Read this file plus the linked seed, renderer, migration, visual-style and asset-attribution documents first.
- Fetch the latest repository state before edits. Do not assume remembered PR branch names or stale SHAs are current.
- Work on a focused branch and submit reviewable PRs against `main0`. Keep the main branch usable; never force-push or overwrite user changes.
- Preserve campaign seed, depth, branch, map, live actor identity, loot and save data.
- Preserve Java-compatible random draw order when comparing generation behavior.
- Keep rendering data separate from authoritative gameplay and campaign semantics.
- Keep gameplay DDA for hitscan/LOS/collision even though the GPU renderer replaces CPU DDA columns.
- Preserve Android API/device fallback paths for audio and rendering.
- Unknown mobs/items/custom content must fail safe or use an explicit fallback, never disappear silently.
- Do not call a proxy mesh, placeholder profile, snapshot or visual adapter a fully restored gameplay feature.
- Tests must cover behavior, not merely data shape or successful compilation.
- Update this document after every significant merged milestone with commit/PR references, measured status and outstanding limits.

**North-star acceptance test:** the same campaign save and seed opens in the first-person GLES3 world with the same floor layout, terrain, progression, relevant mobs and loot; the player can traverse and fight through the floor; original campaign rewards and state survive returning to campaign mode; and every next floor remains the same seeded campaign while the FPS presentation continues.

---

## 13. Verified continuation addendum — 2026-12-10

This addendum supersedes the older CI snapshot and records the recovered state after PRs #379–#398. Keep the historical notes above for context, but use this section and a fresh Actions query when continuing.

### Exact repository and validation state

- Reference branch: `main0`.
- Current `main0` head verified after merge of PR #398: `6d120f0fa2c499b1f098cacfd18121c0df32bca0`.
- Rust checks workflow #762 passed on tree commit `0b07a6eaea3e7ee7fff33691defe05513b9f1a3c`: `cargo fmt --check`, the full Rust workspace tests, Clippy with warnings denied, and the Rust migration metrics step all completed successfully.
- Android build workflow #587 for the same source tree failed at `:core:compileJava`: two Java source files declared the same fully qualified `com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene`. The stale duplicate was under the incorrect source root `core/src/main/java/com/shatteredpixeldungeon/scenes/`; the canonical active source remains under `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/`. PR #403 removes only the stale duplicate. APK/JNI verification in #587 was skipped; require a fresh successful Android build on PR #403 before calling the APK verified.
- PR #398 (campaign snapshot rustfmt signature) is merged. The failed Rust check #760 was only the exact rustfmt difference in `fps_runtime.rs`; it was repaired and the subsequent #762 run is green.
- PR #403 removes the obsolete duplicate `RustFpsScene.java` source that broke Android build #587. The canonical active FPS scene is retained; the PR must pass Android CI before merge.
- Do not carry forward the older run #710 / #532 baseline as the current CI status.

### Recovered completed implementation — do not recreate

- PR #366 delivered the active Android GLES3 perspective/depth renderer, cached Rust world-mesh data and procedural low-poly enemy/world/viewmodel GPU meshes.
- PRs #368–#377 reconciled bodycam camera offset, AK-102 side-on view, wolf paws, flashlight cone, backpack snapshot, GPU draw order and the Rust/Java frame bridge.
- PR #379 created this durable continuation guide and refreshed the README architecture description.
- PR #382 audited the Mob source tree: 96 files under the Mob directory comprise 77 concrete ordinary/variant/quest/boss candidates, 16 NPC-package files, and 3 base/tool files. All 77 candidates are mapped into visual IDs 1–23; unknown classes keep visual kind 0. See `MOB_ARCHETYPE_COVERAGE.md`.
- PR #388 is the merged campaign cell-entry bridge (PR #386 was its earlier iteration): continuous FPS movement invokes the original `Level.occupyCell(hero)` callbacks and reconciles changed terrain, collision, selected mobs and heaps back into the live Rust session. Rust-killed original mobs still complete through their normal `Mob.die(hero)` hooks.
- PR #392 records the cell callback integration. PR #393 adds the operator portrait. PRs #394–#396 reconcile the bounded woodland sleeve mesh and repair its regression test. PR #397 groups the campaign sync payload into `CampaignSyncSnapshot`; PR #398 applies the exact rustfmt signature.
- Important rollback lesson: the prototype PR #258 replaced the original application entry point with a synthetic 12×12 arena and one dummy enemy; PR #260 restored the original Dungeon entry point. Never replace the real campaign start/save/generator with a synthetic demo map as a production migration.

### Seed-preserving world conversion — current contract

- The original Java campaign generator remains authoritative. `FpsLevelSnapshot.captureCurrentFloor()` clones the currently active `Level.map`, collision/pit mask and selected actor/item state, and records `Dungeon.seed`, depth and branch.
- The Rust runtime builds `WorldMesh` directly from those original tile IDs. This is already the fast seed-preserving conversion path: existing generated campaign map → Rust triangle mesh → GLES3 GPU mesh. It does not reroll or regenerate a floor to display it in 3D.
- Seed-code parsing/formatting and Java-compatible UTF-16 hash semantics exist in Rust; that is not yet a fully parity-tested Rust floor generator.
- The current bridge supplies uniform floor height 0.0 and ceiling height 2.8 for ordinary walkable cells. Chasms and selected tile props have distinct geometry, but complete per-cell elevation, stairs/ramps, vertical traversal, and matching collision/navigation are still outstanding.
- Never replace the Java generator until deterministic golden fixtures prove equivalent room graph, tile map, transitions, trap/plant/blob/custom-tile placement, mob spawns, loot and final RNG state for the same seed/depth/branch/challenges.

### Enemy and boss state — distinguish visuals from gameplay

- The Java mapping covers the 77 audited concrete Mob candidates with 23 visual IDs. The Rust renderer has corresponding distinct low-poly procedural silhouette branches and `enemy_config_from_snapshot` provides family-specific baseline movement/size/attack-timing/damage profiles (with the legacy fast/heavy profile overrides).
- The core Rust `EnemyBrain` is still a shared real-time state machine: Idle, Investigating, Chasing, WindingUp, Recovering and Dead. It currently resolves one generic telegraphed attack event. The 23 IDs/profiles do **not** mean that 77 original scripts, projectiles, status effects, summons, resistances, movement exceptions or named boss phases have been restored.
- At most 32 selected living enemies and 64 heap snapshots enter one FPS session. Original Java Mob references are kept in stable order; do not change the snapshot order/count without a versioned JNI contract and tests. Newly spawned mobs are not dynamically registered into the active Rust session yet.
- Next enemy milestone: inventory source behavior class-by-class; separate melee, ranged/projectile and special-ability events; start with verified ranged classes; then add status effects/summons/boss phases with Java/Rust golden fixtures and original death/loot synchronization.

### Renderer and DDA cleanup state

- The active path is `RustFpsScene` → `RustFpsBridge` → `dungeon-android` Rust runtime for simulation/state/mesh data → `FpsGpuRenderer` for GLES3 commands in the existing LibGDX EGL context.
- The CPU DDA screen-column presentation path and JNI column-transfer path are already absent from the active sources. Repository code searches returned no `nativeCastColumns`, `drawRoom` or `drawFloorAndCeiling` symbols; `RustFpsBridge` transfers the cached world mesh and does not pass screen-column buffers.
- **Keep** `dungeon-render::raycast::GridRaycaster`: it remains gameplay math for hitscan, wall occlusion and enemy line-of-sight. Do not remove or rewrite it as part of renderer cleanup.
- The Rust frame-state contract is 551 floats. The regression test in `fps_runtime.rs` pins the current indexes, ending with the 32-slot backpack snapshot. Update Java and Rust together only when intentionally changing this ABI.

### Ordered next work

1. Re-query Actions on the exact current `main0` head and finish Android APK/JNI verification before adding broad changes.
2. Preserve this GLES3 path; do not attempt a second EGL context or replace the real campaign entry point.
3. Extend the read-only level snapshot with versioned per-cell elevation/region/material metadata and deterministic snapshot fixtures. Implement height-aware mesh, collision and navigation together; do not add visual-only stairs that the player cannot traverse.
4. Build the concrete Mob behavior registry from actual source behavior. Keep the 23 visual registry separate from gameplay ability IDs. Add ranged/projectile events and first verified ranged enemy vertical slice before porting every special ability.
5. Add dynamic actor registration for mobs spawned after FPS session creation, preserving stable identity and safe bounds.
6. Continue original item/heap/trap/plant/blob/quest interactions and bidirectional inventory/save synchronization through explicit adapter contracts.
7. Re-run the Android build on PR #403 and verify the APK contains the expected Rust JNI libraries; fix any next Android compile/package error without weakening CI.
8. Recalculate Rust production SLOC only from the current commit. Treat the metric as source-volume evidence, not proof that gameplay parity is complete.

### Measured Rust production SLOC baseline — 2026-12-10

The latest fully successful Rust-check metric step available in the recovered history is workflow **#762** on source commit `0b07a6eaea3e7ee7fff33691defe05513b9f1a3c`. Its `tools/rust_migration_metrics.py` output reports:

| Production source | Non-empty, non-comment-only lines |
|---|---:|
| Java | 169,211 |
| Rust | 14,730 |
| Non-Rust total | 169,211 |
| Total | 183,941 |

**Measured Rust share: 8.01%.** The interim 75% milestone is still 66.99 percentage points away; 100% remains the final target. Do not infer a higher percentage from the number of migrated subsystems or PRs. This report is a source-volume metric, not proof of behavioral parity or production integration. Re-run the script on the exact candidate commit before every future percentage claim.

---

## 14. Latest follow-up after documentation recovery — 2026-12-10

This section is the latest operational state after documentation PRs #400, #404, #405 and #407 were merged.

### Current branch and documentation

- Current `main0` head at this check: `39c031aa490a73afc9f7b275638759edcabd3323`.
- PR #400 merged the verified continuation addendum into this document.
- PR #404 merged the measured 8.01% Rust SLOC baseline.
- PR #405 reconciled `FPS_GAMEPLAY_DESIGN.md` with the implemented GLES3 renderer and clarified the current generic melee AI limit.
- PR #407 reconciled `RUST_MIGRATION.md`: the JNI state is 551 floats, DDA column transfer is removed, the original campaign snapshot is the active production path, and the metric baseline is 8.01%.
- These were documentation-only merges. They do not include the duplicate Java source fix described below.

### Android duplicate-class fix — validated on branch, not merged

- Mainline Android workflow #587 failed at `:core:compileJava` because both `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/RustFpsScene.java` and the stale `core/src/main/java/com/shatteredpixeldungeon/scenes/RustFpsScene.java` declared the same fully qualified class `com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene`.
- The focused fix removed only the stale file from the incorrect source root, retaining the canonical current scene under `com/shatteredpixel/shatteredpixeldungeon/scenes/`.
- The fix branch is `fix/remove-duplicate-rust-fps-scene-20261210`, commit `f40b6dea3b951b0d7755a3ecbf297d7aa4902f3a`. PR #403 was closed unmerged by repository owner `WolfCody` at `2026-12-10T07:14:57Z`. Do not reopen or recreate this PR without explicit direction from the repository owner.
- Importantly, Android Actions #591 on that branch completed successfully: `Build Android debug APK`, `Verify APK output and Rust JNI libraries`, and `Upload Android debug APK` all passed. This proves the deletion resolves the Android compilation/packaging failure on that branch.
- The stale duplicate still exists on `main0` at the head above, because PR #403 was not merged. Therefore mainline Android #587 remains the last verified mainline Android result, and the duplicate-class fix must not be described as merged.
- Before broad gameplay work, resolve this source-tree regression with the repository owner and rerun Android build/ABI packaging checks on the resulting mainline candidate.

### Current validated gates

- Rust checks #762 passed format, workspace tests, Clippy and migration metrics on source commit `0b07a6eaea3e7ee7fff33691defe05513b9f1a3c`.
- Android build #591 passed on fix-branch commit `f40b6dea3b951b0d7755a3ecbf297d7aa4902f3a`; this is not a `main0` build.
- Mainline Android build #587 failed on the duplicate Java class and did not reach APK/JNI verification.
- The last measured Rust share remains 8.01% on the exact #762 metric commit. Recalculate after any code merge; the deletion of a Java duplicate changes the denominator.

---

## 15. Current mainline continuation — 2026-12-10 (supersedes older PR/CI notes)

### Mainline and verified merges

- The source duplicate that caused Android #587 is now fixed in `main0`. PR #403 was reopened with repository-owner approval and **merged** on 2026-12-10 as `85bce3180c56b532f5274cb33098a6a99184b46a`. It removes only the stale `core/src/main/java/com/shatteredpixeldungeon/scenes/RustFpsScene.java`; the canonical `com.shatteredpixel.shatteredpixeldungeon.scenes.RustFpsScene` remains.
- Android workflow #591 on the deletion fix commit passed APK compilation, Rust JNI library verification and artifact upload. Mainline Android validation was then triggered again on later commits.
- PR #411, `feat(fps): restore DM100 ranged magic-bolt attack`, was merged by repository owner `WolfCody` on 2026-12-10 as merge commit `d87c8964ba450c9424656bc17ccc654936ed9dcd`.
- The merged PR adds `docs/MOB_BEHAVIOR_INVENTORY.md`, a source-inspected behavior inventory for DM100, Warlock, Shaman variants, Eye, Scorpio, DM200, DM201 and Necromancer. Read it before implementing the next Mob vertical slice.
- Latest observed `main0` head at this context update: `433a6a049b81bfdcd926b91205236ff430a1d56b`. Fetch branch head again before subsequent code edits.

### DM100: first class-specific ranged attack slice

- Java `FpsLevelSnapshot.enemyProfile(Mob)` now assigns gameplay profile **3** only to the exact `DM100` class. Its procedural visual archetype remains **9** (DM machines).
- The existing five-integer Mob snapshot is unchanged. The 551-float frame-state ABI, stable Mob identity order, 32-enemy transport cap, 64-heap cap and seed/campaign adapters are unchanged.
- Rust adds `EnemyAttackStyle::{Melee, MagicBolt}`; the telegraphed attack event preserves the style and the shared damage event preserves `FpsDamageKind::{PlayerFirearm, EnemyMelee, EnemyMagicBolt}`.
- DM100 profile 3 currently uses sight=10 cells, maximum ranged attack distance=7 cells, 1.0-second wind-up, 0.9-second recovery and deterministic 7 damage. At close range it falls back to a melee-style event. A lost LOS or changed target cancels the wind-up.
- Rust checks workflow on merge commit `d87c8964ba450c9424656bc17ccc654936ed9dcd` passed formatting, the full Rust workspace tests, Clippy and the migration metric step (workflow #772, run ID `48496711769`).
- The first implementation is intentionally **not full DM100 parity**. The original Java `hit()` accuracy/RNG and 3–10 damage distribution are not yet ported; 7 is a deterministic placeholder. Electrical resistance modifiers, exact `Ballistica.MAGIC_BOLT` path semantics, visible traveling bolt/projectile collision, zap particles/audio/animation and original Java death badge/failure callbacks remain outstanding. The completed event currently applies damage when the telegraph expires; do not call it a fully animated projectile.
- Keep the generic health/shield damage pipeline. Add electric resistance as a typed modifier through that pipeline rather than branching around target health.

### Latest measured Rust migration baseline

The successful Rust checks on the PR #411 merge commit `d87c8964ba450c9424656bc17ccc654936ed9dcd` ran the production source-line inventory and reported:

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 14,793 |
| Non-Rust production SLOC | 168,680 |
| Total eligible production SLOC | 183,473 |
| Rust share | **8.06%** |
| Interim milestone | **75.00%** |
| Gap to interim milestone | **66.94 percentage points** |
| Final target | **100.00%** |

The earlier 8.01% measurement on `0b07a6e` remains historical only. Recalculate on the exact candidate commit before future percentage claims. Source-volume share does not establish behavioral parity.

### Android validation status at this update

- The Android build workflow triggered for PR #411's feature head `948142f8d1f66d21d9760e20e91ea187136f0c0c` and the new mainline run for merge commit `d87c8964...` were still in progress at the time of this documentation update. Re-query Actions; do not claim the latest DM100 APK/JNI package is verified until `Verify APK output and Rust JNI libraries` succeeds on mainline.
- The previous Android fix-branch run #591 did pass, and the stale duplicate is now merged out of main.

### Next gameplay priorities

1. Complete DM100 original hit/RNG, electric damage modifier, exact magic-bolt path, visible projectile and audio/VFX integration.
2. Extend the shared typed attack-event system to Warlock and the Red/Blue/Purple Shaman variants, then implement Degrade, Weakness, Vulnerable and Hex as explicit timed effects.
3. Implement Scorpio's projectile path, close-melee fallback, keep-distance behavior and Cripple effect.
4. Implement Eye's charged beam as a multi-target line event with charge/recovery/cooldown, terrain destruction and damage reduction while charging.
5. Implement DM200/DM201 gas fields as typed area/terrain events with cooldowns and stationary/threatened rules.
6. Implement Necromancer-owned summons only together with dynamic Rust actor registration, minion identity/ownership, heal/adrenaline events and death cleanup.
7. Preserve the original generated campaign map/seed, stable Mob refs, death/loot hooks and the gameplay `GridRaycaster`. Do not touch the GLES3 renderer or widen the JNI ABI without a separately versioned, tested contract.

---

## 16. Rust syntax recovery after PR #413 — 2026-12-10

### What happened

- Repository owner `WolfCody` merged PR #413 (`feature/ak102-realistic-light-muzzle-audio-recoil-20261210`) after the DM100 slice. That PR improved the AK-102 muzzle/audio/recoil path, but also introduced duplicated/incomplete Rust fragments in two files.
- Mainline Rust checks #774 on merge commit `916ac5ec9d42dae6790d0245bb9233207c14ea19` stopped at parsing before tests:
  - `rust/crates/dungeon-audio-android/src/audio_engine.rs`: an incomplete `.playback_rate(playback_rate)` builder chain was followed by a second `let playback_rate` declaration.
  - `rust/crates/dungeon-render/src/viewmodel.rs`: `convert_imported_ak_to_ak102` had two nested duplicate function openers.
- The first fix attempt also removed duplicate muzzle-socket copy and duplicate viewmodel test output-buffer declarations that rustfmt surfaced in the same file.

### Focused repair merged

- PR #415 (`fix(rust): repair audio and AK102 viewmodel syntax after PR #413`) was merged by owner `WolfCody` on 2026-12-10 as `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- The fix retains the intended Kira `PlaybackRate(f64)` and gain expression, one AK-102 conversion function, one muzzle-socket metadata copy and one test output buffer. The AK-102 audio/mesh/recoil improvements from PR #413 are not reverted.
- Rust checks #776 passed on fix PR head `6ec3859ab1ea8ad614292a7021d045e6dadf15e8`; mainline Rust checks #777 also passed on merge commit `b8b1770d857a905b584ababd0a3100e9bbf28741`. Both passed formatting, the full workspace tests, Clippy and migration metrics.
- Mainline Android build #611 (run ID `48497678383`) was still in progress at the time of this documentation update. Do not claim the post-PR-415 APK/JNI package is validated until its APK build, JNI-library verification and upload steps all succeed. Android build #609 on the fix branch is an earlier candidate run; use #611 for mainline verification.

### Current authoritative state and metric

- Mainline head at this update: `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- Latest successful mainline Rust inventory: workflow #777, run ID `48497678372`, exact merge commit `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- Production source inventory: 14,793 Rust lines, 168,680 Java/non-Rust lines, 183,473 total; Rust share **8.06%**, gap to 75% interim milestone **66.94 percentage points**.
- PR #403 duplicate scene deletion, PR #411 DM100 special-attack slice, PR #413 AK/audio improvements, PR #414 durable docs and PR #415 syntax repair are all merged. Re-query PRs/Actions before later work because the owner may merge additional changes independently.

### Shaman status effects — source behavior and delivered baseline slice

Source inspection confirms more precise Shaman semantics than the family summary above:
- All Shaman variants spend 1 second on a `MAGIC_BOLT` zap, roll NormalIntRange 6–15 damage, and on a successful hit apply their subclass debuff with 50% chance.
- Red Shaman applies Weakness for 20 seconds; Blue applies Vulnerable for 20 seconds; Purple applies Hex for 30 seconds.
- The base Shaman damage type is `EarthenBolt`, distinct from melee. Preserve a distinct magic damage kind rather than treating these as DM100's electrical bolt.
- The original `Char.attack` math shows Weakness on the attacker reduces outgoing damage to 67%; Vulnerable on the defender multiplies post-armour incoming damage by 1.33; Hex reduces attacker accuracy to 0.8. These are source-specific rules and should be ported with matching fixed-step durations and tests, not guessed from their names.
- `VaultShaman` selects one of five debuff types and serializes that type: 0/1 Weakness, 2/3 Vulnerable, 4 Hex. Preserve the chosen type across campaign snapshot/re-entry if VaultShaman behavior is migrated.
- Delivered after this inventory was written: baseline Shaman/Warlock typed magic attack events and the four real-time player debuff timers (Weakness, Vulnerable, Hex, Degrade). Rust-to-Java exit synchronization is wired; PR #508 adds the reverse entry snapshot so any supported campaign timers already active on the Hero continue from their remaining time in FPS. Keep rendering/audio separate from simulation and avoid widening the five-field JNI Mob record for ability details.
- Warlock's Degrade differs: it reduces effective upgrade levels of owned/equipped items for 30 seconds. In the current session-local FPS inventory, this needs an explicit item-level parity adapter before being represented as a generic weapon-damage penalty.

---

## 17. Final Android verification after PR #415 — 2026-12-10

This section supersedes the pending Android status in section 16.

- Current `main0` head at this check: `d99d03c8066c85f3969731f1484bcc92eb15da73` (documentation PR #416 merge commit).
- Mainline Android build workflow **#611** (run ID `48497678383`) completed successfully on code merge commit `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- All Android gates passed: JDK/SDK setup, compile SDK/build-tools/NDK install, Rust Android targets, cargo-ndk, `Build Android debug APK`, `Verify APK output and Rust JNI libraries`, and `Upload Android debug APK`.
- Verified artifact: `rust-cool-dungeon-debug-apk`, 41,285,169 bytes, available until 2026-12-24. Treat it as a CI debug build artifact, not a release-signed package or physical-device runtime certification.
- Rust checks **#777** (run ID `48497678372`) passed formatting, the full Rust workspace tests, Clippy and migration metrics on the exact same code merge commit `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- The merged PR #415 syntax repair restores valid source in `audio_engine.rs` and `viewmodel.rs` without reverting the intended AK-102/audio/muzzle/recoil additions from PR #413.
- PR #416, which added section 16 and updated the Rust migration baseline, was merged by owner `WolfCody` as `d99d03c8066c85f3969731f1484bcc92eb15da73`.

### Follow-up parity details — baseline Shaman/Warlock slice delivered

Use the original source semantics in [MOB_BEHAVIOR_INVENTORY.md](MOB_BEHAVIOR_INVENTORY.md):
- Shaman variants use a one-second `MAGIC_BOLT` zap; successful hit rolls 6–15 damage with a 50% debuff chance. The damage source is `EarthenBolt`, distinct from DM100's `LightningBolt`.
- Red: Weakness 20s (attacker's outgoing damage multiplier 0.67).
- Blue: Vulnerable 20s (defender's incoming damage multiplier 1.33 after armour).
- Purple: Hex 30s (attacker accuracy and defender evasion rolls each receive a 0.8 multiplier).
- VaultShaman stores a random type 0–4 in its Bundle: 0/1 Weakness, 2/3 Vulnerable, 4 Hex. Preserve this selected identity across campaign/FPS snapshots before claiming VaultShaman parity.
- Hex now increases deterministic FPS projectile spread by 1.25; this is an explicit gameplay approximation for reduced accuracy, not exact legacy hit-probability/evasion parity.
- Per-enemy deterministic random streams cover the baseline damage/status rolls; equivalence to the shared Java campaign RNG call sequence when actors interleave remains a parity check.
- The typed `EarthenBolt`/`MAGIC_BOLT` damage path and timed effect state are delivered for baseline Shaman/Warlock profiles. Continue with exact Java hit/RNG sequencing, source-class spell-path collision, visible projectile/particles/audio, and VaultShaman's stored variant. PR #508 imports pre-existing Weakness/Vulnerable/Hex/Degrade timers on FPS entry.

### Current verified completion gates

- Rust checks #777: success on `b8b1770d857a905b584ababd0a3100e9bbf28741`.
- Android build #611: success on the same code merge commit; APK artifact and all Rust JNI libraries verified and uploaded.
- Current Rust SLOC baseline remains 14,793 Rust / 183,473 total = **8.06%** on that exact code merge commit. The documentation-only merge to `d99d03c` does not change production SLOC.
- The CI debug APK does not replace device smoke testing, rendering/thermal profiling, camera calibration or a play-through of the seeded campaign.

---

## 18. Recovered PR archaeology and authoritative engine state — 2026-12-10

This section consolidates the older implementation sequence checked directly against merged PRs and the current source tree. It supplements the detailed contracts above; it does not replace them.

### Verified implementation sequence

- **Seeded generation foundations — PRs #85, #88, #91 and #96.** PR #85 added seeded procedural room generation in the separate `standalone/` prototype; #88 made those generated floors traversable in its standalone GameState; #91 added RegularBuilder branches. PR #96 ported a bounded set of `RegularLevel` rules into `dungeon-core` (room-count adjustments, mob/respawn eligibility, item counts and selected progression/loot rules). These are real Rust foundations, but they are **not** a complete replacement for the live Android Java `Dungeon` / `RegularLevel` generator. The PR #96 adapter deliberately accepts sampled RNG values/lazy callbacks to preserve Java random draw order.
- **FPS simulation — PRs #106, #126, #143 and #153.** #106 established fixed-step Rust FPS movement, camera, weapon cadence/reload/recoil and aiming. #126 made Android the supported application target and introduced the Android first-person direction. #143 added the continuous enemy brain (Idle, Investigating, Chasing, WindingUp, Recovering, Dead). #153 joined controller, weapon, hitscan, enemy AI and health into one transactional `FpsRuntime`.
- **Important production-entry-point lesson — PRs #258 and #260.** #258 was a synthetic 12×12 arena experiment with a dummy enemy, not the original campaign. #260 restored the original `ShatteredPixelDungeon` application entry point. Never replace the live campaign launcher/generator with a synthetic arena as a migration shortcut.
- **Active Android 3D renderer — PRs #366 and #368–#377.** #366 delivered the GLES 3.0 perspective/depth world renderer in the existing LibGDX EGL context and a cached Rust tile-to-triangle world mesh. The follow-up PRs aligned the bodycam camera, AK-102 viewmodel, wolf paws, flashlight, backpack snapshot and frame/JNI bridge. This is an active Android GPU-rendering path, not merely a wall-column pseudo-3D demo.
- **Enemy visuals and campaign interaction — PRs #382 and #388.** #382 audited 77 concrete non-NPC top-level Mob candidates against 23 procedural visual archetypes. #388 connected crossed-cell movement to the original `Level.occupyCell(hero)` callback and reconciled changed terrain, collision, selected Mob states and Heap snapshots back into Rust.
- **Campaign transition and class-specific attacks — PRs #409 and #411.** #409 preserved the exact Java Level/seed/depth/branch identity across original Chasm/`InterlevelScene` floor transitions. #411 added the first class-specific ranged attack slice for DM100, while explicitly leaving its original accuracy/RNG, full projectile and electrical resistance parity outstanding.
- **Latest repairs and validation — PRs #415 and #417.** #415 repaired Rust syntax regressions introduced by #413 without reverting the intended AK-102/audio work. #417 recorded successful Android and Rust CI results and the source-verified Shaman behavior target.

### Seed-preserving 3D conversion: what is active now

The fast conversion route is already implemented and should remain the default:

1. The original Android campaign generator creates the floor with its original Java-compatible seed and RNG sequence.
2. `FpsLevelSnapshot.captureCurrentFloor()` captures the currently active Java `Level.map`, collision/pit state, player/Mob/Heap snapshots, and `Dungeon.seed`, depth and branch. The snapshot is bound to that exact `Level` object.
3. Rust builds a cached `WorldMesh` from the captured tile IDs; `FpsGpuRenderer` uploads/draws it through GLES3.
4. When campaign cell effects change terrain/collision, the adapter reconciles one snapshot and the mesh is rebuilt only when its revision changes.
5. On an original floor transition, Java `InterlevelScene` remains responsible for generating/loading the next floor; a fresh FPS snapshot is created for that floor.

**Do not regenerate a floor just to display it in 3D.** The current route converts the already-generated map and preserves its seed identity. The Rust seed parser/hash and PR #96 rule port are not yet a full, golden-tested replacement for every legacy floor-generation RNG call. The `standalone/` generator is not the active Android campaign generator.

### Current renderer and geometry boundaries

- GLES3 perspective/depth rendering is active inside the app's existing LibGDX EGL context. Rust owns simulation, ray queries and cached mesh data; Java/LibGDX submits GLES commands. Do not create a second EGL context or replace the real campaign entry point.
- The ordinary walkable-cell mesh currently receives floor height **0.0** and ceiling height **2.8** from the Android adapter. Chasms and selected props have special geometry, but full per-cell elevation, traversable stairs/ramps, vertical collision and navigation parity are still incomplete.
- The old CPU DDA screen-column presentation/JNI transfer was removed before this continuation. A fresh source audit found no active `nativeCastColumns`, `drawRoom` or `drawFloorAndCeiling` path in `RustFpsScene`, `RustFpsBridge` or the Android Rust entrypoint. Do not create a cleanup patch for code that is already absent.
- Keep `dungeon_render::raycast::GridRaycaster` in Rust. The current FPS runtime still uses it for wall distance and enemy LOS/occlusion; it is gameplay math, not the retired screen renderer.

### Mob coverage interpretation

- The audited **77** count is the non-NPC top-level source-file candidate list, not a count of every concrete Java type declared inside those files. Nested concrete Shaman colour variants (`Shaman.RedShaman`, `Shaman.BlueShaman`, `Shaman.PurpleShaman`) are declared inside `Shaman.java`, not separate files. They must be mapped explicitly as visual kind **17**; the current continuation fix adds these names to `enemyVisualKind(Mob)`.
- The 23 IDs are procedural low-poly visual families, not 77 restored original scripts. The continuous FPS brain still has a shared movement/perception/telegraph state machine and only a small number of class-specific attack profiles. Ranged projectiles, per-class status effects, summons, resistances, boss phases and full death/loot parity remain separate work.
- Preserve the current snapshot limits (32 selected enemies, 64 heap records), stable Mob reference ordering, five-integer Mob record and 551-float state contract unless a separately versioned bridge change is necessary and tested.

### Exact CI baseline recovered from Actions

- Code commit `b8b1770d857a905b584ababd0a3100e9bbf28741`: Android build #611 passed APK compilation, Rust JNI library verification and artifact upload; Rust checks #777 passed formatting, workspace tests, Clippy and migration metrics.
- Documentation-only PR #417 subsequently advanced `main0` to `214c1f2feb4d1e2f306c1a6f5f9185354659fec4`; it did not change production code or the measured 8.06% Rust source share.
- The nested-Shaman visual-kind fix is being prepared as a separate source PR. Do not call it merged or CI-green until its own workflow steps pass.

## Android landscape, FPS projection and HUD readability fix (2026-12-10)

Work is being tracked on `fix/android-landscape-hud-lighting-20261210`, based on `main0`. Keep this work isolated until device validation is complete.

### Non-negotiable visual direction
- Preserve the existing gritty low-poly retro-horror art direction, palette, textures, intentional bodycam fisheye/lens warp, pixelation, nearest-neighbour upscale, vignette and overall rendering character.
- Do not redesign the graphics or replace the visual style. Lighting-only adjustments must remain restrained: slightly softer/wider flashlight, more usable falloff, a little more ambient readability, and reduced excessive dither amplitude while retaining visible retro grain.
- Do not remove or flatten the stylized post-processing.

### Findings and implementation
- `AndroidLauncher` is the main activity. The manifest now declares `sensorLandscape` and handles `keyboardHidden|orientation|screenSize|screenLayout` changes. The secondary missing-native handler is also landscape-locked.
- `AndroidPlatformSupport.updateDisplaySize()` no longer consults the legacy `SPDSettings.landscape()` toggle; it always requests `SCREEN_ORIENTATION_SENSOR_LANDSCAPE`.
- The FPS renderer is Java/LibGDX GLES3, not a Rust framebuffer implementation. Rust supplies gameplay state and mesh buffers; Java creates the off-screen RGBA framebuffer with a depth attachment.
- `FpsGpuRenderer.render()` reads current LibGDX surface dimensions every frame, recomputes an aspect-adapted low-resolution target, recreates the framebuffer when dimensions change, and updates both world and weapon perspective cameras with the current aspect. The FBO constructor's depth flag recreates the Z attachment together with the colour target. The existing 100-degree horizontal bodycam FOV conversion is intentional and must not be casually changed; it preserves the authored camera look while deriving the vertical FOV from aspect.
- Lighting shader adjustments are intentionally small: ambient floor raised from 0.16 to 0.20; flashlight cone widened and softened; useful range extended to 9–11 world units with gentler attenuation. Retro dither amplitude reduced from 0.035 to 0.018; palette quantization, grain, scanlines, lens warp and vignette remain in place.
- `RustFpsScene.FpsFrameLayer` uses a 360px virtual-height scale for HUD font size, health panel offsets, button outlines, crosshair thickness, backpack panel spacing and touch-stick travel radius. Action-button drawing remains unconditional during the active FPS frame path; the Noosa pointer areas continue to use the same proportional rectangles as the visible buttons.

### Validation still required
- Run Rust formatting/tests/clippy and Android Gradle debug APK build on the exact branch head.
- Confirm the Android toolchain/NDK targets available in CI before claiming Android Rust cross-compilation.
- Device-test on an actual landscape Android phone: cold launch, app background/restore, rotation sensor changes, framebuffer resize, touch hitboxes, death/restart, flashlight on/off and visibility in dark corridors.
- Check HUD text and button placement on both 16:9 and wider/taller landscape aspect ratios. If touch coordinates differ due to Noosa's virtual coordinate conversion, fix both visual rectangles and PointerArea rectangles together.
- Do not merge until CI and device validation are green. The repository's style guide remains authoritative.
## FPS viewmodel, landscape and multitouch correction (2026-12-10)

- AK-102 and Saiga-12 share local +X as stock-to-muzzle in Rust model space. Rust exports the selected mesh; FpsGpuRenderer.buildWeaponModelMatrix() applies the final world transform. Map local +X directly to camera-forward. Lower-right placement is a separate camera-right/camera-up translation and must not skew barrel aim.
- Recoil rotates local forward/up axes around camera-right. The world-space model matrix is passed once through weaponCamera.combined; do not apply a second camera view transform to model-space vertices.
- Android orientation is enforced by the merged manifest and AndroidLauncher onCreate/onResume. SPDSettings.landscape cannot request portrait. Intermediate portrait resize events are ignored until landscape dimensions arrive; FPS HUD and GLES3 renderer do not build portrait aspect ratios.
- RustFpsScene is inserted at the front of Game.inputHandler's LibGDX InputMultiplexer. It captures complete touch sequences so inherited Noosa UI cannot steal FPS input. RELOAD, WEAPON, PACK and weapon-light hitboxes use the same normalized top-left bounds as HUD drawing; no extra Y inversion is applied.
- Movement, look and fire use separate pointer indices. When a second pointer temporarily owns look while the fire pointer remains held, look returns to the fire pointer's latest position when the second finger lifts. onPause/onResume clear all active and held states.
- Validation requires Rust formatting/tests/Clippy and Android APK build, followed by physical-device checks of aim alignment, orientation, move/look/fire multitouch, all HUD buttons, cancellation and pause/resume. CI cannot confirm visible camera alignment or physical touch feel.

## FPS landscape HUD/touch scale follow-up (2026-12-10)

- Keep the existing dark low-poly retro-horror art direction, palette, texture treatment, lens warp, pixel upscale and restrained post-processing unchanged.
- The Android manifest and platform orientation override are already fixed on `main0`: `AndroidLauncher` uses `sensorLandscape`, configuration changes include orientation/screen size/layout, and `AndroidPlatformSupport.updateDisplaySize()` always requests `SCREEN_ORIENTATION_SENSOR_LANDSCAPE`.
- The GLES3 renderer already derives its low-resolution target and camera projection from the current LibGDX surface aspect on each frame; its depth-enabled framebuffer is recreated when target dimensions change. Keep the established horizontal bodycam FOV and fisheye look.
- The renderer's light-only adjustments on `main0` are deliberately modest: ambient floor 0.20, softer/wider flashlight cone, longer 9–11 unit falloff and lower quadratic attenuation. Dither amplitude is 0.018; grain, palette quantization, scanlines, vignette and lens distortion remain.
- The FPS HUD uses `uiScale = max(1, screenHeight / 360)` for font, health bar, button outlines and margins. This follow-up applies the same scale to virtual-stick travel radius and backpack panel padding/row spacing. Visible action buttons and their existing proportional pointer areas remain in sync.
- Remaining verification: Rust workspace checks and Android Gradle APK build; then test cold launch, app resume, touch areas, 16:9/wider landscape, death/restart, flashlight on/off and low-light readability on a real Android device. Do not claim a build or device test passed until actually run.


## FPS HUD edge layout and lower viewmodel anchor (2026-12-10)

- Keep PACK and lean controls in the left screen margin; keep LIGHT, WEAPON and RELOAD in the right screen margin. The normalized top-left rectangles remain the single source of truth for both HUD drawing and `FpsTouchInput.hitHudButton()`.
- Do not place large action buttons across the middle third of the world view. Keep the centre crosshair and the central field of view unobstructed.
- The chest-mounted AK-102/Saiga-12 rig is presented slightly smaller, lower and farther right/down in camera space. Both wolf paws, the flashlight socket and muzzle metadata share the same model matrix.
- Presentation changes are isolated to `FpsGpuRenderer.buildWeaponModelMatrix()`; never modify the world camera, player yaw/pitch, Rust movement, recoil state, or hitscan aim to reposition the visible weapon.
- Physical landscape-device review is required to confirm both paws remain visible above the bottom edge and that every relocated button is comfortably reachable without overlapping the movement and fire touch zones.


## FPS 3D device review continuation (2026-12-11)

- Current code base for this work: `main0` / PR #474 merge commit `ad4fb342017748458b763be89e9e7346b3e55a3d`. New fixes are isolated on `fix/fps-3d-device-review-20261211`; do not merge before user APK review.
- The updated task and phone acceptance checklist are documented in [FPS 3D Device Review](FPS_3D_DEVICE_REVIEW_2026-12-11.md). The user supplied `chatgpt_fix_3d.md`; its referenced screenshots were not included in this continuation upload.
- Current source audit (not old chat notes): world floor axes are X/Y and up is +Z. Rust controller eye height and Java GLES camera offset are both 1.36 units in the PR #474 base. PR #462's earlier 0.68-versus-1.36 discrepancy is stale. The new brief requests 0.55, so adjust Rust aim origin and Java camera together.
- Confirmed rat UV issue: `FpsGpuRenderer.appendRatBillboard()` assigns `vTop` to floor vertices and `vBottom` to head vertices. Swap the per-frame V assignment only; keep full-screen framebuffer UVs from PR #472 unchanged.
- Confirmed door orientation issue: `world_mesh::door_runs_along_y()` currently returns false when walls are north/south. Such a corridor runs along X, and the leaf must span Y. Reverse the orientation predicate and cover both axes with tests.
- Flashlight needs softer/wider warm lighting and a smoother terminal volumetric fade. Correct the normal transform for non-uniformly scaled panels; preserve depth occlusion and the existing retro visual style.
- PR #474's current AK-102 is an imported graphite OBJ with material colours, separate magazine/charging-handle parts and muzzle metadata. Rust tests validate the source mesh, but only Android device review can confirm that it is visibly legible at runtime. Keep the foreground model transform separate from the world camera and aim ray.
- Hitscan is already Rust-authoritative and vertical-aware: preview the next aim ray, compare DDA wall distance with floor/ceiling intersection, resolve damage in Rust, and draw only a visual tracer and impact sparks. Do not add physical bullet entities or remove pitch-aware surface clipping.
- Preserve Java's original campaign callbacks and Mob death/XP/drop semantics. Missing legacy sprites may suppress only sprite presentation, never health/death/XP/loot.
- PR #474's base commit has completed Rust checks and Android build successfully; the Android workflow published a debug APK artifact. These CI results do not replace user testing on a physical phone.
- Physical acceptance remains pending: upright/floor-anchored rats, perpendicular doors, 0.55 chest camera with aligned hitscan, soft warm flashlight, visible graphite AK-102 and complete campaign interaction/death/transition behaviour.


## User confirmation and FPS view framing correction (2026-12-11)

- The user confirmed the world camera remains too high and the AK-102 is entirely invisible. This is an actual blocker, not a cosmetic preference.
- Source cause: Rust aim ray and GLES camera both used eye_height 1.36. Change both together to floor +0.55 so weapon aiming, tracer target and camera origin stay aligned.
- Source cause: the foreground model matrix placed AK at ~2.16 forward, +0.50 right and -0.78 up inside a narrow 60-degree weapon projection. Move to ~2.12 forward, +0.34 right and -0.45 up so receiver and both paws enter the frame; keep a common transform and never offset only the rendered mesh away from aim.
- Current implementation bundle also addresses the confirmed rat atlas V inversion, doorway axis, warm/softer light cone and inverse-transpose normals. See `docs/FPS_3D_DEVICE_REVIEW_2026-12-11.md` for acceptance checks.
- CI and source tests are pending on this isolated branch. No merge to `main` or `main0` before the user's APK review.



- Follow-up framing correction: the 60-degree weapon-only FOV and initial -0.45 anchor still risked clipping the lower rifle/magazine on ultra-wide phones. The viewmodel-only horizontal FOV is now 72 degrees and the anchor is raised to about -0.25/-0.27 with +0.30 right offset. This does not change the world camera, aim ray, hitscan or damage.


### 8. Null legacy CharSprite during FPS combat

The base Java crash path was verified in source:
- `RustFpsScene.syncRustActorsToCampaign()` sets the original Mob HP to zero and calls `mob.die(hero)` to retain campaign XP/loot/badge callbacks.
- `Mob.die()` performs kill bookkeeping, XP and loot before `Char.die()`; the latter previously called `sprite.die()` without checking whether the 2D `CharSprite` existed.
- `Char.damage()` also contained optional-only sprite calls for invulnerability, shield, bleeding splash/status, Grim particles and damage text.
- `Mob.destroy()` tried to show floating XP through `Dungeon.hero.sprite` unconditionally.

Active correction: every presentation-only `CharSprite` use in the generic damage/death path is conditional on the sprite being present. The health/buff/bleed/destroy flow still runs. Mob XP is always passed to `Dungeon.hero.earnExp()`; only the floating text is conditional. Mob's legacy flair/alert effects are conditional too. Original loot remains in `Level.heaps`: `Level.drop()` already creates a `Heap.NoopItemSprite` when the active scene is not `GameScene`, so existing `.sprite.drop()` call sites stay harmless without discarding items. No blanket catch surrounds damage or death.



### 9. Follow-up null-sprite hardening

The guard pass also covers optional 2D presentation in `Char.attack()`: invulnerability text, attacker/defender hit effects and miss text do not assume a legacy sprite exists. `Char.add()` already guards buff status text. The generic `Char.damage()` and `Char.die()` paths now keep damage, HP changes, buffs, actor removal and death execution independent of the render sprite.

`Mob.destroy()` always calls `Dungeon.hero.earnExp()`; only the XP popup is skipped when the hero sprite is absent. Mob loot uses a small helper that calls `Level.drop(item, pos)` first and animates only when `Heap.sprite` exists. Thus the heap/item remains in the original level regardless of the 2D animation. Alert and bonus-drop flare effects are optional. No exception blanket was added.



### 10. Contextual campaign interaction in FPS

The FPS HUD now resolves one contextual target from the cell in front of the camera using the controller yaw convention (yaw zero faces world +Y). If there is no supported target in front, it checks `Dungeon.hero.pos`. The action control is hidden when no target exists.

- `ПОДНЯТЬ`: only for heap piles whose `doPickUp(Hero,int)` implementation is audited as sprite-safe. It calls the original item pickup override, then `Heap.pickUp()`, retaining the campaign inventory, stack and special item logic. Unreviewed one-off pickup overrides are hidden rather than allowed to crash.
- `ОТКРЫТЬ`: ordinary wooden doors use `openDoorForFps` and normal chests, skeleton piles and remains call the original `Heap.open(hero)`. Changed tile/item snapshots are sent back to Rust.
- `ВНИЗ` / `ВВЕРХ` / `НАРУЖУ`: use the original `Level.activateTransition` path; FPS state is synchronized and the next generated campaign floor rebuilds its FPS snapshot.
- Haunted heaps and `TOMB` containers are intentionally not exposed: opening them can create new Wraith actors, while the current Rust snapshot keeps a fixed original-Mob roster. Locked and crystal chests also remain hidden until their original key-consumption/unlock logic is integrated. This avoids bypassing keys or creating Java-only enemies.
- The target label uses the system-font `RenderedTextBlock`, not the ASCII-only default BitmapFont, so the Russian action text can render.

Physical acceptance must verify: item underfoot pickup, item one cell ahead pickup, ordinary chest reveal, closed-door opening/orientation, stair transition/rebuild, and complete absence of the contextual button in empty space. Also verify that all original inventory contents and heaps persist after leaving/re-entering the floor.



### 11. Additional sprite-null audit

A second pass followed the less obvious campaign callbacks that can occur around combat, item drops and mob state changes:
- `Char.damage()` still applies HP/shield damage, deaths and buff effects when no 2D sprite is present; only damage floating text is conditional.
- `Char.interact()`, `Char.moveSprite()`, `Char.move()` and `Char.throwItems()` no longer require presentation sprites. Positions/cell occupancy and item drops remain authoritative; a dropped heap animation is optional.
- `Mob.defenseProc()` retains SoulMark healing and hunger effects while skipping only the healing popup if the hero sprite is absent.
- Mob alert/lost/investigate/rage/paralysis visuals and attack animation are conditional on the relevant actor sprites; combat and AI state transitions are not skipped.

This is still a source-level/CI validation. Physical campaign testing must confirm that original HP, buff, XP, inventory and heap state remain correct after FPS combat, pickups and transitions.



Interaction safety note: FPS chest opening is restricted to normal non-haunted CHEST heaps. Skeleton/remains use CellEmitter backed by GameScene and must remain hidden until a 3D-compatible effect replaces it.


### 12. Pickup whitelist exclusions

The FPS contextual pickup allowlist deliberately excludes:
- `CorpseDust`: its pickup attaches `DustGhostSpawner`, which later creates `DustWraith` actors. Rust currently owns a fixed campaign enemy roster and cannot yet accept this new Java-spawned actor mid-session.
- `Noisemaker`: its active fuse calls `CellEmitter.center()` when the alarm repeats, but that emitter is backed by `GameScene`. It remains unavailable as an FPS pickup until a 3D-safe visual/alert path is supplied.

Keys, guidebook/document pages, DwarfToken and the specifically guarded common pickups remain in the audited allowlist. Unlisted pickup overrides remain hidden.



### 13. Runtime GameScene emitter guards

Added `GameScene.isGameSceneActive()` so campaign effects can distinguish the original 2D scene from the Rust FPS scene.
- `NoisemakerFuse` still plays its alert sound and beckons the existing Mob roster, but emits the ScreAM particle only while GameScene is active.
- `CorpseDust.DustGhostSpawner` pauses its turn and retains `spawnPower` while GameScene is inactive; it resumes its original spawn cadence when the 2D campaign scene returns. This prevents new Java-only DustWraith actors from appearing in the fixed Rust session.
- `Heap.open()` for skeleton/remains only emits the legacy RATTLE particle while GameScene is active. The FPS contextual HUD still hides these heap types.
These changes skip unsupported presentation/dynamic-spawn callbacks only; they do not delete existing items, heaps, buffs, or ordinary campaign state.



### 14. Hero actor and spell presentation without HeroSprite

The legacy Hero actor can still be scheduled by ordinary item turn-cost callbacks even while the FPS renderer owns movement and combat. Its optional presentation is now guarded:
- `Hero.speed()` applies HeroSprite sprint animation only when the sprite is actually a `HeroSprite`; speed modifiers still apply normally.
- `Hero.ready()`, `actInteract()` and `move()` update actor/action state while skipping missing turn/step visuals.
- Legacy chest/door animation calls dispatch the original `onOperateComplete()` immediately when there is no sprite. Key consumption, heap opening and terrain unlocks remain in the original callback. Crystal-door discovery particles are emitted only when GameScene is active.
- A stale mining action is canceled safely if no HeroSprite exists, because mining is not exposed by the current FPS interaction controls.
- `Hero.actAttack()` does not attempt an old melee sprite animation when sprite-less; Rust remains authoritative for FPS damage. The optional Aggressive Barrier popup is skipped while its actual buff is retained.
- `Hero.search()` retains the discovery/search calculation but omits its status/operate animation.
- `SpellSprite.show()` now returns when GameScene or the actor's CharSprite is absent.

The original turn-based actor scheduler, item pickup effects, key use, HP, buffs and Rust-authoritative FPS combat remain separate from these visuals.



### 15. Detached sprites after leaving GameScene

The visual guard is now stricter than a null check: actor/UI presentation runs only when both the legacy sprite exists and `GameScene.isGameSceneActive()` is true. This handles stale sprite objects that remain referenced after the 2D scene has been destroyed but no longer have a valid scene parent.
- `Char` status, blood, movement and death animations are skipped outside GameScene; movement, HP, buffs, actor removal and drop creation remain authoritative.
- `Mob` attack/alert/rage/paralysis indicators and stealth movement-shadow tweens are skipped outside GameScene; AI movement and state transitions continue.
- `Hero` speed/ready/interact/open/unlock/move/search visuals run only in GameScene. Without it, the original open/unlock completion callback executes synchronously, while unsupported mining is canceled.
- The sprite-less legacy Hero attack path clears its stale action and advances without calling Hero's Java melee completion handler; Rust remains the sole FPS damage authority.


## 19. FPS campaign status-effect entry snapshot — 2026-12-12

PR #508 is merged into `main0`. Campaign FPS entry now preserves the remaining Hero timers for Weakness, Vulnerable, Hex, Degrade and Cripple:

- `FpsLevelSnapshot.captureCurrentFloor()` captures the remaining cooldown for each supported effect in the fixed order Weakness, Vulnerable, Hex, Degrade, Cripple.
- `RustFpsBridge.nativeCreateFromLevel` passes the five-value snapshot to JNI without changing the five-field Mob record or the 551-float frame-state contract.
- The Android Rust entrypoint requires exactly five finite, non-negative durations and restores them before the first FPS simulation step.
- Rust regression coverage checks all five imported timers, rejects invalid data atomically, and verifies that the timers continue to expire on the 120 Hz simulation clock.
- Rust checks passed on code commit `c536c8b050ee79a709dfda2c780c28e6f340c38b`: formatting, all workspace tests, Clippy and migration-metrics scanner.

The import/export bridge covers only these five FPS-supported effects. Degrade is still tracked but does not yet reproduce the loss of campaign item upgrade levels during FPS; other campaign buffs, the original shared RNG sequence and full turn-based scheduler remain separate parity work. The PR's Android APK workflow should be recorded separately after the build and JNI-library verification finish; this Rust CI result is not a physical-device test.

## 20. Campaign Cripple timer import — 2026-12-12

Follow-up PR #513 completes the fifth player-status slot in the campaign-to-FPS entry snapshot:

- Java now captures Cripple after Weakness, Vulnerable, Hex and Degrade, matching `EnemyStatusEffect::snapshot_slot()` and the existing five-slot Rust player-effect state.
- JNI now requires exactly five finite, non-negative durations and restores all five before the first FPS step.
- Cripple already slows FPS movement through the Rust movement multiplier; the new test verifies that its imported timer continues to expire along with the other campaign effects.
- The Rust runtime had gained the fifth slot independently on `main0`; this follow-up closes the Java snapshot/JNI handoff gap rather than changing the runtime's array layout.

The five-effect bridge still does not implement Degrade's equipment-upgrade reduction, nor import other campaign buffs. Exact Java attack RNG, spell path collision and the visible magic-bolt presentation remain independent parity tasks.


## 21. Current main0 continuation — 2026-12-12

This section supersedes the older operational snapshots above. The current `main0` head at this update is `10699344e453f04e1b66e58ae9f9884f3caa73d1`. It includes the Goo callback fix (#518), Noosa/GLES state restoration (#517), DM100's source damage ranges and base hit/defense parity (#522/#523/#525), and Scorpio profile validation (#521).

### Verified CI and migration metric

- Rust workflow #1325 (run ID `48975332369`) passed formatting, all workspace/all-target tests, Clippy with warnings denied, migration-scanner tests and the metric report on PR #525 head `3aa8660d01fddb367214f54ede0a007ec8a2155a`, merged to `main0` as `10699344e453f04e1b66e58ae9f9884f3caa73d1`.
- Android workflow #1231 (run ID `48975332370`) passed `:android:assembleDebug`, APK/Rust JNI verification and artifact upload on the same PR source tree.
- Post-merge mainline Rust workflow #1331 (run ID `48975821777`) passed; Android workflow #1238 (run ID `48975821912`) was still running at this documentation snapshot.
- Exact production SLOC on the measured source tree: 21,894 Rust / 172,897 non-Rust / 194,791 total = **11.24% Rust**. The gap to the 75% interim gate is 63.76 percentage points. Merge commit `10699344` has the same production source tree as the measured PR head; rerun the scanner before reporting a percentage for any later production-code commit.

### Delivered FPS work since the older snapshots

- PR #495 merged the Rust bodycam camera/shared viewmodel transform and bounded travelling hostile-projectile simulation. The current runtime owns hostile projectile movement, collision against enemy/player hitboxes and world obstruction, and impact-only damage/status effects. Player firearms remain immediate Rust-authoritative hitscan; their tracer is presentation-only. Do not conflate the two paths.
- Scorpio profile 8 is integrated with keep-away steering, ranged projectile attacks, 30–40 damage rolls and impact-applied Cripple. PR #521 fixes the shared JNI validators so profile 8 is accepted for both initial spawn and campaign reconciliation. Remaining gaps are exact discrete Java `Ballistica.PROJECTILE` path/accuracy/RNG parity and projectile visual/audio parity.
- PRs #522/#523 restore DM100's source-defined inclusive 3–10 `MAGIC_BOLT` damage range. PR #525 adds `attackSkill=11`, the base two-uniform-roll `Char.hit` comparison, live Rust-backed Hero defense snapshots without turn-based riposte scheduling, and the source's 2x magic accuracy multiplier. It preserves 2–8 melee damage separately from 3–10 magic-bolt damage. PR #532 ports the remaining Bless/Hex/Daze, Ascension/champion, ally BLESS talent and FerretTuft hit-roll multipliers to Rust. Remaining gaps: exact `Ballistica.MAGIC_BOLT` collision, campaign RNG stream parity, `LightningBolt` resistance/type, zap presentation/audio and original death/badge callbacks.
- PR #516 merged the fix that discards hostile-projectile on-hit status metadata when the projectile hits a wall. Keep wall impacts effect-free.

### Recently merged Android integration fixes — device acceptance remains open

- PR #518 (`fix/fps-boss-death-campaign-callbacks-20261212`) merged to `main0` as `f058e92be12d292ce5de7ea11c03d6003d32dceb`. It makes the Goo boss banner optional when the legacy GameScene is absent, allowing the original death callback to continue to campaign drops and boss progression. Android workflow #1220 passed APK/JNI packaging.
- PR #517 (`fix/fps-restore-noosa-gl-buffer-state-20261212`) merged to `main0` as `a73331e32280465f8d29394c30978fe470d3869a`. It restores the default VAO, clears the FPS array/element buffer bindings and rebinds Noosa's shared Quad index buffer before returning from FPS rendering. Android workflow #1219 passed APK/JNI packaging.
- PR #522 (`fix(fps): restore DM100 lightning damage range`) merged as `3d58da03b6d6cdd4c5534c8fc8d702733542a757`; Rust workflow #1318 and Android workflow #1225 passed.
- PR #521 (`fix(fps): accept Scorpio ability profile in JNI snapshots`) merged as `30b036fb97afa817034bc2be8479679bd7967486`; Rust workflow #1316 and Android workflow #1223 passed.
- PR #523 (`feat: DM100 source damage range`, follow-up rebase) merged as `3fb8a0c15f763f414e3ad2a15f53b799abe42103`; Rust workflow #1321 and Android workflow #1228 passed.
- PR #525 (`feat(fps): port DM100 source accuracy roll`) merged as `10699344e453f04e1b66e58ae9f9884f3caa73d1`; Rust workflow #1325 and Android workflow #1231 passed.
- Physical-device acceptance is still required: descend to another floor and verify Noosa text rendering, then exit/re-enter FPS; separately kill Goo in a seeded campaign and verify WornKey/GooBlob, boss progression, XP and loot. CI does not prove the Adreno driver transition or campaign callback behavior at runtime.

### Next gameplay sequence

Follow `MOB_BEHAVIOR_INVENTORY.md`'s source-parity order; do not jump to a new visual family while existing combat profiles still lack core behavior.

1. Complete DM100 `Ballistica.MAGIC_BOLT` tile-path/collision parity and original campaign RNG parity; then add `LightningBolt` resistance/type, visible zap/audio and original death/badge callbacks.
2. Finish Warlock/Shaman source parity: exact magic-bolt path/hit behavior, campaign RNG integration, visible zap/audio and Degrade's weapon-upgrade reduction.
3. Finish Scorpio's discrete `Ballistica.PROJECTILE` path, source accuracy/RNG and projectile presentation/audio.
4. Implement Eye's charged multi-target beam, 4–6 turn-equivalent cooldown, quarter-damage charged state and flammable-terrain events.
5. Add DM200/DM201 typed gas fields; port Necromancer summons only after dynamic actor registration, ownership and death cleanup exist.
6. Keep Java-source golden fixtures and campaign callback tests as gates; visual archetype IDs are not behavior parity.

### Renderer roadmap correction

The bodycam/projectile implementation is merged on `main0`; the earlier renderer-roadmap section that described `feat/rust-bodycam-projectiles` as unmerged and all CI as pending is historical. PR #495 and its later fixes are merged. PR #517/#518 and #521–#525 have passed their individual Rust/Android workflows. PR #525's merged production tree measured 11.24% Rust; post-merge mainline Rust workflow #1331 passed and Android workflow #1238 was still running at this update. Device visual/performance acceptance remains separate from CI.

## 22. Current main0 continuation — 2026-12-12 (post PR #530)

This section supersedes the older operational snapshots above. Current `main0` head at this checkpoint is `35ec08a3180169c1a8d01345a7463be0a7bca8ec` (PR #530). The source tree includes the Noosa/GLES restoration follow-up and the DM100 Ballistica/JNI integration.

### Native crash investigation and renderer correction

- The 2026-12-12 device tombstone reports `SIGSEGV / SEGV_ACCERR` on `SHPD Render Thread`. Its native stack reaches `libGLESv2_adreno.so`, `AndroidGL20.glDrawElements`, `NoosaScript.drawQuadSet` and `RenderedText$TextRenderBatch.draw`. The last recorded app stage, `RustFpsBridge: nativeStep 1 complete`, is only a stage marker; it does not identify Rust simulation as the crashing frame.
- PR #528 moves `drawRadioUi()` inside the FPS renderer's `try/finally` boundary. Noosa's default VAO, array/element buffers and shared Quad index buffer are restored after the final LibGDX SpriteBatch/ShapeRenderer overlay, and Noosa shader/texture caches are invalidated before the next 2D draw.
- Android build/JNI verification passed on mainline commit `bf93e21e3258ebd932cd4c97898e01bedf12ffe8` (run `48976620017`). This is a code/build verification only: repeat the floor-transition sequence on the Xiaomi device before marking the Adreno crash closed.

### Campaign Ballistica JNI and DM100 path

- PR #527 added the Java campaign snapshot fields for exact `Level.solid`, `passable`, `avoid` and static actor occupancy. Audit found that the Java native declarations had gained these arguments while the Rust JNI exports still had their old parameter lists. The Java/Rust JNI argument order is now aligned in both `nativeCreateFromLevel` and `nativeSyncCampaignSnapshot`; each array is length/range validated before the snapshot is committed.
- Rust builds a reusable per-tick character occupancy buffer from static campaign actors, live Rust-managed enemies and the player. Long-range MagicBolt attacks use the existing `dungeon_core::ballistics::Ballistica::build(..., MAGIC_BOLT)` path with the original campaign flags.
- Geometric sight remains separate from spell reach. A blocked DM100 keeps seeing/pursuing the player but cannot start or continue a long-range spell wind-up through an intervening actor or blocking tile. The close-range melee fallback remains intact; blocked casters close distance instead of stopping at their normal ranged radius.
- PR #530 merged as `35ec08a3180169c1a8d01345a7463be0a7bca8ec`. Its PR Rust workflow `48978093051` passed formatting, all workspace/all-target tests, Clippy with warnings denied, migration-scanner tests and the production metric. PR Android workflow `48978093060` passed `:android:assembleDebug`, JNI-library verification and APK artifact upload. Post-merge mainline workflows were still running when this checkpoint was written.

### Verified migration metric

The measured production tree contains 22,189 Rust lines and 172,976 non-Rust lines (195,165 total), for **11.37% Rust production SLOC**. The remaining gap to the 75% interim gate is 63.63 percentage points. The source tree at merge commit `35ec08a` is identical to the measured PR head; rerun `python3 tools/rust_migration_metrics.py` after later production-code changes.

### Remaining DM100 parity and next gameplay sequence

The discrete Ballistica path is now connected, but DM100 is not fully source-parity complete. Remaining work includes:

1. Original campaign RNG stream parity for hit/damage and other source rolls.
3. `DM100.LightningBolt` resistance/type handling (notably AntiMagic's source-class resistance), plus visible zap presentation/audio.
4. Original death/badge callbacks and any remaining campaign failure handling.
5. Then continue the documented Warlock/Shaman sequence; do not mark them complete from generic MagicBolt behavior alone.

Device acceptance remains separate from CI. Re-test descending after a boss kill and confirm Noosa text rendering on the target Android device; also verify campaign floor/seed preservation, boss rewards and re-entry after the transition.

## 23. Black Wolf first-person arms — 2026-12-13 (PR #622)

PR #622 is merged into `main0` as `ba700d327715df03ca1d52b2a14a403fcf074103`.

- The first-person AK-102 and Saiga-12 viewmodels now use the repository-owner-supplied Black Wolf avatar's camo sleeves, dark furry forearms and paws instead of the previous procedural paw geometry.
- The source GLB preview reports a 62-bone rig and 7,020-triangle skinned mesh, but has no animation clips. The arm/hand bones were posed offline into a weapon-ready stance; the compact runtime derivative contains 920 non-degenerate triangles (461 grip/right, 459 support/left), with a 16-color palette and quantized positions.
- The runtime does not skin the full model or render its head, torso, tail or legs in the FPS pass. Both arms share the existing weapon camera/bob/recoil transforms; the support arm keeps the existing handguard → magazine → charging-handle → handguard reload motion. The ordinary 2D campaign character is unchanged.
- Rust CI passed formatting, workspace check, all 77 tests, Clippy with warnings denied and migration-metrics checks. PR Android workflow `49140071174` passed the debug APK build and JNI verification and uploaded `rust-cool-dungeon-debug-apk`.
- Post-merge `main0` Rust and Android workflows `49140589937` and `49140589926` were running at this checkpoint. Device visual acceptance is still required to tune exact screen placement.
- The supplied avatar README has no explicit redistribution license. Confirm the right to distribute the derived arm mesh before publishing a public release.

### Campaign lift, F-1 and grocery overlay

See [Android playtest and verification](CONNECTED_FLOORS.md). The main-branch LAB landings at depths 1 and 2 use the campaign loader between sealed and opening cabin phases. Rust owns the ride, throw reservation, fixed-step motion and effect queries. The campaign owns the F1 stack and the one-time grant marker. Keep the existing eight shop object IDs stable. Read all cleared cells after a pulse, since one frame may affect several props.


## 24. Wolf tactical gameplay continuation — 2026-12-16

Mainline reference: `411a4e966e7d855575d19823811d4aa091cf149d`. Both Rust checks and Android build succeeded for that mainline commit (runs 49819186448 and 49819186568). This is not physical-device acceptance.

### Delivered foundations (merged into main0)

- Wolf Status System (#680, #690, #704): fixed-step burn, poison, haste, slow and invisibility; persisted status state and HUD feedback.
- Wolf Tactical Slot and identification (#682, #683, #685, #687, #693, #697, #701, #706, #708): bounded inventory transactions, run-wide original appearance mapping, dedicated swipe/radial access and backpack pocket wheel. Unknown-item presentation must not reveal identity before confirmed use. Preserve original campaign inventory authority and saved slot assignments.
- Wolf Rune FX and left paw (#681, #684, #686, #689, #692, #694, #698): all 24 ordinary/exotic scroll sprites share a textured curved paper mesh; ignition precedes burn, left paw and local glow are synchronized, and the visual is enlarged. Sprite coverage is not spell-effect coverage.
- Wolf Fracture (#675, #691): localized panel fracture and ash emitted at the actual burn front, sharing the Rust fragment motion primitive.
- Wolf DEV console (#695): bounded grants of ordinary potions and scrolls for testing without searching floors. Keep grants dev-only and separate from the normal loot RNG.
- Healing/Pharmacophobia (#702), thrown frost/flame/toxic fields (#703), Terror scroll retreat (#707), four-finger controls (#705, #709), segmented wolf health silhouette (#710), and Wolf Field Terminal main menu (#711) are merged.
- Preserve the Red Moon courtyard's enormous black monoliths and FPS weapon/ammo persistence (#688, #696, #700). Do not undo the existing Berserk melee/parry (#677), connected floors, and Wolf Haven systems.

### Next vertical slices and owner ideas (not completion claims)

1. Finish ordinary scroll effects one at a time, then exotic effects and potion coverage. Add explicit cast/target/cancel, unsupported-item and death/floor-transition regression cases; no double consumption, premature identity reveal, or duplicate effect. Preserve campaign progression, original save mappings and 2D behavior.
2. Add a clear first-person drinking animation with the black wolf support paw; retain fur/sleeve colors, weapon transforms, independent movement and visual identification. Keep the larger readable scroll and visible rune-to-ash sequence. No extra map or intrusive HUD overlay.
3. Evaluate status/field interactions (burn, frost, poison, haste/slow, invisibility), enemy reactions and bounded particle/field budgets. Any new synergy must have deterministic tests and avoid changing original campaign rules silently. Expand fracture interactions only with matching persistence, protected story geometry and collision tests.
4. Continue the existing engine roadmap: multi-height connected floors, elevator/roof traversal, enemy navigation across height levels, destructible props and durable debris state, stable frame pacing, lightweight DEV FPS diagnostics. Preserve Wolf Haven city, shop, tavern/inn and driving; keep 2D parity and seeded maps.
5. Physical Android QA: four-finger controls, tactical wheel and safe areas, scroll/paw appearance, potion grants and consumption, effect persistence, ammo and equipped item after floor changes, repeated FPS/2D re-entry, fracture persistence and low-end frame timing. CI alone is insufficient.
6. Keep audio assets and original preferred recordings intact while improving Rust audio; only redistribute assets with appropriate rights. Follow the existing audio and migration roadmaps, not an unverified rewrite.

### Rune FX frame-budget patch

The proposed Rust patch moves the 24 immutable Manhattan-distance fields (5,040 bytes) out of the per-frame path and skips finished paper/inactive ash work. Seeded variation, cast timing, color, paper topology and JNI layout stay unchanged. Added exhaustive nearest-ink parity and reused-buffer clearing tests. Independent algorithm comparison covered all 5,040 cells; Rust and Android CI must still pass for the patch itself before it is merged. Do not report a measured FPS gain without device profiling.


### Owner-requested detailed backlog and acceptance criteria

Recovered from the December 14–16 design discussions; these are explicit requirements, not claims of completed implementation.

| Feature | Acceptance |
| --- | --- |
| Scroll timing | 450 ms before authoritative commit (54 ticks at 120 Hz), no consumption or identification before the marker; visible left-paw ignition and ash afterwards. |
| Horror / Terror | Fear and retreat with visibility, range and immunity checks; ordinary Terror is already integrated (#707). Further horror presentation must not bypass the existing eligibility rules. |
| Lullaby | Sleep/drowsiness state with interruption, immunity and wake-on-damage parity. |
| Teleportation | Valid destination, collision and floor bounds; preserve seeded campaign and prevent teleporting into blocked or forbidden story geometry. |
| Mirror Image | Bounded illusion actors, targeting and lifetime; preserve actor registration, save/exit cleanup and original restrictions. |
| Remove Curse | Original item target eligibility, authoritative curse removal and campaign inventory/save parity. |
| Identification | Already supports targeted ordinary potion/scroll appearances. Expand to other eligible original items with the same transactional receipt discipline. |
| Fire Rune | Explicit experimental spell/FX design; bounded flame fields and fracture interaction, distinct from the original scroll catalog until the owner-approved content definition is implemented. |
| Drinking animation | Left support paw, original bottle appearance, readable pose, no loss of black fur/camo colors, no overlapping cast/reload animation. |
| Tactical control | Four-finger touch, unified consumable access, swipe and hold/release wheel, no hidden identity leak; verify Android ergonomics and cancellation. |
| Fracture | Preserve the existing grocery test scene, avoid adding unwanted map overlays or destroying protected story geometry; persistence, collision, debris limits and stress tests. |

Engine experiments remain subordinate to the live migration and compatibility gates: CPU/GPU frame pacing, bounded parallel work, chunk/spatial indexing and occlusion, multi-height geometry and navigation, physical props/platforms/lifts, lighting/shadows, GLB/glTF and skeletal animation, memory/model streaming, DEV profiling and spatial audio. Check the existing roadmap and merged implementation before starting a duplicate. Keep the legacy campaign generator, original save state, 2D fallback and Android JNI packet compatibility intact.

The 450 ms cast correction is implemented in the follow-up branch, pending its own Rust/Android checks; it changes the cast marker and extends the visual lifetime from 1.10 to 1.30 seconds while retaining the 100 ms hold before combustion and the original burn/ash lengths.

## 25. Wolf tactical checkpoint — 2026-12-16 (second continuation)

Verified gameplay commits in `main0`:

| Slice | Merged commit | Verification |
| --- | --- | --- |
| Left-paw timed drinking (#718) | `e134cbac701a6dab54c453e275e8baeedaeec071` | Previously accepted; retain existing animation and transactional consumption. |
| Lullaby (#723) | `6dd8f2c7d887e2381f9f3231c796eb0c20e3fa77` | Rust 49869166197; Android 49869166407. |
| Teleport alternate approach fix (#724) | `604cb88ca2b83909003b983e10d33113e468fd2b` | Rust 49869563923; Android 49869563949. |
| Persistent player sleep (#725) | `29250945753bd3ec0e1f42a345a993b42e396c85` | Rust 49870970418; Android 49870970474. |
| Mapping contact pulse (#726) | `ecf3f696d49fbe0f63b46ec72234a6ab11e2fd69` | Rust 49871168975; Android 49871168957. |

Lullaby uses five seconds of drowsiness followed by eight seconds of sleep; interruptions and damage wake affected actors. Player sleep is encoded in one validated append-only status word; the original 21-word save is accepted, and malformed restores are rejected atomically. Teleport commits only after a safe reachable destination is found; a failed search retains the scroll. The mapping pulse lasts five seconds and marks living contacts within fourteen tiles via the existing compass, without adding a map. Both HUD extensions are optional append-only tails. PR #722 was closed without merge after its overlapping functionality was superseded by individually verified slices.

The following original items are **not completed**; do not interpret scroll appearance coverage or generic cast effects as implementation:

- Mirror Image: implement bounded decoys with deterministic valid spawn selection, enemy target routing, actor lifecycle and save/floor/2D transition cleanup. Do not make them hostile hitboxes or issue duplicate campaign death/reward callbacks.
- Remove Curse: model target eligibility and the committed cleansing effect in Rust using an explicit campaign target descriptor, not potion/scroll appearance as a proxy for a gear identity. Validate the durable owner/target before the cast marker, keep a receipt until acknowledgement, apply the existing inventory mutations and required callbacks through the campaign host. Include the adjacent tormented-spirit path and Degrade behavior before claiming parity. Cancellation must preserve the scroll.
- Fire Rune: use an explicit experimental content definition, distinct from the ordinary twelve scroll identity codes. Validate placement and story protection, enforce bounded field and fracture budgets, and test cancellation, persistence and collision before wiring it into normal loot.

Do not infer real-device stability or increased FPS from CI. Re-run the Android device acceptance cases in section 24, including save/reload during sleep, doorway/stair teleport, compass pulse expiry, and four-finger inventory actions. Keep JNI transfer append-only and cold-path transactions separate from render-frame work.

Sleep-input hardening PR #727 is merged into main0 as `fa91797789618240e0af2c85040885242b3b7a9e`. Rust run 49872981305 passed 1,057 tests (11 ignored, zero failures), workspace check, formatting, Clippy and Linux Java/Rust exchange. Android run 49872981339 passed the APK build and JNI verification. Rust masks host-controlled lift boarding, jump, shelf, look and weapon requests while asleep, without stopping gravity or ongoing ride motion; Java guards durable campaign interactions and legacy inventory entry points using the existing Rust timer. The production Rust SLOC share on the verified PR head is 19.14%, not 100% of the existing game.
