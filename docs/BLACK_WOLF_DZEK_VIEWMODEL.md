# black_Wolf_Dzek — Wolf Operator first-person rig

The campaign selects the new avatar exclusively for `HeroClass.WOLF_OPERATOR`.
The Rust session owns the avatar ID and the motion profile; existing saves,
weapon IDs, JNI frame size, non-Wolf classes and the Bodycam world camera are unchanged.
The JNI class-selection call occurs once when a campaign FPS session is created.

## Geometry and atlas

- Source: owner's `black_wolf_v2_preview.glb` (bone-weighted avatar).
- `tools/pack_black_Wolf_Dzek.py` extracts and poses the left/right arm components
  using the source joints and UVs. Four detached red disks (112 triangles total)
  are removed by connected component, not by recoloring the avatar. Small detached
  fur overlays are omitted to fit the existing mobile triangle ceiling.
- Runtime `arms.bin`: 440 triangles per arm, 880 total (26,408 bytes).
  The dark original PNG is the primary atlas; the supplied green camo atlas
  is retained alongside the packed geometry as a source alternative. Both
  atlases are actual non-interlaced RGB8 PNGs, converted losslessly from the
  decoded WebP pixels (the source files had misleading .png extensions).
- The first-person asset intentionally excludes the head, body, cape and tail,
  so the player's own body cannot cover the camera.
- Existing rifle grip and fore-end contact bounds position the new paws. Pistols
  park the free support paw below the frame; reloads, drinks and scrolls bring it
  back. Jack the Ripper and Berserk replace the old paw geometry while preserving
  the authored weapon skin palette and action timing.

## Motion and camera

Rust advances a damped look spring, velocity-driven walk/sprint gait, and
per-weapon rearward/pitch impulse at the fixed simulation tick. The impulse
moves the entire held rig toward the chest and lifts its muzzle, then settles.
Skinned Jack receives a smaller additive impulse because its existing animation
already includes recoil. Render interpolation applies the same offsets to the
weapon and muzzle/flashlight sockets. Damage, fire rates, ammo, hit detection,
camera aim and postprocessing remain unchanged.

The existing GLES3 vertex stride, VBO revisions and texture/depth passes are
retained. The dedicated atlas is loaded only for the Wolf Operator; a reserved
negative-U namespace selects it in both the lit and skinned foreground shaders.
No extra draw call or per-frame JNI data is needed for sway/recoil. If the
class-specific atlas is unavailable or corrupt, both shaders render a neutral
dark paw material instead of crashing or sampling the wrong texture.

## Rebuild and verification

```sh
blender -b -t 2 --python tools/pack_black_Wolf_Dzek.py -- /path/to/black_wolf_v2_preview.glb
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo check --locked --manifest-path rust/Cargo.toml --workspace --all-targets
cargo test --locked --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --locked --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/check_fps_sprite_atlases.py
bash tools/test_wolf_jni.sh
./gradlew --no-daemon :core:testCampaignJni :android:assembleDebug
```

Rust and native Linux JNI tests cover all seven slots, old/new session isolation,
weapon and palette upload revisions, consumables, mobile buffer limits and
spring recovery. The Android CI also runs an actual native LibGDX Pixmap
decode of both atlases and checks missing/corrupt-asset recovery. On-device landscape/portrait framing, color in actual bodycam
lighting, and finger contacts during weapon-specific animated clips still require
Android playtesting.
