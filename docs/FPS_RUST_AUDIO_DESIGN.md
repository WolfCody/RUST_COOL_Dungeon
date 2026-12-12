# FPS Rust Audio — Spatial and Firearm Sound Design

**Status:** implementation target; do not describe the full spatial system as completed until it has been tested on an Android device.

## Design target

The first-person 3D world must have one authoritative sound path: the Rust-owned Kira mixer backed by Android's native audio output. Java/LibGDX may load and transfer bundled asset bytes, collect the existing SFX volume preference, and call JNI; it must not play FPS-world sounds itself. The ordinary 2D game audio path is outside this restriction.

If the native Rust mixer cannot start on a device, FPS-world SFX should be clearly reported as unavailable/silent rather than silently switching to LibGDX/OpenAL. This keeps the 3D audio path deterministic and avoids two competing mixers. The Android compatibility policy for unsupported API levels must be explicit.

## Current source audit (2026-12-10)

- `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/fps/FpsAudio.java` loads the approved AK reports, the recorded Saiga-12 report, supporting casing payloads, mechanical and footstep assets, then calls Rust JNI to initialize Kira. Casing/hull payloads are retained for the existing JNI contract but are not played by the active mixer. It does not create or play LibGDX `Sound` objects for FPS events; native-audio failure leaves FPS-world SFX silent.
- `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/utils/RustFpsBridge.java` sends one-shot event flags and master volume only when events occur. A separate allocation-free, three-float JNI call refreshes the Kira listener pose each FPS frame, so active one-shot sounds remain spatially positioned as the player moves or turns.
- `rust/crates/dungeon-audio-android/src/audio_engine.rs` owns Kira/CPAL/AAudio, the spatial listener, decoded assets and event playback. Kira spatial tracks attenuate and pan local muzzle reports, reload sounds and alternating footfalls from their event-time world positions. Each shot gets a fixed-position spatial parent with a direct report and low-pass bass-body path. Gun-report reverb and all casing/hull playback are disabled to prevent the metallic ringing previously heard on phone speakers. The AK report selector varies the source take and playback rate.
- `rust/crates/dungeon-audio/src/lib.rs` now retains the legacy Saiga/casing/footstep JNI helper names only as compatibility shims that return digital silence. Active FPS playback uses the recorded Saiga-12 report and bundled recorded footstep takes. Sample-derived DSP and grid acoustics live in `dsp.rs` and `acoustics.rs`; see `docs/RUST_AUDIO_ENGINE_IMPLEMENTATION.md` for exact scope and calibration limits.
- `docs/ASSET_ATTRIBUTION.md` records the four CC0 firearm report takes and their conversion provenance. Keep that license/provenance record current when adding or replacing audio.

## Shot construction: layered, not just louder

A convincing firearm report is a short sequence of related sound components:

1. **Mechanics:** bolt/receiver/trigger transient, tightly synchronized with the weapon animation.
2. **Muzzle report:** the sharp broadband crack and body from the approved recording.
3. **Low-frequency pressure/body:** a restrained low-mid/low-frequency component that adds weight without turning the report into an artificial sub-bass boom.
4. **Environment tail:** reflections and decay determined by the current room/outdoor space. It is a separate overlapping sound/track so a following shot does not cut off the previous tail.

Prefer separate, properly licensed recorded takes for each layer. Keep 4–6 independent recordings per frequently repeated layer when available. Existing AK report recordings must remain attributed to their CC0 source. Do not rip Tarkov/Escape from Tarkov or any other commercial game's audio. Where separate licensed recordings are unavailable, use carefully filtered/derived stems from the approved source only as a transparent interim—not a claim that they are independently recorded sounds.

Apply small deterministic/randomized variation per firing event: playback-rate multiplier approximately **0.97–1.03** (±3%), with no pitch shift so large that the weapon sounds like a different caliber. Preserve simultaneous tails during automatic fire.

## Spatial mix model

Keep a pure, host-testable mix calculation in Rust. It should return independent gains for mechanical transient, direct blast and environmental tail, plus low-pass cutoff and propagation delay.

