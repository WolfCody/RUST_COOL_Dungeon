# Rust migration roadmap

## Product and platform contract

RUST COOL Dungeon is an **Android-only**, fast, hardcore, real-time first-person shooter. The new runtime must use continuous movement, free look/aim, real-time weapon handling and continuously updated enemies. The old tile-turn scheduler is legacy code and must not be copied into the FPS loop.

- **Interim Rust milestone: at least 75%** of maintained production SLOC.
- **Final Rust goal: 100%** of maintained production SLOC, except unavoidable Android bootstrap/platform glue where an explicit exception is documented.
- Android is the only supported application target. The desktop Gradle module and desktop build guide have been removed. Host Rust checks remain development checks, not another supported game platform.
- Every migration report must come from `tools/rust_migration_metrics.py` on the exact commit being reported. File counts are not a migration percentage.

- **dungeon-core:** safe BArray-style boolean operations; deterministic math; PointI/PointF/RectI geometry including legacy x-major inclusive rectangle-point enumeration; checked grid primitives; Java-compatible RNG and nested random streams; recursive ShadowCaster; Level-level visibility composition; Ballistica projectile tracing and collision rules; actor turn scheduler; timed/counter/shield buff state; character HP/HT/deathMarked state; hit resolution; armor/weapon combat arithmetic; incoming damage processing; firearm state; Mob.chooseEnemy target selection and platform-independent Mob state decisions; shared Blob field evolution and compact snapshots; fire/freezing cell precedence; ConfusionGas, StenchGas and Freezing character-effect decisions; room geometry, graph connections, free-space and angle placement; character movement, interaction, Ally Warp and Vertigo decisions; RegularLevel room-count and mob-limit policies, mob/respawn/destination cell eligibility, ordered campaign mob rosters (region/depth distribution, rare additions, Shaman/Elemental variants, alternative rolls and Java-compatible shuffle), item-count and scheduled-loot floor rules; recursive inventory/bag storage, stack merging and equipment iteration; the regular painter grass overlay (ordered inclusive room selection, density-based grass height, occupancy and exact random stream handoff), including explicit candidate transfers after custom room hooks; ordered water-layer painting, batching normal rooms and flushing earlier map writes before evaluating custom room eligibility; trap generation with stable indexed candidate pools, weighted type selection, open-space exclusion, reveal budget and exact RNG/object callback order; seeded and general loot-deck draw/refill/consumption with logarithmic skip-ahead of the original category RNG stream; DungeonSeed nine-letter base-26 parsing/formatting, Java-compatible signed-long text hashing, numeric input conversion and vowel-free random seed generation.
- **dungeon-pathfinding:** legacy-ordered eight-neighbour distance maps, shortest-path reconstruction, first-step lookup, finite distance limits, occupied-start handling, retreat/step-back behavior, and the Mob cached-path/approach policy. The ordered room graph supports nonnegative weighted distances, path descent, and the complete tentative hidden-door connectivity decision through a single JNI batch. Door identities, room hook compatibility, neighbor order and final public room distances are preserved; legacy Graph and painter bodies remain the fallback for unsupported/custom graphs or missing JNI symbols. Host parity exercises 2,880 distance maps, 8,640 paths and 1,440 live painter door decisions. Physical Android smoke tests and device timings remain outstanding.
- **dungeon-render:** oblique projection/inverse mapping for debug/minimap use; DDA grid queries retained for gameplay visibility/hitscan; a tile-grid static world-mesh generator (floor, ceiling, wall boundaries and height transitions); and a model-space black AK-102 / black-wolf-paw / mounted-flashlight viewmodel exporter for hardware view/projection. The 3D geometry contract is renderer-independent and feeds the Android GLES 3.0 backend.
- **dungeon-fps:** bounded 120 Hz fixed-step runtime, continuous movement/collision/look, weapon cadence/reload/recoil, wall-occluded hitscan, multi-enemy AI/perception and authoritative HP/damage. The Android JNI session owns the runtime and is advanced by one frame-input snapshot per rendered frame. DDA remains for gameplay LOS and wall-occluded hitscan, not scene rasterization.

