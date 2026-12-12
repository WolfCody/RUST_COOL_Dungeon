# FPS camera frame-pacing correction

## Symptom and root cause

The Android FPS session advances authoritative gameplay at 120 fixed updates per second. The fixed-step clock already exposes an interpolation remainder, but the renderer previously read only the newest simulation position and yaw/pitch. At display rates that do not divide evenly into 120 Hz, a rendered frame can therefore repeat or skip a simulation pose, producing uneven camera motion even when the simulation clock is stable.

## Ownership and correction

- Rust remains authoritative for player movement, collision, world queries, weapon state, hit registration and aim rays.
- Rust retains the previous fixed-tick bodycam pose and writes a separate render-only interpolated pose into the JNI snapshot.
- Android GLES consumes that pose for the world camera. The Rust-generated AK/Saiga mesh and weapon/paw model matrix use the same interpolated render-tick pitch, bob phase, yaw sway and viewmodel spring offsets, so the foreground rig does not advance on a different simulation sample from the world.
- Interpolation uses shortest-path yaw and bob-phase blending, linear position/pitch/roll/sway/spring-offset blending and the fixed-step clock remainder.
- Large position discontinuities snap to the target pose, preventing interpolation through walls during campaign transitions or scripted teleports.
- Pause/resume clock reset discards the cached pose to avoid blending across a suspended interval.

The gameplay camera and aim ray are not delayed or modified. The interpolated pose is for presentation only.

## Regression coverage

Rust tests cover blended camera position and attitude, yaw wraparound, interpolation-alpha clamping and teleport snapping. The Android state-array ABI is extended with seven render-camera floats; the existing gameplay fields remain at their original indices.

## Device acceptance still required

After CI builds the APK, verify on a physical Android device at 60 Hz and a high-refresh display where available:
- slow continuous look left/right and vertical aim;
- quick 180-degree turns and diagonal movement;
- idle, walk, sprint, firing recoil and recoil recovery;
- entering/leaving 3D and returning to the 2D campaign;
- crosshair, weapon muzzle and hit registration remain aligned.

CI cannot replace the physical-device frame-pacing check.
