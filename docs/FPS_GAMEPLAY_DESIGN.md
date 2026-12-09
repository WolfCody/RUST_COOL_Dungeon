# Real-time first-person FPS gameplay architecture

## Product direction — 2026-12-10

The target game is a **fast, hardcore, real-time first-person shooter** with a gritty pseudo-3D presentation inspired by the broad visual language of *Buckshot Roulette*. First-person view and real-time combat are the core game, not an optional camera mode over the old turn-based roguelike.

The player must aim, move, fire, reload and react continuously. Combat must not wait for a player turn, enemy turn, menu action or tile-action queue. A fixed simulation substep is an internal engineering detail for stable physics and deterministic tests; it is not a turn-based game tick and must not create visible action delays.

The game should reward fast target acquisition, precise mouse/touch aiming, movement, positioning and split-second decisions. "Hardcore" means high stakes and a low time-to-kill with fair, readable feedback—not random unavoidable damage or input latency.

**Implementation status:** the new Rust `dungeon-fps` crate provides an initial fixed-step clock, continuous horizontal movement with grid collision, mouse-look, an aim ray and real-time automatic weapon/reload timers. It is a host-testable simulation foundation, not a complete playable FPS. The existing Java/LibGDX application remains active and has not yet been switched to this runtime.

## Core game loop

Use a real-time simulation and independent render loop:

1. Collect raw input events and build one input snapshot.
2. Advance the simulation using a bounded fixed-step accumulator.
3. Update player movement, view angles and collision.
4. Update enemies, hazards and projectiles from elapsed simulation time.
5. Advance weapon fire/reload/recoil state.
6. Resolve raycasts, projectile collisions, damage and death events.
7. Publish an immutable world snapshot to the renderer.
8. Render at the display refresh rate, interpolating between the last two simulation states.

Start with a **120 Hz fixed simulation target** where the platform can sustain it; support a 60 Hz target or adaptive quality path on slower devices. The renderer may run at 60/90/120 Hz independently. Bound catch-up work to prevent a long frame from creating a spiral of death. If time must be discarded, record it in diagnostics rather than silently running an unbounded loop.

There is no player/enemy turn queue in the new FPS runtime. Do not use the legacy `Actor.act()`, `spend()` or actor-priority scheduler as the main gameplay loop.

## First-person movement and camera

### Camera

- First-person camera at the player's eye height, with continuous yaw and pitch.
- Use a perspective projection and configurable vertical field of view; start around 90 degrees as a tuning default, not a fixed requirement.
- Clamp pitch before the view ray becomes singular. Keep yaw continuous/wrapped.
- Separate gameplay camera from the weapon viewmodel camera so weapon placement does not distort world visibility.
- Keep camera shake, head bob, weapon sway, motion blur and chromatic effects subtle and adjustable. Never use them to conceal hits or reduce aim clarity.

### Aiming

- Desktop: raw relative mouse deltas by default, separate horizontal/vertical sensitivity, no forced mouse acceleration, adjustable FOV and optional ADS sensitivity scaling.
- Touch: independent left movement stick and right look/aim stick, adjustable dead zones, sensitivity curve and button placement. Support gyroscope aiming as an optional additive input.
- Aiming direction is a normalized ray derived from camera yaw and pitch. The crosshair is a presentation guide; gameplay resolves hits against the authoritative world collision/target data.
- Do not require lock-on or automatic aim. Any optional assist must be transparent, tunable and disabled by default in the hardcore preset.
- Never smooth raw desktop aim in a way that adds perceptible latency. Touch filtering may be separately tuned.

### Movement

- Continuous world-space X/Y position and velocity; the room grid is used for static collision, not to snap the player between cells.
- Accelerated walk/run, sprint, strafe, air control, friction and wall sliding. Crouch, jump and slide can be added after basic controller parity is proven.
- Normalize diagonal movement so it is not faster than straight movement.
- Resolve collision continuously against wall geometry and prevent tunneling at the maximum supported speed.
- Separate camera bob/weapon sway from movement physics. Animation must not feed back into collision.

## Weapon handling and combat

Weapon handling runs in seconds or fixed simulation steps, never in legacy actor turns.