- **dungeon-android:** a narrow JNI `cdylib` is built for all four Android ABIs. `RustFpsBridge` owns a checked session handle; `nativeStep` advances the bounded 120 Hz Rust session and returns the current 551-float player/weapon/camera/world/enemy/item/flashlight/backpack state snapshot plus a separate animated model-space AK-102/black-wolf-paw/flashlight vertex buffer. The state array carries up to 32 enemy records and 64 item-heap records. Separate initialization/revision calls upload the cached static world mesh only when it changes (for example, when a door or campaign cell callback changes terrain). The old CPU DDA screen-column JNI transfer has been removed from the active source; `GridRaycaster` remains in Rust gameplay for wall distance, hitscan occlusion and enemy line-of-sight.
- **Android mode entry:** the inherited Dungeon remains the default and the title screen offers an opt-in FPS entry. Production campaign FPS mode uses the original generated Java floor: `FpsLevelSnapshot.captureCurrentFloor()` records `Dungeon.seed`, depth and branch, clones the existing `Level.map` and collision/pit mask, starts from the current Hero cell, and captures the live Hero state and remaining Weakness/Vulnerable/Hex/Degrade/Cripple timers, up to 32 nearest living enemy Mob records, up to 64 visible heap records and a backpack snapshot. It does not generate a replacement 20×18 training floor or reroll the seed. Java retains the matching original Mob references in stable order. During FPS play, Rust owns selected actor simulation; the adapter reconciles player/Mob position and HP back into the original campaign objects, finalizes Rust-caused deaths through `Mob.die(hero)`, and invokes original `Level.occupyCell(hero)` callbacks on crossed cells. Exiting through a dungeon transition returns to the original `InterlevelScene`; after the original generator creates the next seeded floor, the FPS scene is re-entered. The selected 32-Mob/64-heap limits, unported unique Mob scripts, full item actions, campaign buffs beyond the five FPS-supported debuffs (Weakness/Vulnerable/Hex/Degrade/Cripple), and all campaign turn ticks remain explicit limitations.
- **Runtime ownership:** Rust owns FPS movement, collision, yaw/pitch, aim ray, weapon cadence/ammunition/reload/recoil, hitscan/occlusion, enemy AI, HP/damage, static world-mesh construction, AK-102/paw/flashlight geometry and animation, flashlight on/off state, and the session-local field-pack model. Java gathers multi-pointer movement/look/fire/flashlight input and handles Android/LibGDX lifecycle; the GLES3 renderer uses a low-resolution depth framebuffer, full perspective matrices, mesh buffers, muzzle-flash and flashlight-cone lighting, fog and retro post-process. The AK/paws are drawn in a separate depth-cleared foreground pass to keep the viewmodel stable and readable.
- **Camera presentation:** Rust computes camera pose, sway, bob, roll and bodycam effect parameters. Android renders the world into a reusable framebuffer and applies a radial fisheye lens warp, chromatic fringe, vignette, sensor grain and scanlines in a shader pass; the HUD, reticle and touch controls are drawn afterwards to remain sharp. Right-side touch look works independently from held fire.
- **Rendering boundary:** `dungeon-render` supplies CPU DDA gameplay queries, the static tile-grid world mesh and a model-space matte-black AK-102-style / black-wolf-paw / mounted-flashlight viewmodel. The tactical AK-102 detail geometry, flashlight mount/body/lens and two rounded black-wolf forearms/paws are authored in Rust and uploaded together. `FpsGpuRenderer` uses GLES 3.0 through the Android process's existing LibGDX EGL context; Android manifest/runtime now require GLES 3.0 and a 24-bit depth buffer. The active world pass has shared depth for walls, floor/ceiling and procedural low-poly enemy proxies. Current floor/ceiling heights are uniform placeholders; GPU instancing, effect particles, jump/vertical physics, multiple torch lights, imported animated enemies, and physical-device profiling remain outstanding. This is not yet a finished 100% GPU/100% Rust renderer.

## Verified production-SLOC baseline

The latest fully successful PR validation is Rust workflow **#1325** (run ID `48975332369`), measured on PR #525 head `3aa8660d01fddb367214f54ede0a007ec8a2155a`, merged to `main0` as `10699344e453f04e1b66e58ae9f9884f3caa73d1`. Formatting, all workspace/all-target tests, Clippy with warnings denied, migration-scanner tests and the production-SLOC report passed. Android workflow **#1231** (run ID `48975332370`) also passed `:android:assembleDebug`, APK/Rust JNI verification and artifact upload. Post-merge mainline Rust workflow **#1331** (run ID `48975821777`) passed; Android workflow **#1238** (run ID `48975821912`) was still running at this update.

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 21,894 |
| Non-Rust production SLOC | 172,897 |
| Total eligible production SLOC | 194,791 |
| Rust share | **11.24%** |
| Interim milestone | **75.00%** |
| Long-term target | **100.00%** |
| Gap to interim milestone | **63.76 percentage points** |

This measurement replaces the historical 10.85% and earlier baselines for current-mainline reporting. It is tied to the exact commit above; re-run `tools/rust_migration_metrics.py` on every candidate commit before reporting a new percentage. A source-volume percentage is not evidence of runtime integration or behavior parity.

