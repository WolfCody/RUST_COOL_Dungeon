# FPS frame pacing and movement

Reported symptom: one-frame interruption during fast walking/sprinting.

## Root cause addressed in this PR
The Java scene invokes syncCampaignChangesToRust after cell entry. The native snapshot returns the same continuous Rust player position, but FpsRuntime previously called PlayerController::sync_campaign_position unconditionally, zeroing velocity. The subsequent fixed tick accelerates from rest. Exact position echoes now preserve velocity; actual relocations and death still reset momentum. Actual relocations clear old camera history. The simulation remains 120 Hz and camera interpolation remains render-only. No JNI ABI changes.

This is a source-level diagnosis, not proof that every observed device hitch is fixed.

## Next steps (profile before optimizing)
1. Compare frame durations (median/p95/p99 and >16.7 ms at 60 Hz or >8.3 ms at 120 Hz), fixed steps, and time discarded. Measure JNI nativeStep, campaign sync, renderer, and audio separately on Android. Avoid logging every frame.
2. Compare continuous running with repeated cell entry, both in town and dungeon, with and without enemy activity. Check 60/90/120 Hz, warm runs, and thermal throttling.
3. Reuse JNI buffers and avoid copying unchanged terrain, occupancy, and item arrays; add revision-driven snapshots only after tests preserve trap/plant/door callbacks, HP, items, and boss transitions.
4. Profile per-tick enemy perception, camera/viewmodel sampling and mesh generation. Keep cached buffers and rebuild/upload only on actual revision changes.
5. Keep gameplay authority in Rust and never use interpolated positions for collision, aim rays or campaign cells. Avoid simply raising the simulation frequency to mask pacing problems.

## Merge gate
Rust/Android checks plus device sprint reproduction. Regression test verifies repeated exact snapshots do not reset momentum/camera history. Actual relocation remains tested.
