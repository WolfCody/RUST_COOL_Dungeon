# Pseudo-3D first-person rendering concept

## Product direction

The primary game view is **first person**. This document defines the pseudo-3D presentation for a fast, real-time FPS, using the gritty retro-horror visual language associated with *Buckshot Roulette* as broad inspiration.

Do not use an isometric or oblique overhead camera as the main gameplay view. The oblique grid projection already implemented in `dungeon-render` may remain useful for a minimap, editor or debug view, but the actual game camera must be a perspective first-person camera with yaw and pitch.

The project must not copy *Buckshot Roulette*'s scenes, table composition, props, characters, UI, textures, audio, models or other protected assets. Create original dungeon environments and weapon content.

## Implementation status

**Design plus initial simulation foundation; renderer not yet implemented.**

- The `dungeon-fps` Rust crate now provides fixed-step timing, continuous horizontal movement, wall collision/slide, mouse-look, camera aim-ray construction and real-time automatic fire/reload/recoil timers.
- The existing `dungeon-render` crate still contains only oblique projection and depth-order math.
- There is no integrated 3D mesh/scene file or AK-47 model in the repository.
- The current Android/desktop application still launches the inherited Java/LibGDX game. The new Rust FPS runtime is not yet connected to the application.

See [FPS_GAMEPLAY_DESIGN.md](FPS_GAMEPLAY_DESIGN.md) for the full gameplay/runtime plan and [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md) for model status and licensing.

## Visual target: gritty retro-3D in the spirit of Buckshot Roulette

### Geometry and silhouettes

- Use simple, readable low-poly geometry for corridors, rooms, doors, heavy props, machinery, enemies and weapons.
- Favor strong industrial silhouettes, broad facets and deliberate polygon budgets over smooth high-poly geometry.
- Prefer flat or lightly faceted shading. Use hard shape/value contrast, highlights and shadows rather than thick cartoon outlines.
- Build original industrial-dungeon forms: concrete and metal rooms, service corridors, utility fixtures, battered control panels, heavy doors, exposed cables, improvised machinery and environmental hazards.
- World objects must have consistent real-world scale so aiming, collision and cover agree with their visual appearance.

### Materials and textures

- Use small hand-painted or properly licensed low-resolution textures with crisp nearest-neighbour sampling.
- Materials should feel neglected and handled: grime in corners, scratches, worn paint, oxidation, oily smudges, dust and uneven roughness.
- Avoid glossy, spotless, modern PBR surfaces as the default look.
- Keep texture sets compact and shared where possible to control mobile memory and draw-call cost.
- Never use noisy textures on enemy silhouettes, weapon sights, pickups or important hit surfaces.

### Lighting and color

- Use hard localized practical lights: ceiling lamps, warning lights, work lamps, monitor glow and other plausible in-world sources.
- Create warm or sickly pools of light surrounded by deep controlled shadow.
- Keep enemy silhouettes, doorways, weapon sights, pickups, projectile traces and interaction targets readable even in dark rooms.
- Use contact shadows and inexpensive ambient occlusion to ground props. Prefer baked/static lighting for most rooms; reserve dynamic lights for muzzle flashes, impacts, alarms and important moving threats.
- Start from a restrained palette: charcoal and near-black, smoked brown, deep maroon, dirty olive, rust and aged cream. Reserve brighter colors for warnings and gameplay feedback.

### Retro post-processing

- Evaluate a deliberately low-resolution off-screen world render target, then upscale with nearest-neighbour filtering or a carefully controlled integer scale.
- Add optional palette quantization/posterization, ordered dithering, pixelation and restrained film/compression grain.
- Effects must reinforce actual geometry, material and lighting; they must not substitute for a 3D world.
- Keep grain and dithering subtle enough that the player can still identify an enemy at speed and judge cover and distance.
- Avoid mandatory motion blur, heavy chromatic aberration, strong camera shake or persistent screen effects that compromise fast aiming.
- Draw crosshair, weapon state, ammo, health and touch controls in a separate crisp screen-space UI pass.

## First-person camera

- Use a perspective projection with continuous yaw and pitch. The camera is attached to the player eye position.
- Start with a configurable field of view near 90 degrees; support per-player tuning and a separate ADS FOV.
- Keep pitch limits finite and yaw wrap deterministic.
- Use raw mouse deltas by default on desktop, configurable horizontal/vertical sensitivity, and no forced mouse acceleration or smoothing.
- On mobile, support separate movement and look sticks, configurable dead zones and sensitivity curves, optional gyro input and adjustable button placement.
- Keep weapon viewmodel placement independent from world camera geometry. The weapon must not block the crosshair or hide nearby threats unfairly.
- Camera bob, sway and shake are presentation-only and must never alter player physics or aim-ray origin.

## Pseudo-3D world rendering

The dungeon remains authored as a grid of rooms, corridors and wall cells, but the player moves continuously through world-space coordinates.

### Grid raycasting

For the first renderable corridor prototype, use a 2D grid DDA ray traversal:

1. Generate a normalized view ray for each screen column from camera yaw, pitch and FOV.
2. Traverse grid boundaries to find the first wall/door surface along that ray.
3. Return hit distance, surface normal, wall material and texture coordinate.
4. Use perpendicular camera-space distance for perspective-correct wall height to avoid fisheye distortion.
5. Store the nearest depth per column or pixel so sprites, enemies and props cannot render through nearer walls.

The grid is a static-world/broad-phase structure. It does not quantize player movement, enemy position or weapon aiming.

### Floors, ceilings and room geometry

