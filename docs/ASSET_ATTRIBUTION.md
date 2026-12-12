# Asset attribution and third-party content

This register records the origin and distribution status of assets used by the Android build. A reference URL is not, by itself, permission to redistribute an asset.

## Runtime weapon and character geometry — 2026-12-10

- **Graphite AK-102 viewmodel (active runtime mesh):** imported from the repository-owner-supplied `rust/crates/dungeon-render/assets/models/ak102/source/ak102_v2_graphite.zip`. The extracted `ak102_v2.obj` contains 1,008 vertices and 1,704 triangle faces across named receiver, stock, barrel, handguard, magazine, charging-handle, sight, muzzle and detail groups; `ak102_v2.mtl` supplies graphite/polymer/steel diffuse colors. The original ZIP and preview image are retained beside the extracted OBJ/MTL. Rust parses the embedded OBJ at compile time, converts its OBJ axes into the existing +X stock-to-muzzle viewmodel frame, and maps `magazine`/`mag_rib*` to the animated magazine part and `charging_handle` to the animated bolt part. The dark wolf paws and compact bodycam-style flashlight remain separate Rust-generated accessories. The former procedural AK mesh remains only as a defensive fallback if the imported source fails validation.
- **Saiga-12 viewmodel:** imported from the user-supplied `saiga12_graphite.zip`, extracted to `rust/crates/dungeon-render/assets/models/saiga12/saiga12.obj` and `saiga12.mtl`. The OBJ contains 380 vertices and 684 triangle faces in 19 named component groups; the MTL supplies graphite, polymer and steel diffuse colors. Rust converts the source's X-width/Y-up/Z-length axes into the shared +X stock-to-muzzle viewmodel frame. The named magazine and charging handle remain separate animated parts. The source preview is kept with the supplied conversation attachment; the runtime build embeds the OBJ at compile time. The former procedural Saiga remains a defensive fallback.
- **Wolf operator paws:** original Rust-generated geometry using rounded low-poly volumes, tapered digits, dark pads, graphite forearms and charcoal claws. The right paw is offset to wrap the imported Saiga pistol grip; the left paw is positioned under the fore-end and is animated along the handguard → magazine → charging-handle → handguard path.
- **Black-wolf material palette:** the user-supplied `black_wolf.mtl` is retained at `rust/crates/dungeon-render/assets/models/black_wolf/black_wolf.mtl`. It defines fur, eye, nose, camo and boot materials but contains no geometry. A matching wolf OBJ/GLB mesh (preferably rigged with hand/arm bones) is still required before the supplied character model can replace the procedural first-person paws.
- **Retired third-party firearm candidate:** the earlier `ak47_lowpoly.obj`, `ak47_lowpoly.mtl` and `ak47_lowpoly.glb` files were removed because their exact provenance and redistribution permission could not be verified. This is distinct from the repository-owner-supplied graphite AK-102 source above, which is retained in the Rust renderer asset directory.
- **Runtime budget:** both weapon meshes and their attached paws must remain below `MAX_VIEWMODEL_TRIANGLES` (4,096 triangles) to protect the shared Android vertex-buffer contract.
- **Dungeon wall texture:** the FPS raycaster samples the existing `environment/tiles_prison.png` atlas. Its existing project provenance is unchanged.

## Firearm audio recordings