The scanner counts non-empty, non-comment-only production source lines in maintained roots `rust/`, `core/src/`, `SPD-classes/src/`, `android/src/` and `services/`. It excludes tests, generated output, build folders, vendored dependencies, assets, translations, and balanced inline Rust `#[cfg(test)] mod ...` items. Keep the same roots and exclusions when comparing future reports. File counts are descriptive only; they are **not** a migration percentage.

Reproduce the report from the repository root:

~~~sh
python3 tools/rust_migration_metrics.py
~~~

## What has been ported

Run `./gradlew :core:testCampaignJni` on Linux with Cargo and the Android SDK installed. Gradle builds the host JNI library and compares visibility, terrain, seeded generation, routes and save behavior using the game's Java classes. For the optional host benchmark, run `cargo build --manifest-path rust/Cargo.toml --release -p dungeon-android` and then `./gradlew :core:benchCampaignGeneration`. The times cover generation and mask hashing, with four warmup rounds and nine measured rounds of forty operations each.

| Subsystem | Rust implementation | Remaining work |
|---|---|---|
| Utilities and settings | Boolean-array helpers, deterministic math, typed preference values, integer/long range clamping with persisted repair, boolean defaults, and Java UTF-16 string-length validation | Add Android Preferences adapter, map every `SPDSettings` key/default, and route production reads/writes through Rust |
| Geometry/grid | Point/rectangle helpers and checked row-major grid operations | Replace Java geometry/grid callers after parity tests |
| RNG | Java-compatible deterministic RNG and nested generator stack | Route actual game generation and combat through Rust |
| Navigation | PathFinder distance maps, shortest routes, first-step and retreat behavior | More golden fixtures and live runtime integration |
| Shadowcasting | Recursive eight-octant ShadowCaster, including range/rounding rules | Compare complete masks against Java golden maps |
| Level visibility | Blindness/shadows, grass transparency for Warden/SoiledFist/GnollGeomancer, shrouding smoke, rounded discoverable regions, Spirit Hawk Eagle Eye, MindVision, MagicalSight, Cleric/non-Cleric Divine Sense, Awareness, character/heap awareness, shared ally vision, revealed areas, and newly seen heaps | Live through CampaignVision with the original Level method as rollback. Run :core:testCampaignVision to compare masks, mob order and heap state. Physical device checks remain. |
| Campaign terrain masks | Full and incremental flag maps, border rules, large-mob clearance, wall discovery, sewer and last-floor overrides. Existing blob callbacks run between the native passes. | Run :core:testTerrainMasks. Retain Java rollback for device testing. |
| Maze generation | Rust grows room, terrain and in-place masks in one JNI call. Random tracks primitive draws so the next campaign roll stays aligned. A mask without walls is a no-op. Dimension-only overloads start with a perimeter to avoid the old infinite search. | Run :core:testMazeParity. Java remains available for aliased columns and unsupported streams. |
| Patch generation | Seeded fill, clustering, corrections and the active random stream run in Rust in a single call. Two byte masks are reused per thread. | Run :core:testPatchParity against the original per-draw JNI adapter. Keep that adapter for older libraries and unknown streams. |
| Patch rooms | Rust calculates fill and clustering for seven built-in room types, opens doors, retries the eight-way connectivity check, removes diagonal edges and paints the edited mask. | Run :core:testPatchRoomParity. Custom subclasses retain their Java overrides. |
| Cone AOE | `dungeon-core/cone_aoe.rs`, port of `ConeAOE.java` | Add the ConeAOE adapter and switch its callers |
| Projectiles | Ballistica line rasterization, collision ordering, soft-solid handling, Level.insideMap outer-ring exclusion and Java-compatible single-cell fallback when the source is on the border | Integrate actual projectile/effect callers and broaden Java golden fixtures |
| Turn scheduling | Canonical scheduler with actor IDs, priorities, delayed scheduling and time compaction | Connect Actor registration/actions, buff scheduling, scene lifecycle and the real game loop |
| Buffs/shields | Poison and Corrosion tick transitions, damage ramps, duration updates and incoming-DOT estimates are returned by Rust in coarse-grained JNI snapshots; Java retains engine callbacks and save/UI ownership | Attach remaining buffs to Char, implement class-specific effects, UI and save-bundle integration |
| Character combat | Hit-roll/RNG order, armor/weapon formulas, CharacterVitals, LifeLink share calculation, ordered damage modifiers, immunity/resistance, Champion ceilings, flat reductions, shields and HP/deathMarked result; Hero.attackSkill, Hero.defenseSkill, Hero.damageRoll and Hero.drRoll numeric rules | Connect real Char/Hero callers; move live ring/equipment/talent/buff lookup, random rolls/procs, LifeLink traversal, riposte callbacks, death hooks and save migration |
| Firearms | Typed firearm profile, magazine/reload/recoil state and tile-based shot resolution | Add game content/entities, balancing, UI, persistence and gameplay integration |
| Blob fields | Shared Blob volume/area tracking, Java-order diffusion, solid-cell blocking, border exclusion, mutable active-area expansion and double-buffer evolution; `Blob.evolve()` now calls Rust once per field tick with borrowed current/next/blocking arrays and a reusable per-instance metadata buffer | Port remaining concrete blob subclasses, terrain/cell-flag effects, Actor scheduling and Bundle adapter; add Java golden-map fixtures |
| Elemental Blob effects | Shared Blob fields; Fire cell decay/spread/extinguish/burn/terrain decisions and Freezing cell decay/extinguish/effect decisions routed through Android JNI; ToxicGas depth-scaled damage; ParalyticGas duration; ConfusionGas Vertigo duration; StenchGas paralysis/quest flags; Freezing Chill/Frost character durations | Add Java golden map/effect fixtures; move remaining actor, buff, terrain, visual and quest-state mutation behind coarse-grained Rust adapters |
| Electrical conduction | `Electricity.evolve()` calls a reusable Rust maximum-source flood over the live charge and water maps. Greatest-source-first traversal preserves the final charge and expanded rectangle without recursion or repeated weaker floods. Tiny inert fields skip the transfer; modified masks/offsets retain the Java fallback. Actor and heap callbacks and the subsequent decrement remain ordered in Java because callbacks can mutate the live field, consume RNG and change other actors. | Run :core:testElectricityParity (720 direct maps, 4,080 live ticks, exact buffers, area, volume, saves, paralysis, wand charges, RNG, mutating callbacks and rejected layouts). Rust tests also cover a 384² connected pool without recursion. |
| Loot decks | Native category draw, alternate refill and consumption, artifacts never refill, and the overall two-deck schedule. Seeded draws skip the legacy replay in O(log dropped) without touching the outer RNG. | Run :core:testLootDeckParity. Legacy mutable arrays, seed, dropped counter, Bundle keys, object factories and default-only draws remain compatible. Nonstandard map weights and invalid input use the original Java branch; device testing remains outstanding. |
| Inventory and bags | Recursive bag containers, item stacking/similarity, equipment slots and iteration order, lost-inventory rules, bag cycle prevention and item lookup; versioned `InventorySaveV1` snapshot DTO with nested-bag/equipment round-trip and duplicate-ID validation tests | Map legacy `Bundle` fields and stable content IDs into the DTO in the Android adapter; preserve unknown legacy item payloads; add Java golden fixtures and connect actual Android production callers. The DTO alone does not count as save/runtime migration |
| Room layout | Inclusive room bounds, interior/edge checks, reciprocal neighbour graph, connection limits, entrance/exit rules, door ordering/type changes and legacy Bundle values | Integrate with real level-generation callers and save/load adapters; add full generator golden fixtures |
| Room placement | Builder.findFreeSpace, room-angle calculations and Builder.placeRoom positioning/connection flow; Java rounding and RNG tie/dimension decisions injected through callbacks | Verify placement against full Java generated-layout fixtures and connect the runtime Builder adapter |
| Mine gold placement | Rust counts existing gold walls, shuffles rooms, enumerates eligible walls, grows veins and returns the signed quota and original room permutation. On a stalled pass it retains the unplaced quota and exits. | Run :core:testMineGoldParity. Java supplies heap quantities and retains custom room/level overrides and the original fallback. |
| Caves boss arena generation | `dungeon-core/caves_arena.rs` generates the complete 33×42 ellipse, gate, patch/wires, mirrored entrance and corner variants, nested cave decoration seed, upper exit geometry and dry pylon route mask in one JNI transaction. Java retains transition/tilemap identities and the existing native PathFinder validation (including public pylon lists). Live floor-visual flags and stronger-boss challenge flags are honored. Mutable custom arena/gate rectangles and subclass builds retain the Java generator. | Run :core:testCavesArenaParity (640 maps, 576 accepted, 64 rejected; independent original Java decoration reference, exact nested RNG, pylon distance map, modified floor visuals, saved transitions and custom fallbacks). |
| Halls boss arena generation | `dungeon-core/halls_arena.rs` generates the complete 32×32 arena terrain, all five column profiles, both seeded patch masks, decorations, centerpiece layout, entrance/exit cells and preliminary passability from live terrain flags in one JNI transaction. Java instantiates the same transitions and tilemaps; the existing native PathFinder validates the route and retains its public distance buffers. Unknown streams, older JNI libraries and subclass overrides retain the legacy builder. | Run :core:testHallsArenaParity (640 maps, including 80 subclass fixtures, modified passability flags and 38 deliberately disconnected retry cases; exact RNG, tiles, passability, pathfinding state, transitions, saved destination and visuals). |
| Cave terrain decoration | Rust evaluates room corners against connected doors and terrain flags, then decorates floors and mines decorative wall gold in the original scan order. Java preserves merge hooks, trap identities and custom gold callbacks. | Run :core:testCaveTerrainParity (480 seeded maps, 1,985 removed traps, mutable floor visuals and exact RNG continuation). |
| Biome decoration | `dungeon-core/biome.rs` runs Sewer, Prison, City and Halls tile passes in linear scan order. Prison rooms retain bottom-up chasm rolls. Halls uses live terrain flags and returns the RNG to Java before room merge hooks. | Run :core:testBiomeParity for 1,600 seeded maps. Keep Java rollback for modified offsets, unsupported layouts and older native libraries. |
| Regular level rules | Room-count adjustments, first-floor and large-floor mob limits, mob/respawn/destination cell predicates, base item count, Dried Rose petals, cached-ration schedule/cap, guide-page chance, lore target floors and spyglass loot truncation | Connect to Java-compatible RNG and room/item adapters; add seeded full-floor golden fixtures and runtime caller integration |
| Regular builder | `setupRooms` classification, weighted room duplication, stable deduplication, two shuffles, jitter and main-path budget; `createBranches` candidate selection, connector creation, retries, branchability rolls and rollback | Connect concrete room subtype descriptors and Java RNG adapter; finish tunnel integration and validate complete seeded generation fixtures |
| Character movement | Chebyshev adjacency, Ally Warp range/priority, interaction eligibility, Vertigo rerolls and previous-position semantics | Connect Char/Level callers, occupancy updates, movement animation, doors, teleport effects and turn spending through one runtime boundary |
| Mob spawn rotation | Native depth-based roster, rare additions, randomized Shaman/Elemental variants, alternate rolls and exact Collections.shuffle order using a fixed nine-entry buffer. | Run :core:testMobRotationParity (24,576 ordered class-list and RNG-tail comparisons, including modified RARE_ALTS maps). Java retains class identity, public rare-alternative mapping, actual Mob construction, scheduler, and original fallback for custom inventories/trinkets or absent JNI. |
| Mob AI target selection | `Mob.chooseEnemy` forced Dread/Terror, aggression, current-target retarget rules, Amok tiers, Ally/Enemy candidate filters, Charm exclusion, canAttack/distance/hero tie-break and AfterImage selection | Connect real Actor/Level/Buff/FOV/PathFinder data; reproduce the temporary Java HashSet iteration order and verify Java/Rust target-choice fixtures before switching callers |
| Mob AI state behavior | Decision kernel for Sleeping, Wandering, Hunting, Investigating, Fleeing and Passive; classic/stealth detection formulas; recent-attacker replacement, large-mob side-step requests and stealth waypoint cycling | Wire Actor/Level/Buff/RNG/pathfinding/scheduler adapters; add Java-vs-Rust golden fixtures for every state and stealth override; switch Mob.act callers only after Java/Rust golden fixtures and Android integration tests |
| Mob path policy | Rust builds both routing masks from a single actor snapshot, evaluates crystal exceptions, reuses BFS storage, repairs the cache and chooses the next step. | Run :core:testMobNavigation. Retain the previous adapter for unknown modifyPassable overrides and older libraries. |
| Pseudo-3D | Oblique debug projection plus CPU-side DDA first-person wall queries in `dungeon-render`; `dungeon-fps` provides the separate cylindrical-target hitscan/occlusion query | GPU renderer, elevation snapshots, wall/floor projection, depth occlusion, lighting, asset loading, Android surface integration and performance tests |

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
| 0 | Inventory and reproducible baseline | SLOC scanner and Rust CI exist; Android Gradle baseline and physical-device app smoke tests still need separate recorded checks |
| 1 | Utilities, geometry, grid, pathfinding and RNG | Pure Rust implementations and host tests exist; Java golden fixtures and runtime call-site migration remain |
| 2 | Visibility and projectiles | ShadowCaster and Level FOV composition are live with host parity checks. Continue physical-device and projectile coverage. |
| 3 | Actor scheduling and buffs | Canonical scheduler, buff timers/counters and shield processing exist; actual Actor/Char ownership and action-loop integration remain |
| 4 | Character/combat | Hit resolution, equipment arithmetic, damage/health kernels, and deterministic movement/interaction decisions exist; class modifiers and live runtime integration remain |
| 5 | Items and content | Move item behavior, equipment, inventory operations and content registries behind explicit Rust APIs; retain legacy IDs |
| 6 | Dungeon generation and persistence | Port level generation and versioned save models; round-trip existing saves without data loss |
| 7 | Rendering and platform boundary | Connect Rust-owned world snapshots to rendering; verify the first-person pseudo-3D renderer on Android devices |
| 8 | Legacy retirement and 100% gate | 100% Rust production SLOC; all in-scope callers switched; parity tests, save compatibility, platform builds and smoke tests pass |

