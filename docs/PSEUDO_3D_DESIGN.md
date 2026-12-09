# Android first-person pseudo-3D rendering design

## Product direction

The game is **Android-only**, **first-person** and **real-time**. The main view must feel like a compact, gritty retro-3D horror shooter. Use the broad visual language of *Buckshot Roulette* as a reference: low-poly silhouettes, coarse industrial surfaces, oppressive localized lighting, strong shadow shapes and restrained retro post-processing.

This is a visual reference, not a request to reproduce another game's protected content. Do not copy its room layouts, table composition, models, characters, UI, textures, audio, animations or scenes. All shipped content must be original or correctly licensed.

Do not use an isometric or oblique overhead camera for the main gameplay view. Existing oblique projection code may remain for a minimap, editor or debug overlay only. The actual game camera is perspective first-person with continuous yaw and pitch.

## Verified implementation status

- `dungeon-fps` contains an initial Rust real-time controller, collision, look input, aim ray, weapon timers and a tested 3D hitscan resolver for cylindrical enemy hitboxes.
- `dungeon-fps::hitscan` selects the nearest target and rejects targets at or behind a supplied wall-occlusion distance; it does not yet apply damage or connect to production weapon shot events.
- `dungeon-render` contains oblique projection math and CPU-side grid DDA raycasting for first-person wall queries.
- DDA is rendering/world-query math only. There is not yet a GPU renderer, complete scene pipeline, asset loader or integrated 3D model.
- The repository contains **no committed 3D mesh or AK-47 model**. The Sketchfab reference is an external candidate only; see [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md).
- The Android application still launches the inherited Java/LibGDX runtime. The new Rust FPS simulation and renderer are not yet connected to a playable Android application.

## Visual language

### Geometry and silhouettes

- Use low-poly rooms, corridors, doors, industrial machinery, props, enemies and firearms with deliberate polygon budgets.
- Prefer broad readable facets, strong silhouettes and simple geometry over smooth high-poly detail.
- Keep scale consistent across walls, doors, props, weapon sights and collision volumes.
- Use original industrial-dungeon shapes: concrete, dark painted metal, battered panels, utility piping, heavy doors, warning lights and improvised machinery.
- Keep weapons clearly readable against the lower part of the view without blocking the center aiming corridor.

### Materials, light and color

- Use compact low-resolution texture atlases and crisp sampling. Reuse materials where practical to reduce Android memory use and draw calls.
- Materials should look worn: dust, scratches, oxidized metal, old paint, grime and rough surfaces. Avoid spotless glossy PBR as the default.
- Use hard localized practical lights and deep but controlled shadows. Enemy silhouettes, sights, pickups, exits and hit feedback must remain readable.
- Use a restrained palette of charcoal, dirty brown, rust, dark maroon, olive and aged cream. Reserve bright accents for warnings and combat feedback.

### Retro presentation

- Render the world into a deliberately low-resolution off-screen target and upscale with nearest-neighbour filtering or a stable integer scale.
- Optional restrained effects: palette quantization, posterization, ordered dithering, pixelation, subtle film grain and slight color separation.
- Post-processing must not hide enemy silhouettes, the reticle, hit feedback or aim direction.
- Keep camera motion and effects adjustable; no effect may add input latency or obscure a threat.

## Camera and first-person composition

- Use a perspective camera with configurable vertical FOV; begin near 90 degrees as a tuning default.
- Store player position in continuous world coordinates. Yaw and pitch are continuous; clamp pitch before the view direction becomes singular.
- Use an independent foreground weapon-viewmodel projection/camera. Do not let weapon geometry distort the world camera or obscure the crosshair.
- Keep the firearm in the lower frame and preserve a clear aiming corridor.
- Android input uses a left movement zone/stick and right look/aim zone/stick.
- Support configurable placement, size, dead zones, sensitivity curves and optional gyroscope aiming.
- Test portrait and landscape layouts; prevent accidental firing while the player adjusts aim.

## Rendering architecture

Combine inexpensive pseudo-3D world rendering with true 3D weapon geometry where it materially improves the first-person view.

