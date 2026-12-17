#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

javac --release 11 -d "$work" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/FpsHudLayout.java" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/FpsFireInput.java" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/FpsWheelInventory.java" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/utils/TownJukeboxMix.java" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/FpsHudText.java" \
  "$repo/tools/FpsHudTextTest.java" \
  "$repo/tools/FpsHudLayoutTest.java" \
  "$repo/core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/utils/FpsRenderStats.java" \
  "$repo/tools/FpsRenderStatsTest.java" \
  "$repo/android/src/main/java/com/shatteredpixel/shatteredpixeldungeon/android/JukeboxVolumeRamp.java" \
  "$repo/tools/JukeboxVolumeRampTest.java" \
  "$repo/tools/TownJukeboxMixTest.java"
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.scenes.FpsHudLayoutTest \
  "$repo/core/src/main/assets"
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.scenes.FpsHudTextTest
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.utils.TownJukeboxMixTest
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.utils.FpsRenderStatsTest
java -cp "$work" com.shatteredpixel.shatteredpixeldungeon.android.JukeboxVolumeRampTest