## Recently connected production calculations

- `Hero.attackSkill` now sends one resolved equipment/talent/buff snapshot through JNI to `dungeon_core::hero_combat::hero_attack_skill`. Java still owns equipment and buff lookup plus the `LiquidAgilACCTracker` use decrement; Rust owns the deterministic multiplier order and final rounded attack value.
- `Hero.damageRoll` now sends already-rolled weapon/Ring of Force values, augment scope, Physical Empower bonus and Weapon Recharging points through JNI to `hero_combat::hero_damage_roll`. Rust owns augmentation arithmetic, additive ordering, talent scaling and the final non-negative clamp; Java retains RNG, equipment/buff lookup, buff consumption and sound playback.
- `Hero.drRoll` now sends already-rolled armor and weapon defense values, Strength requirements and HoldFast bonus through JNI to `hero_combat::hero_damage_reduction`. Java retains `super.drRoll()` and the armor/weapon RNG calls in their legacy order; Rust applies Strength penalties, ignores non-positive equipment contributions and adds HoldFast after both rolls.
- `Mob.getCloser` supplies live terrain, visibility, actor positions and the previous route in a single JNI call. The native planner distinguishes immediate collision rules from visibility-aware routing, preserves the guardian distance map and distinguishes a null path from an empty path. Java still performs the original move callback and keeps the public game state.

