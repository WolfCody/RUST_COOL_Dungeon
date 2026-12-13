# AGENTS.md — RUST_COOL_Dungeon Autonomous Dev Rules

## 1. Project Identity & Tech Stack
- **Genre:** Fast, hardcore, real-time retro-horror FPS with a gritty bodycam aesthetic.
- **Target Platform:** Android-only.
- **Architecture:**
  - `rust/`: Core simulation, state machines, DDA/occlusion, cached world geometry, physics, AI, and weapon/camera math.
  - Java / LibGDX (GLES3): Thin rendering & Android JNI bridge layer (`RustFpsScene`, `Hero`, `Item`, etc.).

## 2. Hard Engineering Constraints
1. **Rust-First Rule:** Write 100% of new game logic, timers, physics, AI, and state machines in pure Rust inside `rust/`.
2. **Minimal Java/LibGDX Touch:** Only modify Java files to pass necessary JNI inputs, uniforms, audio triggers, or draw calls required to present the Rust feature. Never duplicate simulation logic in Java.
3. **Zero Placeholders:** Every feature must be production-ready, integrated into the active game loop, and safe from panics/crashes (avoid `.unwrap()` on runtime state).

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
- Work cleanly on the active branch or latest `main`.
- Keep commits small, atomic, and strictly per-feature so every commit leaves the repository in a compiling, playable state.
