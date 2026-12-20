# FPS audio assets

The FPS weapon audio uses redistributable recordings rather than audio extracted from the supplied YouTube reference videos.

- `ak47_near_take_01.wav.b64` through `ak47_near_take_04.wav.b64`: four isolated near-distance AK-47 shot reports from `AK-47/C_28P.wav` in the CC0 Prepared SFX Library. Each 1.48-second segment preserves its natural stereo tail; source stereo 96 kHz/24-bit PCM is filtered/downsampled to stereo 22.05 kHz/16-bit PCM. Rust decodes all four at scene initialization and uses a deterministic xorshift selector so successive shots vary without doing decode work in the firing path.
- `ak47_reload.ogg`: *AK-47 Assault Rifle being unloaded and reloaded* by serøutōnin--deprivəd, Freesound sound 674742, CC0 1.0. The original recording is close-miked handling of an AK-pattern airsoft replica; it is used for the magazine-handling sequence, not represented as a live-fire recording.
- `saiga12_report.mp3.b64`: a 1.834-second stereo recording by Kobrakon47 of an actual Saiga 12k firing 12-gauge 00 Buckshot, Freesound sound 569309, CC0 1.0. The author identifies it as raw audio of firing their own Saiga 12; source format is MP3, 48 kHz, 160 kbps. It is used as the dedicated Saiga-12 report, not as a pump-action imitation.
- `casing_drop_01.mp3.b64` through `casing_drop_03.mp3.b64`: three 0.8-second CC0 recordings of brass casings dropping onto concrete, by GrayJoy (Freesound sound 210102). The prepared cuts begin at 2.28 s, 5.40 s and 9.88 s in the original recording.
- `casing_drop_04.mp3.b64` and `casing_drop_05.mp3.b64`: two 0.8-second CC0 recordings of brass casings bouncing on tile, by GryffDavid (Freesound sound 318964). The prepared cuts begin at 4.62 s and 8.48 s in the original recording. These are real recorded casing impacts, not synthesized chirps. Source-project cut/format notes are preserved in the attribution document.
  - Source: https://freesound.org/people/ser%C3%B8ut%C5%8Dnin--depriv%C9%99d/sounds/674742/
  - The OGG packaging copy is from Deases/GunLib, whose repository is marked CC0-1.0: https://github.com/Deases/GunLib

The source recording is CC0. The bundled WAV-in-Base64 source files remain immutable: runtime processing does not rewrite or replace the original files. The FPS-world master SFX preference is still respected.

The four approved AK recordings, the Saiga-12 report, the reload and mechanism recordings, and six CC0 stone footstep recordings are required for the active mixer. A missing, corrupt, or undecodable active take disables only the Rust FPS audio path and logs a diagnostic; it is not replaced by synthesized playback. Casing assets remain packaged for attribution and do not participate in mixer initialization or playback.

## Dzek audio

