# FPS 3D renderer — current context and continuation roadmap

## 0.2 Current main0 bodycam and projectile baseline (2026-12-12)

The Rust bodycam/shared-viewmodel/travelling-projectile implementation is merged into `main0` by PR #495 (merge commit `cc8bd615263786bcd5614b45cf5e52c202a78f99`). The current mainline head at this update is `10699344e453f04e1b66e58ae9f9884f3caa73d1`, including PR #516's wall-impact status-effect fix, PR #518's Goo death callback guard, PR #517's Noosa/GLES state restoration, PR #522/#523's DM100 damage ranges, PR #525's base DM100 hit/defense parity and PR #521's Scorpio JNI profile validation.

- `dungeon-fps::ProjectileSystem` owns bounded hostile projectile entities. Scorpio's profile uses keep-away movement, 30–40 damage and a 50% Cripple roll; damage and status are applied only on collision with the player hitbox.
- Hostile projectile entities advance on the fixed simulation tick and are clipped by enemy/player hitboxes and height-aware world obstruction. Wall impacts must not apply on-hit status metadata.
- Player AK/Saiga fire remains immediate Rust-authoritative hitscan. Player tracers are cosmetic and must never advance damage or collision.
- The shared Rust bodycam viewmodel transform drives the AK/Saiga, both graphite wolf paws and muzzle/flashlight sockets. Android consumes the shared matrix and renders the short-lived projectile/tracer geometry in the existing LibGDX GLES3 context.
- The radial wide-angle/fisheye effect is applied after world + weapon composition; HUD remains sharp. Physical-device tuning of fisheye strength, projectile alignment and frame pacing remains outstanding.

### Current CI snapshot

- Rust checks #1325 (run ID `48975332369`) passed on PR #525 head `3aa8660d01fddb367214f54ede0a007ec8a2155a`, merged as `10699344e453f04e1b66e58ae9f9884f3caa73d1`; migration report is 11.24% Rust (21,894 / 194,791 production SLOC).
- Android build #1231 (run ID `48975332370`) passed on the same source tree, including `:android:assembleDebug`, Rust JNI library verification and artifact upload.
- Post-merge mainline Rust workflow #1331 (run ID `48975821777`) passed; Android workflow #1238 (run ID `48975821912`) was still running at this documentation update.
- Android build #1218 (run ID `48967720322`) passed APK/JNI verification on the same mainline commit.
- PR #518 merged as `f058e92be12d292ce5de7ea11c03d6003d32dceb`; Android workflow #1220 passed APK/JNI packaging.
- PR #517 merged as `a73331e32280465f8d29394c30978fe470d3869a`; Android workflow #1219 passed APK/JNI packaging.
- PR #522 merged as `3d58da03b6d6cdd4c5534c8fc8d702733542a757`; Rust workflow #1318 and Android workflow #1225 passed.
- PR #521 merged as `30b036fb97afa817034bc2be8479679bd7967486`; Rust workflow #1316 and Android workflow #1223 passed.
- PR #523 merged as `3fb8a0c15f763f414e3ad2a15f53b799abe42103`; Rust workflow #1321 and Android workflow #1228 passed.
- Neither result proves the Adreno transition fix or Goo campaign callback behavior on a physical device.
- Do not claim device acceptance until an Android gameplay recording/screenshots and performance observations have been reviewed.

### Next renderer verification

1. Verify the shared muzzle socket, projectile/tracer origin and camera aim alignment on the target Android device.
2. Check world occlusion for hostile projectiles and player tracers, including wall impacts with no status effect.
3. Tune the fisheye only against the established bodycam reference while preserving legibility and the current retro-horror palette.
4. Profile frame pacing, allocations, memory and thermals before increasing resolution or active projectile count.
5. Keep GLES objects owned by Java/LibGDX while it owns the EGL context; do not create a second context.

