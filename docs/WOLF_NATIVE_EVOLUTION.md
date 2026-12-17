# Wolf Engine · Native Evolution

Integration started from #657 (main0 5d78548 + #645 ad55116). The latter already
contains #639, #640, #641, #644 and #646. Preserve main0 sprint and jump logic,
release links and the eight-button safe-area layout. The Android-only audio
borrow fix computes room type before borrowing the random stream. Keep APK
and JNI libraries from the same revision.

## Android rendering in #658

Enable the profiler in LAB before entering FPS mode. With the on-foot HUD
visible, let two windows complete after entering a map or resuming. A window
spans 240 native intervals, about two seconds at 120 FPS. The first can
include cold asset uploads and startup logging. The driving loop uses its
own clock and is excluded. Resume and leaving the car clear both windows.

| HUD field | Unit and scope |
| --- | --- |
| CPU P95 3D | ms on the calling thread from scene preparation through the final lens pass, including driver waits |
| HUD | P95 ms from the end of the 3D pass through ordinary HUD submission; excludes the separate performance overlay |
| DEV | P95 ms for the performance overlay's own formatting-on-change and draw submission; zero on frames with no overlay |
| FPS · 3D | Reported FPS and the internal 3D render target dimensions (not the physical display size) |
| Java heap | Used/committed managed heap (MiB), sampled once per report; excludes Rust/native and GPU memory |
| render frames | Number of valid render samples contributing to this report (up to 240) |
| Static | Mean fraction of static world vertices submitted, including gaps merged to respect the draw cap |
| draws | Mean static world submissions per frame, 0 to 3. Excludes the car, doors, actors, effects and HUD |
| Peak | Largest sum of 3D Mesh.setVertices payloads in one frame, KiB. Excludes textures and the HUD |

A high static percentage can be correct when the whole scene fits the
frustum. Turn away from town to check what the culler actually skips.
Compare steady movement, shelf debris and a lift trip separately. Save
a cold window to check peak mesh writes, then compare warm windows with
the same view. Do not add P95 values across stages. They may describe
different frames. These CPU timers do not measure GPU completion or
display latency. No GL synchronization is forced.

Samples use the existing optional step array. Rust reads the completed
batch outside the session lock and returns the original nine fields plus
render statistics. Logcat WolfFrame also includes the sample count and
mean mesh bytes when profileFrames is enabled. Disabled profiling records
no timestamps and allocates no sample buffer.

### World upload and invalidation

The map generator still selects floor and wall variants. During campaign
refresh it updates a revision if either array changes. The bridge checks
that revision alongside the Rust mesh revision. This removes two full
array comparisons per unchanged frame. Changes to tile visuals must go
through refreshCurrentTileVisuals(). A change to the atlas alone can
reuse the current vertex count. A changed revision still refreshes the
whole mesh, with no partial chunk invalidation yet.

Rust prepares atlas UVs from the immutable source, retains authored
materials and restores opaque alpha for the trailing vehicle. A single
Java array holds both VBO ranges. Only complete transfers are published.
The scratch page holds up to 8190 vertices (393120 bytes), plus two tile
tables at four bytes per cell each. Paging trades extra JNI region writes
on a changed mesh for fewer full-size temporary arrays. A 90000-vertex
mesh needs 11 region writes. Draw ranges are independent of upload pages.
Use the matching APK and native library because the upload entry point
has changed.

The renderer refills two scene-local NPC lists in one actor traversal.
Neutral sprites keep their cell order, town residents keep their source
order and separate outfits. The enemy roll array is borrowed only for a
synchronous step. No visibility, actor liveness or multipliers are cached
between frames.

## Experimental systems

* WorldMesh builds static AABBs locally per 8190 compacted vertices. This
  changes mesh rebuild work only. Check the test-only reference for car
  removal, gate movement, lift height and invalid coordinates. Record CPU
  times separately from GPU frame times.
* Shuttle uses 2–32 landings spaced 3600 mm apart, stops at each floor and
  reverses for pending calls. Only open_floor() exposes a boarding edge.
  Apply tick() displacement only to grounded riders. NPC route selection
  and multi-storey map geometry remain future work.
* TouchShop::vehicle_contact consumes one positive normal speed per contact
  entry. At 1.25 m/s a shelf dents, at 5.4 m/s it clears immediately.
  Only Cleared permits opening a cell. The command-line fixture reuses the
  existing two-bit state per shelf. Live driving requires synchronizing
  collision, navigation and mesh changes in the same committed tick.
* The counter CLI tests three perfect counters less than three seconds
  apart. During the next two seconds a normal counter earns 200% instead
  of 150%. This is a lab reward, independent of campaign damage and rage.
* skin_lab accepts normalized unsigned 8/16-bit VEC4 weights alongside
  floats. It still samples positions on the CPU. Compare against a GPU
  palette on device before enabling animated NPCs.

These changes add no dependencies or save fields. Keep the
120 Hz clock. Leave parallel-model-load opt-in until peak memory is measured.

## Reproduce from rust/

```sh
cargo test --locked --workspace --all-targets
bash ../tools/test_wolf_jni.sh
cargo test --locked --release -p dungeon-android --lib render_summary_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-render --lib world_upload_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-render --lib bench_draw_bounds -- --ignored --nocapture
cargo test --locked --release -p dungeon-core --lib shuttle_tick_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-core --lib vehicle_contact_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-fps --lib rage_trial_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-render --example skin_lab skin_pose_bench -- --ignored --nocapture
```

The Linux JNI test builds the desktop shared library, runs a JVM with
-Xcheck:jni and checks the training arena, a campaign parking fixture and
a full render report. The UV golden test compares 3456 float words with
the legacy Java implementation across 96 triangles. The upload benchmark
includes a host buffer copy and excludes JNI and GLES.

Before promotion, load existing 2D and 3D saves, check release/LAB taps,
jump after releasing sprint, enter and leave the lift, restore a cleared
shelf, retry a missed parry and recreate the GL context. Compare the same
device, seed, quality and refresh cap. Capture P50/P95/P99, Rust step,
VBO upload bytes, draw calls and GPU time. Host timings cannot predict FPS.
