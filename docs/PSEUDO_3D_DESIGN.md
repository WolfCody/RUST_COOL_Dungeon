# Pseudo-3D rendering concept

## Status and implementation boundary

**Design proposal; renderer not yet implemented.** The current Rust `dungeon-render` crate contains platform-independent projection, inverse ground-plane mapping and stable depth-ordering mathematics. It does not create meshes, load 3D models, issue graphics API calls or render a scene. The original 2D renderer remains the active presentation path.

The repository audit on **2026-12-10** found no 3D mesh/scene files (`.glb`, `.gltf`, `.obj`, `.fbx`, `.blend`, `.dae`, `.ply`, `.stl` or equivalent) and no integrated AK-47 model. The proposed Astrien AK-47 is an external candidate only; see [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md). Do not describe the model or a working 3D renderer as already present.

## Goal

Build an optional **2.5D pseudo-3D presentation** with the gritty, low-poly, retro-horror visual language associated with *Buckshot Roulette*. The project should borrow broad rendering characteristics—industrial atmosphere, rough textures, constrained retro image processing and dramatic lighting—not the game's scenes, table composition, props, characters, UI, textures, audio, models or other protected assets.

The result must still read as a tile-based dungeon crawler. Use an oblique/isometric dungeon camera and the existing logical grid; do not copy *Buckshot Roulette*'s first-person tabletop framing.

## Non-negotiable simulation contract

The logical dungeon grid remains authoritative. Movement, collision, line of sight, pathfinding, targeting, turn scheduling, ammunition, damage and save data remain deterministic and two-dimensional. A render transform may add apparent height and depth but must never change tile occupancy or gameplay rules.

Pointer handling must invert the presentation transform and resolve a single logical cell before dispatching a gameplay command. Never infer a hit, collision, reachability or attack range from screen-space overlap.

Keep classic 2D rendering as a selectable accessibility and low-performance fallback.

## Visual target: gritty retro-3D in the spirit of Buckshot Roulette

### Geometry and silhouettes

- Use simple, readable low-poly geometry for room architecture, large props, machines, doors, hazards and weapon models.
- Prefer strong hard-surface silhouettes, broad facets and deliberately restrained polygon density over smooth modern high-poly assets.
- Use flat or lightly faceted shading. Do not add thick cartoon outlines as the default surface treatment; communicate volume with shape, value contrast, highlights and shadows.
- Build original industrial-dungeon forms: service corridors, concrete or metal rooms, utility fixtures, old control panels, heavy doors, exposed cables and improvised machinery.

### Materials and texture treatment

- Favor small, hand-painted or properly licensed photographic textures with crisp nearest-neighbour sampling. Avoid glossy, spotless, modern PBR materials as the default.
- Materials should feel handled and neglected: grime in corners, scratches, worn paint, oxidation, oily smudges, dust and uneven roughness.
- Keep UV irregularity subtle and intentional. A distressed texture is not permission to make important objects unreadable.
- Use a small number of texture sets and shared materials so the style remains coherent and mobile memory use stays predictable.

### Lighting, color and atmosphere

- Use hard, localized practical lights: ceiling lamps, warning lights, work lamps, monitors and other plausible in-world sources.
- Create pools of warm or sickly light surrounded by deep, controlled shadow. Keep the player, enemies, hazards, target cells and interactable objects readable in the darkest scene.
- Use contact shadows and inexpensive ambient occlusion to ground props. Prefer baked/static lighting for rooms; reserve dynamic lights for important gameplay events.
- Start from a restrained, low-saturation palette: charcoal and near-black, smoked brown, deep maroon, dirty olive, rust and aged cream. Reserve brighter colors for warnings, pickups, muzzle flashes and critical feedback.

### Retro image processing

- Evaluate a low-resolution off-screen render target with integer or carefully controlled upscaling and nearest-neighbour filtering.
- Add optional palette quantization/posterization, ordered dithering, pixelation and a light layer of film/compression grain to suggest late-1990s/early-2000s retro 3D.
- Apply the effects after lighting and material composition; they must reinforce actual 3D forms, not replace them with a flat filter.
- Keep grain, dithering and color banding restrained. Do not let them obscure small enemies, tile boundaries, projectiles, health/status indicators, text or touch targets.
- Treat scanlines, chromatic aberration, camera shake and heavy blur as optional experiments, disabled by default unless playtests prove that they improve the scene.

### Camera and composition

- Use a stable oblique/isometric camera aligned with the grid. Perspective scaling, if enabled, must remain bounded and must not make cell selection ambiguous.
- Use deliberate framing and modest camera pans for room entrances, large enemies or exceptional events. Avoid continuous sway and unnecessary motion.
- Separate the world camera from the crisp screen-space UI. Menus, numbers, tooltips and touch controls must not inherit world-space distortion or heavy post-processing.
- The target is a moody, tactile retro-3D dungeon—not a recreation of the tabletop layout or first-person viewpoint from the reference game.

## Grid projection and depth ordering

Each renderable item exposes:
- logical tile position `(x, y)`;
- optional elevation `z` for stairs, platforms, pits, flying effects and decorative props;
- explicit layer/category;
- stable entity ID;
- projected foot/ground anchor and optional visual bounds.

The first prototype uses a fixed oblique projection without camera rotation:

```
screen_x = origin_x + (x - y) * tile_width / 2
screen_y = origin_y + (x + y) * tile_height / 2 - z * elevation_pixels
```

Sort by:

```
(projected_foot_y, explicit_layer_priority, stable_entity_id)
```

The foot/ground anchor controls actor depth order, not the top of its sprite or mesh. Elevation affects screen placement and occlusion; stable layer and ID values break ties deterministically. Do not add camera rotation until inverse hit-testing is proven.