## Current FPS migration slice

The Android FPS test mode is now a playable vertical slice driven by the Rust-owned session in `dungeon-android`/`dungeon-fps`:

- A bounded 120 Hz fixed-step simulation owns continuous movement, collision, yaw/pitch, aim-ray generation, AK-profile fire cadence, magazine/reload/recoil, wall-occluded hitscan, enemy perception/AI and authoritative HP/damage.
- The Rust GPU viewmodel pipeline composes glTF parent/local matrices, animates the AK-102 receiver/bolt/magazine, applies a matte-black graphite finish, adds the under-handguard flashlight mount/body/lens and generates two rounded black-wolf paws. It exports model-space position/normal/UV/RGBA data rather than screen-space projections. The foreground viewmodel uses a close lower-centre/right bodycam transform and keeps depth testing while disabling face culling only for that draw. Weapon bob advances from post-collision player velocity, so pushing into a wall does not animate footsteps.
- The Android touch adapter tracks movement, look and held fire as separate pointers. A second right-side pointer can aim while another holds fire. Rust applies camera sensitivity, pitch limits, and simulation state; Java only forwards touch intent.
- Rust DDA provides wall columns and the wall-distance query used for hitscan occlusion. The enemy billboard shares the same camera-horizon projection as the room, keeping it aligned when the player looks up/down.
- Bodycam-style camera roll/sway, radial fisheye post-processing, chromatic fringe, vignette, sensor grain and scanlines are presentation-only; they do not affect collision or hit resolution. The flashlight toggle is Rust-owned and its cone is positioned/oriented from the mounted lamp's transformed local lens and axis.
- The render camera now interpolates previous/current 120 Hz fixed-tick poses using the simulation accumulator remainder. Position, pitch, roll and lateral offset are blended; yaw uses the shortest angular path. Large position discontinuities snap rather than crossing intervening geometry. The world camera and foreground weapon/paws use the same presentation pose, while authoritative aim rays, collision and hit resolution retain the live simulation pose.
- **Weapon audio:** the optional `libdungeon_audio_android.so` is a separate Rust/Kira/CPAL JNI library built against Android API 26; Java loads it dynamically only on API 26+ after the gameplay library is already running. Rust pre-decodes four distinct stereo CC0 near-field AK reports plus magazine-release/insert/bolt one-shots, selects shot takes with a deterministic xorshift stream, owns the AAudio output and master gain, and applies a restrained room-reverb track; events are triggered by Rust simulation flags. The platform-independent `dungeon-audio` crate also generates the 22.05 kHz PCM fallback WAVs; Java only transfers those bytes to LibGDX when the optional native mixer is unavailable. Android API 21–25 and devices where native audio initialization fails continue using the LibGDX fallback. The main `libdungeon_android.so` remains independent of AAudio and retains the app's API 21 minimum.

