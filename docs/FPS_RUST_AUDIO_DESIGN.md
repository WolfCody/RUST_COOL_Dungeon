# FPS Rust Audio — Spatial and Firearm Sound Design

**Status:** implementation target; do not describe the full spatial system as completed until it has been tested on an Android device.

## Design target

The first-person 3D world must have one authoritative sound path: the Rust-owned Kira mixer backed by Android's native audio output. Java/LibGDX may load and transfer bundled asset bytes, collect the existing SFX volume preference, and call JNI; it must not play FPS-world sounds itself. The ordinary 2D game audio path is outside this restriction.

If the native Rust mixer cannot start on a device, FPS-world SFX should be clearly reported as unavailable/silent rather than silently switching to LibGDX/OpenAL. This keeps the 3D audio path deterministic and avoids two competing mixers. The Android compatibility policy for unsupported API levels must be explicit.

## Current source audit (2026-12-10)

- `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/fps/FpsAudio.java` loads the approved AK reports, the recorded Saiga-12 report, casing variants, mechanical and footstep assets, plus the procedural shotgun-hull placeholder, then calls Rust JNI to initialize Kira. It does not create or play LibGDX `Sound` objects for FPS events; native-audio failure leaves FPS-world SFX silent.
- `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/utils/RustFpsBridge.java` currently sends only event flags and master volume to `nativePlayAudioEvents`. It does not yet send source position, listener orientation, distance, environment class, or wall occlusion.
- `rust/crates/dungeon-audio-android/src/audio_engine.rs` owns Kira/CPAL/AAudio, decoded AK reports, reload/mechanical/casing/footstep samples, and separate direct, low-pass bass, reverb-tail, mechanical and casing tracks. The AK report selector varies take and playback rate; casing events select among five CC0 recorded drops.
- `rust/crates/dungeon-audio/src/lib.rs` still contains deterministic procedural generators for the legacy Saiga-12 and shotgun-hull effects. The active FPS mixer now loads the actual Saiga-12 firing report from the dedicated CC0 recording; only the shotgun-hull effect remains procedural in the active sound path.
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

- `dist` is the actual source-to-listener distance in metres. The player's own muzzle is close to the listener (not 1 m by definition); do not apply a one-second delay to the player's own shot. The `dist / 343` propagation delay is mainly meaningful for remote sound sources.
- A blocked shot should be filtered and attenuated, not merely multiplied by one constant. The wall query must use the same Rust world/grid data that the FPS runtime uses for collision and line-of-sight.
- Panning must use the source bearing relative to listener yaw, not the sound's distance alone.
- A near-field weapon event should retain a sharp transient and strong direct component. At distance, reduce mechanics/high frequencies first; preserve a lower, softer report and environmental tail.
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
4. Extend the Rust/JNI event payload with the minimum source/listener/environment data needed for spatialization. Avoid per-frame JNI audio chatter; send data only for new one-shot events.
5. Add a pure Rust spatial mix calculation and tests for near/far, indoor/outdoor and blocked/unblocked cases.
6. Add independent Kira tracks/effects for direct report, mechanical transient and room tail; vary approved takes by ±3%; ensure overlapping tails survive automatic fire.
7. Add actual remote-source audio only when the relevant Rust gameplay event exposes a stable source position and wall-query result. Do not fake propagation delay for the player's own muzzle.
8. Run Rust formatting, workspace tests, Clippy with warnings denied, and the Android APK/JNI workflow. Then verify report, bass, tail and wall filtering on a physical Android device before calling the sound realistic.


## Implementation progress — branch `feature/rust-spatial-firearm-audio`

The following source changes are present in the current draft implementation:

- FPS 3D audio no longer creates or plays LibGDX `Sound` instances. Java only loads/forwards assets, reads the existing master SFX preference and calls the Rust JNI API. If the native backend or required audio assets fail, the 3D scene stays playable but FPS SFX are silent; the 2D game's audio is unaffected.
- Four approved CC0 AK report takes remain the primary AK shot recordings. Rust selects a take and applies a deterministic playback-rate variation from 0.97 to 1.03.
- A pure Rust `ShotMix` model and tests cover near-field local shots, distance attenuation, indoor/outdoor tail scaling, wall attenuation/filter cutoff and the `distance / 343` propagation-delay rule.
- The Kira engine routes each gun report into separate direct, low-pass bass-body and reverberation-tail subtracks. Each layer is an independent Kira sound instance, so later shots do not cancel the previous tail. AK reports additionally trigger a separately loaded CC0 mechanical-click recording on its own Kira track. Saiga-12 now uses a dedicated CC0 recording of an actual Saiga 12k firing. Rifle casing events choose among five CC0 recorded brass drops from concrete/tile through a dedicated Kira track, with the casing event still delayed by the Rust receiver/ejection timeline. The six CC0 Fantozzi stone-footstep recordings replace the procedural stone-step samples and alternate left/right in the Rust mixer.
- The master Kira track uses conservative peak-control compression. This is not a mathematically brick-wall true-peak limiter; final peak safety still requires audio-loopback/device measurements.

### Remaining work before calling the audio realistic

- The current muzzle event is still a local player weapon event with a fixed close-range indoor profile. Enemy/remote source coordinates, listener yaw and source bearing, and wall-ray occlusion have not yet been connected to the JNI event payload.
- The room profile is currently a fixed stone-interior starting point. It must be selected from actual region/room metadata and tuned for small rooms, large halls and outdoor spaces.
- The low-frequency layer is currently derived from the same approved report take through a low-pass filter; it is not a separately recorded pressure-wave stem. The mechanical/bolt layer also still needs independently licensed recordings synchronized to the Rust weapon animation.
- The Saiga-12 report and rifle casing impacts now use matching CC0 recordings. The shotgun-hull drop remains procedural and needs a suitable licensed recording. Footsteps are recorded for stone only; sand and other surface sets remain unwired.
- CI must verify the Kira code for all Android ABIs, and the final output must be listened to on an actual Android device at moderate volume. The sound cannot be certified from source code alone.

## Acceptance checks

- No FPS-world `Sound.play`/LibGDX fallback path exists.
- All FPS-world one-shot playback and spatial decisions are owned by Rust/Kira.
- AK report variants differ slightly but remain recognizably the same firearm.
- The immediate muzzle report is sharp and weighty without clipping; mechanical parts are distinct but not exaggerated.
- Indoor and outdoor responses differ audibly; blocked remote sounds are attenuated and muffled.
- Remote propagation delay is distance-based; local weapon sounds remain immediate.
- Rapid follow-up shots do not truncate previous tails.
- The Android debug APK packages the Rust audio JNI library, and playback is verified on a real device.