## Rendering architecture

Keep the renderer isolated from gameplay and consume immutable world snapshots.

- **dungeon-core:** authoritative grid, entities, simulation and accepted gameplay events.
- **dungeon-render:** projection, scene extraction, render items, depth sorting, material/lighting descriptors, sprite/mesh selection and interpolation.
- **asset pipeline:** source validation, model conversion, texture processing, sprite baking, atlas metadata, hashes and license manifests.
- **platform adapter:** graphics context, texture/mesh upload, frame lifecycle, input conversion and device capabilities.
- **screen-space UI:** separate pass for text, menus, HUD and touch controls.

Use static room chunks or batched geometry for floors and walls. Keep actors, projectiles, weapon effects and other moving objects in separate dynamic batches. Cache static lighting and shadows where practical. Never let the renderer mutate simulation state or decide combat outcomes.

The current LibGDX application is still the active runtime. Do not add a second graphics backend to that application merely to show one weapon. For the first integrated asset, pre-rendered atlases are the lower-risk route. A future Rust-owned renderer may evaluate a compact glTF/GLB path and a backend such as wgpu only after the platform boundary and performance budget are established.

## Weapon model integration: first candidate AK-47

The asset register records the proposed [Low Poly AK-47 by Astrien on Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117). The reported 4.8k triangles and CC BY-NC license are project-owner supplied and still require verification. **The model file is not currently in this repository.** No mesh, sprite atlas or baked derivative may be added until the exact source terms and distribution compatibility are approved.

### Stage A — intake and technical validation

1. Verify author, exact license version, download permissions and triangle count on the source page and in the downloaded original.
2. Record exact attribution text, source URL, retrieval date, source SHA-256 and license evidence.
3. Import a legally cleared copy into Blender. Check mesh scale, origin, pivot, normals, UVs, material slots, forward/up axes and object hierarchy.
4. Inspect whether the receiver, barrel, stock, handguard, magazine, trigger or bolt are separate objects. Do not assume that the model is rigged or mechanically animated.
5. Define game-unit scale and muzzle/magazine sockets. Create a machine-readable manifest before runtime conversion.

### Stage B — first game integration: pre-rendered sprite atlas

Use this first because the inherited runtime is a 2D LibGDX application.

- Bake **8 facing directions** first; expand to 16 only if aim/readability tests justify the extra atlas memory.
- Use one fixed orthographic camera, lighting setup, render scale and post-process chain for every direction.
- Produce the states needed by the game: ground/inventory item, idle/equipped, raised or aiming, firing, reload start, magazine removal, magazine insertion and reload completion.
- Keep the muzzle anchor, magazine anchor and actor-hand attachment point consistent between frames and directions.
- Export atlas rectangles, pivots, frame durations, direction IDs, anchors, source/model hashes and conversion metadata.
- Animate recoil, bolt travel, muzzle flash, shell ejection, tracers and reload cues as separate game events where possible.
- Validate readability at the real Android screen sizes and compare the same weapon action in classic 2D and pseudo-3D modes.

### Stage C — future lightweight 3D presentation

After Rust owns the relevant runtime boundary and the Android/desktop renderer is stable:

- Evaluate GLB/glTF 2.0 loading behind the renderer adapter.
- Render the model as a world prop or equipped-weapon attachment with a shared camera/material contract; do not hard-code the weapon into gameplay or tile simulation.
- Animate only verified separate parts, using authored keyframes or small procedural transforms.
- Keep a sprite fallback for low-end devices and unsupported graphics features.
- Profile GPU time, memory, upload cost, shader complexity, battery and frame pacing before enabling live meshes by default.

## Firearm simulation / rendering contract

The Rust dungeon-core firearms module owns deterministic magazine/reserve state, reload completion, fire cadence, recoil state, range checks and damage falloff. Projectile collision is resolved by dungeon-core ballistics. A runtime adapter converts input into weapon commands and accepted shot events into animation events.

The renderer may display recoil, muzzle flash, tracers, shell ejection and reload animations; it must never consume ammunition, decide whether a shot hits or modify health.

## Prototype milestones and acceptance criteria

1. **Projection tests:** verify projected coordinates, inverse mapping and depth ordering with synthetic rooms.
2. **Greybox room:** render a small room with a floor, walls of differing heights, one actor, a prop and a contact shadow.
3. **Art-direction pass:** apply low-poly materials, dirty industrial texture treatment, localized lighting, limited palette and controlled retro post-processing.
4. **Occlusion and input:** test actor/wall overlap and prove pointer input selects the same logical cell as classic 2D.
5. **AK-47 asset test:** after licensing approval, bake and display one weapon atlas; verify direction changes, anchors and animation state transitions.
6. **Runtime prototype:** add optional live GLB rendering only if atlas limitations justify it and the Rust/platform boundary is ready.
7. **Device verification:** profile frame time, memory, overdraw, heat and battery on representative Android devices and desktop.
8. **Parity gate:** run identical movement, targeting, firing and save/load scenarios in both render modes; the simulation result must be identical.

## Risks and safeguards

- **Readability:** preserve clear floor cells, silhouettes, target highlights and projectile traces.
- **Input mismatch:** always invert the presentation transform before dispatching input.
- **Performance:** batch static geometry, cache static lighting and bound texture sizes and dynamic light counts.
- **Accessibility:** retain classic 2D, offer reduced post-processing and avoid mandatory camera motion.
- **Licensing:** preserve upstream notices; track every model, texture and derivative separately; do not assume a render or sprite bake removes license obligations.
- **Scope:** do not couple the art pipeline to the first Rust gameplay migration slices.
