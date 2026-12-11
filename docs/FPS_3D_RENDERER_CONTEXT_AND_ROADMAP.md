# FPS 3D renderer — current context and continuation roadmap

**Updated:** 2026-12-11  
**Purpose:** preserve the verified implementation context and translate the supplied floor-height, stairs, doors, flashlight and tracer guides into the architecture that is actually used by this project.

## 0. Latest verified implementation delta (2026-12-11)

This section supersedes earlier height/camera status statements below where they conflict.

- rust/crates/dungeon-core/src/terrain_height.rs now provides a validated HeightField, per-cell floor/ceiling arrays, and directional stair profiles. The renderer's build_grid_mesh_with_stairs emits tread tops, risers and side faces from that profile.
- FpsLevelSnapshot now carries five elevation arrays through RustFpsBridge.nativeCreateFromLevel into Rust: floor heights, ceiling heights, stair direction, stair count and rise per step. Array lengths and values are validated in Rust before the FPS session is created.
- The existing Pixel Dungeon campaign snapshot still defaults to flat floor 0.0 / ceiling 2.8. This is deliberate: current campaign terrain and transition data do not expose authoritative per-tile elevations. setCellElevation and setStairProfile are explicit hooks for a source that does provide real height metadata; ordinary ENTRANCE/EXIT IDs are not guessed into raised stairs.
- GridCollision::with_height_field uses the same HeightField as rendering. Movement samples the segment in 0.05-unit increments, rejects rises above 0.22 and drops below -0.35, and retains horizontal wall sliding. Stair height is sampled per tread rather than averaged per cell.
- PlayerController now smooths its floor elevation with the fixed-step response 1 - exp(-15 * dt). The configured eye offset is 1.36 units, matching FpsGpuRenderer's world-camera offset. Hitscan starts at floor_height + eye_height, so camera and aim no longer disagree at 1.36 versus 0.68. Enemy hit volumes were raised to intersect the calibrated horizontal eye line. The independent weapon camera remains attached to the main camera and therefore preserves foreground weapon framing.
- Java/Rust frame-state length is now 553 floats; index 552 carries the smoothed player floor elevation. Rust unit tests, formatting and Clippy passed on commit 0213e2a4ab4d320499d4da8e82a503b45f46f73c (workflow 48739989910).
- The Android debug APK/JNI build for that commit was still running at the time of this update (48739989913); do not mark it successful until its artifact verification and upload steps complete.
- The current flashlight remains a world-space cone sourced from the actual under-handguard lamp transform. The supplied camera-centred shader formula is not substituted because it would incorrectly move the flashlight origin from the physical lamp to the camera.
- Visible bullet tracers are still not implemented. Door panels are still emitted in the cached world mesh and open/close discretely; dynamic per-door model transforms remain a later milestone. GLES objects are currently owned/disposed by the Java LibGDX renderer, while unsafe JNI calls remain at the Rust/Java boundary.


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

## 2. Existing doors, flashlight and tracers

### Doors

On the current PR branch:

- Closed doors remain collision blockers (terrain ID 5), and open doors are passable (terrain ID 6).
- The world mesh now emits a visible low-poly wooden slab, inset panels and handles for a closed door; an open door emits a separate swung leaf. Neighbouring stone edge geometry is prevented from covering the closed panel.
- Rust can open nearby doors before collision traps the player. Java campaign door changes avoid invoking the legacy 2D `GameScene`/`CharSprite` presentation path while the FPS scene owns rendering. Door entry/exit preserves the campaign heap/actor checks.
- Door opening is currently a discrete terrain/mesh change. The supplied sliding-panel animation (`open: 0..1`) is **not yet implemented**. A future animation should update a small dynamic door mesh/transform (or a deliberately throttled door-only mesh update), not rebuild the entire world mesh every frame. Keep collision/interaction state authoritative and avoid closing a panel on the player or another actor.

### Flashlight

- A Rust-owned flashlight state already exists and can be toggled by the F key or the on-screen LIGHT control.
- The under-handguard flashlight mesh is attached to the AK-102 viewmodel. The GLES world shader already has a narrow cone light whose origin/direction follow the actual lamp transform.
- The supplied CPU `flashlight(color, dist, nx, ny, on)` framebuffer function is therefore not the implementation path. Future work should extend the existing shader/light data, with Android-friendly bounds and no effect on aim/collision.

### Tracers and depth

- Hitscan and wall-occlusion queries already exist; this is gameplay logic, not a visible tracer effect.
- Visible tracers are a separate rendering feature. Adapt the guide into a short-lived, depth-tested GPU primitive (thin camera-facing ribbon/line or a small emissive mesh) from the actual muzzle socket toward the resolved hit point, clipped/occluded by world depth. Use Rust shot events and a short lifetime; never let the visual tracer determine damage or hit resolution.
- Enemies are 3D meshes, not 2D billboards, so the guide's per-column sprite-vs-`zbuf` loop does not apply. Keep enemies in the world pass sharing the depth attachment.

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
