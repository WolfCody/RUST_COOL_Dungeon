# FPS audio assets

The FPS weapon audio uses redistributable recordings rather than audio extracted from the supplied YouTube reference videos.

- `ak47_near_take_01.wav.b64` through `ak47_near_take_04.wav.b64`: four isolated near-distance AK-47 shot reports from `AK-47/C_28P.wav` in the CC0 Prepared SFX Library. Each 1.48-second segment preserves its natural stereo tail; source stereo 96 kHz/24-bit PCM is filtered/downsampled to stereo 22.05 kHz/16-bit PCM. Rust decodes all four at scene initialization and uses a deterministic xorshift selector so successive shots vary without doing decode work in the firing path.
- `ak47_reload.ogg`: *AK-47 Assault Rifle being unloaded and reloaded* by serøutōnin--deprivəd, Freesound sound 674742, CC0 1.0. The original recording is close-miked handling of an AK-pattern airsoft replica; it is used for the magazine-handling sequence, not represented as a live-fire recording.
  - Source: https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/674742/
  - The OGG packaging copy is from Deases/GunLib, whose repository is marked CC0-1.0: https://github.com/Deases/GunLib

The source recording is CC0. The game should keep the shot, reload and mechanical event levels under the user's global SFX volume setting. Do not increase output gain beyond normalized peak merely to make the sound seem louder; preserve transient dynamics and avoid clipping.

When a recorded sample is unavailable, `rust/crates/dungeon-audio` generates the same deterministic mono 22.05 kHz PCM WAV fallbacks for the rifle report, magazine release, magazine insertion and charging-handle release. The Android gameplay JNI exposes these buffers to the LibGDX fallback path, so Java does not synthesize audio.
