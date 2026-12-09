# RUST COOL Dungeon — WolfCody's absurd roguelike mod

An unofficial, fan-made mod fork derived from [Shattered Pixel Dungeon](https://shatteredpixel.com/shatteredpd/). The goal is to build a recognisable dungeon crawler with its own chaotic humour, strange items, unusual enemies, surprise events, and a gradual Rust-first gameplay migration.

The inherited game is an open-source traditional roguelike based on the [Pixel Dungeon source code](https://github.com/00-Evan/pixel-dungeon-gradle), originally created by [Watabou](https://watabou.itch.io/). The existing Gradle application currently provides Android, iOS, and desktop launchers.

## Project direction

- **Absurd humour:** strange equipment, chaotic dungeon events, ridiculous enemies, harmless fake traps, and reactive jokes. See the [mod concept](docs/MOD_CONCEPT.md); these ideas are proposals until implemented and tested.
- **Rust migration:** move at least 75% of maintained production source lines to Rust, measured by the repository's repeatable SLOC report. The migration is incremental; legacy Java remains until each Rust replacement is integrated and parity-tested.
- **Pseudo-3D:** explore an optional 2.5D presentation layer while keeping the tactical dungeon grid authoritative for movement, collision, combat, and saves.
- **Compatibility:** preserve existing game behaviour, save compatibility, and platform support throughout the transition.

## Documentation

- [Mod concept and absurd-humour direction](docs/MOD_CONCEPT.md)
- [Rust migration roadmap and measured status](docs/RUST_MIGRATION.md)
- [Pseudo-3D rendering concept](docs/PSEUDO_3D_DESIGN.md)
- [Combined Rust migration and pseudo-3D architecture](docs/rust-migration-and-pseudo-3d.md)
- [Quick Setup](docs/quick-setup.md)
- [Getting Started](docs/getting-started.md)
  - [Compiling for Android](docs/compiling-for-android.md)
  - [Compiling for Desktop Platforms](docs/compiling-for-desktop.md)
  - [Compiling for iOS](docs/compiling-for-ios.md)
- [Recommended changes for making your own version](docs/recommended-changes.md)

## Rust workspace

The platform-independent Rust workspace is under rust/. From the repository root:

~~~
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
~~~

The SLOC report measures source volume, not runtime integration. The 75% target is not yet achieved; check the roadmap for the latest verified count.

## Licensing and attribution

This fork is derived from Shattered Pixel Dungeon and retains its GPL-3.0 licensing and applicable upstream notices. Review [LICENSE.txt](LICENSE.txt) and preserve the required attribution and source-distribution obligations when modifying or distributing the project. This is an independent fan project, not the official upstream game.
