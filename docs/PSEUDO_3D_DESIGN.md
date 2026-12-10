# Android first-person pseudo-3D rendering design

## Product direction

The game is **Android-only**, **first-person** and **real-time**. The main view must feel like a compact, gritty retro-3D horror shooter. Use the broad visual language of *Buckshot Roulette* as a reference: low-poly silhouettes, coarse industrial surfaces, oppressive localized lighting, strong shadow shapes and restrained retro post-processing.

This is a visual reference, not a request to reproduce another game's protected content. Do not copy its room layouts, table composition, models, characters, UI, textures, audio, animations or scenes. All shipped content must be original or correctly licensed.

Do not use an isometric or oblique overhead camera for the main gameplay view. Existing oblique projection code may remain for a minimap, editor or debug overlay only. The actual game camera is perspective first-person with continuous yaw and pitch.

## Verified implementation status

- The inherited Dungeon remains the default application mode. The title screen exposes an opt-in `FPS MODE` button that opens `RustFpsScene` without replacing the normal dungeon entry.
- The title-screen FPS entry uses the Rust-authored 20×18 three-room training floor with three independently simulated enemy units. A second entry in the active-run menu snapshots the current generated `Level` map and up to eight nearest living enemy `Mob` placements into a Rust-owned FPS preview; the original turn-based floor remains unchanged when returning. This is a read-only bridge, not yet a full campaign conversion: enemy abilities/loot, all-enemy simulation and synchronization of combat results back to the saved `Level` remain outstanding.
- `dungeon-fps` owns bounded 120 Hz movement/collision, continuous yaw/pitch and aim ray, AK-profile fire cadence/ammunition/reload/recoil, wall-occluded hitscan, enemy AI/perception and HP/damage. The Rust core also supplies camera sway/roll and post-collision movement bob.
- The repository contains an original low-poly AK-pattern OBJ/MTL source plus a self-contained glTF 2.0 runtime asset (`ak47_lowpoly.glb`). Its three named nodes are `Receiver`, `Bolt` and `Magazine`. `dungeon-render::viewmodel` traverses the glTF scene hierarchy using parent × local transforms, applies the `muzzle_socket` transform, performs camera-facing triangle culling and returns per-vertex perspective depth. The side-view projection keeps X/Y orthogonal and treats Z only as depth, preventing weapon-axis shear. Rust also procedurally adds a low-poly tactical AK detail set (dust cover, rail, gas tube, front/rear sights, ribbed handguard, receiver pins and muzzle brake) on the same local axes. Two procedural rounded black-wolf forearms/paws (palms, four digits, thumbs and dark graphite claws) are appended in the same weapon-local coordinate system; they are original Rust-generated geometry with no white outline or external paw texture.
- The Android FPS scene now uses a GLES 3.0 world pass inside LibGDX's existing EGL/Surface lifecycle. Rust builds a cached static triangle mesh for floor, ceiling, solid boundaries and elevation transitions; Android uploads it to a GPU vertex buffer. The low-resolution 480×270 (aspect-adapted) color+depth framebuffer uses nearest-neighbour upscale, a shared radial fisheye camera warp, palette quantization, ordered dither, grain, vignette and exponential distance fog. World geometry uses perspective view/projection matrices, Z testing and back-face culling. The current level adapter supplies a flat 0.0 floor and 2.8 ceiling; the mesh API accepts per-cell elevations, but legacy pits/stairs are not yet mapped to variable height metadata.
- Enemies are currently generated as low-poly 3D proxy meshes (torso, head and limbs) from the authoritative Rust enemy positions and health, and share the world camera/depth buffer. They are no longer screen-space billboards, although distinct imported enemy glTF assets and animation rigs are not yet wired.
- Android input uses separate movement/look/fire pointer tracking. Looking and firing can happen simultaneously, and a second pointer can take over right-side aiming while another holds the trigger. Camera yaw/pitch and the authoritative aim ray remain Rust-owned.
- The bodycam-style presentation includes camera roll/sway and a real Android framebuffer post-process with radial fisheye, chromatic aberration, vignette, grain and scanlines. The HUD and reticle are composited after the lens pass. These effects are visual-only; no post-processing changes aim, collision or damage.
- The first hardware-3D milestone is implemented, but the renderer is not yet feature-complete. Rust now exports the animated AK receiver/bolt/magazine plus attached procedural black-wolf forearms, paws, digits and claws in model space; the GPU applies camera view/projection and a dedicated foreground depth pass. The bodycam fisheye now warps the entire 3D image, so the rifle and paws bend with the same lens as the world. The GLES fragment shader has hard directional lighting, exponential fog and a local point-light flash at the weapon muzzle. Remaining work includes spatial torch/explosion light arrays, imported animated enemy/prop models, real elevation metadata for stairs/pits, ballistic shell/blood/debris instancing, jump/vertical collision, physical-device profiling and moving the GL command backend itself from the Android/LibGDX layer into the Rust crate (the current implementation deliberately reuses LibGDX's already-current EGL context).

## Visual language

### Mandatory art direction: Buckshot Roulette-inspired retro industrial horror

Treat *Buckshot Roulette* as the primary high-level visual reference for atmosphere and image treatment. The intended result is **dark, dirty, low-resolution 3D with an oppressive industrial mood**, not clean modern photorealism. This is a project-wide requirement for rooms, enemies, props, weapons, lighting and environment materials.

- **World mood:** abandoned industrial interiors, concrete, corroded metal, old electrical equipment, exposed cables, battered machinery, utilitarian fixtures and dense but purposeful environmental clutter. Every prop should help the place feel used, hostile and mechanically functional.
- **Geometry:** use simple low-poly or deliberately hard-surface meshes with readable silhouettes, broad facets and visibly angular edges. Keep small details in silhouette or texture; do not spend polygons on details that disappear at the target render resolution.
- **Texture treatment:** use compact, visibly low-resolution textures with crisp nearest-neighbour sampling. Allow controlled wear, grime, stains, scratches, uneven paint and imperfect texture placement. Avoid pristine glossy PBR materials, excessive high-frequency normal maps and smooth showroom surfaces.
- **Raster style:** render the 3D world to a deliberately reduced internal resolution, then upscale with nearest-neighbour filtering. The scale must be configurable per device and stable during combat; never blur the final image with bilinear upscaling. Keep geometry and camera movement continuous even when the pixel grid is coarse.
- **Color and contrast:** use a restrained, dirty palette—charcoal, near-black, concrete grey, old ivory, muted olive, tobacco brown, oxidized orange and dark red. Use limited bright accents for muzzle flashes, alarms, pickups, damage and other gameplay-critical feedback.
- **Lighting:** prefer localized practical lights, sharply readable light pools, deep corners and strong directional contrast. Darkness is part of the atmosphere, but enemy silhouettes, doors, pickups, weapon sights and hazards must remain readable. Do not use darkness as a substitute for level design.
- **Post-processing:** apply subtle palette quantization/posterization, restrained dithering and fine film grain after the world render. These effects must be configurable and must never obscure the reticle, hit markers, targets or interaction prompts. Avoid strong motion blur and heavy chromatic aberration because the game depends on rapid target acquisition.
- **Composition:** keep the first-person view claustrophobic and grounded. Use visible depth layers, door frames, pipes, machinery and foreground silhouettes to create tension without narrowing the actual aim corridor.
- **Interface separation:** keep the HUD, reticle, ammunition, touch controls and combat feedback in a final sharp screen-space pass. Do not pixelate or distort essential aim information together with the world image.

A useful public reference for the intended mood is the [80 Level interview with Buckshot Roulette creator Mike Klubnika (3 June 2024)](https://80.lv/articles/buckshot-roulette-developer-on-making-the-game-solo-feedback-success/), which discusses the game's industrial atmosphere, abandoned factories and electronics. Use this only as art-direction research. **Do not copy** Buckshot Roulette's rooms, table composition, dealer, props, models, textures, UI, sounds, animations or screenshots. All shipped content must be original or correctly licensed.

### Prototype rendering defaults

Start with the following tunable defaults, then validate them on the minimum supported Android device:

- World render target: reduced 16:9 resolution with a stable scale factor; expose a quality setting rather than hard-coding one output size for every phone.
- Texture filtering and final upscale: nearest-neighbour.
- Geometry shading: simple flat or faceted shading; avoid expensive material stacks.
- Color treatment: restrained palette quantization with optional low-strength dithering.
- Film grain: subtle, temporally stable and independently adjustable.
- HUD and reticle: native-resolution sharp overlay rendered after world post-processing.
- Quality fallback: lower render resolution or dynamic-light count before reducing input sampling, simulation frequency or aim responsiveness.

The render pipeline should be ordered as follows:

1. Render the perspective world and depth information to the reduced-resolution target.
2. Resolve wall, floor/ceiling, actor and prop visibility using the same camera and depth convention.
3. Apply the limited retro color treatment and low-strength grain to the world target only.
4. Upscale the world image with nearest-neighbour filtering.
5. Draw the independent firearm viewmodel with its dedicated foreground camera/depth handling.
6. Draw the sharp HUD, reticle, hit feedback and Android touch controls last.

Do not let retro post-processing change gameplay data. Rust simulation, collision, hitscan, damage, enemy AI and ammunition remain authoritative and independent of render resolution.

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

The original CPU DDA wall-column renderer is no longer the active FPS presentation path. The current Android scene uses the GLES 3.0 pipeline documented in [GPU_RENDERER_DESIGN.md](GPU_RENDERER_DESIGN.md).

- Rust publishes the authoritative gameplay state, builds a cached tile-grid triangle mesh and animates the AK/black-wolf-paw viewmodel in model space.
- The low-resolution GLES framebuffer renders floors, ceilings, walls and low-poly enemy proxies with perspective view/projection matrices, shared world depth, back-face culling and hard lighting.
- The viewmodel uses the same camera yaw/pitch and lens treatment, but is rendered in a separate depth-cleared foreground pass.
- The radial fisheye, exponential fog, palette reduction, dithering, grain and vignette are applied after the world and viewmodel are composited; HUD and touch controls remain sharp.
- DDA is still required by Rust gameplay for static collision, wall-occluded hitscan and enemy line-of-sight. Do not remove that gameplay raycaster when retiring its old screen-column output.

The geometry builder accepts per-cell floor/ceiling heights, but the current level adapter supplies a flat floor and ceiling. Actual stair, pit, multi-floor and jump support requires matching height-aware physics and navigation, not visual offsets alone.

## Weapon and 3D asset pipeline

### First candidate: Low Poly AK-47

The runtime model is `core/src/main/assets/models/ak47_lowpoly.glb`, with the corresponding OBJ/MTL source retained alongside it. The GLB has independent `Receiver`, `Bolt` and `Magazine` nodes and a `muzzle_socket` extra on the receiver. Rust loads it without enabling an image importer or platform-specific graphics backend. The local mesh's exact upstream provenance and redistribution permission are still under review; do not infer a license from the unrelated CC0 firearm audio recording. The Sketchfab listing below is an external reference only and is not asserted to be the source of the committed mesh.

The technical conversion to GLB does not resolve the source mesh's rights. Complete the review in [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md) before distributing the model in a public APK or commercial build. A NonCommercial license may conflict with monetization, distribution or inherited repository licensing; a rendered sprite or converted GLB remains a derivative and does not bypass the license.

### Integration stages

1. **Greybox first:** verify camera composition, reticle clearance, foreground depth-state isolation and touch aiming using the integrated low-poly test mesh.
2. **Asset intake:** after rights approval, obtain the source file and record SHA-256, exact license/version, attribution, retrieval date and modification history. Keep the untouched source master separately from runtime exports.
3. **Asset validation:** inspect scale, axes, normals, material slots, pivots and mesh parts; verify muzzle, magazine, grip and stock anchors before any production asset approval.
4. **Android optimization:** retain a low-poly silhouette, merge materials into a compact atlas, use compressed textures and validate memory/draw-call cost. Preserve attribution in the asset manifest and in-game credits.
5. **Viewmodel integration:** Rust returns the animated AK receiver/bolt/magazine and attached black-wolf paws as model-space vertices (position, normal, UV and RGBA). Android uploads the reusable buffer to a GLES3 mesh, applies camera view/projection and the shared bodycam lens warp, and draws it in a dedicated foreground depth pass. The world and enemy meshes use a common perspective depth buffer; the viewmodel gets a depth-only clear so the firearm remains readable while retaining its own 3D depth.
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
