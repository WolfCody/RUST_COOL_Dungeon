# Android GLES3 world renderer

## Runtime ownership

The FPS renderer runs inside the Android application's existing LibGDX EGL context. It does not create a second EGL context or attempt to own the Android Surface from JNI. This avoids competing surface lifetimes and lets the Android host keep responsibility for pause/resume, orientation changes and input dispatch.

Rust remains authoritative for:
- 120 Hz fixed-step player/enemy simulation and collision.
- Camera yaw/pitch, aim ray, movement bob, sway and recoil state.
- Weapon cadence, ammo/reload/bolt timing, hit resolution and enemy health.
- Static tile-grid geometry generation and world-mesh invalidation.
- AK/Saiga OBJ parsing and animation of receiver, bolt and magazine parts plus the imported Black Wolf first-person arms.

Android/LibGDX is presently responsible for the GLES3 command backend:
- Create and use the current EGL context on the render thread.
- Upload Rust vertex streams into GPU meshes.
- Configure the perspective cameras, depth state, culling and framebuffer objects.
- Submit opaque world, enemy and foreground weapon draw calls.
- Run the low-resolution post-process and draw crisp HUD/input overlays.

This is an intentional first migration stage. The GL command backend is still Java/LibGDX; the next native-renderer stage can move GL calls into a small Rust GLES abstraction without changing the mesh or simulation contracts.

## Frame flow

1. Android collects one multi-pointer input snapshot.
2. One coarse-grained JNI `nativeStep` call advances Rust simulation and fills both the fixed-size state array and the reusable model-space AK/Black-Wolf-arm vertex array.
3. Rust returns the current world-mesh revision in the state snapshot.
4. If a door or other static geometry change incremented the revision, Android requests the new mesh through `nativeWorldMeshVertexCount` and `nativeCopyWorldMesh`. This is a rare geometry update, not a per-frame transfer.
5. GLES3 renders the static world mesh and procedural enemy meshes into a 480×270 offscreen target (aspect-adapted for portrait screens) with a depth attachment.
6. The world camera uses the Rust yaw/pitch state and a true perspective projection. The opaque world and enemies share the Z buffer; back-face culling is enabled.
7. The depth buffer is cleared while color is preserved, then the animated AK and attached Black Wolf arms are rendered in a dedicated first-person pass. This keeps the viewmodel legible when it overlaps walls while retaining 3D depth within the weapon itself.
8. A final shader applies the same radial fisheye to the full image, plus exponential fog, low-bit palette quantization, dithering, vignette, grain and scanlines. The image is upscaled with NEAREST filtering.
9. The HUD, reticle and touch hints are drawn at native screen resolution after post-processing.

## Geometry contract

### World

`dungeon-render::world_mesh::build_grid_mesh` returns a triangle list with twelve floats per vertex:

| Offset | Data |
|---:|---|
| 0..2 | world position XYZ |
| 3..5 | flat face normal XYZ |
| 6..7 | tiled UV |
| 8..11 | linear RGBA |

Every non-solid tile creates a floor (+Z normal) and ceiling (-Z normal). Solid/out-of-bounds neighbours create vertical boundary quads. Adjacent open tiles with differing floor/ceiling heights create non-duplicated vertical transition faces. The API accepts explicit per-cell floor and ceiling arrays and validates all values. The current Android session initializes floor=0.0 and ceiling=2.8 for every open tile; mapping actual stairs, pits and legacy room elevations remains a separate level-adapter task.

Door opening mutates the authoritative collision snapshot, rebuilds the cached mesh and increments the revision. Android only reuploads the mesh when the revision differs.

### Weapon and Black Wolf arms

The AK-102 viewmodel uses the repository's graphite OBJ asset: a continuous receiver/stock, barrel, angled grip, curved detachable magazine and separately animated bolt group. The Saiga-12 now uses the user-supplied `rust/crates/dungeon-render/assets/models/saiga12/saiga12.obj` with its companion MTL palette. The source contains 380 vertices and 684 triangle faces across named receiver, dust-cover, sights, handguards, gas system, magazine, grip, stock, barrel, muzzle and charging-handle groups. Rust converts its OBJ axes into the shared viewmodel basis and maps the magazine and charging handle to the existing reload/fire animation parts. The original procedural Saiga remains a defensive fallback if the imported OBJ fails validation.