- Automatic and semi-automatic weapons support continuous trigger input, fire cadence, magazine/reserve ammunition and reload duration.
- Recoil changes weapon/camera presentation and subsequent aim according to weapon balance; recovery is time-based.
- Weapon spread, projectile speed, penetration, damage and falloff are game-balance data, not claims about real firearms.
- Use hitscan rays for weapons intended to feel immediate; use simulated projectiles where travel time and visible trajectories matter.
- Apply shot results through gameplay collision and damage systems. The renderer may display muzzle flash, tracers, impact sparks, shell ejection and reload animation but must not decide a hit or mutate health.
- Give players unmistakable feedback for dry fire, reload start/end, hits, armor, critical damage and death.

### Hardcore fairness

- Fast time-to-kill and scarce ammunition can create tension, but critical threats need readable cues and consistent damage rules.
- Avoid enemy attacks that are impossible to see, audio cues hidden by ambience, or hitboxes that disagree with rendered silhouettes.
- Difficulty should come from aim, movement, resource pressure and enemy behavior—not random input delay.
- Add a training/test arena and deterministic combat fixtures before tuning campaign difficulty.

## Dungeon world and pseudo-3D view

Preserve the useful dungeon data: room layouts, corridors, doors, loot locations, spawn points and static wall collision. Replace turn-based player motion with continuous world coordinates.

The map grid remains a level-authoring and broad-phase structure. It is not the player's movement unit, aiming unit or real-time combat clock. Each cell/edge must expose the geometry and properties required by the first-person renderer and collision/raycast queries.

For the initial pseudo-3D renderer:

- Cast screen rays through a 2D grid using a DDA traversal to find wall boundaries and distance.
- Use perspective-correct wall projection, texture coordinates and depth correction.
- Render floor/ceiling planes or layered low-poly geometry; do not rely on a flat isometric camera for the main game view.
- Draw enemies, props and pickups as camera-facing billboards or simple low-poly meshes with depth testing and occlusion.
- Render the active weapon as a dedicated 3D viewmodel attached to the first-person camera.
- Keep the HUD and crosshair in a separate screen-space pass.
- Support per-pixel or per-column depth information so sprites and viewmodel effects do not appear through nearer walls.

The existing oblique grid projection in `dungeon-render` remains useful for minimap/debug visualization or legacy compatibility. It is not the main first-person projection.

## Rust architecture