1. **Rust world snapshot:** publish immutable room geometry, wall flags, visible actors, props and lighting. Rendering consumes snapshots but never decides damage, ammunition, hit confirmation or collision.
2. **DDA wall traversal:** cast one ray per screen column through the 2D occupancy grid. Use nearest wall hit, side, distance and texture coordinate to build perspective-correct vertical wall spans.
3. **Hitscan occlusion handoff:** pass the nearest DDA wall distance into `dungeon-fps::hitscan::resolve_hitscan`. DDA distance is measured in the horizontal world plane; hitscan distance is measured along the normalized 3D aim ray. For non-zero pitch, convert it as `wall_distance_3d = wall_distance_2d / hypot(aim_ray.direction.x, aim_ray.direction.y)`. A wall at the same distance as an actor blocks the shot.
4. **Perspective correction:** use perpendicular camera-space distance for wall height/depth, not raw off-axis ray length. Keep depth per column or pixel for occlusion.
4. **Floor and ceiling:** start with floor/ceiling spans or plane casting. Add raised geometry only after wall projection is stable.
6. **Actors and props:** use camera-facing billboards or low-poly meshes with depth testing. Enemies and objects must not draw through nearer walls.
7. **Lighting:** begin with baked/static room lighting and inexpensive distance/side shading. Add muzzle flashes, impacts, alarms and moving threat lights only after the base renderer is stable.
8. **Weapon viewmodel:** draw the active firearm in a separate foreground pass with its own depth buffer and camera transform; keep position, scale and FOV independent of the world camera.
9. **HUD:** draw crosshair, ammunition, health, hit markers, interaction cues and touch controls in a final screen-space pass.

The oblique projection stays available for minimap/debug use, never as the main camera.

## Weapon and 3D asset pipeline

### First candidate: Low Poly AK-47

The first model candidate is [Low Poly AK-47 by Astrien on Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117). The reported 4.8k triangles and CC BY-NC license were supplied by the project owner and must be independently verified. **The mesh is not currently in the repository.** Do not represent it as integrated.

Before downloading or committing it, complete the rights review in [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md). A NonCommercial license may conflict with monetization, distribution or inherited repository licensing; a rendered sprite or converted GLB remains a derivative and does not bypass the license.

### Integration stages

1. **Greybox first:** create a placeholder weapon from simple renderer geometry. Verify camera composition, reticle clearance, depth separation and touch aiming before importing an external asset.
2. **Asset intake:** after rights approval, obtain the source file and record SHA-256, exact license/version, attribution, retrieval date and modification history. Keep the untouched source master separately from runtime exports.
3. **Blender validation:** normalize scale and axes; inspect normals, material slots, pivots and mesh parts. Add explicit muzzle, magazine, grip and stock anchors. Remove hidden geometry and unused materials.
4. **Android optimization:** retain a low-poly silhouette, merge materials into a compact atlas, use compressed textures and validate memory/draw-call cost. Preserve attribution in the asset manifest and in-game credits.
5. **Viewmodel integration:** load the approved optimized mesh into the Android renderer; use a dedicated camera and depth buffer. If live mesh rendering is not ready, generate a 16–32-angle view-aligned sprite atlas as a temporary fallback. Mark it as a baked derivative, not as a live 3D model.
6. **Animation:** drive idle, aim, recoil, bolt movement, magazine removal/insertion and reload from weapon-state events. Rust gameplay timing and ammunition remain authoritative.
7. **Weapon family:** use a shared asset contract for each firearm: model, scale, forward/up axes, sockets, texture atlas, animation clips, viewmodel offsets, gameplay specification and license record.

### Android performance rules

- Start with one weapon model and one test room. Do not import a full model catalogue before profiling.
- Keep world geometry and viewmodel passes separate.
- Use texture atlases, instancing/batching where supported, frustum culling and bounded dynamic lights.
- Target stable 60 FPS on the minimum supported Android device; evaluate 90/120 Hz only on devices that sustain them.
- Track frame time, thermal throttling, memory, texture residency and touch-to-view latency.
- Provide scalable resolution/effects, but never downgrade to an isometric or turn-based presentation.

## Acceptance tests

- DDA returns the nearest wall cell, stable hit side, correct texture coordinate and expected horizontal distance.
- A 3D aim ray hits the nearest cylindrical target and does not hit a target at or behind the supplied DDA wall distance, including when aim pitch is non-zero.
- Wall depth correctly hides actors and props; no sprite appears through a nearer wall.
- Camera yaw/pitch and Android touch-look respond without visible action delay.
- Weapon viewmodel stays stable while the world camera turns and does not cover the primary aim corridor.
- Firing, reload and recoil animations match Rust weapon events and never determine shot damage.
- The same timestamped input sequence produces the same player and weapon simulation state.
- Profile frame pacing, memory and heat on real Android devices and emulators.
- Do not mark renderer or AK-47 integration complete until code, asset files, tests and license evidence are present.
