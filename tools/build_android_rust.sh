#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${1:-$ROOT_DIR/android/build/generated/rust-jni-libs}"

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust cargo is required to build the Android JNI library." >&2
    exit 1
fi

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "Installing cargo-ndk because it is required for Android cross-compilation..."
    cargo install cargo-ndk --locked
fi

if [[ -z "${ANDROID_NDK_HOME:-}" && -n "${ANDROID_NDK_ROOT:-}" ]]; then
    export ANDROID_NDK_HOME="$ANDROID_NDK_ROOT"
fi

if [[ -z "${ANDROID_NDK_HOME:-}" && -n "${ANDROID_HOME:-}" ]]; then
    shopt -s nullglob
    ndk_candidates=("$ANDROID_HOME"/ndk/*)
    shopt -u nullglob
    if (( ${#ndk_candidates[@]} > 0 )); then
        export ANDROID_NDK_HOME="${ndk_candidates[-1]}"
    fi
fi

if [[ -z "${ANDROID_NDK_HOME:-}" || ! -d "$ANDROID_NDK_HOME" ]]; then
    echo "Android NDK not found. Set ANDROID_NDK_HOME or ANDROID_NDK_ROOT." >&2
    exit 1
fi

mkdir -p "$OUTPUT_DIR"

# Build only the supported Android application ABIs. cargo-ndk places each
# resulting libdungeon_android.so in OUTPUT_DIR/<abi>/ for Gradle packaging.
for abi in armeabi-v7a arm64-v8a x86 x86_64; do
    echo "Building dungeon-android for $abi"
    cargo ndk -t "$abi" -o "$OUTPUT_DIR" build \
        --manifest-path "$ROOT_DIR/rust/Cargo.toml" \
        --package dungeon-android \
        --release
done

for abi in armeabi-v7a arm64-v8a x86 x86_64; do
    library="$OUTPUT_DIR/$abi/libdungeon_android.so"
    if [[ ! -s "$library" ]]; then
        echo "Expected Android JNI library was not produced: $library" >&2
        exit 1
    fi
done

echo "Android JNI libraries are ready in $OUTPUT_DIR"
