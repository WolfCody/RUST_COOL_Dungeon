# Asset attribution and third-party content

This register identifies candidate material and the conditions that must be satisfied before it is included in the repository or a distributed build. A reference URL is not, by itself, permission to redistribute an asset.

## Repository asset audit — 2026-12-10

The recursive Git tree for the pre-cleanup `main0` snapshot was inspected in full (2,186 entries; the API reported `truncated: false`).

- **Integrated 3D models: none found.** No `.glb`, `.gltf`, `.obj`, `.fbx`, `.blend`, `.dae`, `.ply`, `.stl` or equivalent 3D source/scene files were present.
- **AK-47 model: not present.** The Astrien Sketchfab listing below is an external candidate/reference only; no original mesh, converted GLB, rendered sprite sheet or baked derivative is committed.
- **Renderer: not a completed 3D renderer.** `rust/crates/dungeon-render/` contains oblique projection math and CPU-side grid DDA raycasting. It does not yet load mesh assets, create GPU geometry or call a graphics API.
- **iOS directory: absent.** No `ios/` path was found. The supported application target is Android only.

This is a source-control inventory snapshot from before the current FPS asset integration, not a claim that no assets exist outside the repository or in unsupported binary locations.

## Current integrated FPS assets — 2026-12-10

- **AK-47 viewmodel:** `core/src/main/assets/models/ak47_lowpoly.obj` and `ak47_lowpoly.mtl` are now present. Rust parses the mesh/material data and projects its triangles into a separate screen-space viewmodel pass. The original model's upstream provenance and redistribution permission still require a separate review; do not infer its license from the unrelated firearm audio license below.
- **Dungeon wall texture:** the FPS raycaster now samples the existing `environment/tiles_prison.png` atlas. The base 16×16 flat-wall cell is sampled using each Rust ray's horizontal texture coordinate and distance shading; other dungeon atlases remain available for later room/biome mapping.
- **AK-47 report:** `core/src/main/assets/fps_audio/ak47_shot_22k.wav.b64` is a trimmed mono WAV recording, Base64-encoded as a text asset for Android packaging. Original source: `AK-47/C_27P.wav` from the Prepared SFX Library in [petroulacl/fps-asset-kit](https://github.com/petroulacl/fps-asset-kit), which mirrors [The Free Firearm Sound Library](https://opengameart.org/content/the-free-firearm-sound-library). OpenGameArt lists this library as **CC0** and credits Ben Jaszczak, Brian Nelson, Kevin Heras, and Matthew Nanney. The included copy was trimmed to a 0.5-second segment and converted from stereo 96 kHz/24-bit PCM to mono 22.05 kHz/16-bit PCM. This is a format conversion/trim, not a new recording.
- **Audio fallback:** generated firing sound remains as a runtime fallback; the magazine release, insertion and charging-handle sounds are still procedural until suitable separately licensed recordings are integrated.

## External firearm reference: Low Poly AK-47

- Source: [Low Poly AK-47 — Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117)
- Author: Astrien (project-owner supplied metadata; verify on the source page).
- Polygon count: approximately 4.8k triangles (project-owner supplied metadata; verify against the downloaded original).
- License: CC BY-NC (project-owner supplied metadata; exact version and download terms must be verified).
- Intended role: external reference only; this listing is not asserted to be the source of the currently committed OBJ.
- Repository status: the AK OBJ is integrated separately, but the exact origin/license of that local mesh must be verified independently.

The Sketchfab page and exact downloadable license terms were not independently verified during this documentation pass. Therefore, the author, triangle count and license above are explicitly unverified and must not be treated as a completed rights review. The model must not be described in release notes or screenshots as an integrated in-game asset until an approved copy and runtime presentation are committed.

## Mandatory asset intake and licensing gate

1. Re-open the source page and confirm author, exact Creative Commons license/version, downloadable file terms and triangle count.
2. Record license URL, exact attribution text, retrieval date, source file SHA-256 hash and every modification.
3. Keep the original download outside the repository until review is complete. Do not add raw model, textures, baked sprites, renders or derivative atlas to a public release before approval.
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