The project owner supplied two MP3 files for **Джек Потрошитель** on 2026-12-15. Credits follow the embedded artist tags and are also shown in About. See the [Sound Effects Factory license](https://soundeffectsfactory.com/license) and [terms](https://soundeffectsfactory.com/terms). The source recordings are outside the repository and have separate terms from the CC0 banks above.

| Owner-supplied source | Artist | SHA-256 |
| --- | --- | --- |
| `Shotgun Shoot and Reload-(SoundEffectsFactory.com)_.mp3` | SoundEffectsFactory | `7e0bc4be335f40b777a0fed814ad01d63b12b739f9c5a028742a3bee0f27548c` |
| `Shotgun Pumps-(SoundEffectsFactory.com)_.mp3` | SoundEffectsFactory / jeseid77 | `b8552e7d5c8c49cb1c1bf2207a865d87409f233864065344fc0ae5a8d97496e2` |

The owner requested a new mix for this slot on 2026-12-15. It also uses a layer from the [Kobrakon47 CC0 recording](https://freesound.org/people/Kobrakon47/sounds/569309/) already in the project. The decoded MP3 SHA-256 is `80d8ee2ee949df95a55a503146f0bb767c23ff6dc82ba40d3cd2388632b4b63b`. The source assets and playback settings for all other slots stay unchanged.

Run `python3 tools/pack_dzek_audio.py /path/to/attachments` with both MP3s in that directory. The packer checks all three input hashes. It was tested with NumPy 2.3.5, SciPy 1.17.0 and FFmpeg 7.1.6. The output `rust/crates/dungeon-audio-android/assets/jack_the_ripper.ogg` contains ten stereo clips at 48 kHz in Vorbis quality 7, then 50 ms of padding. The packer is only for rebuilding the asset.

| Time in bank (s) | Clips | Source and processing |
| --- | --- | --- |
| 0–3.12 | 3 reports × 1.04 s | Attack cut from 0.019–0.390 s of Shoot and Reload, layered with the CC0 recording, filtered noise and a short synthesized low transient. Each take has its own envelope, resampling ratio and texture. |
| 3.12–5.28 | 3 pump cues × 0.72 s | Three pairs from Pumps near 0.41/0.72, 3.31/3.61 and 4.30/4.61 s. Slower layers and contact accents near 2.29/2.52 s add weight. Both stops align with the animation at about 225 and 495 ms. |
| 5.28–5.56 | 1 insert × 0.28 s | Filtered 2.180–2.415 s cut from Pumps with a short fade. |
| 5.56–8.68 | 3 room returns × 1.04 s | Stereo early reflections and a diffuse tail generated offline for a corridor, a small room and a hall. The runtime selects one return using the existing acoustic grid. Outdoors the direct report plays alone. |

Kira decodes the bank once. Each cue shares the same PCM buffer. The game selects different consecutive takes for fire and pump independently. The transition to the Pump clip and each completed ammo transfer trigger their own sounds. An interrupted reload cannot produce an extra insert. Only the new mix has these room returns. The AK and Saiga playback notes below refer to those slots.

## Rust audio runtime extension

The user explicitly requested a more realistic, Rust-only FPS audio mix on 2026-12-11. This authorizes *runtime playback processing* of the approved CC0 recordings while preserving the source files themselves:

- AK-102 firing selects among the four bundled CC0 report takes. The runtime applies a small deterministic playback-rate variation (0.97–1.03) to reduce repeated-shot sameness. The four underlying source assets are not modified on disk.
- The current Kira mix routes each AK report to two paths only: the direct transient and a low-pass-filtered low-frequency body layer, both derived from the same approved recording. No reverb return, muzzle mechanical-click overlay, casing impact or shotgun-hull sound is played; these metallic/transient layers are deliberately excluded to prevent bell-like tails on phone speakers. The separately recorded CC0 AK mechanism-click remains reserved for explicit reload keyframes.
- The Kira master track uses gentle 4:1 compression (-4 dB threshold, 2 ms attack, 85 ms release) to control overlapping shots while preserving the report transient. It is not a brick-wall true-peak limiter; device loopback measurement and tuning remain necessary.
- The local player muzzle and footsteps are positioned relative to the current Rust player pose. Kira handles spatial panning and distance attenuation; the Rust audio grid supplies geometry-dependent attenuation and low-pass filtering for blocked paths. Remote shooter events are not yet connected to the JNI audio payload. The pure Rust acoustic model is tested independently, but active reports do not add synthetic reverb or a propagation delay.
- Kira is the sole FPS-world playback engine on supported Android API 26+ devices. Java may read packaged bytes, read the global SFX setting and forward events to Rust, but it does not play FPS-world samples. On Android API 21–25 or when native Kira initialization fails, FPS-world SFX are intentionally silent rather than falling back to LibGDX/OpenAL. Ordinary 2D game audio is unaffected.
- Five short CC0 brass-drop recordings (three concrete takes by GrayJoy and two tile takes by GryffDavid) remain packaged and attributed, but all rifle-casing and shotgun-hull playback is suppressed. The reverb return on gun reports is also disabled, so firing uses only the direct report and its low-pass body layer. This removes the metallic transient/tail layers associated with the reported bell-like sound. The Saiga-12 report uses a CC0 recording of an actual Saiga 12k firing. The AK-pattern reload remains a licensed recording of close-miked handling of an airsoft replica. Stone footsteps use six recorded CC0 variants (three left, three right) with deterministic left/right alternation in Rust. Sand and other surface-specific step sets are not yet wired. The AK mechanism-click sample is a separate CC0 mechanical recording, reserved for explicit reload keyframes. The Saiga source is a field recording, but it is a single compressed MP3 take, not a professionally recorded multi-take set.
- Manual shoulder lean is available through the on-screen LEAN L / LEAN R hold controls and keyboard Q / E. Rust smooths the lean in/out and applies a camera-space roll and lateral offset; it does not modify collision or hit registration.

The aim is to build realism through correctly sourced recordings, layers, spatialization and acoustics—not by simply raising gain. Preserve transient headroom, obey the Android system volume, and do not claim a calibrated real-world firearm sound-pressure level. Final evaluation must happen on the target Android device at moderate listening volume.

## Recording integrity and authorization

The earlier project requirement to preserve Jack-approved recordings remains in force for the original asset files: do not overwrite, replace, or re-encode the four bundled AK source files or the reload source without explicit approval. The user's 2026-12-11 request specifically authorizes controlled runtime mix processing (including the ±3% playback-rate variation, filtered bass layer and master peak control) in Rust/Kira. This newer instruction supersedes the earlier restriction on runtime effects, but does not authorize modifying the source assets themselves.

Any additional weapon, casing, mechanical or footstep recording must have its own verified source, license and provenance entry. The bundled `ak47_click.ogg.b64` remains the CC0 `ak47_click.ogg` recording from Deases/GunLib, whose README credits `CLICK_47.wav` to Jaszunio15 under CC0. The six `fantozzi_stone*.ogg.b64` files are the CC0 Fantozzi's Footsteps stone set from OpenGameArt, distributed by the CC0/public-domain `petroulacl/fps-asset-kit`. Do not rip Tarkov or other commercial-game audio. Prefer separate 4–6 take recordings per frequently repeated layer when properly licensed material is available. Current derived bass/tail stems are temporary and must not be represented as separately recorded acoustic layers.

## Local report playback repair (2026-12-13)

The player's own AK/Saiga recordings now use persistent non-spatial stereo report and low-frequency body buses, with 48 overlapping voices per bus. The direct report no longer uses world-distance loss, wall filtering or synthetic reverb; geometry influences only the subtle low-frequency body gain using the listener's room. Recorded stereo tails remain. Pitch variation is disabled for this path. AK takes start at 65 ms to remove measured pre-report lead-in (first sample over 5% full scale: 75.7–82.4 ms); the Saiga MP3 starts at zero. The source files are unchanged. Reload and footstep paths retain their spatial playback; casing sounds remain suppressed. These are playback changes, not newly recorded material. Device listening and peak validation are still required. This section supersedes earlier descriptions of local report spatial processing and playback-rate variation.

## Owner-approved bodycam recording bank (2026-12-13)

Install the prepared, unmodified `ak102_bodycam_bank.zip` in `core/src/main/assets/fps_audio/`. Archive SHA-256: `a0384c3cef6d0feb1332a99d88969a27ec4518aaf071505d13d3957e76acb8e3`. Do not extract the ZIP. The original approved report files remain packaged and are used only when the optional archive is absent. A present invalid archive fails with an explicit error, never silently substitutes another sample. FpsReportBank verifies every recording's SHA-256 before JNI handoff. The four shots use the existing Rust variant selection, stereo report bus, and 65 ms playback offset.

Sources (CC0 1.0):

- mahecic, Kalashnikov 1 (indoor), https://freesound.org/s/812210/; Kalashnikov 2 (indoor), https://freesound.org/s/812211/. Recorded on a phone at a staircase, with author post-processing. Both full original 2.375-second recordings are used.
- Felix Blume, Rifle Gun Shot AK47, https://freesound.org/s/136399/. Close outdoor range recording, source segments 4.615–5.980 s and 24.105–25.480 s; short boundary fades prevent edit clicks.
- All four derived WAVs retain 48 kHz stereo, are scaled linearly to -2 dBFS before conversion to PCM16, and have 65 ms of silent preroll for the current Rust playback offset. The original float indoor recordings exceed unity peak; scaling before integer conversion prevents hard clipping. No artificial reverb, pitch shifting, EQ, or added metallic sound is included. Detailed hashes and gain values are in the archive's manifest.json.
- The supplied Moosegravy pack (https://freesound.org/people/moosegravy/packs/24480/) contains CC0 recordings of other rifles and medium/distant shotguns. It is not used as a substitute for the existing authentic close Saiga-12 sample.

The verified archive is packaged in the repository; the four source uploads are not bundled in the APK. Original legacy game audio remains intact. `bash tools/test_fps_report_bank.sh` validates the loader and, if the archive is present, all four exact WAV payloads. Physical Android listening remains necessary.

## Rifle report coherence (2026-12-14)

The existing approved bank mixes two stairwell recordings with two outdoor range recordings. Rust now selects only within the appropriate pair according to the existing acoustic-grid room estimate (not a verified roof/ceiling classification). The four legacy fallback takes are from one recording, so either pair remains source-consistent. The rifle path submits one original stereo report per event, without the independently scheduled filtered bass duplicate. The existing onset offset, master volume/compressor, source bytes, recorded tails, reload sounds and Saiga mix are unchanged. No pitch randomization, synthesis or new recordings. The generic rifle event is still shared by PM, Desert Eagle and Mk14 pending dedicated licensed assets; do not claim these are authentic Mk14 recordings. Verify on Android in a stationary indoor/outdoor burst and at a room transition, and compare the AK and Saiga with the previous build.

## Bundled Mk14 and weapon-switch audio (2026-12-14)

Three owner-supplied CC0 WAV assets are now stored under core/src/main/assets/fps_audio/ and loaded directly from APK assets once at FPS scene startup. No ZIP or player import is required. Rust/Kira atomically decodes two Mk14 report variants and the switch cue; the report variants alternate without pitch modulation, extra bass or the AK onset offset. Missing, invalid or undecodable assets leave the existing mixer active with generic report fallback. The weapon switch has its own event; switching does not discard already-emitted frame events. The existing AK, Saiga, pistol, footstep and reload paths remain intact.

Sources (CC0 1.0):
- mk14_report.wav: seroutonin//deprived, https://freesound.org/s/883066/ (Git blob 411c459682e542f0792a5dba8d8119383a95db18).
- mk14_report_soft_ping.wav: seroutonin//deprived, https://freesound.org/s/883067/ (Git blob e9c755344b91053dbcbcb35d3f8309032d9799da), owner-approved reduced-ring edit. Both are designed M1 Garand effects, not authentic Mk14 field recordings.
- weapon_switch.wav: qubodup, https://freesound.org/s/688765/ (Git blob 079690fdfc750daaeb4dea2777613d5299b5a851), cinematic unholster effect; source uses CC0 sounds 415304 and 111676.
- mk14_mechanical.wav remains an owner-uploaded source in the repository root, not active in the APK. Candidate provenance: ricexzeeb, https://freesound.org/s/262598/ (CC0, replica M14 SOCOM, 5.977 seconds); exact file identity and animation edit pending. Do not play the entire long file as a short reload keyframe.

No paid PSE files are included. Device listening, native Android build and dedicated Mk14 reload edit remain required.

## Companion reload sample

The supplied Freesound original `262598__ricexzeeb__gun-cocking-sound.wav` is CC0 (https://freesound.org/people/ricexzeeb/sounds/262598/), author ricexzeeb, recorded from a replica M14 SOCOM, not live fire. Inspected locally: 48 kHz, stereo PCM24, 286938 frames, SHA-256 `844a79e88847f978ff7df16ccb9b4fbc74f9103d2b759b69e7a219210d9b9b1d`. Install the unmodified original as `core/src/main/assets/fps_audio/mk14_mechanical.wav`. The loader pins its exact hash and Rust uses one bounded 0.22–0.95 second region for the existing reload-completion cue only; other weapons retain their previous cues. No synthetic processing. The owner-uploaded original was copied byte-for-byte from the repository root into the asset directory; the full file SHA-256 matches the pinned value above. Its timing and gain still need device audition. The redundant root copy was removed after byte comparison. Other reload phases remain the legacy sound.


## Owner-supplied pistol audio bank (2026-12-15)

The only retained copy of the original upload is at `core/src/main/assets/fps_audio/pistol_audio_bank.zip` (Git blob 5ce3a1686a76fe07dbd0775528d53f586d97678f, archive SHA-256 47d9c785875cc59c010cd12406b659f86187556ddd285d479fc98dab1900546b). The six WAVs and manifest remain unmodified. The loader validates all six pinned checksums before optional atomic installation in Rust/Kira. Failure retains the previous cues without affecting the AK, Saiga or Mk14 bank.

Sources listed as CC0 in the supplied manifest:
- coolabc: PM report https://freesound.org/s/569174/ and reload https://freesound.org/s/578596/. The report's live-fire provenance is not established; both originals have full-scale samples. Runtime gain reduces playback peaks, not original clipping.
- areniporgen: primary Desert Eagle report https://freesound.org/s/712310/.
- vabadus: alternate report https://freesound.org/s/151071/, last-round report https://freesound.org/s/151069/, slide cue https://freesound.org/s/151070/.

A separate five-bit integer-valued snapshot field preserves pistol event identity across same-frame weapon switches without losing precision in the original float mask. Java forwards these bits in the upper integer bits of the existing audio JNI call. Debris count/payload indices move by one in both Rust and Java; both native and Java code must be rebuilt together. PM reload uses three bounded recording regions at existing reload events; Desert Eagle uses the recorded slide cue at completion, and retains generic magazine cues because no separate matching recordings were supplied. Normal Desert Eagle reports alternate, with provisional gains accounting for differing recorded peaks. PM report starts at 0.10 s; no synthetic processing or source rewrite. Validate cuts, loudness, tails and switch/reload behavior on Android before merge; no physical-device audition performed.

Pistol-specific presentation follow-up: cached mesh contacts drive a smooth magazine drop/return and support-paw reach, with separate visual slide travel for PM and Desert Eagle. Magazine seating reaches rest at the existing insertion event (0.52 reload progress). This is a visual-only pass, preserving weapon gameplay and all other viewmodels. Actual Android arm alignment, slide sound timing and camera appearance still require device review.

Owner follow-up: normal Desert Eagle shots use only the sharper areniporgen report (0.65 playback gain). The quieter vabadus alternate is now a short local impact feedback cue (0.04–0.40 s slice) emitted only for a confirmed Desert Eagle tracer impact, not on misses without impact. Last-round and slide recordings remain distinct. Source WAVs are unchanged; device audition is still required.

## AK-102 game-audio EQ experiment (2026-12-15)

A dedicated AK-only event identity (bit 23 of the legacy exact integer float event mask) selects a preprocessed stereo variant of the existing approved AK bank. The Rust DSP uses two broad, conservative parametric EQ bands to reduce boxy coloration and modestly restore presence; this is a provisional artistic preset, not a measured correction or authentic AK-102 capture. Both channels share a peak attenuation ceiling of 0.84 before the existing mixer, without hard clipping, auto-normalizing quiet samples, synthetic layers, reverb or pitch modulation. This is not a true-peak or summed-output limiter. Original bytes, onset offset, natural recorded tail, room selection, generic fallback voices, Saiga, Mk14 and reload paths are retained. DSP is executed only during bank initialization; prepared frames are cached. No new Rust dependency or native audio backend. Host tests cover stereo isolation, sample peaks and EQ response. Android CI and level-matched on-device audition are required before claiming subjective improvement.

## Desert Eagle consistent report variants (owner correction)

Both muzzle variants now use the louder approved areniporgen recording, with identical 0.65 playback gain and alternating original / 0.985 playback rate in Rust/Kira. Last-round muzzle playback follows the same pair, eliminating the previous different recording on the final shot. The original last-round file remains packaged and validated for future use. The existing quieter vabadus impact cue and slide/reload playback are unchanged. No additional samples, layers, re-encoding or dependencies. Device audition is needed to assess perceived similarity and loudness.

## WF516 Dzek · Wolf Operator

Slot zero now uses an original designed sound inspired by the short, sharp report of a 5.56 carbine. It is a game mix. There is no verified HK416 field recording in this bank. The older AK-only EQ experiment above no longer runs for the operator. The old packaged recordings remain intact for other fallback paths.

Rebuild with `python3 tools/pack_wf516.py` (NumPy, SciPy, FFmpeg with libvorbis). All sampled layers come from the CC0 material documented above.

- Prepared SFX Library `AK-47/C_28P.wav` via the four archived near takes provides the high transient and the filtered low band. The body and outdoor decay come from the two [Felix Blume range cuts](https://freesound.org/s/136399/). The packer stops before the secondary range impulse.
- [ricexzeeb](https://freesound.org/s/262598/) and [serøutōnin--deprivəd](https://freesound.org/s/674742/) supply replica handling. Short resampled segments form the action, magazine release, seating and bolt cues. A decaying low transient, asymmetric reflections and diffuse room return are created offline.
- The 48 kHz stereo Vorbis file contains four one-second dry takes, their four indoor versions, three half-second reload cues and 50 ms of padding. Kira decodes it once. A non-repeating selector uses the existing acoustic classification. The three handling events follow the runtime reload edges. Legacy campaign playback uses the separately exported mono `atk_wf516.wav`.
- Bit 23 of the first word marks the WF516 report. Bit 23 of the second word marks WF516 reload edges. Both words fit the exact 24-bit integer range of a float and use the existing JNI event call.

On Android, tap ADS in the Wolf HUD or hold C or the right mouse button. Check the sight at rest, while leaning and after a burst. Check the return from sprint, the empty reload, and a quick swap to the blade. Compare the indoor and outdoor tails at moderate volume on a device.
