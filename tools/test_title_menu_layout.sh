#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/TitleMenuLayout.java" \
  "$repo/tools/TitleMenuLayoutTest.java"
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.scenes.TitleMenuLayoutTest
