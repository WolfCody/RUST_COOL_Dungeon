# Quick Setup — Android only

The application target is Android. Run these commands from the repository root.

## Requirements

- A compatible JDK and the Gradle wrapper included in this repository.
- Android SDK Platform and Build Tools installed.
- An Android phone/tablet or configured emulator.

## Build and install a debug APK

```sh
./gradlew :android:assembleDebug
./gradlew :android:installDebug
```

The debug APK is written under `android/build/outputs/apk/`.

## Build a release variant

```sh
./gradlew :android:assembleRelease
```

Configure signing before distributing a release. Never commit signing credentials.

## Run Rust checks

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

Host-side Rust tests are not a substitute for installing and testing the Android APK on a device.
