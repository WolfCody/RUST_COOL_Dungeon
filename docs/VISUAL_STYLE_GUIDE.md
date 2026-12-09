# Visual style guide: gritty retro pseudo-3D

## Art direction

RUST COOL Dungeon should have an original first-person retro-horror look. Use the broad visual language associated with *Buckshot Roulette* as a reference for atmosphere and rendering treatment only: textured low-poly 3D, deliberately rough surfaces, a dark limited palette, hard practical lights, deep shadows and restrained dithering/posterization.

This is not a request to reproduce another game's protected content. Do not copy its rooms, camera staging, characters, models, props, interface, textures, effects, animation, sound or compositions. Build an original dungeon identity and original assets.

The reference look is intentionally imperfect rather than clean or glossy: industrial spaces feel functional, worn and uncomfortable; grime and surface variation help unify the scene. The developer has discussed industrial/Brutalist environments and deliberately rough, weathered texturing in interviews:
- [80 Level — interview with the developer](https://80.lv/articles/buckshot-roulette-developer-on-making-the-game-solo-feedback-success)
- [Mobidictum — interview with the developer](https://mobidictum.com/interview-with-mike-klubnika-developer-of-buckshot-roulette/)

## Visual rules

### Geometry and silhouettes

- Prefer chunky, readable low-poly forms with deliberate bevels and broad planar facets.
- Use a consistent scale for rooms, doors, stairs, obstacles and characters.
- Keep silhouettes clear against dark backgrounds; avoid decorative micro-detail that disappears on a phone display.
- Use original industrial-dungeon architecture: service corridors, concrete rooms, metal partitions, utility structures and purposeful machinery.
- Do not add cartoon outlines. Let shape, material, lighting and depth communicate form.

### Materials and palette

- Use compact, low-resolution texture atlases with visible but controlled wear: stains, scratches, dust, faded paint and uneven roughness.
- Avoid immaculate glossy surfaces and bright, uniformly saturated colours as the default.
- Build the base palette around charcoal, deep brown, muted maroon, olive, dirty cream and tarnished metal.
- Reserve small bright accents for navigation, status indicators and moment-to-moment feedback.
- Keep texture noise coherent across adjacent objects; avoid making each prop look like it belongs to a different art style.

### Lighting and atmosphere

- Prefer a few strong local light sources over flat, uniform illumination.
- Use hard overhead/practical lights, pronounced but readable shadow shapes, pools of light, dark corners and subtle atmospheric depth.
- Use local coloured accents sparingly. Do not let darkness hide important geometry, interactable objects or moving characters.
- Keep lighting consistent with the room's practical sources; avoid a bright, glossy, showroom-like PBR appearance.

### Retro image treatment

- Render the 3D scene to a deliberately reduced-resolution target and upscale with nearest-neighbour filtering or a stable integer scale.
- Test ordered dithering, restrained posterization, palette reduction and subtle grain as configurable effects.
- Add vignette or colour separation only when they improve atmosphere without reducing clarity.
- Avoid excessive blur, heavy chromatic aberration or effects that make touch aiming and motion hard to read.
- Preserve crisp screen-space text and controls separately from the world image.

## Translate the reference into this game

The reference game's staged presentation is not the gameplay template. RUST COOL Dungeon remains a freely moving, continuous first-person experience:

- Keep continuous yaw and pitch; do not use a fixed, table-centred or isometric camera.
- Translate the moody, enclosed industrial atmosphere into original corridors, rooms, arenas and transitions.
- Compose each space around a clear visual focal point and a readable route through the environment.
- Keep foreground elements from obscuring the central view and preserve visual separation between near and distant geometry.
- Use restrained camera motion and post-processing so the scene remains comfortable and legible on Android displays.

## Pseudo-3D rendering direction

Use a hybrid renderer rather than forcing every surface into one technique:

1. Keep the grid/world representation as the gameplay source of truth.
2. Use Rust DDA wall queries for perspective-correct first-person wall spans and wall depth.
3. Add floor/ceiling projection and depth-aware occlusion after wall projection is stable.
4. Render original low-poly scene objects and characters as meshes where useful; use billboards only for elements that benefit from them.
5. Keep world geometry, actor presentation and screen-space UI in separate passes.
6. Treat oblique projection as a minimap/debug feature only, never as the main gameplay camera.

The renderer must consume immutable world snapshots. Visual code must not decide gameplay outcomes or mutate authoritative simulation state.

## Android performance and acceptance

- Start with one compact greybox room and a small set of original placeholder meshes.
- Keep materials and texture atlases small; profile memory, draw calls, frame pacing and thermal behaviour on real Android hardware.
- Aim for stable 60 FPS on the minimum supported device before enabling optional visual effects.
- Provide scalable render resolution and effect quality without changing the first-person camera or gameplay rules.
- Validate the same room in bright, low-light and alarm-light states. Check that geometry, routes, characters and interface elements remain readable in every state.
- Do not call the visual pipeline complete until an Android build displays the scene, depth/occlusion tests pass and performance has been measured.

## Relationship to the technical specification

This file defines the art direction. The rendering architecture, coordinate conventions and implementation status live in [PSEUDO_3D_DESIGN.md](PSEUDO_3D_DESIGN.md). The asset provenance and licence register lives in [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md).
