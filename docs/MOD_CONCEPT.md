# RUST COOL Dungeon — game concept

> Product direction: a fast, hardcore, real-time first-person shooter with a gritty pseudo-3D retro-horror presentation.

## Core identity

RUST COOL Dungeon is an unofficial fan-made project with original chaotic humor, unpredictable events and memorable dungeon runs. The primary game is **first person and real time**. The player moves continuously, aims freely, fires and reloads without turns or action queues.

The intended feel is fast and unforgiving: rapid target acquisition, responsive movement, deliberate weapon control and high-stakes encounters. Difficulty must remain fair and readable. Players should die because they mis-aimed, exposed themselves or mismanaged resources—not because input was delayed or an enemy attack had no visible cue.

The visual direction draws on broad gritty retro-3D techniques associated with *Buckshot Roulette*: low-poly geometry, rough industrial materials, dramatic localized lighting and restrained retro post-processing. All environments, props, models, UI, audio and narrative must be original.

## Gameplay pillars

### 1. Fast first-person combat

- Continuous WASD/mouse controls on desktop and independent movement/look touch sticks on mobile.
- Raw desktop mouse input by default, adjustable sensitivity and optional gyro aiming on mobile.
- Automatic and semi-automatic weapons with real-time fire cadence, recoil, reload, magazine and reserve ammunition.
- Hitscan for immediate weapons and visible simulated projectiles where travel time matters.
- High lethality, compact encounters, readable enemy silhouettes and clear damage feedback.
- No turn-based waiting, tile-targeting combat or enemy action turns in the new runtime.

### 2. Hardcore dungeon runs

- Original industrial rooms, corridors, service spaces and dangerous arenas connected into procedural dungeon runs.
- Ammunition, health, healing and weapon availability create meaningful pressure.
- Enemies flank, investigate sound, reposition and attack continuously.
- Cover, line of sight and room geometry matter to both movement and shot resolution.
- Difficulty is tuned around reaction time and tactical movement, not hidden randomness.

### 3. Chaos events and absurd humor

Occasional dungeon-wide events can change the encounter while keeping rules understandable:

- suspiciously lucky hour: a harmless bonus may appear, followed by a silly drawback;
- alarm failure: emergency lights and sirens alter visibility and audio;
- floor-wide hiccup: props or machinery behave strangely for a short duration;
- the dungeon announcer comments on an unusual streak of player behavior.

Events must have clear durations and visible/audio feedback. They must not silently alter hitboxes, corrupt saves or make a required route impossible.

### 4. Absurd equipment and consumables

Add original items with clear, funny trade-offs rather than random unavoidable punishment:

- a dramatic spoon that is surprisingly effective against one very specific enemy;
- noisy boots that make sprinting easier but give away the player's location;
- a cardboard shield with limited durability and an embarrassing sound;
- a potion whose side effect is cosmetic while its primary effect remains understandable.

Descriptions must explain actual mechanics. All items need gameplay tests and balance definitions.

### 5. Unusual enemies and bosses

Give each enemy a readable combat identity:

- a mimic that is terrible at pretending to be a supply crate;
- a skeleton that loudly complains before pushing an attack;
- a tiny miniboss with an unnecessarily grand title;
- bosses with multiple phases, clear tells and dangerous but avoidable attacks.

Enemy movement, perception and attacks run in continuous simulation time. Heavy AI planning can run at a bounded cadence, but it must not create turn-based pauses.

## World and visual direction

- Build room topology and static world geometry from the existing dungeon-generation data where practical.
- Use continuous world coordinates for player and enemy movement; never snap movement to tile centers.
- Render the world from a perspective first-person camera using pseudo-3D grid raycasting plus low-poly meshes/billboards.
- Use a camera-space 3D weapon viewmodel. The AK-47 candidate is the first test asset after rights approval.
- Keep a crisp screen-space HUD, crosshair, ammo, health and touch controls.
- Keep a low-performance visual tier while preserving the first-person camera and real-time combat.

## Technical direction

- Rust owns the new real-time player controller, weapon simulation, collision, raycasts, enemy runtime, health/damage and authoritative gameplay state.
- The new `dungeon-fps` crate is the first foundation: fixed-step clock, movement, mouse-look, aim ray and real-time weapon timers.
- The existing Java/LibGDX application remains a compatibility launcher while the new Rust runtime and renderer are integrated.
- Do not mechanically port the old Java `Actor.act()` turn scheduler into the FPS game loop. Reuse room, inventory, item and content data only through documented interfaces.
- Keep renderer state separate from weapon ammo, hit confirmation and damage.
- Preserve inherited upstream notices and asset licenses; a Rust rewrite does not remove existing obligations.

## First playable milestone

Build one test room with continuous player movement, responsive aim, one enemy, one weapon, real-time fire/reload, wall occlusion and a first-person world view. Add procedural content and larger weapon/enemy rosters only after the vertical slice passes deterministic replay, collision, input and performance tests.

See [FPS_GAMEPLAY_DESIGN.md](FPS_GAMEPLAY_DESIGN.md) and [PSEUDO_3D_DESIGN.md](PSEUDO_3D_DESIGN.md) for the implementation architecture.
