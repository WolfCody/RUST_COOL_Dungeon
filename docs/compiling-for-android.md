# Compiling for Android

Android is the only supported application target for RUST COOL Dungeon. Desktop and iOS application modules are not part of this project.

## Requirements

- Android Studio with the Android SDK and Android Gradle Plugin support.
- A JDK version compatible with the Gradle wrapper.
- A physical Android device or emulator for testing.
- Rust stable toolchain with the Android targets listed below.
- Android NDK `27.2.12479018` and `cargo-ndk` (`cargo install cargo-ndk --locked`).

Open the repository root in Android Studio and allow Gradle to sync. Install any missing SDK components through the SDK Manager, including NDK `27.2.12479018`.

Install the Rust Android targets and `cargo-ndk` once:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
```

Gradle builds `dungeon-android` as a Rust shared library for all four Android ABIs and packages it from the generated `jniLibs` directory.

## Build from the command line

From the repository root:

```sh
./gradlew :android:assembleDebug
./gradlew :android:installDebug
```

For a release build:

```sh
./gradlew :android:assembleRelease
```

The generated APK/AAB artifacts are located under `android/build/outputs/`.

## Signing and distribution

Configure your own release signing key before distributing the application. Keep keystores, passwords and signing configuration secrets out of Git.

The inherited Shattered Pixel Dungeon code is licensed under GPL-3.0-or-later. Distributing a modified build requires compliance with that license, including providing corresponding source and preserving applicable copyright and license notices. See [LICENSING_AND_CLEAN_REWRITE.md](LICENSING_AND_CLEAN_REWRITE.md) and [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md).

## Rust checks

Run the host-side Rust checks from the repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

A passing host-side Rust workflow does not replace an Android Gradle build, device installation or application smoke test.
