# Shattered Pixel Dungeon — WolfCody fork

This repository is a personal mod/fork of [Shattered Pixel Dungeon](https://shatteredpixel.com/shatteredpd/), with a planned Rust-first gameplay core and an optional pseudo-3D visual direction.

The inherited game is an open-source traditional roguelike dungeon crawler based on the [Pixel Dungeon source code](https://github.com/00-Evan/pixel-dungeon-gradle), by [Watabou](https://watabou.itch.io/). The existing Gradle application currently provides Android, iOS, and desktop launchers.

## Project direction

- **Rust migration:** move at least 75% of maintained production source lines to Rust, measured by the repository's repeatable SLOC report. The migration is incremental; legacy Java remains until each Rust replacement is integrated and parity-tested.
- **Pseudo-3D:** investigate an optional 2.5D presentation layer while keeping the tactical dungeon grid and gameplay rules authoritative.
- **Compatibility:** preserve existing game behavior, save compatibility, and platform support throughout the transition.

## Documentation

- [Rust migration roadmap](docs/RUST_MIGRATION.md)
- [Pseudo-3D rendering concept](docs/PSEUDO_3D_DESIGN.md)
- [Combined migration and pseudo-3D direction](docs/rust-migration-and-pseudo-3d.md)
- [Quick Setup](docs/quick-setup.md)
- [Getting Started](docs/getting-started.md)
  - [Compiling for Android](docs/compiling-for-android.md)
  - [Compiling for Desktop Platforms](docs/compiling-for-desktop.md)
  - [Compiling for iOS](docs/compiling-for-ios.md)
- [Recommended changes for making your own version](docs/recommended-changes.md)

## Rust workspace

The platform-independent Rust workspace is under rust/. From the repository root:

~~~sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
~~~

## Licensing and attribution

This fork is derived from Shattered Pixel Dungeon and retains its GPL-3.0 licensing and applicable upstream notices. Review [LICENSE.txt](LICENSE.txt) and preserve the required attribution and source-distribution obligations when modifying or distributing the project.
