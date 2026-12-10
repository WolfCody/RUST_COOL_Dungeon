# Project Context and Continuation Guide

> **READ THIS FIRST before continuing autonomous work.** This is the durable project hand-off document. It records the product direction, architecture boundaries, verified implementation state, important PR history, known limitations and next work. Update this file whenever a major subsystem changes or a milestone is verified. Do not rely on an old chat transcript as the source of truth.

**State snapshot:** 2026-12-10  
**Reference branch:** `main0`  
**Reference commit when this snapshot was written:** `e098b916541c964aecaf6f70d15f7ae4f8effe0b`  
**Target platform:** Android only  
**Primary implementation direction:** Rust-owned real-time FPS simulation with a GLES3 renderer hosted by the existing Android/LibGDX application.

The live branch may advance after this snapshot. Always fetch the current `main0` head and current CI runs before making code changes.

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

### Current world conversion boundary

- `dungeon-render::world_mesh::build_grid_mesh` generates triangle geometry for floors, ceilings, walls/boundaries, height transitions, chasms and selected low-poly tile props.
- Original terrain IDs and collision flags remain authoritative for gameplay.
- The current campaign adapter supplies uniform walkable floor/ceiling heights (documented baseline: floor 0.0, ceiling 2.8). Chasms and selected special tiles have distinct presentation, but complete stair/ramp/multi-storey elevation metadata and matching collision/AI/physics are not done.
- The cached world mesh is re-uploaded when its revision changes, not transferred in full every frame.

Detailed specification: [Seed Preservation and 3D Levels](SEED_PRESERVATION_AND_3D_LEVELS.md).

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
- The world and enemy meshes render with perspective/depth. The foreground AK/wolf-paw viewmodel uses its own pass: preserve depth testing and disable back-face culling only for that close foreground pass when needed by mixed source winding.
- The retro fisheye/post-process is shared by the rendered world and viewmodel; HUD overlays remain sharp.

**Important:** the GLES3 renderer is real and integrated, but GL command submission is still Java/LibGDX. Do not describe the renderer as a fully Rust-native GLES backend. Moving GL commands into Rust is a separate later milestone.

Detailed specification: [GPU Renderer Design](GPU_RENDERER_DESIGN.md).

## 4. DDA rule: gameplay raycaster stays

The old CPU DDA *screen-column presentation path* has been replaced by the active GLES3 perspective/depth renderer.

The Rust DDA query in `dungeon-render::raycast` is still required for gameplay: hitscan, wall occlusion and line-of-sight. It must not be deleted as part of presentation cleanup.

Only retire a legacy method when no active production caller uses it. Before removing any JNI method, search all Java/Kotlin/Rust call sites and tests. Never remove collision, LOS or hitscan math just because the renderer no longer draws DDA columns.

## 5. Camera, weapon and audio baseline

- The viewmodel is built from the repository's low-poly AK glTF asset and Rust mesh logic. Its current presentation is a matte-black AK-102-style weapon, attached wolf forearms/paws and an under-handguard tactical flashlight.
- The rifle, paws and light must share the same camera/model transform. The bodycam composition is lower-right/lower-centre and exposes the weapon's broad side; avoid an edge-on rifle.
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
- Verify AK-102 bodycam framing, paw attachment, muzzle placement and light cone on the target Android phone.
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
