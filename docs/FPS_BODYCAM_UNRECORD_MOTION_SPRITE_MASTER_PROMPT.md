# FPS Visual & Motion Master Prompt — Bodycam / Unrecord Direction

**Priority:** persistent project direction. Keep this document as the source of truth for future FPS visual, camera, weapon, enemy, and environment work. Do not replace it with a generic "realistic FPS" description.

**Visual reference source:** [Issue #486](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/486), especially the user's attached gameplay screenshots and reference images. The weapon must be compared against those exact images before changing its position.

## 1. Overall visual identity

Build a dark, grounded, cinematic first-person dungeon shooter with the raw handheld-camera feeling of Bodycam and Unrecord, while preserving the project's own world, gothic atmosphere, and visual identity.

The result should feel like a real operator walking through an oppressive physical space:
- believable scale, depth, material response, contact shadows, and occlusion;
- imperfect but controlled handheld camera movement;
- strong contrast between dark unlit areas and practical light sources;
- subdued, dirty, desaturated environmental colors with restrained warm flashlight and muzzle highlights;
- subtle sensor grain, vignette, lens distortion, chromatic aberration, exposure adaptation, and occasional motion blur — never so strong that enemies, doors, weapon sights, or pickups become unreadable;
- no clean arcade HUD aesthetic and no glossy sci-fi look.

Use the reference games as camera, handling, and presentation references, not as a reason to copy their proprietary assets or recreate their maps. Use the project's own assets and any properly licensed textures already in the repository.

## 2. Weapon placement — highest priority

The current weapon presentation is not acceptable when it looks like a small floating model far away from the operator. Use issue #486's attached images as the authoritative position and scale reference.

Required framing:
- the AK-102 (and later the Saiga-12) is a large, close, foreground object;
- its receiver and handguard occupy the lower-right foreground and extend naturally beyond the bottom/right frame edges where appropriate;
- the muzzle and iron sights point naturally into the scene, not toward an arbitrary screen-space point;
- both hands and forearms visibly support and control the firearm;
- the weapon, hands, and forearms share one coherent 3D viewmodel transform, perspective, camera motion, recoil, and animation rig;
- preserve correct depth, parallax, occlusion, shadows, and barrel-origin effects.

**Do not** solve framing by replacing the weapon with a flat orthographic HUD overlay, by shrinking the weapon, by detaching the paws/hands, or by moving the model to an arbitrary camera-centre point. Do not change the weapon's mesh/materials or remove geometry just to make it fit. Make small, measurable transform changes and compare rendered device screenshots against issue #486.

## 3. Dynamic arms and weapon handling

Create layered, procedural or rig-driven motion inspired by the handling weight of Arena Breakout and Escape from Tarkov:
- relaxed ready/low-ready idle pose with small breathing and hand motion;
- walk cycle with gentle alternating forearm/weapon sway and delayed settling;
- sprint pose: weapon dips and rotates into a believable carry position, elbows/forearms react, camera bob increases, and the weapon returns to ready with damped recovery;
- acceleration/deceleration and direction changes produce visible but damped weapon inertia;
- aim/look changes create delayed lag in weapon and hands, with spring-damper recovery;
- recoil is a short impulse followed by damped settling; reload and weapon switching have distinct animation phases;
- flashlight and muzzle effects remain aligned to their actual attachment points throughout all poses.

Use stable fixed-step simulation for gameplay state and frame-time-aware interpolation for presentation. Clamp delta time and validate all motion values to prevent NaNs, runaway oscillation, or device-dependent instability. Camera recoil, viewmodel recoil, and movement sway must be coordinated but not double-applied.

## 4. Bodycam / Unrecord camera

Implement a coherent camera pipeline rather than stacking arbitrary post-processing effects:
- controlled wide-angle lens and mild fisheye distortion, strongest near the edges;
- subtle handheld head-bob and body sway, with different profiles for idle, walk, sprint, and recoil;
- small camera roll during strafing, sharp turns, and movement transitions;
- damped horizon recovery rather than instant snapping;
- subtle lens vignette, grain, chromatic aberration and exposure adaptation;
- optional focus and motion blur only where it improves the sense of physical movement;
- preserve a readable central sight picture and clear UI / interaction prompts.

Effects should be configurable and low-cost on Android GPUs. Include low/medium/high quality tiers or sensible adaptive resolution. Keep all post-processing passes in a deliberate order and document which stage owns each effect to prevent duplicate distortion or grain.

## 5. Enemies — original game sprites, not generic models

Enemies must use the original Shattered Pixel Dungeon sprite artwork available in this project:
- use each enemy family's correct texture sheet, frame dimensions, frame indexing, and animation timing;
- preserve original silhouettes, colors, and recognizable details;
- render sprite billboards or camera-facing impostors at the correct world scale and floor elevation;
- orient/flip using the enemy's real facing direction and movement;
- animate idle, walk, attack, hurt, death, and special states where the source sprite provides those frames;
- keep feet grounded on stairs, raised rooms, and uneven floor profiles;
- preserve world depth testing, wall occlusion, flashlight response, and contact shadows;
- use a safe, visible fallback only for enemy classes without a verified sprite mapping.

Do not replace the original enemy art with coloured low-poly boxes, generic humanoids, or one shared texture. Do not stretch every atlas into a guessed 16×16 grid. Maintain an explicit mapping table from enemy visual kind to sprite asset, frame width/height, frame count, animation rows, world height, and facing rules. Add validation/tests for every mapping.

## 6. Environment materials and atmosphere

Keep the existing dungeon layout, procedural generation, and gothic visual language, but improve surface fidelity:
- inspect existing project textures/atlases first and reuse original wall, floor, door, stair, rubble, and prop materials where appropriate;
- map textures to the correct world surfaces with consistent scale, orientation, UVs, and texture filtering;
- avoid stretching or repeating atlas regions incorrectly;
- use varied rough stone, worn masonry, dirty floor, damp patches, old wood, rusted metal, and subtle grime only where the repository provides suitable assets or licensed sources;
- add restrained variation in roughness, normal/detail response, vertex tint, and decals if the renderer supports it;
- preserve readable doors, frames, openings, and interaction targets;
- flashlight falloff, shadows, ambient occlusion approximation, and dark-zone visibility must feel physical and remain performant.

Do not fetch or copy proprietary assets from Bodycam, Unrecord, Arena Breakout, or Escape from Tarkov. Use the project's own textures, original Shattered Pixel Dungeon resources, or properly licensed art.

## 7. Rendering, Rust ownership, and Android constraints

- Keep Rust authoritative for gameplay simulation, weapon state, enemy movement/health, collision, hit resolution, and deterministic motion state where appropriate.
- Keep Java/GLES as the Android presentation adapter unless an existing Rust rendering subsystem already owns the required data path.
- Avoid duplicate state between Rust and Java. Every animation parameter must have one clear owner.
- Preserve existing 16 KiB page alignment, Android packaging, offline/reproducible build constraints, and bounded memory allocation.
- Reuse meshes, textures, vertex arrays, and shader programs; do not allocate per-frame.
- Dispose GPU/audio resources on scene shutdown and handle context loss safely.
- Keep all existing campaign interactions, doors, pickups, stairs, and saves working.

## 8. Validation and acceptance checklist

Before calling a visual change complete:
1. Build Android APK and run Rust tests, rustfmt, and Clippy.
2. Inspect main0 and the feature branch for duplicate methods, duplicate resources, stale experimental implementations, unused assets, and conflicting camera/viewmodel paths.
3. Capture device screenshots at the same landscape resolution as issue #486 and compare weapon size, location, angle, arm visibility, and crosshair alignment against the attached references.
4. Test idle → walk → sprint → stop → aim → fire → recoil recovery → reload → weapon switch.
5. Test every enemy sprite family in idle/movement/attack/death, including stairs and wall occlusion.
6. Test flashlight, darkness, door orientation, item pickup, and interaction prompts with post-processing enabled and disabled.
7. Confirm no visual effect makes the UI or gameplay unreadable and no low-end Android device exceeds the intended frame-time budget.

**Never regress the weapon framing to a small distant screen overlay. Never replace the original enemy sprites with generic low-poly placeholders when a verified sprite sheet exists.**
