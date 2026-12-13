# Real-time first-person FPS gameplay architecture

## Product direction — 2026-12-10

RUST COOL Dungeon is an **Android-only, fast, hardcore, real-time first-person shooter**. The target visual presentation is gritty retro pseudo-3D inspired by the broad visual language of *Buckshot Roulette*. First-person view and continuous combat are the core game, not an optional camera mode over the old turn-based roguelike.

The player must aim, move, fire, reload and react continuously. Combat must not wait for a player turn, enemy turn, menu action or tile-action queue. A fixed simulation substep is an internal engineering detail for stable physics and deterministic tests; it is not a turn and must not create visible action delays.

The game should reward fast target acquisition, precise touch/gyro aiming, movement, positioning and split-second decisions. "Hardcore" means high stakes and a low time-to-kill with fair, readable feedback—not random unavoidable damage or input latency.

**Implementation status (2026-12-10):** The inherited Dungeon remains the default application with an opt-in `FPS MODE`. Rust owns the bounded 120 Hz gameplay simulation, continuous movement/look, weapon cadence/reload/recoil, wall-occluded hitscan, enemy AI and health/damage. The Android scene has moved from DDA wall columns and CPU-projected AK triangles to a GLES 3.0 hardware world pass hosted by the existing LibGDX EGL context. Rust builds a cached static tile-grid mesh with floor, ceiling, outer/interior wall faces and height-transition support; the current adapter supplies flat floor=0 and ceiling=2.8 values until legacy floor elevation metadata is connected. The low-resolution offscreen target (480×270, aspect-adapted) retains its color/depth buffers, nearest-neighbour upscaling, perspective matrices, Z testing, back-face culling, hard directional shading, exponential fog, fisheye warp, palette quantization, dithering and restrained sensor effects. Enemies are procedural low-poly 3D proxy meshes sharing world depth instead of billboards. The Rust viewmodel now converts the embedded AK GLB into a matte-black AK-102-style weapon, keeps the receiver/bolt/magazine animated and attaches the two black-wolf forearms/paws. Its camera-space matrix uses a close lower-centre/right bodycam composition with the muzzle aimed forward-left toward the reticle; the foreground pass retains depth testing and disables back-face culling only for the viewmodel draw. A compact under-handguard flashlight mesh is attached to the weapon, and a narrow cone light is driven by Rust's flashlight toggle state (F key / LIGHT touch control). Rust also owns a session-local 20-slot field pack using the existing `dungeon_core::inventory::Bag` model; the Android panel displays its per-frame Rust snapshot. DDA remains in Rust for gameplay collision, line-of-sight and hit occlusion; only the old presentation use of DDA columns has been disconnected. Remaining stages: real pit/stair elevation mapping, jump and vertical collision, imported enemy/prop models, multiple torch/explosion lights, GPU-instanced ballistic shell/blood/debris effects, live campaign item pickup/equipment/save synchronization, Android-device profiling, and moving the GL command backend itself from the Java/LibGDX wrapper to a Rust-owned GLES abstraction.

## Real-time core loop

Use a real-time simulation and independent render loop:

1. Collect Android touch/gyro events and build one input snapshot.
2. Advance simulation using a bounded fixed-step accumulator.
3. Update continuous player movement, view angles and collision.
4. Update enemies and hazards; advance only attacks that explicitly use simulated projectiles.
5. Advance weapon fire/reload/recoil state.
6. Resolve player camera-origin hitscan, hostile projectile collisions, damage and death events.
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

### Four-finger Android claw layout

The FPS touch layout is designed for a four-finger claw grip, not thumb controls.
The player's thumbs support the phone from the lower left and lower right and must
not be required to touch the display. Keep the bottom 20% of the landscape viewport
free of gameplay controls and touch hit regions.

- Left index: continuous movement drag zone in the upper-left/middle field.
- Left middle: dedicated hold-to-fire pad in the upper-left control strip.
- Right index: continuous look/aim drag zone in the upper-right/middle field.
- Right middle: reload, weapon switch, flashlight and contextual interaction in
  the upper-right action cluster.
- Backpack, return-to-2D and lean actions stay in the upper-left strip, outside
  the movement drag field. Quick slots sit along the top centre, not the bottom.
