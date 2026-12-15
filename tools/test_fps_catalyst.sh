#!/usr/bin/env bash
# Run with JDK 17+, cargo, and a classpath containing the LibGDX desktop/headless
# dependencies (including desktop natives) and org.json.
set -euo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo"
: "${FPS_TEST_CLASSPATH:?Set FPS_TEST_CLASSPATH to the test JVM dependencies}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
find core/src/main/java SPD-classes/src/main/java services \
  -path '*/src/main/java/*' -name '*.java' \
  | grep -vE '/android/|/debugUpdates/|/debugNews/' > "$work/sources"
mkdir -p "$work/classes" "$work/save"
javac -encoding UTF-8 -cp "$FPS_TEST_CLASSPATH" -d "$work/classes" \
  @"$work/sources" tools/FpsCatalystPickupTest.java tools/FpsAlchemyTest.java
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
java -Xcheck:jni -Djava.library.path="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")" \
  -cp "$work/classes:$FPS_TEST_CLASSPATH" \
  com.shatteredpixel.shatteredpixeldungeon.scenes.FpsCatalystPickupTest "$work/save"
java -Xcheck:jni -Djava.library.path="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")" \
  -cp "$work/classes:$FPS_TEST_CLASSPATH" \
  com.shatteredpixel.shatteredpixeldungeon.scenes.FpsAlchemyTest "$work/save"
