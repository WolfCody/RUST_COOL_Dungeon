# FPS 3D renderer — current context and continuation roadmap

**Updated:** 2026-12-11  
**Purpose:** preserve the verified implementation context and translate the supplied floor-height, stairs, doors, flashlight and tracer guides into the architecture that is actually used by this project.

## 0. Latest implementation status (2026-12-11)

This section supersedes older implementation-status statements in the rest of this document.

- **True 3D path remains active.** The GLES 3.0 perspective world mesh and shared depth buffer render the scene. DDA is reserved for gameplay hitscan, wall range and line-of-sight; no screen-column raycaster is introduced.
- **Height data and stairs:** `dungeon-core::terrain_height::HeightField` stores validated per-cell floor/ceiling heights and directional `StairProfile` data. `build_grid_mesh_with_stairs` emits tread tops, risers and side faces; `GridCollision::with_height_field` samples the exact same profile. Movement tests a segment in 0.05-unit increments, rejects upward steps above 0.22 and drops below -0.35, and preserves axis sliding. Player floor elevation eases with `1 - exp(-15 * dt)`.
- **Camera and aim use one elevation source.** Rust aim origin is `floor_height + eye_height`; configured eye offset is 1.36 units, matching the GLES camera. This fixes the earlier 0.68-vs-1.36 mismatch. The weapon viewmodel remains on its separate foreground camera.
- **Campaign height limitation:** `FpsLevelSnapshot` passes floor, ceiling, stair direction, stair count and per-step rise through JNI. The existing Pixel Dungeon campaign currently supplies flat floor 0.0 / ceiling 2.8 because its active level snapshot has no authoritative per-cell elevation source. The Java setters `setCellElevation` and `setStairProfile` provide explicit metadata hooks; the bridge must not infer physical height from ordinary ENTRANCE/EXIT markers.
- **Door geometry is now split.** Closed and open door tiles both count as openings in the static wall-topology mask. The static world mesh owns the floor/ceiling and fixed jamb/lintel geometry; the wooden leaf is absent from static vertices and is represented by per-door metadata. Tests assert that the static vertex buffer is identical for closed and open states.
- **Door motion is an independent fixed-step effect.** Rust advances each leaf over 0.20 seconds and exports six floats per panel (center X/Y, bottom, top, orientation and open progress). Java caches one reusable float array; GLES draws one shared low-poly panel mesh using a separate model matrix for each door. Door opening changes collision and panel progress only; it does not rebuild the static world mesh. Non-door terrain changes still rebuild the cached mesh.
- **Visible tracers are implemented.** Rust exports the endpoint from the authoritative hitscan impact; on a miss it resolves the nearest wall or the 12-unit range limit. Java starts at the imported AK-102 muzzle socket and renders a short-lived camera-facing two-layer quad (0.075 s) using additive `GL_ONE, GL_ONE`, with depth test on and depth writes disabled. Tracer graphics do not affect hitscan or damage.
- **Flashlight uses the supplied fragment-light profile at the physical lamp.** The shader computes `L = u_flashlightPos - v_worldPos`, normalized `l`, cone thresholds 0.906/0.970, Lambert diffuse and inverse-square-style attenuation. The position/direction are taken from the under-handguard flashlight transform, not the camera position; global ambient/sun lighting remains separate.
- **Frame-state contract:** 557 floats. Index 552 is the smoothed player floor height; indices 553–556 are tracer endpoint X/Y/Z and fade intensity.
- **Allocation discipline:** door transform data is refreshed into a preallocated Rust vector and Java array; per-door drawing reuses one GPU mesh and matrices. The camera basis reuses vectors instead of allocating new vectors every render frame.
- **GL ownership:** LibGDX/Java owns GLES buffers and `Mesh.dispose()` lifecycle because it owns the EGL context and GL calls. Rust retains game state and JNI buffers; unsafe code stays at the JNI boundary rather than adding a second GL ownership system.

### Verification snapshot

- Rust formatting, unit tests and Clippy passed on commit `81ae87ac1f1964ea06420d5d4c8eed8b60dc3934` (workflow `48743851145`).
- Android debug APK/JNI verification for the same commit was still running at the time this document was updated (workflow `48743851215`). Do not mark that build complete until artifact verification/upload succeeds.
- PR #474 remains open against `main0`; it has not been merged. No manual POCO/device test has been performed for the new door animation/tracer/height integration.


> This document describes the current implementation on branch `fix/fps-doors-transition-and-ak102-viewmodel`, PR #474. That branch is based on `main0` and is not merged yet. Do not read branch-only changes as already present in `main0`.

## 1. Current architecture (verified against source)

### Runtime ownership

