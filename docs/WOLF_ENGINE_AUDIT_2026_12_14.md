# Wolf Engine implementation audit, 14 December 2026

Baseline `main0` at `81d8204`. Companion to [the roadmap](WOLF_ENGINE_FUTURE_3D_ROADMAP.md).
The changes below live in separate review branches. Run comparisons with the same seed,
quality, refresh rate and device. The numbers here are host observations only.

## Frame and resource ownership

* Android owns the EGL context, GLES submissions and campaign callbacks. Keep the
  Rust simulation at 120 Hz. The interpolated camera must never feed occupancy or saves.
  Repeated campaign positions already preserve momentum. Avoid a second camera fix.
* The session table mutex spans native simulation and output. #639 returns the packed
  door version while it already holds that lock. Zero is a valid empty version.
  Initialization and campaign reconciliation still query it explicitly. Preserve
  full snapshots on cell entry until revision tracking also covers traps, occupancy,
  visual changes and inventory. Never mix Java and native libraries across versions.
* The tick stages a copy to support rollback. #639 reuses backing storage and filters
  the source during collision queries. It still pays for the staging copy. A release
  x86-64 probe of 24 moving projectiles, 32 targets, no hits, 100 runs of 240 steps,
  gave median 194.57 ms before and 138.76 ms after across eight samples per build.
  This workload omits AI, rendering, actual impacts and JNI.
* Audio listener commands depend on the position and orientation independently.
  #639 avoids redundant commands and moves grid conversion outside the mixer lock.
  Test a stationary listener, turning without moving, resuming, and room transitions.
  Confirm attenuation and channel balance on headphones.
* #641 compacts immutable CPU model arrays. A cold loader can use one helper
  under `parallel-model-load`. Profiling must include peak memory while two decoders
  coexist. Keep the feature off by default. The glTF example samples positions only.
  Verify normals, materials, skin palette limits and the existing arm pose before
  considering a live model replacement.

## Spatial and lighting limits

The current static mesh follows emission order. #639 groups 8,190 vertices per
bounding box and skips ranges outside the frustum. A city view from y=12 toward +Y
places 32,760 of 85,413 static vertices beyond the 48-unit far plane in whole ranges.
A three-draw cap can include some hidden groups. This measures eligible geometry.
No GPU timings were captured. The moving car has a separate buffer and transform.
Compare with the baseline while turning at the town boundary, near stairs and doors,
in the car and when the GL context is recreated.

Ordinary terrain edits still rebuild the mesh. Spatial streaming needs a separate
cell-to-region index and revisioned local buffers. Include neighbor faces, stair
edges, props crossing boundaries and the visual tile arrays in invalidation.
Stage a replacement from an immutable snapshot, check the session and revision,
then publish collision, sight, navigation and mesh together at a tick boundary.
A draw range alone cannot invalidate a shelf.

Surface uses a baked lightmap with separate steady and flickering channels.
Dynamic occluders can leave baked illumination stale. Before adding shadow passes,
measure overdraw and GPU time on a real device. Compare a bounded local update
against a full bake after a test obstruction. Keep flashlight and door transforms
on the same frame as the camera. This pass leaves lighting quality unchanged.

## Reproducible simulation labs

From the repository root run the following commands.

```sh
cargo run --manifest-path rust/Cargo.toml -p dungeon-core --example lift_lab
cargo run --manifest-path rust/Cargo.toml -p dungeon-core --example grocery_lab
cargo run --manifest-path rust/Cargo.toml -p dungeon-fps --example counter_lab
cargo test --manifest-path rust/Cargo.toml -p dungeon-core -p dungeon-fps --examples
```

* Lift corridors overlap in XY. Integer travel and clearance are specific to this
  fixture. The real terrain still has one height profile per cell. A live shaft
  needs a support ID per actor, swept contacts, safe recovery on resume and a
  dynamic render mesh. Keep the existing inn and campaign stairs unchanged.
* Grocery shelf IDs come from the original Surface cells. Events must arrive in
  sequence. Reset rejects occupied cells. The lab models debris lifetimes only.
  Before #633 can enter the game, remove the matching static prop from the test
  mesh and integrate all spatial queries. Keep cashier, doors and quest cells protected.
* Counter inputs are discrete edges on the fixed clock. All reward percentages,
  recovery and timing windows are provisional. Verify telegraphs and consumption of
  exactly one damage event before wiring controls or changing encounter balance.

## Device gate

With #639, set `adb shell setprop log.tag.WolfFrame DEBUG` before a cold launch,
then use `adb logcat -s WolfFrame`. Restore the previous log level and restart to
disable sampling. Each window contains 240 intervals between native step entries,
native wall time through output copy, total simulation ticks, discarded milliseconds
and step array bytes. A clock reset discards a partial window. This excludes separate
campaign, audio, mesh and door calls from the byte count. These intervals do not
measure screen presentation or GPU completion.

Capture cold load, warm sprint, populated combat, pauses and 2D/3D round trips at
60, 90 and 120 Hz where supported. Record p50/p95/p99, thermal state, memory,
mesh upload sizes and GPU timings. Check a pre-existing save and both transition
directions for position, health, items, quests and surviving actors. Hold release
if long frames grow, visible geometry disappears or state diverges.
