# Asset attribution and third-party content

This register records the origin and distribution status of assets used by the Android build. A reference URL is not, by itself, permission to redistribute an asset.

## Джек Потрошитель · 2026-12-15

The project owner provided the game model and two recordings directly for this integration. The original attachments are kept outside the repository.

- **Model** — `jack_maw.glb`, glTF 2.0 binary exported by Blender I/O v5.0.21, SHA-256 `d0bf82d8e35a07db468d741e1e845fd14cc243ab5c6d86b6fc67192b818c8f4b`. The owner requested the [Dzek](https://www.youtube.com/@dzekiwolf) signature. Use of the supplied art here is specific to this game.
- **Conversion** — Run `python3 tools/pack_jack_the_ripper.py /path/to/jack_maw.glb` with NumPy (tested with 2.3.5) to regenerate the checked-in data. The packer replaces 192 triangles of lettering with the Dzek mark on the right and top faces. It retains both paws, the original outline, the 256×256 PNG atlas and all three 30 Hz clips. The final 7,718 triangles use 12 bytes per vertex. The 95 poses contain a socket and ten joint transforms per frame. The game reads the packed files directly without Python or a GLB importer.
- **Sound** — Sound Effects Factory and jeseid77, credited in About, plus a layer from the existing CC0 recording by Kobrakon47. The new game mix also contains synthesized accents and offline room reflections. See [audio sources and edits](FPS_AUDIO_ASSETS.md#dzek-audio) and the publisher’s [license](https://soundeffectsfactory.com/license) and [terms](https://soundeffectsfactory.com/terms). The edited cues are included for playback in this game. The recordings retain their own terms and are excluded from the CC0 audio collection.

## Runtime weapon and character geometry — 2026-12-10

- **Graphite AK-102 viewmodel (active runtime mesh):** imported from the repository-owner-supplied `rust/crates/dungeon-render/assets/models/ak102/source/ak102_v2_graphite.zip`. The extracted `ak102_v2.obj` contains 1,008 vertices and 1,704 triangle faces across named receiver, stock, barrel, handguard, magazine, charging-handle, sight, muzzle and detail groups; `ak102_v2.mtl` supplies graphite/polymer/steel diffuse colors. The original ZIP and preview image are retained beside the extracted OBJ/MTL. Rust parses the embedded OBJ at compile time, converts its OBJ axes into the existing +X stock-to-muzzle viewmodel frame, and maps `magazine`/`mag_rib*` to the animated magazine part and `charging_handle` to the animated bolt part. The dark wolf paws and compact bodycam-style flashlight remain separate Rust-generated accessories. The former procedural AK mesh remains only as a defensive fallback if the imported source fails validation.
- **Saiga-12 viewmodel:** imported from the user-supplied `saiga12_graphite.zip`, extracted to `rust/crates/dungeon-render/assets/models/saiga12/saiga12.obj` and `saiga12.mtl`. The OBJ contains 380 vertices and 684 triangle faces in 19 named component groups; the MTL supplies graphite, polymer and steel diffuse colors. Rust converts the source's X-width/Y-up/Z-length axes into the shared +X stock-to-muzzle viewmodel frame. The named magazine and charging handle remain separate animated parts. The source preview is kept with the supplied conversation attachment; the runtime build embeds the OBJ at compile time. The former procedural Saiga remains a defensive fallback.
- **Black Wolf first-person arms:** extracted from the repository-owner-supplied `black_wolf_vrc_preview.glb` preview of the supplied `black_wolf_vrc.zip` avatar kit. The source README reports one skinned mesh, 7,020 triangles, one 1024×1024 texture, 62 humanoid/extra bones and up to three bone influences per vertex; it contains no animation clips. The weapon-ready pose was baked from the arm/hand bones, and only the two arms, sleeves and paws are included in the FPS viewmodel. The mobile-ready derivative at `rust/crates/dungeon-render/assets/models/black_wolf/arms_v1.b64` contains 920 non-degenerate triangles (461 right/grip, 459 left/support); its source atlas colors are baked into a 16-color palette and its positions are quantized for the bounded GPU stream. At decode time, the fur palette is mapped to darker charcoal swatches already present in the source atlas, then the arm albedo is divided by the foreground viewmodel pass's 3.2× brightness gain (olive camouflage and the AK palette are unchanged). Both arm groups are expanded 1.20× around their fixed weapon-contact anchors so the sleeves and forearms keep a fuller silhouette without moving either grip. The right hand stays on the grip; the left arm reuses the existing handguard → magazine → charging-handle → handguard reload motion. This is a first-person arm subset, not the full-body character.
- **Black-wolf material reference:** `rust/crates/dungeon-render/assets/models/black_wolf/black_wolf.mtl` remains as a material reference. The imported arm subset uses the GLB's embedded texture atlas; no runtime texture sampling or extra material draw is added. The original GLB/FBX is retained in the user-provided source files, while the repository stores only the compact arm derivative. The supplied README contains setup notes but no explicit license statement; confirm redistribution rights before publishing a release that includes the derivative.
- **Retired third-party firearm candidate:** the earlier `ak47_lowpoly.obj`, `ak47_lowpoly.mtl` and `ak47_lowpoly.glb` files were removed because their exact provenance and redistribution permission could not be verified. This is distinct from the repository-owner-supplied graphite AK-102 source above, which is retained in the Rust renderer asset directory.
- **Runtime budget:** the AK-102/Saiga-12 meshes plus the 920-triangle Black Wolf arm subset and attached flashlight must remain below their original 4,096-triangle budget within the shared `MAX_VIEWMODEL_TRIANGLES` limit (8,192 triangles) to protect the shared Android vertex-buffer contract.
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

## Wolf Haven gallery, 2026-12-14

The project owner provided the eight sources below directly for the mod.
The gallery uses a single 1024 × 512 RGB PNG. Rust image 0.25.10 resized each
source to a 256 × 256 slot with Lanczos3 and composited transparency over
RGB (35, 39, 45). The mesh restores each print's aspect ratio. The first
tile shows the guest with a plush wolf, displayed downstairs and upstairs.
No remote images are fetched. The contributor has not supplied independent
third-party author credits or licenses for these images. Check redistribution
rights before a public release. Storefront lettering and vehicle livery are
procedural geometry, with no endorsement implied.

Source file names and SHA-256 values in row-major order

```
a1bd425cf82c912a379987b65e4b4b7d3108d5d41c0242cbc77cdfc351175a66  1002805871(1).jpg
809151c97e4b54b25a286a3f9fd373b25c366a3a1713e9855893e63a94e0279a  1000000683.jpg
7ef539bd8d48e4b42eb93c44fa872899764d3c7250926ea652a0c1c9e36e0d11  1000000387.jpg
abf4698da437a82317e89161c6ad9acb0b970c0e36b10863661519e36d194d4d  1000008147.jpg
82ad3a54ebc17f6bb80a77bc7bee843f1ecd27cb3a65ba7306a9dbc41b4c7b7d  1000008222.png
3233d993475adf810569b9992a88e2e4f6f7899b0e89a9bf4676e01fb4f3af3a  1000009742.webp
11b88e883a1eb19c46096605b91f20f0eb76c6ccfb11dae92cb3f78fa336d69a  1000010889.webp
1073719400037a981deadc3ca1b2b7c3260462723604e17aecaf63c7b2f8d6f7  1000008849.webp
```

## Red Moon music and Eclipse Fang

- **Saiga Requiem** by [BaddySpring on Yandex Music](https://share.google/7pVshyd8mbwNUsBZP), supplied by the project owner with permission from the artist to use the music with a credit link. The Android asset is an Ogg Vorbis transcode of the supplied recording. The artist retains rights to the recording.
- **Under the Stone** and **Blood Meridian** are original synthesized loops for this project. Rebuild with `python3 tools/render_moon_score.py` using NumPy, SciPy and FFmpeg. Pass the authorized source MP3 as the optional first argument to also transcode Saiga Requiem.
- **Eclipse Fang** is a runtime variation of the project's JackBlade rig and atlas based on the owner's blade and wolf references. No private chat screenshots or source archives ship with the game.