- Render floor/ceiling planes with perspective-correct texture mapping or a lightweight low-poly surface pass.
- Give walls explicit height and material data. Doors, windows, cover and low obstacles must expose consistent collision and render geometry.
- Use room geometry chunks and cached static data to avoid rebuilding an entire level each frame.
- Use localized dynamic lighting for a small number of important sources; batch/cull the rest.

### Enemies, props and pickups

- Begin with camera-facing billboards or low-poly meshes for distant/simple actors.
- Use depth testing and world-space hit volumes; the hit volume must match the visible actor silhouette.
- Add low-poly mesh rendering for important enemies and interactive props when the renderer can support it.
- Render projectiles, traces, impact effects and particles in world space with correct depth against walls and actors.

### Weapon viewmodel

The currently equipped weapon is a dedicated 3D viewmodel rendered in camera space, not an ordinary tile sprite.

- Place the weapon using a camera-relative transform and an independent viewmodel FOV.
- Define muzzle, magazine and hand/attachment anchors in the asset manifest.
- Keep the weapon model low-poly with the same dirty industrial material and lighting direction as the world.
- Animate idle, aim, firing, recoil, reload, magazine removal/insertion and empty states.
- Keep the muzzle flash, shell ejection and tracer as timed visual/gameplay events; the renderer does not decide whether the shot hits.
- Provide a baked sprite or simplified model fallback for hardware where the live mesh is too expensive.

## Rust renderer architecture

- **dungeon-core:** authoritative player/enemy/weapon state, world collision, target hit volumes and gameplay damage.
- **dungeon-fps:** fixed-step simulation, continuous controller, yaw/pitch, input interpretation, aim-ray and weapon timers.
- **dungeon-render:** first-person camera projection, grid DDA wall traversal, depth buffer, billboard/mesh passes, lighting and post-processing.
- **asset pipeline:** glTF/GLB import, mesh validation, texture conversion, viewmodel preview, anchor export, hashes and license manifests.
- **platform adapter:** graphics context, mesh/texture upload, mouse/touch/gyro input, frame lifecycle and device capabilities.
- **screen-space UI:** crosshair, ammo, health, hit indicators, menus and touch controls.

Use immutable world snapshots from gameplay. The renderer may interpolate visual transforms, but it cannot mutate simulation state, consume ammunition, decide hits or apply damage.

The current LibGDX application is still active. Do not bolt on an unrelated graphics backend just to display one model. The new Rust renderer should be introduced as a coherent vertical slice with explicit Android/desktop surface ownership and performance tests.

## First model integration: AK-47 candidate

The proposed [Low Poly AK-47 by Astrien on Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117) is the first candidate. The reported 4.8k triangles and CC BY-NC license are project-owner supplied and still need verification. **The model is not currently committed or integrated.**

### Stage A — source and rights intake

1. Verify the exact source author, license version, download rights and actual triangle count.
2. Record attribution, source URL, retrieval date, source hash and all modifications.
3. Check compatibility with the inherited GPL-3.0-or-later repository and the intended distribution model. CC BY-NC must not be assumed safe to bundle merely because the project is free.
4. Do not commit the original mesh or any derivative atlas until the rights gate in [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md) is complete.

### Stage B — live first-person viewmodel

1. Import a cleared model into Blender and inspect scale, origin, pivot, normals, UVs, materials, forward/up axes and object hierarchy.
2. Convert to a documented GLB/glTF 2.0 runtime asset and preserve the untouched source master separately.
3. Place the model in a first-person camera-space viewmodel scene with a dedicated viewmodel FOV.
4. Author muzzle and magazine sockets; inspect the model before assuming the bolt, magazine or other parts can animate separately.
5. Integrate idle, aim, firing/recoil and reload states. Use procedural whole-model transforms only as a fallback when the source has no separate parts.
6. Validate weapon placement, crosshair clearance and reload visibility at desktop and real Android screen sizes.

### Stage C — asset variants and optimization

- Create lower-detail meshes and smaller textures for mobile quality tiers.
- Bake preview/inventory icons and optional directional sprites for fallback use; these are not the primary first-person representation.
- Record model/texture hashes, optimized triangle counts, animation metadata and material limits.
- Profile upload cost, GPU time, overdraw, memory, heat and battery before shipping the live model on low-end devices.

## Prototype and acceptance gates

1. **Controller:** raw mouse-look, pitch clamp, continuous movement, diagonal normalization, sprint and collision slide.
2. **Raycast:** test DDA against synthetic rooms with known wall distances, surface normals and texture coordinates.
3. **Occlusion:** confirm that targets behind walls are not visible or hittable through cover.
4. **First-person room:** render a player-height view with walls, floor, ceiling, one prop, one enemy and clear depth.
5. **Weapon viewmodel:** display the AK candidate after rights approval; align muzzle and magazine anchors and verify animation state transitions.
6. **Combat:** held trigger fires on real elapsed time; reload blocks shots until completion; hit results are determined by Rust world queries.
7. **Fast aim:** verify raw mouse input, configurable sensitivity, touch dual-stick and optional gyro without forced aim-assist.
8. **Device quality:** profile 60/90/120 Hz targets, frame pacing, memory and heat on representative Android hardware and desktop.
9. **Determinism:** replay the same timestamped inputs twice and compare player state, shots, ammo and damage events.
10. **Gameplay parity:** there is no turn-based action delay or enemy-turn waiting in the new runtime.

## Safeguards

- Do not copy protected *Buckshot Roulette* art, maps, props, models, UI or audio.
- Keep dark scenes readable and keep the crosshair responsive.
- Keep mouse/touch input and simulation on the same coordinate/time contract.
- Keep renderer state separate from health, ammo and collision state.
- Retain an accessibility/performance quality mode without forced camera motion.
- Do not mark pseudo-3D renderer or 3D assets complete until the actual runtime code and model files are present and tested.
