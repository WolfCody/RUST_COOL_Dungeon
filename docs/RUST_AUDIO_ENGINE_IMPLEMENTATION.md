# Rust FPS Audio Engine — Implementation Status

**Status:** Phase 1 implementation; Android verification pending for the current head. This document distinguishes implemented DSP/math from features that still need device validation or additional event data.

## Non-negotiable sound policy

- No arcade, 8-bit, anime, magical, coin, bell, chime, synthetic UI, or placeholder weapon sounds.
- Weapon reports must come from approved recordings. DSP layers are derived from those recordings, not independent oscillators or noise bursts.
- If a material-specific foley recording is unavailable, the event stays silent. Do not invent a substitute.
- Rust owns decoding, DSP, spatialization, room response, occlusion and mixing. Java is a thin JNI adapter for asset bytes and primitive level snapshots only.
- The normal 2D Shattered Pixel Dungeon soundscape has not been globally replaced by this FPS-only work. It must be audited event-by-event before removing original 2D cues; a blanket deletion would break gameplay feedback and is not claimed here.

## Phase 1 — implemented in Rust

### Sample-derived firearm DSP (`dungeon-audio::dsp`)

- `process_firearm_report` extracts a high-frequency transient band and an 80–180 Hz body band from an approved recording.
- The body band receives bounded soft saturation; the transient remains source-derived and is not synthesized from white noise.
- `apply_low_pass` provides a stable one-pole low-pass for occluded sources.
- `apply_early_reflections` adds delayed, low-pass copies of the source waveform. It cannot create independent tonal or noise-only tails.
- Inputs are validated; non-finite samples are silenced and output is bounded.

### Grid acoustics (`dungeon-audio::acoustics`)

- The audio backend receives the current solid-cell snapshot from the FPS level.
- A deterministic grid trace measures source-to-listener distance and crossed opaque cells.
- Stone and wood walls have different transmission and cutoff models; closed doors are opaque and open doors transmit.
- The source's four cardinal wall distances classify an open boundary, corridor, small room or hall.
- Room profiles expose RT60, wet gain and first-reflection timing for the mixer.
- The Android mixer applies wall-derived low-pass filtering and a restrained Kira reverb send to the direct report path; the low-frequency body remains a separate filtered track.

### Legacy procedural placeholders

The old JNI helper names are retained only for binary/API compatibility. Their Rust implementations now return valid PCM digital silence. The active FPS scene uses the bundled recorded Saiga-12 report and recorded footstep takes. Procedural casing/hull playback remains disabled until verified material-specific field recordings are approved. This avoids keeping fabricated metallic ringing or synthetic weapon reports audible.

## Physical assumptions and calibration limits

- Grid coordinates are logical game tiles, not metres. The engine does **not** schedule sound propagation delay from tile distance. A calibrated world-units-to-metres scale is required first.
- The current collision snapshot exposes a binary solid mask. It does not yet identify stone/wood/metal material or distinguish every door state in the acoustic data contract. The current integration conservatively maps solid cells to stone and open cells to air.
- Room classification uses four cardinal spans from the source cell; this is a fast grid heuristic, not full 3D ray tracing or a complete room-boundary reconstruction.
- Kira's reverb is a diffuse Freeverb-style approximation. It is not a measured room impulse response. Device recordings are required to tune feedback/damping and ensure the result does not ring on phone speakers.
- Enemy gunfire, distant enemy breathing, ballistic impacts and ricochets are not integrated because the current Rust FPS simulation does not yet emit those weapon/foley source events with authoritative world positions. No fake events are synthesized.

## Required next phases

1. Extend the level snapshot with acoustic material IDs and explicit open/closed door state, then update only on topology changes.
2. Add source-positioned Rust audio events for actual enemy actions and impacts; never infer them from render-only visibility.
3. Add material-specific recorded foley (stone/wood/water/soil/metal) with provenance and deterministic take variation.
4. Add a proper measured/derived room-IR pipeline or validated convolution, then compare against Kira reverb on Android.
5. Audit the original 2D audio catalog separately, replace only clearly arcade-like sounds with licensed realistic recordings or silence, and preserve essential accessibility/gameplay cues.
6. Validate loudness, clipping, latency, CPU cost and audible quality on physical Android hardware at moderate volume.

## Verification

For each audio change, require:

- `cargo fmt --all -- --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets`
- Android debug APK build and JNI library verification
- Listening tests on physical Android hardware; CI cannot judge realism or speaker-specific resonances.
