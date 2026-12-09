# Pseudo-3D rendering concept

## Status

**Design proposal only.** This document records a possible visual direction for the fork. It does not enable a 3D renderer, change the current camera, or alter gameplay. The existing 2D presentation remains the default until a prototype proves that the visual gain is worth the performance and compatibility cost.

## Goal

Explore a restrained pseudo-3D look while preserving the readable grid-based roguelike structure, pixel-art identity, and predictable tactical visibility. The first implementation should be an optional rendering layer, not a rewrite of dungeon simulation.

## Proposed visual model

### 1. Grid remains authoritative

Gameplay continues to use integer tile coordinates. Movement, collision, line of sight, pathfinding, and turn scheduling remain two-dimensional and deterministic. A render transform may add apparent height and depth, but must never change logical tile occupancy.

### 2. Depth and draw ordering

Each renderable object can expose:
- logical tile position (x, y);
- optional elevation z for stairs, platforms, flying effects, and decorative props;
- a stable layer/category;
- a depth key derived from the projected foot point.

The renderer should sort by projected foot position (typically increasing screen-space Y), then by explicit layer and stable object ID. Stable tie-breaking prevents flicker when entities share a depth coordinate.

### 3. Perspective scaling

Use a bounded scale function based on distance from a virtual camera horizon. Keep the scale range deliberately narrow so nearby and distant tiles remain legible. The grid and hit-testing continue to use unscaled world coordinates.

### 4. Parallax backgrounds

Optional background planes may move at different fractions of camera displacement:
- distant architecture: very low parallax;
- mid-distance structures: moderate parallax;
- foreground decoration: stronger parallax.

Parallax must be cosmetic and must not affect map navigation or screen-space input mapping.

### 5. Pseudo-volume and lighting

Candidate techniques:
- wall side faces generated from existing wall tiles;
- top/side shading with a small fixed palette;
- contact shadows beneath characters and props;
- subtle ambient occlusion at corners;
- directional light masks with a strict sprite-budget;
- height offsets for projectiles and flying entities.

Avoid expensive per-pixel effects on mobile devices. Prefer batched geometry, cached masks, and palette-aware shading.

## Projection and coordinate contract

The first prototype should use a fixed oblique/isometric projection with no perspective distortion. A grid cell at logical coordinate `(x, y)` and elevation `z` is projected as:

```
screen_x = origin_x + (x - y) * tile_width / 2
screen_y = origin_y + (x + y) * tile_height / 2 - z * elevation_pixels
```

Here, `tile_width` and `tile_height` are the full dimensions of a floor diamond. The projection is a presentation transform only: the simulation continues to store integer `(x, y)` cells, and save data does not store projected screen coordinates.

Pointer handling must apply the inverse ground-plane transform and then test candidate elevated surfaces from the topmost visual layer downward. The selected result must resolve to one logical cell before gameplay input is dispatched. Never infer collision, reachability, or attack range from projected pixel overlap.

Use a stable draw-order key such as:

```
(projected_foot_y, explicit_layer_priority, stable_entity_id)
```

The actor's foot point, not the top of its sprite, controls depth order. Elevation affects screen placement and occlusion, while the stable layer and ID break ties deterministically. The first prototype should not add camera rotation until inverse hit-testing is proven.

## Prototype acceptance tests

- Project known grid coordinates and compare them against fixed expected pixel coordinates.
- Invert the projection for cells at multiple elevations and verify that hit-testing resolves the expected logical cell.
- Render two actors crossing each other and assert stable, flicker-free draw ordering.
- Test wall occlusion while preserving a readable actor silhouette and a way to reveal a hidden player.
- Compare the same gameplay actions in flat 2D and pseudo-3D modes; the selected tile and simulation result must be identical.

## Rust architecture direction

Keep the future renderer isolated from gameplay:
- dungeon_core: authoritative grid, entities, and simulation state;
- dungeon_render: projection, depth keys, draw lists, lighting data, and render interpolation;
- platform adapter: graphics context, texture upload, input conversion, and lifecycle.

A future render item could carry world_x, world_y, elevation, layer, and a stable ID. Projection converts this into screen coordinates and a sortable depth key. No renderer should mutate the simulation state.

## Prototype milestones

1. Add unit-tested projection and depth-sort math using synthetic scenes.
2. Render one room with optional wall side faces and contact shadows.
3. Add a toggle to compare the current 2D renderer and pseudo-3D prototype.
4. Test readability at small phone resolutions and on low-end Android hardware.
5. Profile frame time, memory, overdraw, and battery impact before expanding the effect.
6. Only then decide whether pseudo-3D should become a default visual mode.

