# AGENTS.md — RUST_COOL_Dungeon Autonomous Dev Rules

## 1. Project Identity & Tech Stack
- **Game:** Dzek: Beneath the Red Moon, a real-time first-person 3D retro-horror game with a bodycam aesthetic.
- **Target platform:** Android. The playable target for new work is the existing 3D FPS path.
- **3D architecture:**
  - `rust/` owns the FPS simulation, movement and collision, AI, state machines, and 3D geometry preparation.
  - Android/Java and LibGDX submit the perspective, depth-tested GLES3 scene and bridge to Rust through JNI. The legacy Java campaign and save integration have not been fully migrated.
  - **DDA is a gameplay query, not the renderer.** The Rust grid DDA still traverses the floor plane for wall occlusion and line of sight used by the 3D game. Do not interpret it as a 2D game mode or restore a screen-column raycaster. See [Project Overview](docs/PROJECT_OVERVIEW.md).

## 2. Hard Engineering Constraints
1. **3D only for new gameplay:** Implement and verify new features in the active Android 3D FPS scene. Do not add or restore a playable 2D mode, a 2D mode toggle, a pseudo-3D screen-column renderer, or a parallel 2D implementation of a feature. Normal HUD and menu overlays are not a 2D game mode.
2. **Preserve shared systems:** Keep the grid math, DDA, map generation, campaign rules, and save compatibility that the 3D path still uses. A 2D data structure alone is not a reason to remove it or rewrite it as 3D. Trace callers before retiring legacy code.
3. **Rust first:** Put new game logic, timers, physics, AI, and state machines in `rust/`. Use Java/LibGDX for necessary platform, JNI, and presentation work; do not duplicate the simulation there.
4. **No placeholders:** Integrate each feature into the active game loop and handle runtime errors without panicking.

## 3. Execution & Speedrun Workflow (No Stalling)
- **Act Immediately:** Never pause to ask for confirmation, clarification, or plan approval. Do not loop endlessly on redundant code reviews.
- **Atomic Loop:** For each requested feature:
  1. Quickly inspect relevant structs in `rust/` and JNI bindings.
  2. Implement the complete feature in `rust/` and wire it into the loop/renderer.
  3. Verify compilation and tests immediately.
  4. Commit with a clean conventional message (`feat(rust): ...` or `fix(rust): ...`) and push.
  5. Immediately advance to the next task without stopping.

## 4. Build & Verification Commands
- Discover exact CI/build scripts from `.github/workflows/` or root `build*.sh` / `build.gradle` on startup.
- **Mandatory Rust Check (always run):**
  ```bash
  cargo check --manifest-path rust/Cargo.toml
  cargo test --manifest-path rust/Cargo.toml
  ```
- **Android / NDK Build (run if Android SDK/NDK is present in the environment):**
  - Run the repository's native build script or `./gradlew assembleDebug` / `cargo ndk`.
  - If Android SDK/NDK is unavailable in the sandbox, rely on `cargo check`, `cargo test`, and `cargo clippy --manifest-path rust/Cargo.toml` without blocking progress.

## 5. Git & PR Hygiene
- Work cleanly on the requested branch or the latest `main0` by default.
- Keep commits small, atomic, and strictly per-feature so every commit leaves the repository in a compiling, playable state.
