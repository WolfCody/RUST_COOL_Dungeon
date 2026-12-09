# RUST COOL Dungeon

An independent fan-made game project in development: a **fast, hardcore, real-time first-person shooter** with an original gritty pseudo-3D retro-horror presentation and chaotic dungeon encounters. The repository still contains inherited Shattered Pixel Dungeon Java code while the new Rust runtime is being built; see the [licensing and clean-rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md).

## Project direction

- **First-person real-time FPS:** continuous player movement, raw responsive aiming, automatic/semi-automatic firearms, real-time reloads and enemies that act continuously. No turn-based player/enemy action queue in the new runtime.
- **Pseudo-3D world:** a perspective first-person camera, grid DDA wall raycasting, depth-aware low-poly props/enemies and a dedicated 3D weapon viewmodel. Visual direction uses broad gritty retro-3D techniques associated with Buckshot Roulette without copying its protected assets or scenes.
- **Rust-first simulation:** the new Rust runtime owns controller, weapon state, collision, enemy behavior, hit resolution and authoritative gameplay state. The long-term target is 100% of maintained production source lines in Rust, measured by the repeatable SLOC report.
- **Original identity and content:** develop original enemies, items, events, environments, UI, models, audio and narrative. Do not present this project as the official upstream game.
- **Incremental transition:** keep the current Java/Gradle application as a compatibility launcher until complete Rust vertical slices pass tests and are integrated. Do not mechanically port the legacy turn scheduler into the FPS loop.

## Documentation

- [Real-time FPS gameplay and Rust architecture](docs/FPS_GAMEPLAY_DESIGN.md)
- [Mod concept and gameplay pillars](docs/MOD_CONCEPT.md)
- [Rust migration roadmap](docs/RUST_MIGRATION.md)
- [First-person pseudo-3D rendering concept](docs/PSEUDO_3D_DESIGN.md)
- [Combined Rust migration and pseudo-3D architecture](docs/rust-migration-and-pseudo-3d.md)
- [Licensing and clean-room rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md)
- [Asset attribution and licensing register](docs/ASSET_ATTRIBUTION.md)
- [Quick Setup](docs/quick-setup.md)
- [Getting Started](docs/getting-started.md)
  - [Compiling for Android](docs/compiling-for-android.md)
  - [Compiling for Desktop Platforms](docs/compiling-for-desktop.md)
- [Recommended changes for making your own version](docs/recommended-changes.md)
- [Standalone Apache Rust core](standalone/README.md)

## Rust workspaces

The migration workspace is under `rust/`. From the repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

The new `dungeon-fps` crate currently provides the first simulation slice: fixed-step timing, continuous movement/collision, mouse-look, aim-ray generation and real-time weapon fire/reload/recoil timers. It is not yet connected to a playable application or a finished renderer.

The independent clean-room package lives under `standalone/` and has its own Apache-2.0 license boundary:

```sh
cargo fmt --manifest-path standalone/Cargo.toml --all -- --check
cargo test --manifest-path standalone/Cargo.toml --all-targets
cargo clippy --manifest-path standalone/Cargo.toml --all-targets -- -D warnings
```

The SLOC report measures source volume, not runtime integration. Check the migration roadmap for the latest verified count; the 100% target has not yet been achieved.

## Licensing status

**The repository is not currently Apache-2.0 licensed as a whole.** It contains inherited GPL-3.0-or-later material, so [LICENSE.txt](LICENSE.txt), upstream copyright notices and applicable attribution must remain intact while that material remains. The new `standalone/` package is separately marked Apache License 2.0 and is authored independently; its license does not relicense the legacy application. See [LICENSING_AND_CLEAN_REWRITE.md](docs/LICENSING_AND_CLEAN_REWRITE.md) for the transition gates. Do not remove or relabel third-party notices to make the project appear independent.
