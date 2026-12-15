#!/usr/bin/env bash
set -euo pipefail

# HEADLESS_CLASSPATH must include GDX, GDX natives, GDX headless backend,
# freetype, controllers, and org.json from the project's Gradle dependencies.
: "${HEADLESS_CLASSPATH:?Set HEADLESS_CLASSPATH to the headless libGDX dependencies}"
cd "$(dirname "$0")/.."
build_dir="$(mktemp -d)"
trap 'rm -rf "$build_dir"' EXIT
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/rust/target}"
cargo build --manifest-path rust/Cargo.toml -p dungeon-android --locked
find core/src/main/java SPD-classes/src/main/java services -path '*/src/main/java/*' -name '*.java' |
    grep -vE '/android/|/debugUpdates/|/debugNews/' > "$build_dir/sources"
mkdir "$build_dir/classes" "$build_dir/data"
javac -encoding UTF-8 -cp "$HEADLESS_CLASSPATH" -d "$build_dir/classes" \
    "@$build_dir/sources" tools/FpsYogEncounterTest.java tools/FpsBossRosterTest.java tools/FpsRosePetalTest.java
java -cp "$build_dir/classes:$HEADLESS_CLASSPATH" \
    -Djava.library.path="$CARGO_TARGET_DIR/debug" FpsYogEncounterTest "$build_dir/data"
java -cp "$build_dir/classes:$HEADLESS_CLASSPATH" \
    -Djava.library.path="$CARGO_TARGET_DIR/debug" FpsBossRosterTest "$build_dir/data"
java -cp "$build_dir/classes:$HEADLESS_CLASSPATH" \
    -Djava.library.path="$CARGO_TARGET_DIR/debug" FpsRosePetalTest "$build_dir/data"
