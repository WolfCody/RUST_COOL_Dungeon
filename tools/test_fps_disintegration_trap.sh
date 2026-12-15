#!/usr/bin/env bash
# Requires a Java classpath containing the compiled core game and libGDX.
set -euo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
classpath="${1:?pass the game classes and libGDX classpath}"
native_dir="${2:?pass the directory containing the host dungeon_android library}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
javac -cp "$classpath" -d "$work" "$repo/tools/FpsDisintegrationTrapTest.java"
java -Djava.library.path="$native_dir" -cp "$work:$classpath" FpsDisintegrationTrapTest