---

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
- **Visible tracers remain presentation-only.** Rust exports the endpoint from the authoritative hitscan impact; on a miss it resolves the nearest wall or the 12-unit range limit. Java starts at the imported AK-102 muzzle socket and renders a short-lived camera-facing two-layer quad (0.075 s) using additive `GL_ONE, GL_ONE`, with depth test on and depth writes disabled. Tracer graphics do not affect hitscan or damage.
- **Original RatSprite is now a Rust-built 3D billboard.** Rat/Albino/FetidRat (visual kind 1) use the original `sprites/rat.png` 256×64 atlas, split exactly as `RatSprite.java` does into 16×15 frames (16 columns, four complete rows). Rust advances idle `[0,0,0,1]` at 2 FPS, run `[6,7,8,9,10]` at 10 FPS, attack `[2,3,4,5,0]` at 15 FPS and death `[11,12,13,14]` at 10 FPS. The `dungeon-render::billboard` module now builds all six world-space XYZ/UV vertices and the six ground-shadow vertices in Rust, including camera-right orientation, horizontal flip and floor anchoring. Android only copies the precomputed vertex data into reusable GLES meshes. GLES uses `GL_NEAREST`, alpha cutout at 0.5 and the shared world depth buffer; walls can occlude the sprite without distance sorting.
- **Billboard lighting has no surface normal.** Its fragment shader uses world position, the weapon flashlight origin/direction, distance attenuation and the 0.906/0.970 cone profile. Ambient fill remains visible with the flashlight disabled. Non-rat enemy kinds retain their existing low-poly fallback for now; this is an intentional staged migration, not a claim that every enemy atlas is already animated.
- **Hitscan remains authoritative and is not duplicated.** `dungeon-fps::hitscan::resolve_hitscan` resolves target cylinders against the supplied wall distance; combat applies the impact immediately. The visible tracer ends at that resolved impact (or the nearest world obstruction on a miss). There are no physical projectile entities added by the billboard pass.
- **Flashlight uses the supplied fragment-light profile at the physical lamp.** The shader computes `L = u_flashlightPos - v_worldPos`, normalized `l`, cone thresholds 0.906/0.970, Lambert diffuse and inverse-square-style attenuation. The position/direction are taken from the under-handguard flashlight transform, not the camera position; global ambient/sun lighting remains separate.
- **Frame-state contract:** 2,737 floats shared by Rust and `RustFpsBridge`. Indices 0–556 retain their previous meanings. Index 552 is the smoothed player floor height; indices 553–556 are tracer endpoint X/Y/Z and fade intensity. The enemy visual block starts at 557 and uses four floats per stable enemy: atlas frame index, horizontal flip, sampled floor elevation and visibility (the last value keeps a dead rat visible for the 0.4-second death animation). Impact spark world XYZ/intensity occupy 685–688; visible heap floor elevation/prop kind occupy 689–816. Rat billboard XYZ/UV vertices occupy 817–1,776 and ground-shadow vertices occupy 1,777–2,736. Each rat reserves six 5-float vertices in each block, so Java and Rust must keep the same 32-enemy limit and offsets.
- **Allocation discipline:** door transform data is refreshed into a preallocated Rust vector and Java array; per-door drawing reuses one GPU mesh and matrices. Rat billboard and shadow vertices use bounded preallocated arrays and reusable meshes; the fallback enemy `FloatBuilder` is reused with `clear()` instead of being allocated every frame. The camera basis reuses vectors instead of allocating new vectors every render frame.
- **GL ownership:** LibGDX/Java owns GLES buffers and `Mesh.dispose()` lifecycle because it owns the EGL context and GL calls. Rust retains game state and JNI buffers; unsafe code stays at the JNI boundary rather than adding a second GL ownership system.

### Verification snapshot

- Rust regression tests verify the original idle/run/attack/death frame sequences, non-looping last-frame behavior, exact spark position publication at authoritative hitscan impacts, and preview-vs-real controller aim equality. Rust checks pass on the current runtime head; the Android debug APK/JNI verification is still in progress.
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
- Floors, ceilings, boundary faces, elevation transitions, doors and low props are emitted as mesh triangles. Rat-family enemies use textured camera-facing billboard quads with alpha cutout and shared world depth; other enemy archetypes remain low-poly 3D proxies while their Java sprite films are mapped in subsequent stages.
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