## Risks and safeguards

- **Readability:** maintain clear tile boundaries, silhouettes, and attack ranges.
- **Input mismatch:** hit testing must invert the camera transform.
- **Performance:** cache static geometry and keep dynamic lighting bounded.
- **Accessibility:** preserve a flat 2D mode and avoid camera motion that can cause discomfort.
- **Scope creep:** do not mix renderer work into the first gameplay-logic migration milestones.


## Art direction: gritty retro-3D, not a game clone

The visual target takes inspiration from broad rendering techniques associated
with *Buckshot Roulette*, not its game design, layout, scenes, characters,
props, audio, UI, screenshots, textures, or other protected assets. All dungeon
rooms, models, UI and effects must be original to this project.

Target visual language:
- low-poly silhouettes and deliberately low-resolution, nearest-filtered
  textures;
- restrained, dirty palette: charcoal, deep maroon, olive, rust and aged cream;
- hard localized spotlights, deep shadow regions and strong readable highlights;
- optional ordered dithering, coarse posterization, subtle grain and restrained
  color banding;
- worn industrial surfaces, scratches and stains rather than clean modern PBR;
- silhouette contrast, rim light and contact shadows instead of mandatory
  cartoon outlines.

Translate this rendering language into the roguelike's room-scale view; do not
copy the first-person tabletop composition. The tile world must remain readable.
Enemies, doors, loot, floor hazards, target cells and projectile traces need
strong contrast even in dark scenes. Grain and dithering are optional post-
processing effects and must never obscure targeting, status icons or attack
telegraphs. Keep the original flat 2D renderer as an accessibility and
performance fallback.

## Weapon asset integration plan

The initial candidate model and its rights-review checklist are recorded in
[ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md). The reported Astrien authorship,
approximately 4.8k triangle count and CC BY-NC terms are project-owner supplied
metadata awaiting verification. Do not commit the model or baked derivatives
until license and GPL compatibility have been reviewed.

### Stage A — prepare and validate the source

1. Import a legally cleared source into Blender and inspect scale, origin,
   pivot, normals, UVs, material slots and forward/up orientation.
2. Inspect the mesh before deciding whether receiver, barrel, stock, handguard,
   magazine, trigger or bolt can be animated as separate parts. A static mesh
   must not be assumed to contain a rig.
3. Define a documented game-unit scale, muzzle socket and magazine socket.
4. Create a low-resolution material variant using a compact palette and baked
   ambient occlusion; retain the untouched source master.
5. Produce an asset manifest with license evidence, pivot and sockets,
   animation states, source hash, triangle count and output hashes.

### Stage B — first runtime path: pre-rendered sprite atlases

Start with this path because the inherited app uses a 2D LibGDX renderer:
- bake 8 facing directions first; expand to 16 only if aiming tests show a
  meaningful readability benefit;
- render consistent states: world/inventory icon, idle, raised/aiming, firing,
  reload start, magazine removal, magazine insertion and reload finish;
- hold camera framing, orthographic scale, pixel density, lighting, muzzle
  anchor and foot/bottom anchor constant across directions;
- export atlases with machine-readable frame rectangles, pivots, durations,
  direction, muzzle socket and magazine socket;
- animate recoil, bolt movement, muzzle flash, shell ejection, tracer and reload
  cues with sprites;
- keep all hit, damage, ammunition and collision decisions in Rust.

### Stage C — optional lightweight 3D presentation layer

Only after the Rust game-state boundary and Android/desktop rendering path are
stable:
- evaluate a compact glTF/GLB loader behind a renderer adapter;
- render the weapon as an isolated overlay using a shared camera/lighting
  contract;
- animate only parts that exist in the source topology, using authored curves
  or small procedural transforms;
- keep mesh presentation independent from tile collision and combat state;
- profile GPU time, memory, shader cost and battery impact on target Android
  hardware before enabling this path by default.

Do not add a second graphics backend to the current LibGDX app only to display
one weapon. A future Rust-owned renderer may evaluate wgpu, but sprite baking
is the lower-risk first path.

## Firearm simulation / rendering contract

The dungeon-core firearms module owns deterministic magazine and reserve
ammunition, reload completion, fire cadence, recoverable recoil, range checks
and game damage falloff. It delegates grid collision to dungeon-core ballistics.
The separate dungeon-render crate owns projection and draw-order mathematics.
A future runtime adapter converts player input into weapon commands and accepted
shot events into animation events.

The renderer must never decide whether a shot hits, consume ammunition or
modify health. Gameplay must never infer a hit from projected screen-space
overlap.