- Drawn bounds and touch hit-testing must use the same normalized rectangles.
  Multi-touch pointers remain independent; releasing one finger must not cancel
  another finger's movement, aim or held trigger state.
- Preserve a clear centre reticle and avoid placing large opaque controls over
  the world view. Use restrained charcoal panels, worn muted-metal borders and
  subdued text; no glossy neon or cartoon styling.

The Wolf Operator portrait at
`core/src/main/assets/sprites/wolf_operator_portrait.png` is the established
health emblem. Reuse it in the compact HP status plate rather than substituting
a generic heart or unrelated icon.

## Movement

- Continuous world-space position and velocity; the room grid is used for static collision, not player snapping.
- Accelerated walk/run, sprint, strafe, friction and wall sliding. Crouch, jump and slide can be added after controller parity.
- Normalize diagonal movement so it is not faster than straight movement.
- Resolve collision continuously and prevent tunneling at the maximum supported speed.
- Separate camera bob/weapon sway from movement physics; animation never feeds back into collision.

## Weapon handling and combat

Weapon handling runs in seconds or simulation steps, never in legacy actor turns.

- Automatic and semi-automatic weapons support continuous trigger input, fire cadence, magazine/reserve ammunition and reload duration.
- Recoil changes weapon/camera presentation and subsequent aim according to game balance; recovery is time-based.
- Spread, penetration, damage and falloff are gameplay parameters, not claims about real firearms.
- Player firearms such as the AK-102 and Saiga-12 use camera-origin hitscan. The nearest target cylinder before the first blocking world surface is selected on the firing fixed step, and Rust applies damage immediately.
- The player's tracer is presentation-only: its head animates from the weapon muzzle to the resolved target, wall/floor/ceiling, or maximum-range endpoint. It has no collision or damage authority.
- Keep simulated projectile entities for hostile ranged attacks and mechanics that explicitly require travel time; ordinary player firearm bullets are not simulated.
- Rust owns player hit selection, world occlusion, damage and death. The renderer may display muzzle flash, the cosmetic player tracer, hostile projectiles, impact sparks, shell ejection and reload animation, but must not decide hits or mutate health.
- Give unmistakable feedback for dry fire, reload start/end, hits, armor, critical damage and death.

### Hardcore fairness and speed

- Fast time-to-kill and scarce ammunition create tension, but critical threats need readable cues and consistent damage rules.
- Avoid attacks impossible to see, cues hidden by ambience, or hitboxes that disagree with rendered silhouettes.
- Difficulty comes from aim, movement, resource pressure and enemy behavior—not artificial input delay or hidden randomness.
- Tune on a repeatable test arena with deterministic combat fixtures before campaign difficulty.

## Dungeon world and pseudo-3D view

Preserve useful dungeon data: room layouts, corridors, doors, loot locations, spawn points and static wall collision. Replace turn-based player motion with continuous world coordinates.

The map grid remains a level-authoring and broad-phase structure. It is not the player's movement unit, aiming unit or real-time combat clock. Each cell/edge must expose geometry and properties required by the first-person renderer and collision/raycast queries.

The active first-person renderer is a GLES 3.0 perspective/depth pipeline hosted inside the existing LibGDX EGL context:

- The original generated Java `Level` remains authoritative for the seeded floor, tile IDs, transitions and campaign state.
- `dungeon-render::world_mesh::build_grid_mesh` converts the captured tile/collision snapshot into a cached 12-float-per-vertex triangle mesh. The Rust bridge exposes the mesh and revision; Java does not rebuild geometry every frame.
- `FpsGpuRenderer` uploads and draws world, enemy and heap meshes with perspective projection, depth testing, fog, directional flashlight lighting and the shared low-resolution fisheye/post-process. The HUD remains a crisp screen-space layer.
- The AK-102 and attached wolf paws use a separate foreground depth pass; their transform and flashlight position must stay aligned with the bodycam camera.
- Rust DDA is retained only for gameplay queries such as player wall distance, hitscan occlusion and enemy line-of-sight. It is not the active screen-column renderer.
- When FPS movement crosses campaign cells, the scene invokes original `Level.occupyCell(hero)` callbacks and reconciles changed map/collision data. A changed terrain snapshot rebuilds the cached mesh and increments its revision.
- The current Android adapter supplies uniform floor height 0.0 and ceiling height 2.8 on walkable cells. Chasms and selected props have special geometry, but full per-cell elevation, stairs/ramps and matching vertical collision/navigation are still incomplete.
- Do not introduce a second EGL context or replace the original campaign entry point with a synthetic test arena. Moving GLES command submission from Java/LibGDX into a Rust-owned backend is a later milestone, not a prerequisite for using the current renderer.

