# Getting started — Android only

RUST COOL Dungeon is developed and distributed as an **Android-only application**. Desktop and iOS application targets are not supported.

## Prerequisites

- A computer capable of running Android Studio and the Android SDK.
- A JDK version supported by the repository's Gradle wrapper and Android Gradle Plugin.
- Android SDK Platform, Build Tools and Platform Tools installed through Android Studio.
- An Android phone or tablet for real-device testing; an emulator is also supported.
- Git, if you plan to work with branches and commits.

## Open the project

1. Clone or download this repository.
2. Open the repository root in Android Studio.
3. Allow Gradle to sync and install any missing Android SDK components.
4. Select an Android device or emulator.
5. Build and run the `:android` application configuration.

## Build from a terminal

From the repository root:

```sh
./gradlew :android:assembleDebug
./gradlew :android:installDebug
```

To build a release variant:

```sh
./gradlew :android:assembleRelease
```

A release intended for distribution must be signed with the project's own release key. Do not commit signing keys or passwords.

## Rust development checks

The Rust workspace currently has host-side checks. These verify Rust code but do not, by themselves, prove that the Rust runtime is integrated into the Android application:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

## Further documentation

- [Quick Android setup](quick-setup.md)
- [Android build and APK/AAB guide](compiling-for-android.md)
- [Real-time FPS gameplay architecture](FPS_GAMEPLAY_DESIGN.md)
- [First-person pseudo-3D rendering plan](PSEUDO_3D_DESIGN.md)
- [Rust migration roadmap](RUST_MIGRATION.md)
- [Licensing and asset attribution](ASSET_ATTRIBUTION.md)