This remains a **test arena**, not a completed campaign. The arena and single enemy are synthetic Rust-owned fixtures; live generated dungeon levels, production `Char`/`Mob` actor snapshots, level transitions, campaign saves, multiple enemy content definitions, sound and device-level latency/frame-time profiling remain outstanding. The renderer still needs floor/ceiling plane casting, a general scene depth/occlusion solution, textured environment materials and a scalable lighting/post-processing pipeline.

## SLOC measurement and milestones

The scanner counts non-empty, non-comment-only production source lines and excludes tests, generated output, build folders, assets and documentation. Its maintained roots are:

- `rust/`
- `core/src/`
- `SPD-classes/src/`
- `android/src/`
- `services/`

1. Define a versioned runtime adapter for one complete subsystem, with stable character IDs, tile positions, health state and action events.
2. Add Java/Rust golden fixtures for movement legality, Mob target choices and HashSet tie ordering, Mob cached-path repair/retargeting, Hero attack/defense/damage calculations (including Java float order and RNG inputs), blob diffusion, fire/freezing interactions, gas damage, inventory stacking/iteration, room placement/connections, line of sight, hit resolution and damage outcomes.
3. Connect complete operations across one coarse-grained boundary. Avoid a JNI crossing for every small calculation.
4. Switch one production caller path at a time, retaining the Java implementation as a rollback adapter until parity and host parity fixtures and Android device smoke tests pass. Mob navigation has Java-vs-Rust plan comparisons. Physical campaign smoke tests remain required.
5. Then connect the new inventory/bag model to real Item/Belongings callers, then move remaining item behavior and dungeon generation/save state; these are still major sources of maintained production logic needed to reach 100%.