The oblique grid projection is for minimap/debug use only, never the main gameplay camera.

## Rust architecture

| Component | Responsibility | Status |
| --- | --- | --- |
| `dungeon-fps` | Integrated 120 Hz controller/collision, look, weapon/reload/recoil, wall-occluded hitscan, enemy perception/AI and authoritative health/damage; called by the Android FPS session bridge | The shared enemy brain currently has Idle/Investigating/Chasing/WindingUp/Recovering/Dead states and one generic telegraphed close attack. The 23 Mob visual families have coarse movement/size/damage profiles, not 77 complete original behaviors. Add real ranged/projectile events, special abilities, status effects, summons, boss phases, dynamic actor registration and device profiling. |
| `dungeon-core` | Health, inventory, deterministic RNG, room/world data, enemy/damage rules and reusable gameplay kernels | Many Rust kernels exist; production caller migration and parity coverage remain |
| `dungeon-pathfinding` | Pathfinding and mob-pathing algorithms | Rust kernels exist; application adapter/parity work remains |
| `dungeon-render` | Gameplay DDA queries, cached Rust grid-to-triangle world-mesh generation, glTF-backed AK viewmodel mesh processing and camera math | Active Android scene uses `FpsGpuRenderer` for GLES3 perspective/depth submission in the existing LibGDX EGL context. Improve height-aware terrain/props/lighting and device performance; a Rust-owned GLES command backend is future work. |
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
- **Stage 3 — enemy runtime (partially integrated):** shared continuous perception/pursuit and telegraphed melee attacks plus coarse profiles for the 23 visual families. Remaining work is real ranged/projectile attacks, per-class movement and abilities, status effects, summons and unique boss phases.
- **Stage 4 — GLES3 world rendering (baseline integrated):** perspective/depth world, low-poly enemy/heap meshes, foreground weapon pass and bodycam/fisheye post-process are already active. Remaining work is seed-snapshot golden tests, full terrain/elevation metadata, traversable stairs/ramps, collision/navigation parity, more props/lights and Android-device profiling.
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


## Tactical combat feedback — seven HUD features

The Android campaign HUD adds lightweight, presentation-only feedback derived from
the Rust frame snapshot. These elements never select targets, apply damage or alter
simulation state:

1. **Threat compass:** live hostile contacts are projected around the top-centre
   compass from their Rust world positions and the player's Rust yaw.
2. **Nearest-contact readout:** distance and current health of the nearest living
   hostile are shown without auto-aim or target lock.
3. **Hit confirmation:** a brief text confirmation appears when a hostile's
   authoritative Rust health decreases.
4. **Neutralization counter:** confirmed hostile deaths increment a run-session
   counter; it is informational and does not change campaign rewards.
5. **Damage feedback:** a restrained red edge flash is triggered by a decrease
   in Rust-authoritative player HP.
6. **Low-ammunition warning:** the HUD warns when the active magazine is nearly
   empty or empty while reserve ammunition remains.
7. **Reload progress strip:** a compact progress bar follows Rust's normalized
   reload timeline and is not an independent timer.

All seven are visual-only and add no new audio cues. They remain inside the
existing HUD layer, preserve the centre view and do not add touch hit regions.


## FPS field-pack interaction model

The FPS backpack remains a view over the live campaign `Hero/Bag` objects; it
does not create a second inventory authority. The panel now supports row selection,
a compact item description, safe FPS actions for the operator radio and field
medkit, direct item dropping into the current campaign heap, and nested-container
navigation with a return path. Items whose legacy actions open turn-based targeting
windows or consume actor turns are intentionally not executed from FPS until they
have explicit real-time adapters. This avoids silently advancing the old turn queue
inside the 120 Hz FPS session.


## FPS quick-slot and equipment interaction pass