| Component | Responsibility | Status |
| --- | --- | --- |
| `dungeon-fps` | Fixed-step clock, real-time controller, mouse-look, aim ray, automatic fire/reload/recoil timers | Initial Rust crate passes workspace formatting, 17 FPS unit tests, and Clippy in workflow run [#48395783474](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48395783474); app integration and full FPS gameplay remain outstanding |
| `dungeon-core` | Health, inventory, content definitions, deterministic RNG, room/world data, enemy and damage rules | Many pure Rust legacy-compatible kernels exist; integration/refactoring remains |
| `dungeon-render` | First-person camera projection, DDA wall raycasting, depth buffer, low-poly mesh/sprite passes, post-processing | Existing crate has oblique projection/depth math only |
| `dungeon-content` (planned) | Weapon/enemy/item definitions, balance and spawn configuration | Planned |
| `dungeon-save` (planned) | Versioned saves for the new continuous world/player/weapon state and migration from legacy saves | Planned |
| `dungeon-platform` (planned) | Mouse/touch/gyro input, window/surface lifecycle, audio and device capabilities | Planned |
| `dungeon-app` (planned) | Runtime orchestration and application entry point | Planned |

Keep simulation code independent of LibGDX, Android, JNI and graphics APIs. Define coarse-grained interfaces between Java platform glue and Rust while the old runtime remains active; avoid one JNI call per tiny movement operation.

## Java-to-Rust transition strategy

The current repository is a Shattered Pixel Dungeon derivative, not a pre-existing FPS engine. Its Java `Actor` scheduler, `Hero` tile actions, `Mob` turn states and `GameScene` cell-selection flow are designed around turn-based, tile-targeted play. Mechanical translation of those classes would preserve the wrong game loop.

Use a controlled replacement strategy:

1. **Freeze the turn-based runtime as legacy compatibility/reference.** Keep notices, save handling and launcher behavior intact while the new runtime is being developed.
2. **Write behavior-neutral specs for reusable systems.** Inventory, item IDs, room topology, loot tables, textures, localization and save provenance can be migrated or adapted separately.
3. **Build the real-time Rust runtime.** The first slice is `dungeon-fps`; next add collision/raycasting, player health/damage, enemies updated in continuous time, weapon definitions and world snapshots.
4. **Introduce a narrow platform adapter.** Collect input on the Java/LibGDX side initially and deliver a frame snapshot to Rust. Rust returns state/events; the renderer consumes a snapshot. Move the actual render path to Rust only when the graphics backend is ready.
5. **Replace vertical slices end-to-end.** A player can move/aim/shoot against one room and one enemy before migrating more of the legacy game. Then add pickups, doors, enemy archetypes, room transitions and campaign persistence.
6. **Retire Java gameplay modules only after no production caller uses them.** Keep Java platform startup or menus temporarily where necessary; record remaining Java SLOC and do not claim migration from a parallel Rust implementation alone.

Do not port the turn scheduler or turn-spend model into the new FPS runtime. Old pathfinding may still support enemy navigation on room geometry, but its route selection must not quantize player movement or delay real-time combat.

## First implementation roadmap

### Stage 1 — simulation foundation (current slice)

- Fixed-step clock with bounded catch-up and interpolation fraction.
- Continuous movement, acceleration, sprint, diagonal normalization and wall sliding.
- Raw mouse-look with yaw wrap and pitch clamp.
- Camera aim ray.
- Real-time automatic fire interval, magazine/reserve state, reload completion and recoil recovery.
- Unit tests for time accumulation, input validation, collision, movement and weapon timers.

Exit gate: Rust formatting, all workspace tests and Clippy pass; add Java-free tests for all controller/weapon behavior.

### Stage 2 — collision and hitscan

- Build world collision from room wall data.
- Add a ray-vs-grid DDA query that returns first wall, distance, normal and texture coordinate.
- Add ray-vs-target hit volumes and consistent world-space hitboxes.
- Resolve damage events in Rust and add repeatable fixtures for head/body/armor/cover interactions.

### Stage 3 — enemy real-time simulation

- Replace discrete enemy turns with continuous state machines (patrol, investigate, engage, reposition, reload, retreat).
- Run expensive perception/path planning at a bounded cadence while movement, firing and damage remain time-based.
- Ensure every enemy attack has an observable tell and the same deterministic timing under replay fixtures.

### Stage 4 — first-person pseudo-3D renderer

- DDA wall rendering, perspective correction and depth buffer.
- Low-poly prop and enemy rendering, contact shadows and localized lights.
- Retro render target/post-processing and screen-space HUD.
- Separate first-person weapon viewmodel and world meshes.
- Keep a low-quality mode for mobile hardware.

### Stage 5 — AK-47 and weapon family

- Clear asset rights and import the test model.
- Render the AK as a camera-space 3D viewmodel; author camera/hand placement, muzzle socket and magazine socket.
- Add idle, aim, firing, recoil, reload and empty states.
- Add additional weapons through data-driven `WeaponSpec` definitions, not per-weapon engine branches.

### Stage 6 — integration and migration

- Add the Rust runtime adapter to the Android and desktop applications.
- Run identical deterministic input replays on desktop and Android.
- Migrate world content, enemy archetypes, inventory, pickups and saves.
- Remove Java gameplay modules only after their Rust replacements are used by the production runtime and platform/build/save checks pass.

## Performance and input targets

Treat these as engineering targets to validate, not current measured results:

- 120 Hz simulation on capable devices; 60 Hz fallback where required.
- Raw desktop mouse input with no artificial smoothing latency.
- Responsive touch aiming with configurable dual-stick and optional gyro controls.
- Bounded per-frame simulation catch-up.
- Stable frame pacing and no allocation-heavy per-frame world rebuilds.
- Low-resolution retro world render with crisp UI and scalable texture/lighting budgets.

## Acceptance criteria for a playable vertical slice

- Start a first-person session in a generated room.
- Move in all directions continuously and slide along walls without crossing them.
- Aim independently on horizontal and vertical axes using mouse or touch.
- Fire a held automatic trigger according to elapsed simulation time.
- Reload and see ammunition transfer only when the reload completes.
- Hit a target only when the actual aim ray/projectile intersects its hit volume without intervening cover.
- Run identical input replays twice and receive identical gameplay outcomes.
- Render a first-person view with correct wall depth and a weapon model or clearly labeled temporary placeholder.
- Pass Rust formatting, tests and Clippy. The Java application remains a compatibility launcher until the new runtime has platform integration.

## Licensing

The Astrien Low Poly AK-47 link is only a candidate asset. The supplied CC BY-NC details must be verified and reconciled with the repository's GPL-derived code and distribution plan before the mesh or any derivatives are bundled. See [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md). Do not remove inherited GPL notices or claim that Rust migration alone changes the project's licensing.
