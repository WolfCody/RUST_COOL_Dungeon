# Asset attribution and third-party content

This register identifies candidate material and the conditions that must be satisfied before it is included in the repository or a distributed build. A reference URL is not, by itself, permission to redistribute an asset.

## Repository asset audit — 2026-12-10

The recursive Git tree for the pre-cleanup `main0` snapshot was inspected in full (2,186 entries; the API reported `truncated: false`).

- **Pre-integration audit:** at the time of the initial audit no 3D model files were found. That inventory was superseded by the AK asset integration recorded below.
- **Current integrated model:** `ak47_lowpoly.obj`, `ak47_lowpoly.mtl` and `ak47_lowpoly.glb` are committed. The GLB is the runtime format and contains `Receiver`, `Bolt` and `Magazine` nodes.
- **Renderer:** `dungeon-render::viewmodel` now parses the embedded GLB in Rust and produces perspective-projected triangles. Android draws them in a dedicated foreground pass; this is not yet a hardware-accelerated mesh renderer or general GPU scene pipeline.
- **iOS directory: absent.** No `ios/` path was found. The supported application target is Android only.

This is a source-control inventory snapshot from before the current FPS asset integration, not a claim that no assets exist outside the repository or in unsupported binary locations.

## Current integrated FPS assets — 2026-12-10

- **AK-47 viewmodel:** the source OBJ/MTL and runtime `core/src/main/assets/models/ak47_lowpoly.glb` are present. The GLB has three independently animated nodes and a receiver `muzzle_socket` extra. Rust loads and projects its triangles; the Android overlay renders the mesh plus a short socket-anchored flash. The local model's upstream provenance and redistribution permission still require separate review; do not infer its license from the unrelated firearm audio license below.
- **Procedural black-wolf paws:** generated in `rust/crates/dungeon-render/src/viewmodel.rs` from original rounded ellipsoids and six-sided tapered segments, with in-code charcoal fur, graphite claws and no outline stroke. No external paw mesh or texture is bundled.
- **AK viewmodel detail geometry:** the dust cover, rail ribs, gas tube, sights, handguard ribs, receiver pins, selector and muzzle brake are generated from original low-poly primitives in the same Rust module; these details are not external assets.
- **Dungeon wall texture:** the FPS raycaster now samples the existing `environment/tiles_prison.png` atlas. The base 16×16 flat-wall cell is sampled using each Rust ray's horizontal texture coordinate and distance shading; other dungeon atlases remain available for later room/biome mapping.
- **AK-47 reports:** `core/src/main/assets/fps_audio/ak47_near_take_01.wav.b64` through `ak47_near_take_04.wav.b64` are four 1.48-second stereo report segments extracted from separate events in `AK-47/C_28P.wav` in the Prepared SFX Library. The source repository [petroulacl/fps-asset-kit](https://github.com/petroulacl/fps-asset-kit) mirrors [The Free Firearm Sound Library](https://opengameart.org/content/the-free-firearm-sound-library), which is listed as **CC0** and credits Ben Jaszczak, Brian Nelson, Kevin Heras, and Matthew Nanney. Each source take was converted from stereo 96 kHz/24-bit PCM to stereo 22.05 kHz/16-bit PCM with low-pass filtering before decimation. This is a trim/format conversion of the CC0 recording, not a new recording.
- **Rust audio engine:** the optional `dungeon-audio-android` crate builds `libdungeon_audio_android.so` with Kira 0.12.6, CPAL/AAudio and `ndk-context` against Android API 26. The Java bridge loads this library dynamically only on API 26+; the main gameplay JNI library remains compatible with the API 21 minSdk. Rust decodes four independent recorded AK report takes and the magazine-handling recording before gameplay, selects the report variation using a deterministic xorshift sequence, and applies a restrained main-track room reverb. Magazine insertion and bolt-release samples remain procedurally generated. LibGDX playback remains the fallback below API 26 or when native audio initialization fails.

## External firearm reference: Low Poly AK-47

- Source: [Low Poly AK-47 — Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117)
- Author: Astrien (project-owner supplied metadata; verify on the source page).
- Polygon count: approximately 4.8k triangles (project-owner supplied metadata; verify against the downloaded original).
- License: CC BY-NC (project-owner supplied metadata; exact version and download terms must be verified).
- Intended role: external reference only; this listing is not asserted to be the source of the currently committed OBJ.
- Repository status: the AK OBJ is integrated separately, but the exact origin/license of that local mesh must be verified independently.

The Sketchfab page and exact downloadable license terms were not independently verified during this documentation pass. Therefore, the author, triangle count and license above are explicitly unverified and must not be treated as a completed rights review. Runtime integration is now committed in the working branch, but that does not constitute rights approval. Do not distribute the model in a public APK or commercial build, or describe its provenance as cleared, until the local source mesh receives a separate documented rights review.

## Mandatory asset intake and licensing gate

1. Re-open the source page and confirm author, exact Creative Commons license/version, downloadable file terms and triangle count.
2. Record license URL, exact attribution text, retrieval date, source file SHA-256 hash and every modification.
3. Keep any new external download outside the repository until review is complete. The currently integrated local mesh remains under review; do not include it in distributed public APKs or commercial releases before its source and license are verified.
4. The reported NonCommercial restriction excludes uses primarily intended for or directed toward commercial advantage or monetary compensation. Do not use this candidate in paid builds, commercial distribution, sponsorship deliverables or other commercial contexts unless the rights holder grants separate permission.
5. A rendered sprite sheet, material bake or texture atlas remains derived from the source asset; rendering it does not automatically remove attribution or license obligations.
6. This repository still contains inherited GPL-3.0-or-later material. Review whether the exact asset license and planned distribution can coexist with the repository's licensing and packaging model. Do not assume that "free to download" or "non-commercial fan project" settles the question. If terms conflict or remain unclear, do not bundle the asset; obtain separate written permission or use an original/verified compatible asset.
7. Preserve the author's attribution wherever the model or any derivative is presented, including a separate asset pack or in-game credits, as required by the confirmed license.

## Integration plan

After the gate is approved, follow [PSEUDO_3D_DESIGN.md](PSEUDO_3D_DESIGN.md):

- validate source mesh, scale, axes, pivots and sockets in Blender;
- optimize materials and texture atlases for Android GPU/memory limits;
- integrate the approved mesh as a dedicated first-person weapon viewmodel in the Android renderer;
- use a 16–32-angle sprite atlas only as a temporary fallback if live mesh rendering is not ready; the atlas remains a derivative of the licensed model;
- add firing/reload/recoil presentation as animation events, with Rust gameplay remaining authoritative.

Do not claim any integration stage is complete until corresponding source, generated files, tests and provenance manifest exist in Git.

## Import manifest

When cleared, record:

- stable asset ID and source URL;
- author and exact license/version plus attribution text;
- source format and SHA-256 hash;
- Blender/importer version and conversion settings;
- original and optimized triangle counts;
- texture dimensions, formats and color space;
- object names, pivots, game-unit scale, forward/up axes and animation tracks;
- muzzle and magazine socket transforms;
- generated atlas or GLB hashes and all derivative modifications.

Preserve the untouched source master separately from optimized runtime assets.
