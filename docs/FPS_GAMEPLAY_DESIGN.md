# Real-time first-person FPS gameplay architecture

## Product direction — 2026-12-10

RUST COOL Dungeon is an **Android-only, fast, hardcore, real-time first-person shooter**. The target visual presentation is gritty retro pseudo-3D inspired by the broad visual language of *Buckshot Roulette*. First-person view and continuous combat are the core game, not an optional camera mode over the old turn-based roguelike.

The player must aim, move, fire, reload and react continuously. Combat must not wait for a player turn, enemy turn, menu action or tile-action queue. A fixed simulation substep is an internal engineering detail for stable physics and deterministic tests; it is not a turn and must not create visible action delays.

The game should reward fast target acquisition, precise touch/gyro aiming, movement, positioning and split-second decisions. "Hardcore" means high stakes and a low time-to-kill with fair, readable feedback—not random unavoidable damage or input latency.

**Implementation status:** The inherited Dungeon remains the default application, with an opt-in `FPS MODE` entry on the welcome, title and save-selection screens. The FPS test scene uses a handle-based Rust JNI session and a Rust-authored 20×18 three-room floor with three independently simulated enemy units. Rust owns the bounded 120 Hz simulation, movement/collision, yaw/pitch, aim ray, AK fire/reload/recoil state, wall-occluded hitscan, enemy AI, HP/damage and AK viewmodel projection/animation state. The glTF AK has separate receiver, bolt and magazine nodes; Rust drives the magazine reload timeline, 50 ms firing-bolt cycle, 45 ms muzzle-flash envelope and muzzle-socket projection. Android collects multi-pointer movement/look/fire input and rasterizes returned DDA wall columns and low-poly viewmodel triangles; looking and firing can occur simultaneously, including separate aim and fire pointers. The wall columns now sample the existing prison dungeon texture atlas using Rust-provided wall hit coordinates. The AK viewmodel is drawn in its own stable screen-space pass, separate from bodycam camera movement. Bodycam-style roll/sway, vignette and restrained sensor artifacts remain presentation-only. A bundled CC0 field recording is used for AK fire audio; playback now normalizes the sample and requests full app-level volume without clipping, while magazine/bolt reload cues remain procedural. Enemy billboards are rendered far-to-near against the same camera horizon and queried wall depth as the room. The title screen retains the standalone three-room training floor. In an active run, the in-game menu can open a read-only FPS preview of the current generated `Level`: Java copies passability/pit cells, hero spawn/HP and up to three nearest living enemy `Mob` positions/HP into a bounded JNI snapshot; Rust then owns the FPS session and assigns fast/balanced/heavy combat profiles. The preview returns to the unchanged turn-based floor, so kills, movement, loot and HP are not written back yet. Full `Mob` ability/loot behavior, all-enemy simulation, campaign-state synchronization, floor/ceiling plane casting, general world depth/occlusion, broader biome mapping, GPU lighting and physical-device profiling remain outstanding.

## Real-time core loop

Use a real-time simulation and independent render loop:

1. Collect Android touch/gyro events and build one input snapshot.
2. Advance simulation using a bounded fixed-step accumulator.
3. Update continuous player movement, view angles and collision.
4. Update enemies, hazards and projectiles from elapsed simulation time.
5. Advance weapon fire/reload/recoil state.
6. Resolve raycasts, projectile collisions, damage and death events.
7. Publish an immutable world snapshot to the renderer.
8. Render at the display refresh rate, interpolating between simulation states.

Start with a **120 Hz fixed simulation target** where the device can sustain it; support a 60 Hz target or adaptive quality path on slower devices. Rendering should target stable 60 FPS first; evaluate 90/120 Hz only on devices that sustain them. Bound catch-up work to prevent a long frame creating a spiral of death. Record discarded time in diagnostics rather than introducing an unbounded catch-up loop.

There is no player/enemy turn queue in the new FPS runtime. Do not use legacy `Actor.act()`, `spend()` or actor-priority scheduling as the main game loop.

## First-person movement and camera

### Camera

