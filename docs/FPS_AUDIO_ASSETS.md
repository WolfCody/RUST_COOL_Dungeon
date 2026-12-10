# FPS audio assets

The FPS weapon audio uses redistributable recordings rather than audio extracted from the supplied YouTube reference videos.

- `ak47_near_take_01.wav.b64` through `ak47_near_take_04.wav.b64`: four isolated near-distance AK-47 shot reports from `AK-47/C_28P.wav` in the CC0 Prepared SFX Library. Each 1.48-second segment preserves its natural stereo tail; source stereo 96 kHz/24-bit PCM is filtered/downsampled to stereo 22.05 kHz/16-bit PCM. Rust decodes all four at scene initialization and uses a deterministic xorshift selector so successive shots vary without doing decode work in the firing path.
- `ak47_reload.ogg`: *AK-47 Assault Rifle being unloaded and reloaded* by serøutōnin--deprivəd, Freesound sound 674742, CC0 1.0. The original recording is close-miked handling of an AK-pattern airsoft replica; it is used for the magazine-handling sequence, not represented as a live-fire recording.
  - Source: https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/674742/
  - The OGG packaging copy is from Deases/GunLib, whose repository is marked CC0-1.0: https://github.com/Deases/GunLib

The source recording is CC0. The bundled WAV-in-Base64 source files remain immutable: runtime processing does not rewrite or replace the original files. The FPS-world master SFX preference is still respected.

The four approved AK recordings are required assets. A missing, corrupt or undecodable take disables only the Rust FPS audio path and logs a diagnostic; it must not be replaced by a synthesized rifle imitation. Procedural placeholders remain for some non-AK events (including the Saiga report, casing drops and footsteps); they are not authentic field recordings and are not the final audio set.

## Rust audio runtime extension

The user explicitly requested a more realistic, Rust-only FPS audio mix on 2026-12-11. This authorizes *runtime playback processing* of the approved CC0 recordings while preserving the source files themselves:

- AK-102 firing selects among the four bundled CC0 report takes. The runtime applies a small deterministic playback-rate variation (0.97–1.03) to reduce repeated-shot sameness. The four underlying source assets are not modified on disk.
- The current Kira prototype routes each AK report to three independent paths: a direct transient, a low-pass-filtered low-frequency body layer, and a reverb send/tail. These report paths are derived from the same original recording and are a first mix-design pass, not independently recorded stems. A separately recorded CC0 AK mechanism-click transient is loaded and routed through its own Kira track at shot time.
- The Kira master track uses conservative high-ratio compression for peak control. This is not certified as a brick-wall true-peak limiter; device loopback measurement and tuning remain necessary.
- The current local player muzzle event uses a fixed close-range indoor stone-room profile. The pure Rust `shot_mix` model has tests for near/far distance, indoor/outdoor tail scaling, wall attenuation/filter cutoff and `distance / 343` propagation delay. Remote shooter coordinates, listener bearing/panning, actual wall ray queries and room-region metadata are not yet connected to the JNI event payload; therefore full 3D occlusion and distance acoustics are not complete.
- Kira is the sole FPS-world playback engine on supported Android API 26+ devices. Java may read packaged bytes, read the global SFX setting and forward events to Rust, but it does not play FPS-world samples. On Android API 21–25 or when native Kira initialization fails, FPS-world SFX are intentionally silent rather than falling back to LibGDX/OpenAL. Ordinary 2D game audio is unaffected.
- Saiga and casing sounds remain procedural placeholders; the AK-pattern reload remains a licensed recording of close-miked handling of an airsoft replica. Stone footsteps now use six recorded CC0 variants (three left, three right) with deterministic left/right alternation in Rust. Sand and other surface-specific step sets are not yet wired. The new AK mechanism-click sample is a separate CC0 mechanical recording, but it has not yet been device-listened or timing-tuned. These must not be described as field-recorded live-fire reports.
- Manual shoulder lean is available through the on-screen LEAN L / LEAN R hold controls and keyboard Q / E. Rust smooths the lean in/out and applies a camera-space roll and lateral offset; it does not modify collision or hit registration.

The aim is to build realism through correctly sourced recordings, layers, spatialization and acoustics—not by simply raising gain. Preserve transient headroom, obey the Android system volume, and do not claim a calibrated real-world firearm sound-pressure level. Final evaluation must happen on the target Android device at moderate listening volume.

## Recording integrity and authorization

The earlier project requirement to preserve Jack-approved recordings remains in force for the original asset files: do not overwrite, replace, or re-encode the four bundled AK source files or the reload source without explicit approval. The user's 2026-12-11 request specifically authorizes controlled runtime mix processing (including the ±3% playback-rate variation, filtered bass layer, reverb tail and master peak control) in Rust/Kira. This newer instruction supersedes the earlier restriction on runtime effects, but does not authorize modifying the source assets themselves.

Any additional weapon, casing, mechanical or footstep recording must have its own verified source, license and provenance entry. The bundled `ak47_click.ogg.b64` is the CC0 `ak47_click.ogg` recording from Deases/GunLib, whose README credits `CLICK_47.wav` to Jaszunio15 under CC0. The six `fantozzi_stone*.ogg.b64` files are the CC0 Fantozzi's Footsteps stone set from OpenGameArt, distributed by the CC0/public-domain `petroulacl/fps-asset-kit`. Do not rip Tarkov or other commercial-game audio. Prefer separate 4–6 take recordings per frequently repeated layer when properly licensed material is available. Current derived bass/tail stems are temporary and must not be represented as separately recorded acoustic layers.

