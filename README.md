# RUST COOL Dungeon

An independent game project in development, combining a Rust-first dungeon
simulation, original chaotic humor, and an optional gritty pseudo-3D
presentation. The current repository still contains inherited Shattered Pixel
Dungeon code while the independent replacement is being built; see the
[licensing and clean-rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md).

## Project direction

- **Original identity and content:** develop original enemies, items, events,
  environments, UI, models, audio and narrative. Do not present this project as
  the official upstream game.
- **Rust-first simulation:** replace inherited gameplay in cohesive,
  independently specified subsystems. The long-term target is 100% of
  maintained production source lines in Rust, measured by the repeatable SLOC
  report. A Rust translation is not considered a clean-room rewrite merely
  because it uses a different language.
- **Pseudo-3D presentation:** build an original optional 2.5D renderer while
  keeping the logical dungeon grid authoritative for movement, collision,
  combat and saves.
- **Contributor-friendly development:** welcome reviewed contributions to
  independently authored project components. Require tests and provenance
  records; do not submit code or assets without redistribution rights.
- **Compatibility during transition:** keep the current application usable
  until replacement systems pass parity, save-compatibility and platform tests.

## Documentation

- [Mod concept and humor direction](docs/MOD_CONCEPT.md)
- [Rust migration roadmap](docs/RUST_MIGRATION.md)
- [Pseudo-3D rendering concept](docs/PSEUDO_3D_DESIGN.md)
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

The existing migration workspace is under `rust/`. From the repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

The independent clean-room package lives under `standalone/` and has its own
Apache-2.0 license boundary:

```sh
cargo fmt --manifest-path standalone/Cargo.toml --all -- --check
cargo test --manifest-path standalone/Cargo.toml --all-targets
cargo clippy --manifest-path standalone/Cargo.toml --all-targets -- -D warnings
```

The SLOC report measures source volume, not runtime integration. Check the
migration roadmap for the latest verified count; the 100% target has not yet
been achieved.

## Licensing status

**The repository is not currently Apache-2.0 licensed as a whole.** It contains
inherited GPL-3.0-or-later material, so [LICENSE.txt](LICENSE.txt), upstream
copyright notices and applicable attribution must remain intact while that
material remains. The new `standalone/` package is separately marked Apache
License 2.0 and is authored independently; its license does not relicense the
legacy application. See
[LICENSING_AND_CLEAN_REWRITE.md](docs/LICENSING_AND_CLEAN_REWRITE.md) for the
transition gates. Do not remove or relabel third-party notices to make the
project appear independent.
