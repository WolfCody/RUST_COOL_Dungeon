#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
: "${FPS_JAVA_CLASSPATH:?Set FPS_JAVA_CLASSPATH to the host libGDX and project dependency JARs}"
: "${FPS_JAVA_NATIVE_PATH:?Set FPS_JAVA_NATIVE_PATH to the directory of the host dungeon-android library}"
cd "$repo"

find core/src/main/java SPD-classes/src/main/java services -path '*/src/main/java/*' -name '*.java' \
  | grep -vE '/android/|/debugUpdates/|/debugNews/' > "$work/sources"
javac -encoding UTF-8 -cp "$FPS_JAVA_CLASSPATH" -d "$work/classes" @"$work/sources" tools/FpsAscensionTest.java
java -Djava.library.path="$FPS_JAVA_NATIVE_PATH" -cp "$work/classes:$FPS_JAVA_CLASSPATH" com.shatteredpixel.shatteredpixeldungeon.scenes.FpsAscensionTest