- Rust continues to own hitscan and damage. For a shot, the tracer end is the hit point; for a miss, the ray is clipped to the nearest blocking world surface or the 12-unit maximum range.
- On a target hit or a real world-surface miss (wall/floor/ceiling), Rust publishes the exact impact position plus a 0.12-second fade window. Java renders a small six-ray warm spark fan from that point with the shared beam mesh, additive blending, depth test on and depth writes off. A clean maximum-range miss emits no sparks. The spark effect is presentation-only and does not create projectiles or modify damage.
- `dungeon-android::fps_runtime::world_surface_distance` is shared by combat occlusion and tracer output. It traverses wall cells with DDA, checks ray Z against each wall tile's floor/ceiling interval, continues through walls the ray passes above or below, and separately detects the first floor/ceiling intersection. Downward rays sample `HeightField::floor_at`, including individual stair treads, so hitscan and tracer terminate on the same surface. Regression tests cover vertical floor/ceiling hits, passing above a low wall and hitting the next full-height wall.
- `PlayerController::preview_aim_ray` advances a copy of the controller with the exact fixed-step input and `GridCollision`, then returns the ray that the authoritative step will use. The Android adapter calculates wall DDA from this predicted ray and passes that distance into the same runtime step. This removes the one-fixed-step stale wall-distance bug when the player turns and fires in the same frame. A controller test asserts that the preview ray exactly equals the ray after the real update.
- The visual effect starts at the actual imported AK muzzle socket, fades over 0.075 seconds and is drawn as a narrow camera-facing ribbon with two intensity layers. It uses additive `GL_ONE, GL_ONE`, depth testing enabled and `glDepthMask(false)`; depth writes are restored immediately after rendering. On a miss it uses the same 3D world-surface distance solver as hitscan, rather than an independent horizontal-only ray.
- The renderer draws the tracer before clearing depth for the foreground weapon, so world geometry can occlude it while the viewmodel remains independent.
- Rat-family enemies are rendered as camera-facing textured quads inside the same GLES world depth attachment; alpha-discarded pixels write no depth, and opaque sprite pixels are naturally occluded by world surfaces. Rust publishes frame, horizontal flip, sampled floor Z and death visibility as four appended floats per enemy after the original 557-float prefix. Other enemy types currently remain low-poly meshes. There is no per-column sprite-vs-z-buffer pass.

## 3. Per-tile elevation and stair implementation

### Data contract already implemented

- `dungeon-core::terrain_height::HeightField` validates map dimensions, finite floor/ceiling heights, valid ceiling clearance and supported stair profiles.
- Each tile receives floor and ceiling elevations. A stair tile may additionally have one of four directions, a bounded step count and positive rise per tread. The current helper uses five treads at 0.2-unit rise each.
- Java `FpsLevelSnapshot` carries floor heights, ceiling heights, stair direction, step count and rise per step through `RustFpsBridge.nativeCreateFromLevel`; Rust validates all five arrays before constructing the session.
- `build_grid_mesh_with_stairs` and `HeightField.floor_at` consume the same tread profile. The mesh emits tread tops, risers and side closures, while the floor sampler returns the tread height at the player's actual X/Y position.

### Movement and camera already implemented

- `GridCollision::with_height_field` combines horizontal occupancy with height-aware segment traversal. It samples every 0.05 units, accepts per-tread stair changes, rejects upward changes above 0.22 and drops below -0.35, and preserves axis sliding.
- `PlayerController` stores a smoothed foot elevation; the response is `1 - exp(-15 * dt)`. Aim-ray origin is the same smoothed floor height plus the configured 1.36 eye offset.
- The GLES world camera uses that same 1.36 eye offset plus Rust floor elevation. Weapon/paws remain on their independent foreground camera, so stairs do not move the viewmodel by the full world-height delta.
- Spawn synchronizes the sampled floor height. Teleport and next-floor handoff still need device-level verification to ensure they explicitly reset/interpolate the height at the right lifecycle boundary.

