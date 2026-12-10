# Android GLES3 world renderer

## Runtime ownership

The FPS renderer runs inside the Android application's existing LibGDX EGL context. It does not create a second EGL context or attempt to own the Android Surface from JNI. This avoids competing surface lifetimes and lets the Android host keep responsibility for pause/resume, orientation changes and input dispatch.

Rust remains authoritative for:
- 120 Hz fixed-step player/enemy simulation and collision.
- Camera yaw/pitch, aim ray, movement bob, sway and recoil state.
- Weapon cadence, ammo/reload/bolt timing, hit resolution and enemy health.
- Static tile-grid geometry generation and world-mesh invalidation.
- AK GLB node parsing and animation of receiver, bolt, magazine and attached procedural black-wolf forearms/paws.

Android/LibGDX is presently responsible for the GLES3 command backend:
- Create and use the current EGL context on the render thread.
- Upload Rust vertex streams into GPU meshes.
- Configure the perspective cameras, depth state, culling and framebuffer objects.
- Submit opaque world, enemy and foreground weapon draw calls.
- Run the low-resolution post-process and draw crisp HUD/input overlays.

This is an intentional first migration stage. The GL command backend is still Java/LibGDX; the next native-renderer stage can move GL calls into a small Rust GLES abstraction without changing the mesh or simulation contracts.

## Frame flow

1. Android collects one multi-pointer input snapshot.
2. One coarse-grained JNI `nativeStep` call advances Rust simulation and fills both the fixed-size state array and the reusable model-space AK/paw vertex array.
3. Rust returns the current world-mesh revision in the state snapshot.
4. If a door or other static geometry change incremented the revision, Android requests the new mesh through `nativeWorldMeshVertexCount` and `nativeCopyWorldMesh`. This is a rare geometry update, not a per-frame transfer.
5. GLES3 renders the static world mesh and procedural enemy meshes into a 480×270 offscreen target (aspect-adapted for portrait screens) with a depth attachment.
6. The world camera uses the Rust yaw/pitch state and a true perspective projection. The opaque world and enemies share the Z buffer; back-face culling is enabled.
7. The depth buffer is cleared while color is preserved, then the animated AK and attached wolf paws are rendered in a dedicated first-person pass. This keeps the viewmodel legible when it overlaps walls while retaining 3D depth within the weapon itself.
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

### Weapon and wolf paws

The GPU viewmodel uses the existing embedded `ak47_lowpoly.glb` and the Rust-generated tactical detail geometry. Receiver, bolt and magazine remain named GLB parts; bolt and magazine transforms are animated using the authoritative reload/fire timeline. Two black-wolf forearms/paws, palms, four digits per paw, thumbs and graphite claws are generated in the same weapon-local coordinates. The exported data is model-space position, flat normal, UV placeholder and RGBA; no CPU screen projection is used by the active render path.

The weapon model matrix mirrors the rifle's local forward axis to place the muzzle at the reticle-side of the screen, while the same transform carries both paws. The weapon camera follows the full world yaw/pitch/roll. The image-space fisheye is applied only after world and viewmodel composition, so camera lens distortion affects them together.

### Enemies

The first hardware pass uses procedural low-poly proxies assembled from torso, head, arms and legs using Rust-authoritative positions and health. These opaque meshes share the world camera and depth buffer, replacing the prior flat billboards. Distinct imported enemy GLB models, skeletal animation and prop/item meshes are not yet part of this milestone.

## Lighting and atmosphere

The world fragment shader uses hard directional diffuse response, a low ambient floor and exponential distance fog. A short-radius point light follows the AK muzzle during the Rust muzzle-flash envelope. The retro pass quantizes the palette, adds screen-space dithering/noise and a restrained fisheye/vignette. Multiple torch lights and explosion lights, shadows, material texture sampling and clustered/tiled light culling are future work.

## Known limitations and follow-up milestones

- The GLES3 backend runs in Java/LibGDX; the Rust geometry/state contract is ready for a future `glow` or small raw GLES wrapper.
- World elevation data is uniform in the first adapter. Pit, stair, bridge and multi-floor navigation need a shared height-aware collision/AI model, not just mesh offsets.
- Jumping and vertical player velocity have not been added to `dungeon-fps`.
- Enemy meshes are procedural proxies; props, pickups, separate glTF enemies, rigs and animation remain outstanding.
- Shell casings, blood, debris and dismemberment are not yet GPU-instanced; there is no particle ballistic/collision system in this milestone.
- The current muzzle flash is one point light. Torch arrays, explosion lights, shadows and physically based material response are not implemented.
- No physical Android device FPS/thermal/battery profiling has been recorded. Validate the target 60 FPS on low/mid-tier devices before increasing render resolution, light count or particle count.
- The old DDA ray query remains required for gameplay LOS/hitscan/collision. Only its screen-column rendering role is disconnected; do not delete the gameplay raycaster.