- The project is Android-first and uses the existing LibGDX EGL context.
- Rust owns the real-time 120 Hz FPS simulation, player horizontal movement, collision, yaw/pitch, aim ray, weapon state, hitscan, enemy behavior, and static world-mesh generation.
- Java/LibGDX currently owns the GLES 3.0 command backend, GPU uploads, framebuffer/depth/culling state, render submissions, post-processing and sharp HUD overlay. Moving the GL command backend into Rust is a later migration stage, not a prerequisite for improving the current renderer.
- The original Java Pixel Dungeon `Level` remains authoritative for generated floor geometry/layout, seed, depth, branch, terrain flags, campaign actors and heaps. `FpsLevelSnapshot` passes a snapshot to the Rust FPS runtime; it must not silently replace the campaign generator or desynchronize the original 2D run.

### Active 3D render path

- The active world renderer is `dungeon-render::world_mesh::build_grid_mesh`, rendered through GLES3 perspective matrices and a shared world depth buffer.
- World coordinates are X/Y on the dungeon plane and +Z for elevation. Each vertex has 12 floats: position XYZ, face normal XYZ, tiled UV and linear RGBA.
- Floors, ceilings, boundary faces, elevation transitions, doors and low props are emitted as mesh triangles. Enemies are currently low-poly 3D proxies and share the world camera/depth buffer.
- The AK-102 and wolf paws use an independent foreground 3D viewmodel pass. The fisheye lens effect is applied after world/viewmodel composition; HUD and touch controls remain sharp.
- The old DDA renderer is not the active screen-column renderer. The DDA/grid ray query remains in use for gameplay hitscan, wall distance and enemy line-of-sight. Keep it; do not replace the GPU renderer with the supplied pixel-framebuffer raycaster.
- The world mesh is cached and uploaded again only when its revision changes.

### Current elevation and movement state

- `dungeon-android/src/fps_runtime.rs` currently creates `floor_heights = vec![0.0; area]` and `ceiling_heights = vec![2.8; area]`. It passes these arrays into `build_grid_mesh`; this is an existing extension point, not proof that campaign stairs are already working.
- `dungeon-fps::controller::GridCollision` currently checks horizontal occupancy against a solid-cell grid. It has no per-position floor-height sampling, step-up/drop limit or vertical velocity.
- `PlayerController` currently stores horizontal position/velocity and yaw/pitch. Its default `eye_height` is **0.68 world units** and its aim ray uses that height. The guide's `EYE = 1.36` is illustrative and must not be copied over without reconciling the actual world/camera scale.
- The current Java campaign snapshot sends terrain IDs and solid/pit flags, but no authoritative per-cell floor elevation array. No separate per-cell floor-height data is currently sourced from Pixel Dungeon.
- The Pixel Dungeon terrain map has `ENTRANCE` and `EXIT` marker IDs, while campaign transition data also exposes the current exit cell. Reaching the next floor must continue through the existing original-generation/transition handoff rather than inventing a second floor generator or stacking floors in the same scene.

## 2. Doors, flashlight and tracers

### Doors

- Terrain ID 5 remains a movement blocker; ID 6 is passable. For static wall geometry, both are treated as an opening so neighbouring masonry cannot fill the doorway.
- The static mesh contains the threshold/floor, ceiling and fixed wooden jambs/lintel. It does not contain the movable leaf.
- Rust stores one progress value per door, advances it on the fixed tick over 0.20 seconds and sends a compact six-float record to Java. Opening the door updates collision plus this record, not the static world mesh or its revision.
- Java owns one reusable low-poly leaf mesh and draws each copy with a door-specific model matrix. The panel uses the world depth buffer and has no connection to the AK viewmodel matrix.
- The original campaign Level remains authoritative. The FPS path avoids legacy 2D sprite/scene callbacks while it owns presentation; existing heap/actor checks around entering/exiting doors remain.

### Flashlight

- Flashlight state is Rust-owned and toggled by F or the on-screen LIGHT control.
- The lamp is attached to the imported AK-102 under-handguard transform. The GLES fragment shader uses the supplied spotlight profile—cone smoothstep 0.906/0.970, Lambert diffuse and distance attenuation—but evaluates it from `u_flashlightPos` and `u_flashlightDirection`, which are the actual lamp origin and axis. Using camera position would move the light source away from the weapon-mounted flashlight.
- Global sun/ambient contribution remains separate from the flashlight contribution. The beam's world-space geometry remains depth-tested against walls.

### Tracers and depth

- Rust continues to own hitscan and damage. For a shot, the tracer end is the hit point; for a miss, the ray is clipped to the nearest wall or the 12-unit maximum range.
- The visual effect starts at the actual imported AK muzzle socket, fades over 0.075 seconds and is drawn as a narrow camera-facing ribbon with two intensity layers. It uses additive `GL_ONE, GL_ONE`, depth testing enabled and `glDepthMask(false)`; depth writes are restored immediately after rendering.
- The renderer draws the tracer before clearing depth for the foreground weapon, so world geometry can occlude it while the viewmodel remains independent.
- Enemies remain 3D world meshes sharing the same depth attachment; there is no per-column sprite-vs-z-buffer pass.

## 3. Per-tile elevation and stair implementation plan

The supplied stair guide is a useful design direction, but its `floor_at`, `try_move`, `cam_z` names and 1.36 eye height are examples. Implement equivalent behavior in the existing Rust controller/runtime and GLES mesh path.

