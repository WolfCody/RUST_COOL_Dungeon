# Rust FPS Gameplay Mechanics — 2026-12-13

This change set adds five independent mechanics to the authoritative Rust FPS simulation.

## 1. Locomotion-driven aim stability

`dungeon_fps::AimStability` tracks horizontal movement load with asymmetric exponential response. Moving raises weapon spread quickly; stopping allows a slower recovery. The multiplier is bounded to 1.48 and is applied to the existing authoritative hitscan spread calculation, not merely to the rendered reticle.

## 2. Incoming-fire suppression

The existing `SuppressionState` is now connected to active hostile projectiles in `FpsRuntime`. The simulation measures the projectile's closest current distance to the player's torso and registers near misses. Suppression decays exponentially and increases the next frame's authoritative weapon spread. The suppression state also computes bounded camera-jitter and audio-muffle values for later presentation integration. A hit is not required.

## 3. Exertion and stamina

`Stamina` drains from movement intent and recovers while stationary. Exhaustion smoothly reduces movement speed to a 76% floor and adds up to 18% weapon spread. Invalid time steps cannot mutate the state.

## 4. Gunshot investigation

A player firearm discharge produces a Rust `NoiseStimulus` at the firing position. Enemies that cannot currently see the player can investigate that position using their existing hearing-range and perception state machine. An externally supplied world noise stimulus takes precedence.

## 5. Heat-induced weapon stoppage

`WeaponState` accumulates barrel heat per shot and cools it over simulation time. A deterministic sequence-derived reliability roll can produce a cycling stoppage after sustained hot fire. A jam blocks subsequent shots without consuming ammunition. The existing reload input performs a short clearing action and then resumes a normal reload if ammunition is missing. Rust exports the jam state through an event bit; Java only displays the short status prompt.

## Validation

Each mechanic includes deterministic unit tests for bounds, decay/recovery and invalid-input handling. The Rust simulation remains platform-independent. The Android bridge changes are limited to the event flag and HUD message; the simulation and all gameplay math remain in Rust.

The PR must pass the repository's Rust format/test/clippy workflow and Android debug APK/JNI verification before merge. Device playtesting is still required to tune gameplay values.