### Current campaign limitation

The current Pixel Dungeon campaign snapshot still supplies a flat 0.0 floor and 2.8 ceiling. This is not a renderer limitation: the active source `Level` snapshot does not yet publish authoritative per-cell elevation or stair profile data. The Java `setCellElevation` and `setStairProfile` methods are explicit hooks for authored sources that possess that information. Do not infer physical stairs from ordinary ENTRANCE/EXIT IDs or create stacked floors; use the original campaign generator and transition handoff.

### Regression coverage already present

- HeightField rejects dimension mismatch, non-finite/inverted floor/ceiling data and invalid stair profiles.
- Stair sampling validates all five tread heights and direction order.
- Mesh tests validate tread tops, risers, side faces and finite vertex data.
- Controller tests cover stair traversal, excessive drops, floor-height smoothing, aim origin and collision/height-grid dimension mismatch.
- Door mesh tests additionally assert that changing a door from closed to open does not alter the static world vertex buffer.

Remaining coverage is campaign-source metadata, spawn/teleport/level-transition behavior, and full physical-device validation.

## 4. Remaining development order

1. Connect an authoritative campaign elevation source to the existing `FpsLevelSnapshot.setCellElevation` and `setStairProfile` hooks. Until such data exists, normal campaign floors correctly remain flat.
2. Verify stair traversal, the camera/aim alignment and the weapon's independent foreground framing on Android using an authored/test map with explicit staircase profiles.
3. Test sliding doors at walking and sprint speeds, checking that the moving leaf clears the opening before the player intersects its visible geometry.
4. Verify tracer origin, endpoint, depth occlusion, additive intensity and short lifetime on the actual device; hitscan/damage must remain Rust-authoritative.
5. Profile the renderer on Android. Preserve the current allocation strategy: reusable Rust/Java door arrays, shared door/tracer/billboard meshes, preallocated billboard vertex arrays, reusable enemy/item builders and camera vectors. The builder uses a fixed 12-float vertex writer instead of per-vertex varargs arrays.
6. If GPU ownership is ever moved out of LibGDX, introduce a single explicit Rust GL resource owner with RAII. Until then, keep GLES objects in the Java/LibGDX lifecycle and unsafe code at the JNI boundary.

## 5. Current PR and verification baseline

- PR: https://github.com/WolfCody/RUST_COOL_Dungeon/pull/474
- Branch: `fix/fps-doors-transition-and-ak102-viewmodel`, based on `main0`; PR remains open and unmerged.
- Latest code baseline when this document was refreshed: `b8fd37e5c79304faa03b1200fe584df4ea89b0d1`; subsequent documentation commits do not change runtime behavior.
- Rust CI on the preceding runtime head passed formatting, workspace tests and Clippy, including the new 3D floor/ceiling ray tests. The latest follow-up run is in progress; verify the current head before merge.
- Android debug APK/JNI verification for the current runtime changes is still running in GitHub Actions. Wait for APK verification and artifact upload before treating Android compilation as complete.
- No manual POCO/device test has been performed for sprite orientation/scale, enemy wall occlusion, steep hitscan, floor/ceiling clipping, stair traversal, moving doors or the updated AK viewmodel.
- No manual POCO/device test has been performed for the new height, sliding door, tracer or spotlight behavior. The earlier manual door/2D→FPS transition, AK-102 placement and reload checks also remain outstanding.

### Wolf Operator DEV spectator controls

While grounded in a 3D Wolf Operator run, enable the separate LAB DEV console
and open **DEV → Spectator**. It opens in free flight, with the game paused.
Drag the left **MOVE** pad for horizontal flight; drag the view to look and
hold **UP** / **DOWN** to change altitude. Desktop equivalents are WASD, E
and Q, with drag-to-look. **RECENTER** restores the starting viewpoint;
**ORBIT** and **STUDIO** retain close inspection and model-only backgrounds.
**BACK** resumes the original run. Only the detached camera can traverse
walls in this DEV view; the avatar, combat simulation and saves do not move.
