# RUST COOL Dungeon

An unofficial, fan-made roguelike mod fork derived from Shattered Pixel Dungeon. The project combines a playful, chaotic gameplay direction with a gradual migration of shared gameplay systems to Rust.

**Development status:** work in progress. The existing Java/Gradle game remains the runtime baseline while Rust modules are built, tested, and integrated subsystem by subsystem. The 75% Rust target is a goal, not a completed claim.

## Project direction

- **Absurd humor:** strange items, unusual enemies, surprise events, secrets, and self-aware dungeon dialogue.
- **Pseudo-3D:** an optional 2.5D presentation layer is being explored; the classic tile grid remains authoritative.
- **Rust-first gameplay:** move deterministic shared logic to Rust without breaking saves or supported platforms.
- **Compatibility:** preserve the existing game until each Rust replacement has parity tests and real callers.

## Project documentation

- [Mod concept and humor direction](docs/MOD_CONCEPT.md)
- [Rust migration roadmap and current status](docs/RUST_MIGRATION.md)
- [Pseudo-3D rendering concept](docs/PSEUDO_3D_DESIGN.md)
- [Combined Rust migration and pseudo-3D architecture](docs/rust-migration-and-pseudo-3d.md)
- [Getting started](docs/getting-started.md)
- [Recommended changes for a fork](docs/recommended-changes.md)

## Current technical layout

The application is still a multi-platform Gradle project with shared Java gameplay code and Android, desktop, and iOS launchers. A separate Cargo workspace lives under the rust directory. The Rust crate is platform-independent; it is not yet called by the running Java application.

## Upstream project and attribution

This fork is derived from [Shattered Pixel Dungeon](https://github.com/00-Evan/shattered-pixel-dungeon), an open-source traditional roguelike dungeon crawler, which in turn is based on [Pixel Dungeon](https://github.com/00-Evan/pixel-dungeon-gradle) by [Watabou](https://watabou.itch.io/).

This repository is an independent fork and is not the official Shattered Pixel Dungeon project. The original author has stated that the upstream repository does not accept pull requests. Changes made here are maintained separately and should not be presented as upstream changes.

The existing license, copyright notices, and attribution must be preserved. Review LICENSE.txt before redistributing source or binaries. The official download links below refer to the original upstream game, not to this fork.

### Original game links

- [Google Play](https://play.google.com/store/apps/details?id=com.shatteredpixel.shatteredpixeldungeon)
- [App Store](https://apps.apple.com/app/shattered-pixel-dungeon/id1563121109)
- [Steam](https://store.steampowered.com/app/1769170/Shattered_Pixel_Dungeon/)
- [GOG](https://www.gog.com/game/shattered_pixel_dungeon)
- [Itch.io](https://shattered-pixel.itch.io/shattered-pixel-dungeon)
- [Original GitHub repository](https://github.com/00-Evan/shattered-pixel-dungeon)
- [Original project blog](https://www.shatteredpixel.com/blog/)
- [Original translation project](https://explore.transifex.com/shattered-pixel/shattered-pixel-dungeon/)

### Independent development and AI assistance

The upstream maintainer has published a policy stating that the original project does not use or support AI/LLM-assisted contributions. This fork is developed independently and may include AI-assisted engineering. It is not an upstream contribution and does not imply endorsement or support from the original maintainer.

## Build prerequisites

- Java and Gradle for the existing application and platform modules.
- Rust 1.75 or newer for the Rust workspace.
- Android, desktop, and iOS platform-specific tooling as described in the build guides.

To run the Rust checks locally:

1. Change directory to rust.
2. Run cargo fmt --all -- --check.
3. Run cargo clippy --workspace --all-targets -- -D warnings.
4. Run cargo test --workspace.