- `core/src/main/assets/fps_audio/ak47_near_take_01.wav.b64` through `ak47_near_take_04.wav.b64` are four 1.48-second stereo report segments extracted from separate events in `AK-47/C_28P.wav` in the Prepared SFX Library.
- `core/src/main/assets/fps_audio/ak47_click.ogg.b64` packages the OGG mechanical-click recording from [Deases/GunLib](https://github.com/Deases/GunLib). The upstream `README. MD` credits `CLICK_47.wav` to Jaszunio15 and marks it Creative Commons 0. The original OGG bytes are stored as Base64 text and decoded at load; they are not edited. This sample is a separate mechanical layer, not a muzzle report.
- `fantozzi_stonel1.ogg.b64` through `fantozzi_stonel3.ogg.b64` and `fantozzi_stoner1.ogg.b64` through `fantozzi_stoner3.ogg.b64` are the six stone-surface left/right recordings from Fantozzi's Footsteps. The upstream `petroulacl/fps-asset-kit` README identifies the Fantozzi/OpenGameArt pack as CC0. Runtime alternates left and right groups and randomly varies among the three takes for each side.
- `casing_drop_01.mp3.b64` through `casing_drop_03.mp3.b64` are three short recorded brass-on-concrete drops cut from *Brass bullet shell casing drop onto concrete, multiple takes* by GrayJoy, Freesound sound 210102, CC0 1.0 (source: https://freesound.org/people/GrayJoy/sounds/210102/). The source-project credits document 0.8-second cuts at 2.28 s, 5.40 s and 9.88 s.
- `casing_drop_04.mp3.b64` and `casing_drop_05.mp3.b64` are two recorded brass-on-tile drops cut from *Bouncing Shell Casings (Various Sizes)* by GryffDavid, Freesound sound 318964, CC0 1.0 (source: https://freesound.org/people/GryffDavid/sounds/318964/). The source-project credits document 0.8-second cuts at 4.62 s and 8.48 s.
- `saiga12_report.mp3.b64` is a recording of a real Saiga 12k firing a 12-gauge 00 Buckshot load by Kobrakon47, Freesound sound 569309, CC0 1.0 (source: https://freesound.org/people/Kobrakon47/sounds/569309/). The author describes it as a raw recording of firing their own Saiga 12. The source is 1.834 seconds, stereo MP3 at 48 kHz/160 kbps; this is used as the Saiga-12 report, not as a pump-action gunshot.
- The casing and Saiga MP3 segments are copied from the CC0 source project's prepared audio and Base64-packaged for Android asset loading. Rust selects among five casing takes when the delayed AK casing event arrives and uses the Saiga recording for the shotgun report.
- The source repository [petroulacl/fps-asset-kit](https://github.com/petroulacl/fps-asset-kit) mirrors [The Free Firearm Sound Library](https://opengameart.org/content/the-free-firearm-sound-library), which is listed as **CC0** and credits Ben Jaszczak, Brian Nelson, Kevin Heras, and Matthew Nanney.
- Each source take was converted from stereo 96 kHz/24-bit PCM to stereo 22.05 kHz/16-bit PCM with low-pass filtering before decimation. This is a trim/format conversion of the CC0 recording, not a new recording.
- The optional `dungeon-audio-android` crate uses Kira 0.12.6, CPAL/AAudio and `ndk-context` against Android API 26. The Java bridge loads it dynamically only on API 26+; FPS-world playback is Rust/Kira-only. On API 21–25 or if native initialization fails, FPS-world SFX are silent rather than falling back to LibGDX/OpenAL. The ordinary 2D game audio path remains separate.
- The Saiga-12 report now uses a dedicated CC0 Freesound recording of an actual Saiga 12k firing. The shotgun-hull ejection sound remains procedural; the rifle-casing sound is selected from five recorded CC0 brass-drop takes, and stone footsteps use six CC0 recordings. The Kira audio branch adds separate direct/bass/tail tracks, mechanical and casing tracks, and a master peak-control compressor. The bass/tail layers are derived from the same AK report recording, not independent recorded stems. Do not describe the fixed indoor profile as live room-geometry simulation.

## External firearm model candidate — not integrated

- Candidate reference: [Low Poly AK-47 — Sketchfab](https://sketchfab.com/3d-models/low-poly-ak-47-9ee0f5c01dfe4f09a61d60b450ec5117).
- Project-owner-supplied metadata previously identified the author as Astrien and the license as CC BY-NC, but the exact source page, license version, download terms and triangle count were not independently verified.
- This candidate is not used by the current runtime. Do not download, derive from, bundle or distribute it until its exact rights and compatibility with the repository's licensing are verified.

## Mandatory asset intake gate

Before adding any external model, texture, recording or derivative:

1. Confirm the author's identity, exact license/version, attribution text and download terms from the source page.
2. Record the retrieval date, source URL, source SHA-256, original format, importer/tool version and every conversion or modification.
3. Review compatibility with this repository's licensing and the planned distribution model. “Free to download” is not permission to redistribute.
4. Keep unverified assets out of Android application asset directories and release builds.
5. Preserve required attribution in the repository and in-game credits.
6. For firearm viewmodels, record game-unit scale, forward/up axes, mesh part names, muzzle/magazine sockets, triangle counts and the Android memory/performance budget.

The project's [Visual Style Guide](VISUAL_STYLE_GUIDE.md) remains the art-direction source of truth: original, chunky low-poly industrial geometry, readable silhouettes, restrained charcoal/tarnished-metal materials and no copied third-party compositions or models.
