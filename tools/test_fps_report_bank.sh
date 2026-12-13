#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
build_dir="$(mktemp -d)"
trap 'rm -rf "$build_dir"' EXIT
javac -d "$build_dir" core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/fps/FpsReportBank.java tools/FpsReportBankTest.java
bank=core/src/main/assets/fps_audio/ak102_bodycam_bank.zip
if [[ -f "$bank" ]]; then
    java -cp "$build_dir" FpsReportBankTest "$bank"
else
    java -cp "$build_dir" FpsReportBankTest
    echo "New bank is not packaged; original approved AK reports remain active."
fi
