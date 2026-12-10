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

## Mandatory contributor brief: Buckshot Roulette-inspired visual treatment

This is a required art-direction gate for every new environment, prop, enemy, weapon, material, lighting setup and rendered gameplay screenshot. It describes an original interpretation of the reference's **visual treatment**, not a recreation of its content.

- **Image character:** gritty retro 3D, visibly low-resolution textures, chunky faceted silhouettes, restrained pixelation and ordered dithering/posterization. Do not use clean glossy showroom PBR as the default.
- **Palette:** near-black charcoal, dirty brown, muted maroon, olive, tarnished metal and dirty cream. Reserve small saturated accents (for example, warning red or instrument green) for gameplay signals.
- **Surface:** worn concrete, scratched or oxidized metal, faded paint, dust, stains and imperfect industrial props. Keep texture detail coherent and readable at the target mobile render size.
- **Lighting:** hard practical overhead/local lights, strong pools of light, deep but readable shadows and a few restrained emissive indicators. Important paths, enemies, pickups and weapon sights must remain visible.
- **Camera and motion:** a freely moving perspective first-person camera with continuous yaw/pitch and responsive real-time control. The reference's fixed/tabletop staging is not a gameplay camera template; isometric or oblique projection is never the main view.
- **Pass separation:** render the world at a configurable reduced resolution and upscale with nearest-neighbour filtering. Keep the reticle, touch controls, text, ammo and critical hit feedback crisp in a separate screen-space pass.
- **Originality:** do not copy the reference's room layout, props, weapon meshes, characters, UI, textures, composition, effects or audio. Create original dungeon assets that follow the mood and rendering rules.

A scene is art-direction compliant only when a gameplay screenshot from the Android runtime visibly demonstrates the low-resolution textured 3D treatment, hard practical lighting, restrained dirty palette, legible silhouettes and sharp HUD. A concept image or editor viewport alone is not renderer integration.


## FPS camera and character references (Reference only)

The screenshots in [FPS visual references](FPS_VISUAL_REFERENCES.md) are **Reference** material for camera framing, first-person weapon presentation, controls layout and a restrained bodycam/fisheye lens. They are not replacement art assets and must not be copied one-to-one.

- Preserve the established RUST COOL Dungeon visual identity and current renderer treatment.
- Do not change textures, materials, lighting, shaders, render resolution, grain, colour grading, lens/post-processing values, or HUD styling while implementing the requested camera and input improvements.
- Camera work is limited to geometric correctness, stable horizon/up direction, first-person placement, input mapping and restrained camera motion consistent with the references.
- The user's black wolf operator is a separate original character. His reference art informs the model silhouette and clothing only; it does not authorize copying any third-party character or game asset.
## Preserved FPS and Wolf Operator reference material

See [FPS camera and Wolf Operator references](FPS_VISUAL_REFERENCES.md). The reference images document camera framing, fish-eye/bodycam perspective, mobile control layout and the user's original wolf operator. They are guidance only; keep the existing renderer art direction and visual effects unchanged.