The first-person arms now use a compact, baked subset of the user-supplied Black Wolf avatar. Its GLB preview contains a 62-bone rig and a single 7,020-triangle skinned mesh but no animation clips. The arm/hand bones were posed offline into the AK/Saiga ready position; only the two camo sleeves, dark furry forearms and paws are retained. The runtime asset contains 920 triangles, split into 461 grip-arm and 459 support-arm triangles, with the embedded camo atlas reduced to a 16-color palette. This keeps the full body, head and tail out of the FPS viewmodel and avoids runtime skinning/texture sampling. Both arms share the firearm's bodycam/recoil/bob transform; the support arm continues through the existing handguard → magazine → charging-handle → handguard reload path. The under-handguard tactical flashlight remains a Rust-generated attached accessory. The ordinary 2D campaign character is unchanged; this integration is only the first-person 3D arms.

The model matrix places both firearms at a lower-right, chest-mounted bodycam anchor. AK and Saiga share local +X as stock-to-muzzle, +Y as up and +Z as width; Rust regression coverage asserts this is a right-handed basis. The bore axis points toward the screen reticle rather than receiving a fixed lateral cant. A bounded spring-damper adds yaw/pitch/roll follow-through to the weapon only; camera look, hitscan and the Rust aim ray remain immediate. Movement bob comes from the Rust movement phase, and recoil moves the rig back while pitching the muzzle upward. The orthonormal model basis is rebuilt with Gram-Schmidt after lag/recoil, so no negative scale or shear is introduced. Both weapons, paws and mounted flashlight share the same transform. Back-face culling is disabled only during the foreground viewmodel draw; depth testing remains enabled. Only the depth buffer is cleared before this foreground pass, preserving the world colour. The image-space fisheye is applied after world and viewmodel composition, so camera lens distortion affects them together; HUD elements stay sharp afterward.

The weapon vertex stream is cached per Rust FPS session. Weapon swaps, reload and bolt articulation advance its geometry revision, appended to the Android frame snapshot without shifting existing offsets. Only those revisions copy the large model-space array over JNI and upload a new GLES vertex buffer; camera motion, recoil matrices and lighting still update every frame. The Android first-frame crash checkpoints are persisted once per renderer, not in the steady-state render loop. Neither change alters render resolution or animation timing.

### Enemies

The first hardware pass uses procedural low-poly proxies assembled from torso, head, arms and legs using Rust-authoritative positions and health. These opaque meshes share the world camera and depth buffer, replacing the prior flat billboards. Distinct imported enemy GLB models, skeletal animation and prop/item meshes are not yet part of this milestone.

## Lighting and atmosphere

The world fragment shader uses hard directional diffuse response, a low ambient floor and exponential distance fog. A short-radius point light follows the AK muzzle during the Rust muzzle-flash envelope. The AK-102 flashlight has a separate narrow cone light whose origin is transformed from the actual under-handguard lens and whose direction follows the attached +X lamp axis. Its on/off state is owned by the Rust FPS session and is toggled by the F key or the touch-screen LIGHT control. The retro pass quantizes the palette, adds screen-space dithering/noise and a restrained fisheye/vignette; those global presentation settings are unchanged. Multiple torch lights and explosion lights, shadows, material texture sampling and clustered/tiled light culling are future work.

## Field pack and Android controls

The FPS session also publishes up to 12 ballistic casing visuals in a version-appended JNI snapshot: each record carries world position, velocity, remaining-life fraction and casing archetype. Rifle brass and Saiga hulls are spawned on the same delayed ejection event as their existing mechanical audio cues, then receive gravity and up to two damped floor bounces. Android renders the records as small, muted metallic geometry before the foreground weapon pass. The particle cap and fixed record stride keep allocations and JNI traffic bounded.

The FPS session now owns a Rust `dungeon_core::inventory::Bag` with a 20-slot backpack model. The first field-pack snapshot contains an AK-102, 5.56 NATO ammunition, medkits and a flashlight cell; each rendered frame publishes the backpack capacity, item count and (type, quantity) pairs alongside the camera/weapon state. Android draws a restrained 4×5 pack panel from that Rust snapshot. The F / LIGHT control toggles the Rust-owned flashlight state through the same per-frame JNI input boundary.

This first field pack is intentionally session-local. It is not yet connected to the legacy Java `Heap` / `Belongings` pickup, equipment, quickslot or Bundle save callbacks. Existing campaign loot remains authoritative in the original campaign model and is not silently removed or copied into the FPS field pack. Live pickup, item activation, equipment changes, campaign synchronization and persistent pack saves require a versioned adapter and parity tests before they can replace those callers.

## Known limitations and follow-up milestones