The field pack can now display equipped campaign gear alongside backpack items
at the root level. Equipped rows are marked `[WORN]`; the gear action can equip
or unequip supported campaign weapons, armor, rings and artifacts through their
existing item APIs. Cursed equipment remains protected. Armor seal-transfer and
misc-slot swaps that require a legacy `WndOptions` are deliberately refused in
FPS mode rather than opening an invisible turn-based dialog.

The `SLOT` action enters assignment mode. The player then taps one of the six
existing top-centre quick slots; the original `Dungeon.quickslot` object remains
the only assignment authority. Tapping a quick-slotted bag opens its nested
contents. Supported quick-slot use remains limited to the operator radio,
field medkit and equipable campaign gear. Other consumables, wands and thrown
items remain gated until they have safe real-time adapters.

Dropping equipped gear first attempts the normal campaign unequip path. If the
pack has no room, the legacy unequip API places the item on the current floor;
the FPS adapter detects that result and does not duplicate the drop. The modal's
action strip is positioned in its upper area so the lower thumb-clear screen
region remains free of touch controls.

The custom Rust FPS firearm selection (AK-102 / Saiga-12) remains independent
from legacy campaign weapon selection. Equipping a campaign weapon updates
`Hero/Belongings`; it does not falsely claim to change the Rust viewmodel weapon.
Player defense continues to be sampled from the live Hero campaign adapter.


### Real-time consumable adapters

Basic ration, small ration, berry and meat-pie items can now be consumed
from the live campaign inventory or a quick slot through `Food.useForFps`.
The adapter preserves their supported hunger, berry-seed, food-talent, catalog,
statistics and badge behavior, but skips 2D-only animation, eating audio and
turn-queue time spending.

Mystery meat variants, buff-heavy special foods, cooked blandfruit and holiday
pasties remain gated until their additional status effects and secondary
actions have dedicated FPS-safe adapters. Healing potions, other potions,
scrolls, wands and throwable items also remain gated: their existing code may
start delayed turn-based buffs, target a cell, open a 2D confirmation window,
or mutate world effects that Rust does not yet own. They must not be invoked
through generic `Item.execute` from the FPS loop.


Champion weapon handling is special-cased: if the primary weapon slot is free,
the campaign weapon equips there; otherwise, if the secondary slot is free, it
equips there. If both are occupied, the FPS action refuses the swap and asks the
player to unequip one first. This preserves the original primary/secondary
choice without opening the old 2D selection dialog.


FPS equipment mutations also snapshot and restore the campaign Hero's actor time,
ready flag and global current-actor scheduler pointer in a `finally` block.
This allows existing item equip/unequip code to maintain its campaign inventory,
curse, talent and passive-buff effects without carrying its legacy
`spendAndNext` / `next` turn scheduling into the Rust-owned real-time session.


## Rust bodycam combat response systems

Five simulation-side systems deepen combat feedback without introducing new sound
assets or UI touch zones. They run on the fixed Rust FPS clock and use the same
campaign-derived actor IDs, hitboxes and collision snapshot as the main combat loop.

1. **Suppressing fire:** a fired round projects a short response corridor along the
   visible hitscan segment. Nearby living hostiles that were not hit are staggered
   briefly; the segment is clipped by the first hit or blocking wall, so enemies
   behind cover do not receive suppression.
2. **Hit stagger:** non-lethal confirmed firearm impacts interrupt an enemy attack
   wind-up and reduce its current velocity. Precision head hits produce a slightly
   longer stagger; lethal hits still transition directly to the dead state.
3. **Downed-ally squad alert:** when a hostile is killed, the runtime broadcasts
   its last world position to surviving allies. This priority alert temporarily
   overrides ordinary sighting reports and causes out-of-sight allies to investigate
   the fallen actor's location, not the operator's current position.
4. **Weapon report signatures:** rifle and shotgun specifications carry distinct
   normalized hearing intensities. These values shape AI perception only; the audio
   system still plays only its approved recordings, and no new sound or procedural
   noise is generated.
5. **Investigation sweep:** an enemy reaching a last-known noise location searches
   around it using a deterministic four-direction sweep. Candidate offsets are
   accepted only if the current collision snapshot says the enemy capsule can
   occupy them. A changed target, campaign relocation or death resets the sweep.

The implementation is authoritative in `dungeon-fps`; Android/LibGDX remains a
snapshot consumer. These features preserve existing mobile claw controls and do
not add HUD buttons or change the lower thumb-clear region.
