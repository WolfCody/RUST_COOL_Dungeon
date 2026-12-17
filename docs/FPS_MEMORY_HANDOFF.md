# FPS memory handoff

The classic renderer is still a compatibility mode; the campaign level and
save format remain authoritative. Switching to FPS no longer requires keeping
its reproducible decoded pixels or its old tile quad buffers alive.

## Measured and bounded memory

| Source | Host verification / storage size |
| --- | --- |
| Four classic title atlases (actual shipped PNGs) | LibGDX decodes 12,582,912 bytes (12 MiB) of native pixels; binding releases all four CPU copies. The FPS handoff also deletes their four GL allocations without invalidating the Java texture objects. |
| Largest classic title atlas, `mid_mixed.png` | 2048 × 1024, 8 MiB in RGBA8888. |
| Classic tile vertices | 16 floats/cell/layer (64 bytes); a 128 × 128 test layer uses 1 MiB. These direct buffers are allocated only when the layer actually draws, reused on same-size remaps and released from both owners on teardown. |
| Campaign → Rust terrain sync | Existing per-floor map and four mask arrays reused rather than allocating 8 bytes/cell per reconciliation. Tested savings: 12,144 bytes (sewers), 5,760 bytes (King arena), 31,000 bytes (surface town), plus array headers. Enemy rows and same-count heap packets also reuse buffers. |
| Rust → GLES world mesh | 12 floats/vertex (48 bytes). Host JNI town fixture: 366,984 floats / 1,467,936 bytes previously duplicated in Java heap. At the 500,000 vertex cap, bypassing that staging array avoids 24,000,000 bytes. Terrain and the separate moving-car mesh are transferred bit-for-bit against the original array interface. |

These are allocation-level measurements, not a claim about total Android
process RSS, driver texture overhead or device FPS. Device profiling (PSS,
graphics memory, GC and frame-time percentiles) should determine the next
largest runtime costs.

## Compatibility

- A file-backed `SmartTexture` retains dimensions, filtering, wrapping and
  asset identity. Use `pixelMap()` or `getPixel()` for CPU access; do not
  retain the borrowed Pixmap across a render/upload/transition. Its public
  `bitmap` field is nullable after upload. Mutable textures (fog, generated
  overlays and explicit bitmap replacements) retain their CPU backing.
- EGL restoration and FPS cache eviction reload reproducible textures only
  when bound; already loaded but unused classic texture IDs do not occupy
  GPU storage during FPS.
- Destroyed classic tilemaps still retain logical tile data because campaign
  custom tile visuals can participate in water and inspection rules. Maps
  remapped during FPS do not allocate geometry. Java-managed direct buffers
  become collectible; their reclamation timing is controlled by the VM.
- Campaign reconciliation reuses the already owned terrain arrays and applies
  the session-only shelf clearance after synchronous JNI transfer. Heap
  records and their sprite IDs come from one sparse traversal/sort, keeping
  rose-petal priority, distance and stable cell ordering; malformed mod heap
  keys use the original scan. Public independent snapshot methods remain.
- The direct JNI mesh transfer borrows writable, native-order LibGDX buffers
  synchronously, validates capacity/alignment/non-overlap and retains no
  pointer. The legacy array path remains available for unsupported VMs and
  the public array accessor. Geometry and atlas-only changes both invalidate
  the GPU upload generation.

## Repeatable tests

- `./gradlew :core:testTextureMemory` (native desktop Pixmap decoder, fake GL)
- `bash tools/test_wolf_jni.sh` (real host JNI, including car and invalid buffers)
- `./gradlew :core:testFpsConsumables` (production bridge, real LibGDX Mesh,
  campaign interop and array fallback)
- `cargo test --manifest-path rust/Cargo.toml --locked --workspace --all-targets`