- The GLES3 backend runs in Java/LibGDX; the Rust geometry/state contract is ready for a future `glow` or small raw GLES wrapper.
- World elevation data is uniform in the first adapter. Pit, stair, bridge and multi-floor navigation need a shared height-aware collision/AI model, not just mesh offsets.
- Jumping and vertical player velocity have not been added to `dungeon-fps`.
- Enemy meshes are procedural proxies; props, pickups, separate glTF enemies, rigs and animation remain outstanding.
- Rust now simulates up to 12 short-lived rifle casings / shotgun hulls per FPS session, including ejection velocity, gravity and damped floor bounces. Android receives compact fixed-stride records and draws subdued, depth-tested brass geometry; these are bounded cosmetic particles and do not participate in gameplay collision. Blood, debris and dismemberment remain outstanding.
- The current muzzle flash is one point light plus one player-controlled AK flashlight cone. Torch arrays, explosion lights, shadows and physically based material response are not implemented.
- The Rust field pack is a session-local starter inventory; it does not yet collect live campaign heaps or persist back to legacy saves.
- No physical Android device FPS/thermal/battery profiling has been recorded. Validate the target 60 FPS on low/mid-tier devices before increasing render resolution, light count or particle count.
- The old DDA ray query remains required for gameplay LOS/hitscan/collision. Only its screen-column rendering role is disconnected; do not delete the gameplay raycaster.

## Original seeded campaign integration

The FPS campaign does not generate a replacement dungeon. The original Java
Dungeon and Level remain the source of truth for the run seed, floor number,
branch, generated terrain, original Mob instances and Heap contents.

When FPS mode is entered from a live floor, FpsLevelSnapshot.captureCurrentFloor
copies the already-generated grid and records Dungeon.seed, Dungeon.depth
and Dungeon.branch. The player starts at the current Hero cell, not at the
floor entrance. Rust builds the GPU mesh once from this immutable tile snapshot;
it does not call a second RNG or attempt to recreate RegularLevel room layouts.
The mesh build is linear in the number of level cells, and the resulting vertex
stream is uploaded once per mesh revision.

The snapshot currently transfers:
- Terrain IDs and the original solid/pit mask.
- Up to 32 living Mob placements, health, a lightweight combat profile and a
  stable visual archetype ID. The Java snapshot retains the corresponding
  original Mob references in the same order.
- Up to 64 visible item heaps as [cellX, cellY, Heap.Type ordinal, stackCount].
  These become 3D world props (loose heaps, sale piles, normal/locked/crystal
  chests, tombs, skeleton piles and remains).
- Campaign seed/depth/branch identity for diagnostics and session ownership.

The 3D renderer has 23 low-poly archetype IDs covering common legacy
families: rats, snakes, gnolls, crabs, bats, bees, brutes/golems,
skeletons/wraiths, DM machines, slimes, mimics, piranhas, scorpions,
floating eyes/wisps, thieves/bandits, elementals, necromancers/shamans/warlocks,
guards/monks/succubi, fungal/rot creatures, crystal guardians/statues, demons,
named bosses and swarms. Rust maps these families to different movement,
collision radius, attack wind-up/recovery and damage profiles. They are
real-time FPS proxies, not the original turn-based AI or imported skeletal GLB
animations.

When leaving FPS mode, the current player position and health are copied back
to the original Hero; selected Mob positions/health are copied to their original
Java actors. Killed original mobs are finalized through Mob.die(hero) so the
campaign keeps its original loot rolls, XP and death callbacks. The next-floor
transition sets a one-shot flag consumed by InterlevelScene only after the
original Java level has finished generating; the newly generated floor is then
captured and rendered in GLES3 again, so the FPS mode continues across the
campaign instead of falling back to the turn-based GameScene after each exit.

### Campaign bridge boundaries

- The seed is preserved as identity and the generated level is reused directly;
  Rust does not yet implement a second seeded dungeon generator.
- Current regular-floor heights use a common floor/ceiling pair, with explicit
  low chasm basins and height-aware mesh inputs reserved for future level
  metadata. Original pits and several solid decorations are already rendered
  as pits or low props rather than full-height walls.
- The first FPS snapshot carries at most 32 living mobs and 64 item heaps.
  Additional mobs/heaps remain in the original Java level but are not currently
  represented in the FPS scene.
- Item heaps and chests now have 3D visuals. Opening, buying and picking up
  those heaps from the FPS touch controls still need a bridge into the original
  Hero/Heap action handlers.
- Buffs, talents, equipment modifiers, traps, ranged mob abilities, boss
  mechanics and all other turn-based systems are not automatically translated
  into Rust combat yet. The exit/return bridge preserves selected actor state,
  but it is not a complete port of every original rule.
