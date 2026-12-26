#!/usr/bin/env bash
# Compile the campaign once, then run each consumable regression with an isolated save.
# Requires cargo, JDK 17+, LibGDX core/controllers/freetype/headless/desktop natives, and org.json.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
: "${FPS_TEST_CLASSPATH:?Set FPS_TEST_CLASSPATH to the desktop/headless JVM dependencies}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

tests=(
    FpsMetamorphosisTest
    FpsPsionicBlastTest
    FpsMagicMappingTest FpsChallengeTest
    FpsAntiMagicScrollTest FpsTargetedScrollTest FpsEnchantmentScrollTest FpsPotionCatalogTest FpsHealingPotionTest
    FpsCleansingPotionTest FpsMagicalSightPotionTest FpsDivineInspirationPotionTest
    FpsEarthenArmorPotionTest FpsShieldingPotionTest FpsIcyTouchTest FpsArcaneArmorElixirTest FpsArmorInteropTest
    FpsArmorEquipmentTest
    FpsMightElixirTest FpsHoneyedElixirTest
    FpsRechargingTest FpsMirrorImageTest FpsPrismaticImageTest FpsSirensSongTest FpsExoticStaminaTest FpsMasteryPotionTest
    FpsAquaticElixirTest FpsMysticalEnergyTest FpsPassageTest FpsCampaignDialogueTest FpsProximityTest
    FpsMenuSettingsTest
    FpsTitleNavigationTest
    FpsSpectatorFlightTest
    FpsWorldUploadTest
    FpsContainerMeshTest FpsResourceTest
    FpsSnapshotReuseTest
    FpsRedMoonTest
    FpsRedMoonHudTest
    FpsRedMoonFloorTest
    FpsDoorFractureCampaignTest
    FpsBossIntroTest
    FpsTownArcadeTest
    FpsDreadScrollTest
    FpsCorrosiveGasPotionTest
    FpsTavernWheelTest FpsRoseQuestTest
)
find core/src/main/java SPD-classes/src/main/java \
    -path '*/src/main/java/*' -name '*.java' \
    | grep -vE '/android/' > "$work/sources"
for test_class in FpsCatalystPickupTest "${tests[@]}"; do
    printf '%s\n' "tools/$test_class.java" >> "$work/sources"
done
mkdir -p "$work/classes"
javac -encoding UTF-8 -cp "$FPS_TEST_CLASSPATH" -d "$work/classes" @"$work/sources"
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
native="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")"
for test_class in "${tests[@]}"; do
    mkdir -p "$work/$test_class"
    java -Xcheck:jni -Djava.library.path="$native" -cp "$work/classes:$FPS_TEST_CLASSPATH" \
        "com.shatteredpixel.shatteredpixeldungeon.scenes.$test_class" "$work/$test_class"
done