Run the scanner regression tests and report from the repository root:

```sh
python3 tools/test_rust_migration_metrics.py
python3 tools/rust_migration_metrics.py
```

The report shows the current Rust share, the gap to the 75% interim milestone and the 100% final goal. Recalculate after every substantial migration or source-scope change. Historical percentages must not be copied forward as current measurements.

## Host overlay profiling

Synthetic Linux x86-64 release JNI runs, not Android FPS measurements:

- Mob spawn rotation: 0.96x / 1.51x / 1.83x / 1.47x / 1.04x for the five regions, respectively, in a synthetic host release JNI benchmark (20,000 roster builds per round, five median rounds after four warmups, no active hero). Sewer rosters were effectively flat/slightly slower; the benchmark excludes Mob construction and is not an Android frame-time measurement.
- Biome decoration and mine gold placement on synthetic 48×48 maps with 25 rooms, including map reset and hashing (median of seven rounds of 180 calls after four warmups). Sewer 1.45x, Prison 1.53x, City 1.83x, Halls 2.09x, mine gold placement 5.56x (71,023 to 12,775 ns). Each round checks map hashes and the following random draw against Java.
- Electrical conduction: 2.22–2.84x for 24²–72² water-rich fixtures with uniform source strengths, 26.87–94.65x for fully connected pools with competing strengths (seven median rounds, 250 calls/round after four warmups; includes map reset, reflection, JNI transfer and result hashing). A sparse single-source fixture was 0.24–0.93x; tiny inert fields bypass JNI, but a small conductive field still pays the whole-level transfer. These are propagation-only timings, not whole actor turns or Android measurements.
- Caves boss arena complete build on 500 seeded 33×42 maps per round: 80,456 to 65,776 ns (1.22x), median of seven rounds after four warmups, including level allocation, JNI patch/decorations, pylon pathfinding, map hashing and RNG tail; baseline uses the already-native cave decoration and patch adapters.
- Halls boss arena complete build (including Java level allocation, both masks, transitions, pathfinding, map hashing and RNG tail): 148,230 to 130,440 ns (1.14x), median of seven rounds of 500 seeded builds after four warmups. This compares the existing Rust-patch-backed Java builder with the batched Rust arena backend.
- Cave terrain decoration on the same 48×48 synthetic fixture: 35,186 to 27,642 ns (1.27x), including JNI transfer, map reset and hashing.
- Hidden-door connectivity batches: 1.35–1.69x faster for 16–256 room fixtures. Standalone uniform-weight distance-map calls can be slower after snapshot transfer (0.70–0.87x), so the regular painter uses the combined decision instead of repeating the single-map boundary.
- Grass placement, including patch generation: 2.18–4.25x faster for synthetic 24²–72² maps; the original ordered room hooks and RNG tail match in 640 parity fixtures.
- Seeded loot-deck transitions: 1.22x at 0 prior drops, 4.64x at 64, 16.27x at 256, 61.29x at 1,024 and 462.31x at 10,000 (109,104 ns to 236 ns). Synthetic Potion deck, five median measured rounds after three warmups, excluding item construction; each round compares a rolling checksum of the selected indices. The JNI adapter uses reusable native transfer vectors and retains array identity except on refill. These are host deck-transition timings, not overall game or Android FPS speedups.
- Trap placement: 2.00–7.61x on ordinary synthetic room maps and 1.24–5.55x on extra-trap maps (24²–72²). Indexed rank selection preserves duplicate candidates and first-occurrence removal. 640 live Java/Rust fixtures cover room hooks, weighted types, visibility, position, RNG and the temporary passable mask.
- Water placement, including patch generation: 1.09–1.13x faster for regular-room fixtures, 1.04–1.06x on mixed-hook fixtures after restricting each transfer to its validated cell span; 720 painter parity fixtures include hooks that observe earlier map mutations.

