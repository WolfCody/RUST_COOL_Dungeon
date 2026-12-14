# Wolf Engine · Native Evolution

Integration baseline: #657 (main0 5d78548 + #645 ad55116). The latter already
contains #639, #640, #641 and #646. Preserve main0 sprint and jump logic,
release links and the eight-button safe-area layout. The Android-only audio
borrow fix computes room type before borrowing the random stream. Keep APK
and JNI libraries from the same revision.

## Experimental delta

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

The lab changes add no dependencies, save fields or JNI calls. Keep the
120 Hz clock. Leave parallel-model-load opt-in until peak memory is measured.

## Reproduce from rust/

```sh
cargo test --locked --workspace --all-targets
cargo test --locked --release -p dungeon-render --lib bench_draw_bounds -- --ignored --nocapture
cargo test --locked --release -p dungeon-core --lib shuttle_tick_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-core --lib vehicle_contact_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-fps --lib rage_trial_bench -- --ignored --nocapture
cargo test --locked --release -p dungeon-render --example skin_lab skin_pose_bench -- --ignored --nocapture
```

Before promotion, load existing 2D and 3D saves, check release/LAB taps,
jump after releasing sprint, enter and leave the lift, restore a cleared
shelf, retry a missed parry and recreate the GL context. Compare the same
device, seed, quality and refresh cap. Capture P50/P95/P99, Rust step,
VBO upload bytes, draw calls and GPU time. Host timings cannot predict FPS.
