#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
build_dir="$(mktemp -d)"
trap 'rm -rf "$build_dir"' EXIT
javac -d "$build_dir" core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/fps/FpsReportBank.java tools/FpsReportBankTest.java
bank=core/src/main/assets/fps_audio/ak102_bodycam_bank.zip
mechanical=core/src/main/assets/fps_audio/mk14_mechanical.wav
if [[ ! -f "$bank" ]]; then
    bank=""
    echo "New bank is not packaged; original approved AK reports remain active."
fi
# This owner-approved file is now part of the game; missing packaging is a CI failure.
if [[ ! -f "$mechanical" ]]; then
    echo "Missing approved Mk14 mechanical recording: $mechanical" >&2
    exit 1
fi
pistols=core/src/main/assets/fps_audio/pistol_audio_bank.zip
if [[ ! -f "$pistols" ]]; then
    echo "Missing approved pistol bank: $pistols" >&2
    exit 1
fi
java -cp "$build_dir" FpsReportBankTest "$bank" "$mechanical" "$pistols"
