# Audio Preservation Requirement — Jack

> "Jack wants exactly these sounds. They must not be changed."

This is a hard owner requirement for the RUST_COOL_Dungeon project.

## Non-negotiable rules

- Preserve the original audio content and identity of every owner-approved recording.
- Do not replace, synthesize over, EQ, compress, normalize, pitch-shift, time-stretch, resample, truncate or otherwise alter an approved recording without Jack's explicit approval.
- Playback-rate and per-shot gain randomization are not permitted for approved recordings. Variation may come only from selecting another original take in the approved set.
- Never silently substitute generated/procedural audio when a required approved recording fails to load. Report the exact missing or invalid asset clearly.
- Keep every source file's provenance and license documented. A new recording needs a verified source and license; it must not overwrite an approved file.
- Do not describe procedural placeholders as authentic field recordings.

## Current approved recordings

The four AK near-field takes and the AK-pattern reload recording documented in [FPS_AUDIO_ASSETS.md](FPS_AUDIO_ASSETS.md) are protected source assets. Their files and playback identity must remain unchanged unless Jack explicitly approves a change.

## Validation

For each audio change, verify source asset hashes, verify that the mixer receives the original decoded bytes, run the Rust and Android build checks, and perform listening validation on a physical Android device. Compilation alone does not prove that the audio sounds correct.