- First-person camera at player eye height, with continuous yaw and pitch.
- Perspective projection with configurable vertical field of view; begin around 90 degrees as a tuning default.
- Clamp pitch before the view ray becomes singular. Keep yaw continuous/wrapped.
- Separate gameplay camera from weapon viewmodel camera so weapon placement does not distort world visibility.
- Keep camera shake, head bob, weapon sway, motion blur and chromatic effects subtle and adjustable. Never use effects to conceal hits or reduce aim clarity.

### Android aiming

- Use independent left movement and right look/aim touch zones or virtual sticks.
- Expose adjustable horizontal/vertical sensitivity, dead zones, response curves, button sizes and placement.
- Support configurable gyroscope aiming as additive fine control or an optional standalone mode; provide calibration and recentering.
- Build an aim direction as a normalized ray from camera yaw and pitch. The reticle is presentation only; Rust world collision/target data determines hit results.
- Do not require lock-on or automatic aim. Any optional assist must be transparent, adjustable and disabled by default in the hardcore preset.
- Keep touch/gyro filtering minimal and configurable. Never introduce perceptible input delay.

### Movement

- Continuous world-space position and velocity; the room grid is used for static collision, not player snapping.
- Accelerated walk/run, sprint, strafe, friction and wall sliding. Crouch, jump and slide can be added after controller parity.
- Normalize diagonal movement so it is not faster than straight movement.
- Resolve collision continuously and prevent tunneling at the maximum supported speed.
- Separate camera bob/weapon sway from movement physics; animation never feeds back into collision.

## Weapon handling and combat

Weapon handling runs in seconds or simulation steps, never in legacy actor turns.

- Automatic and semi-automatic weapons support continuous trigger input, fire cadence, magazine/reserve ammunition and reload duration.
- Recoil changes weapon/camera presentation and subsequent aim according to game balance; recovery is time-based.
- Spread, projectile speed, penetration, damage and falloff are gameplay parameters, not claims about real firearms.
- Use hitscan rays for weapons intended to feel immediate; use simulated projectiles where travel time and visible trajectories matter.
- Resolve shot results through Rust gameplay collision and damage systems. The renderer may display muzzle flash, tracers, impact sparks, shell ejection and reload animation, but must not decide hits or mutate health.
- Give unmistakable feedback for dry fire, reload start/end, hits, armor, critical damage and death.

### Hardcore fairness and speed

- Fast time-to-kill and scarce ammunition create tension, but critical threats need readable cues and consistent damage rules.
- Avoid attacks impossible to see, cues hidden by ambience, or hitboxes that disagree with rendered silhouettes.
- Difficulty comes from aim, movement, resource pressure and enemy behavior—not artificial input delay or hidden randomness.
- Tune on a repeatable test arena with deterministic combat fixtures before campaign difficulty.

## Dungeon world and pseudo-3D view

Preserve useful dungeon data: room layouts, corridors, doors, loot locations, spawn points and static wall collision. Replace turn-based player motion with continuous world coordinates.

The map grid remains a level-authoring and broad-phase structure. It is not the player's movement unit, aiming unit or real-time combat clock. Each cell/edge must expose geometry and properties required by the first-person renderer and collision/raycast queries.

The first-person renderer should:

- Cast screen-column rays through the 2D grid using DDA to find nearest wall boundaries.
- Use perpendicular camera-space distance for perspective-correct wall projection.
- Produce texture coordinates, wall side and depth for each hit.
- Render floor/ceiling spans or inexpensive plane casting.
- Draw enemies/props as billboards or low-poly meshes with depth testing/occlusion.
- Render the active firearm as a dedicated 3D viewmodel in a separate foreground pass.
- Keep HUD and touch controls in a screen-space pass.

The oblique grid projection is for minimap/debug use only, never the main gameplay camera.

## Rust architecture