### Data contract

1. Add a validated, versioned elevation representation to the Rust FPS session snapshot. At minimum, each cell needs a floor height and ceiling height; stair cells additionally need a defined direction/profile or strip data. Keep lengths exactly equal to map area and reject non-finite, inverted or unsupported values.
2. Decide one authoritative source for elevations. For authored FPS test rooms this can be a Rust level description. For campaign floors it must be derived from explicit campaign transition/terrain metadata in Java and passed through the snapshot; do not infer arbitrary heights from unrelated terrain IDs.
3. Store the active player floor elevation in Rust simulation state. The sampled floor at a world position must be shared by movement, camera/aim origin, enemy navigation and geometry conventions.

### Movement and camera

- Replace the solid-only walk test with height-aware horizontal collision while retaining the current collision radius and axis/slide behavior.
- A candidate destination is legal only if it is horizontally occupiable and its floor-height delta is inside separately defined step-up and drop/fall limits. The guide's one-sided `h - floor <= MAX_STEP` check is insufficient because a large negative drop also passes it.
- Sample along movement segments where necessary so diagonal movement cannot skip a riser, corner or wall.
- Smooth camera height toward `player_floor + configured_eye_height` using fixed-step/frame delta. Initialize it explicitly on spawn, teleport, campaign handoff and floor transition to prevent interpolation from the previous floor. Use the existing project eye-height/world scale until a measured camera calibration justifies changing it.
- Keep the weapon viewmodel in its independent foreground camera. It must not inherit terrain elevation or bob vertically by the full stair height.

### Five-strip stair geometry

- A first prototype may divide a stair surface into five strips along its travel axis, with successive top heights 0.2, 0.4, 0.6, 0.8 and 1.0 world units (relative to the lower landing). These are proposed values and need checking against the actual cell scale, player radius and the existing 0.68 eye offset.
- Emit each strip's top face and every exposed riser/front face, plus the side closures needed to prevent visible holes. Use consistent face winding/normals and ensure adjacent wall/floor edges do not cover the risers.
- The same stair profile must drive collision sampling and rendered geometry. Do not render stairs using one profile and approximate collision using only the destination cell's average floor.
- Support ascending and descending traversal, and test movement both directions. If the five strips are encoded as micro-geometry inside a single tile, the floor sampler must evaluate the strip under the player's actual X/Y position rather than only reading a per-cell scalar.
- At the top/exit endpoint, use the existing campaign exit/level-transition handoff. The original Pixel Dungeon generator must create the next floor; then capture that generated floor and rebuild the Rust/GLES world mesh. Do not stack two independent campaign floors vertically in the first implementation.

### Regression coverage

Add Rust tests before device testing:
- flat-floor movement remains unchanged;
- each stair strip returns the expected floor height;
- ascending and descending within the configured limits succeed;
- excessive upward step and unsafe drop are rejected or routed through explicit fall handling;
- diagonal movement cannot bypass a stair riser or wall corner;
- floor/ceiling arrays and stair profiles reject invalid lengths, NaN/Infinity and inverted ranges;
- each stair top and riser is present in the generated mesh with correct normals and no holes;
- camera height converges to the new floor after movement, spawn, teleport and level handoff;
- the viewmodel stays stable while world elevation changes;
- campaign exit still generates/loads the next original Pixel Dungeon floor and preserves seed/depth/branch identity.

## 4. Recommended development order

1. Preserve this document and keep the current door/AK PR verification separate from new stair work.
2. Add a small Rust height/profile data type and unit tests without changing Android JNI yet.
3. Implement stair strip sampling and height-aware collision/controller tests.
4. Extend the session snapshot/JNI contract to transfer validated floor/profile data from the Java campaign adapter.
5. Extend `world_mesh.rs` to generate stair top/riser/side geometry and add mesh regression tests.
6. Feed player floor height into camera and aim-ray origin; verify fixed-step smoothing and spawn/transition resets.
7. Implement GPU-visible bullet tracers as an independent short-lived effect.
8. Add interpolated door motion using a dynamic door-only rendering path.
9. Profile on a physical Android device before adding many dynamic lights or particles.

## 5. Current PR and verification baseline

- PR: https://github.com/WolfCody/RUST_COOL_Dungeon/pull/474
- Branch: `fix/fps-doors-transition-and-ak102-viewmodel`
- Branch head at the time of this update: `5f7e15ba1123e6126880415d62b35d023ca09007`
- Rust formatting, unit tests and Clippy passed on this head (workflow run `48732409412`).
- Android debug APK build, Rust JNI library verification and artifact upload passed on this head (workflow run `48732409627`).
- APK artifact: `rust-cool-dungeon-debug-apk` (artifact ID `16495192367`; expires 2026-12-25).
- The PR is still open and based on `main0`; it has not been merged. Manual installation/device verification of doors, 2D→FPS transition, imported AK-102 placement and reload animation remains outstanding.
