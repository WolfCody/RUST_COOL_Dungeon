#!/usr/bin/env bash
# Standard potion campaign progression and throw receipts through the production JNI: Mastery selection and legacy-equipment persistence.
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
  @"$work/sources" tools/FpsCatalystPickupTest.java tools/FpsMasteryPotionTest.java
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
java -Xcheck:jni -Djava.library.path="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")" \
  -cp "$work/classes:$FPS_TEST_CLASSPATH" \
  com.shatteredpixel.shatteredpixeldungeon.scenes.FpsMasteryPotionTest "$work/save"