| Component | Responsibility | Status |
| --- | --- | --- |
| `dungeon-fps` | Continuous 120 Hz controller/collision, look, weapon/reload/recoil, wall-occluded hitscan, enemy AI/perception and authoritative health/damage; called by the Android FPS session bridge | Add multiple enemy/content definitions, projectile/hazard systems, persistence and device profiling; keep the render loop independent of simulation |
| `dungeon-core` | Health, inventory, deterministic RNG, room/world data, enemy/damage rules and reusable gameplay kernels | Many Rust kernels exist; production caller migration remains |
| `dungeon-pathfinding` | Pathfinding and mob-pathing algorithms | Rust kernels exist; application adapter/parity work remains |
| `dungeon-render` | Oblique debug projection, CPU-side DDA grid raycasting, glTF-backed three-part AK viewmodel loading/projection and muzzle-socket metadata | No hardware-accelerated world renderer, world depth buffer or general scene-occlusion pipeline yet |
| `dungeon-content` (planned) | Weapon/enemy/item definitions, balance and spawn configuration | Planned |
| `dungeon-save` (planned) | Versioned saves for continuous player/world/weapon state and legacy save import | Planned |
| `dungeon-platform` (planned) | Android touch/gyro input, Activity/surface lifecycle, audio and device capabilities | Planned |
| `dungeon-app` (planned) | Runtime orchestration and Android application entry point | Planned |

Keep simulation code independent of LibGDX, Android APIs and graphics APIs. Define a narrow coarse-grained Android adapter; avoid one JNI call per tiny movement or weapon update.

## Java-to-Rust transition strategy

The current repository is a Shattered Pixel Dungeon derivative, not an existing FPS engine. Its Java `Actor` scheduler, `Hero` tile actions, `Mob` turn states and `GameScene` cell-selection flow are designed for turn-based tile play. Mechanical translation would preserve the wrong game loop.

1. Freeze legacy turn-based gameplay as compatibility/reference code; preserve required license notices, settings and save-import behavior.
2. Write behavior-neutral specs for reusable systems: inventory, item IDs, room topology, loot tables, textures, localization and save provenance.
3. Maintain Java golden fixtures for deterministic legacy behavior.
4. Build the real-time Rust FPS: hit volumes/damage, enemy simulation, weapon definitions and immutable world snapshots after the existing controller.
5. Introduce a narrow Android adapter and migrate complete vertical slices, not disconnected methods.
6. Switch Android production callers to Rust only after parity tests, save compatibility and device smoke tests pass.
7. Delete old Java gameplay code only after no Android production caller depends on it. Never remove Android bootstrap/platform code without a tested Rust/NDK replacement.

## Milestones

- **Stage 1 — controller:** continuous movement, collision slide, look input, yaw/pitch limits, aim ray.
- **Stage 2 — combat simulation:** authoritative weapon state, fire cadence, reload, recoil, health/damage and deterministic hit resolution.
- **Stage 3 — enemy runtime:** continuous enemy perception, navigation, attack tells, projectiles and damage events.
- **Stage 4 — pseudo-3D rendering:** DDA wall projection, floor/ceiling, depth buffer, occlusion, lights and HUD.
- **Stage 5 — firearm viewmodel:** approved low-poly model pipeline, weapon socket transforms and animation events.
- **Stage 6 — Android integration:** Activity/surface lifecycle, touch/gyro controls, audio, APK build and device testing.
- **Stage 7 — legacy migration:** inventory, content, level generation, status effects, saves and remaining caller paths.
- **Stage 8 — completion:** at least 75% Rust production SLOC, then final 100% goal; all in-scope Android callers switched and all required verification green.

## Verification gates

- 120 Hz simulation on capable devices; 60 Hz fallback on slower devices without turning updates into player turns.
- Stable Android render frame pacing and bounded memory/thermal behavior.
- Continuous movement and wall collision without grid snapping.
- Responsive touch-look and optional gyro without hidden smoothing delay.
- Held trigger follows elapsed-time fire cadence; reload blocks firing until complete.
- Wall occlusion and hitboxes agree with rendered silhouettes.
- Deterministic input replay produces identical player, weapon and damage state.
- Android debug/release Gradle builds and installation/smoke tests pass.
- Rust formatting, tests and Clippy pass; report exact Rust SLOC share from the merged commit.

See [PSEUDO_3D_DESIGN.md](PSEUDO_3D_DESIGN.md) and [RUST_MIGRATION.md](RUST_MIGRATION.md) for renderer and migration details.