Claude's starting-point model:

```rust
pub struct ShotMix {
    pub mech: f32,
    pub blast: f32,
    pub tail: f32,
    pub lowpass_hz: f32,
    pub delay_s: f32,
}

pub fn shot_mix(dist: f32, indoor: bool, blocked: bool) -> ShotMix {
    let d = dist.max(1.0);
    let far = (d / 150.0).min(1.0);
    let wall = if blocked { 0.5 } else { 1.0 };
    let cutoff = 18_000.0 * (1.0 - far) + 1_200.0 * far;

    ShotMix {
        mech: (1.0 - d / 10.0).max(0.0) * wall,
        blast: (1.0 / (1.0 + d / 25.0)) * wall,
        tail: if indoor { 0.8 } else { 0.4 + 0.4 * far } * wall,
        lowpass_hz: if blocked { cutoff.min(900.0) } else { cutoff },
        delay_s: d / 343.0,
    }
}
```

These values are only tuning seeds, not calibrated acoustics. Validate and improve them with controlled playback tests. Important corrections when integrating:

- The pure `ShotMix` helper accepts the caller's world-distance unit. The current game grid has not been calibrated to metres, so its returned `delay_s = dist / 343` remains a physical model/test value and is not yet scheduled. Kira's local attenuation uses world coordinates and tuned game-unit ranges. Do not apply artificial propagation delay to the player's own muzzle.
- A blocked shot should be filtered and attenuated, not merely multiplied by one constant. The wall query must use the same Rust world/grid data that the FPS runtime uses for collision and line-of-sight.
- Kira pans local muzzle, reload and footstep emitters from fixed source positions relative to the continuously refreshed listener. Shot/source positions remain fixed while the listener follows the camera every FPS frame. Remote enemy panning still needs a real enemy source position.
- A near-field weapon event should retain a sharp transient and strong direct component. Local Kira attenuation/panning is active; remote-source filtering and attenuation from actual wall rays remain unconnected.
- Indoor/outdoor state should come from explicit level/region metadata. Do not infer it from a generic tile color or assume every floor uses the same room response.
- Reverb must be tied to a source/room send or appropriate track, not compounded blindly on the master bus. Keep old tails alive when subsequent shots arrive.

## Room response

- **Small enclosed stone room:** short, dense early reflections; relatively low stereo width; a controlled decay that does not blur the shot transient.
- **Large hall:** stronger/longer reflections and a more audible decay, but not an endless wash.
- **Outdoor/courtyard:** little early room reflection; longer, quieter environmental decay and more open stereo placement.
- **Behind a wall:** lower direct gain, a low-pass filter, and a less defined crack; if the sound is remote, retain a distant low-frequency boom and its delayed arrival.

Kira 0.12.6 supports static sound playback-rate/panning/volume settings and track effects including low-pass filtering, reverb and compression. Build these effects on separate Rust-owned mixer paths; do not route FPS-world playback back through LibGDX.

## Loudness, bass and safety

The desired impression is weight and pressure, not unrestricted digital clipping or forcing a phone speaker/headphone to reproduce real firearm sound-pressure levels. Keep the sample's transient, add controlled low-frequency body, preserve headroom, use a master limiter/compressor with a known ceiling, and leave the system/media volume under Android's control. Do not normalize every layer independently to full scale. Test with headphones and the device speaker at moderate volume.

## Implementation sequence