Keep the legacy fallback and require on-device smoke and performance measurements before claiming Android speedups.

## Migration rules

1. **Preserve a working Android baseline.** Keep the current application buildable while Rust vertical slices are developed.
2. **Inventory before porting.** Map Java callers, platform dependencies, serialization formats, save compatibility and behavior.
3. **Port reusable deterministic systems first.** Geometry, grids, RNG, ray traversal, pathfinding, combat arithmetic and data transformations need Rust unit tests and Java golden fixtures.
4. **Build the real-time FPS loop separately.** Use a bounded fixed-step simulation and render independently. Do not port `Actor.act()`, `Actor.spend()` or tile-action queues into the FPS runtime.
5. **Connect complete vertical slices.** A player must be able to move, aim, fire and reload against an enemy in a first-person room before expanding content.
6. **Switch Android production callers one subsystem at a time.** Use a narrow adapter and retain Java rollback code only while it still has active callers.
7. **Migrate saves explicitly.** Use versioned Rust data models and round-trip fixtures. Never silently discard unknown fields or overwrite existing user saves.
8. **Remove Java only after replacement is complete.** Confirm no production caller remains, tests and parity fixtures pass, and Android build/device smoke tests succeed.
9. **Re-measure SLOC.** A parallel Rust reimplementation does not count as migrated until the Android production path calls it.

## Priority sequence

### A — FPS foundation
- Continuous player coordinates and movement/collision.
- Android touch-look, optional gyroscope, yaw/pitch limits and aim ray.
- Real-time weapon state, automatic/semi-automatic cadence, ammunition, reload and recoil.
- Hit volumes, deterministic hit resolution, health and damage events.

### B — First playable Android vertical slice
- The original campaign Level snapshot converted to the cached Rust world mesh and rendered through the GLES3 perspective/depth path.
- One player, up to 32 selected simultaneous enemies and up to 64 heap records in the FPS bridge, one weapon and real-time damage.
- Android touch controls, HUD, sound and lifecycle handling.
- Deterministic replay tests and a physical-device smoke test.

### C — Pseudo-3D renderer and content
- Active GLES3 perspective camera, shared world/enemy depth buffer, cached tile mesh and separate foreground weapon pass (integrated baseline).
- Continue with per-cell terrain/elevation metadata, traversable stairs/ramps, low-poly props/enemies, occlusion and localized lighting.
- Dedicated weapon viewmodel pass; first model candidate only after licensing approval.
- Android performance, memory, heat and touch-to-view latency tests.

### D — Legacy gameplay migration
- Reusable inventory, items, buffs, room generation, enemy behavior, saves and UI models.
- Java/Rust compatibility fixtures for every switched subsystem.
- Delete obsolete Java gameplay classes only when all Android call sites are migrated.

### E — Completion gates
- At least 75% Rust production SLOC for the interim milestone.
- 100% Rust production SLOC for the final migration goal, with documented Android platform-glue exceptions only.
- Android debug/release Gradle builds and install/launch smoke tests pass.
- Rust formatting, tests and Clippy pass; no critical regressions, save loss or unresolved parity failures.
- The first-person renderer, weapon assets and performance claims are backed by committed files and reproducible tests.

## Licensing and provenance

The repository retains inherited Shattered Pixel Dungeon licensing obligations. A Rust rewrite or removal of a platform launcher does not relicense inherited Java/assets. Preserve upstream notices, track third-party assets and complete the separate review in [LICENSING_AND_CLEAN_REWRITE.md](LICENSING_AND_CLEAN_REWRITE.md) and [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md).