1. Keep the verified framebuffer orientation fix untouched.
2. Store this design and keep asset credits complete.
3. Make the FPS audio path Rust-only; remove LibGDX sound playback as an FPS fallback. If native initialization fails, log the cause and keep the game playable without FPS SFX.
4. [x] Keep one-shot audio flags event-driven, and refresh the listener's three-float position/yaw with a separate lightweight JNI call each FPS frame. Remote enemy sources, room metadata and wall-query results are a later payload extension.
5. [x] Add a pure Rust spatial pose/mix calculation and tests for coordinate conversion, listener facing, left/right footfall placement, finite inputs, near/far, indoor/outdoor and blocked/unblocked cases.
6. [x] Add Kira's spatial listener and source tracks; keep the direct report and filtered bass body on separate paths, vary approved takes by ±3%, and retain per-shot emitter positions while samples finish. Gun-report reverb and casing/hull transients remain disabled pending device verification.
7. Add actual remote-source audio only when the relevant Rust gameplay event exposes a stable source position and wall-query result. Do not fake propagation delay for the player's own muzzle.
8. Run Rust formatting, workspace tests, Clippy with warnings denied, and the Android APK/JNI workflow. Then verify the direct report and bass body—and confirm that no unwanted metallic ring follows the shot—on a physical Android device.


## Implementation progress — branch `feature/rust-spatial-firearm-audio`

The following source changes are present in the current draft implementation:

- FPS 3D audio no longer creates or plays LibGDX `Sound` instances. Java only loads/forwards assets, reads the existing master SFX preference and calls the Rust JNI API. If the native backend or required audio assets fail, the 3D scene stays playable but FPS SFX are silent; the 2D game's audio is unaffected.
- Four approved CC0 AK report takes remain the primary AK shot recordings. Rust selects a take and applies a deterministic playback-rate variation from 0.97 to 1.03.
- A pure Rust `ShotMix` model and tests cover near-field local shots, distance attenuation, indoor/outdoor tail scaling, wall attenuation/filter cutoff and the `distance / 343` propagation-delay rule.
- The Kira engine routes each gun report into exactly two audible paths: the original direct recording and a restrained low-pass body layer derived from that same recording. There is no muzzle-click overlay, reverb return, casing impact or shotgun-hull playback: those metallic/transient layers were deliberately excluded after reports of bell-like ringing on phone speakers. The separate CC0 mechanical-click recording is used only at explicit reload keyframes. Saiga-12 uses a dedicated CC0 recording of an actual Saiga 12k firing. The five CC0 rifle-casing recordings remain packaged and attributed but are not played. The six CC0 Fantozzi stone-footstep recordings replace procedural stone-step samples and alternate left/right in the Rust mixer.
- The master Kira track uses conservative peak-control compression. This is not a mathematically brick-wall true-peak limiter; final peak safety still requires audio-loopback/device measurements.

### Remaining work before calling the audio realistic

- The current spatial event set covers player-attached sources only. Enemy/remote source coordinates, per-enemy listener-relative bearing, wall-ray occlusion and propagation delay have not yet been connected to gameplay events. Kira's map-unit attenuation ranges still require calibration against real level scale/device listening.
- The room profile is still a fixed stone-interior starting point. It must be selected from actual region/room metadata and tuned for small rooms, large halls and outdoor spaces; the current code does not yet vary reverb by room geometry.
- The low-frequency layer is currently derived from the same approved report take through a low-pass filter; it is not a separately recorded pressure-wave stem. The mechanical/bolt layer also still needs independently licensed recordings synchronized to the Rust weapon animation.
- The Saiga-12 report uses a matching CC0 recording. Both rifle-casing and shotgun-hull sounds are silent, and the gun-report reverb return is disabled. Footsteps are recorded for stone only; sand and other surface sets remain unwired.
- CI must verify the Kira code for all Android ABIs, and the final output must be listened to on an actual Android device at moderate volume. The sound cannot be certified from source code alone.

## Acceptance checks

- No FPS-world `Sound.play`/LibGDX fallback path exists.
- All FPS-world one-shot playback and spatial decisions are owned by Rust/Kira.
- AK report variants differ slightly but remain recognizably the same firearm.
- The immediate muzzle report is sharp and weighty without clipping; mechanical parts are distinct but not exaggerated.
- Indoor and outdoor responses differ audibly; blocked remote sounds are attenuated and muffled.
- The propagation-delay model is unit-tested but not yet wired to remote events; local weapon sounds remain immediate.
- Rapid follow-up shots do not truncate previous direct-report or bass-body samples.
- The Android debug APK packages the Rust audio JNI library, and playback is verified on a real device.
