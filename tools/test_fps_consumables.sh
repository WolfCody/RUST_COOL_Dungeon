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
    FpsContainerMeshTest
    FpsSnapshotReuseTest
    FpsRedMoonTest
    FpsRedMoonHudTest
    FpsRedMoonFloorTest
    FpsDoorFractureCampaignTest
    FpsBossIntroTest
    FpsTownArcadeTest
    FpsDreadScrollTest
    FpsCorrosiveGasPotionTest
    FpsTavernWheelTest
)
find core/src/main/java SPD-classes/src/main/java \
    -path '*/src/main/java/*' -name '*.java' \
    | grep -vE '/android/' > "$work/sources"
for test_class in FpsCatalystPickupTest "${tests[@]}"; do
    printf '%s\n' "tools/$test_class.java" >> "$work/sources"
done
mkdir -p "$work/classes"
javac -encoding UTF-8 -cp "$FPS_TEST_CLASSPATH" -d "$work/classes" @"$work/sources"
if [[ "${FPS_TEST_PUBLIC_ALPHA_ONLY:-}" == "1" ]]; then
    cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --features public-alpha --lib
    native="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")"
    # Exact host JNI binary must not export test arenas, DEV/inspection or training entry points.
    nm -D --defined-only "$native/libdungeon_android.so" > "$work/symbols"
    if grep -Eq 'RustFpsBridge_native(CreateV2|CreateRedMoon|CreateGunTest|GunTestFrame|DevGrant|DevPreview|DzekInspect|DzekFly|DzekBody)$' "$work/symbols"; then
        echo "Public JNI exports a developer entry point" >&2
        exit 1
    fi
    mkdir -p "$work/publicAlpha"
    java -Xcheck:jni -Djava.library.path="$native" -cp "$work/classes:$FPS_TEST_CLASSPATH" \
        com.shatteredpixel.shatteredpixeldungeon.scenes.FpsTitleNavigationTest "$work/publicAlpha" --public-alpha
    mkdir -p "$work/publicWood"
    java -Xcheck:jni -Djava.library.path="$native" -cp "$work/classes:$FPS_TEST_CLASSPATH" \
        com.shatteredpixel.shatteredpixeldungeon.scenes.FpsDoorFractureCampaignTest "$work/publicWood" --public-alpha
    exit
fi
cargo build --locked --manifest-path rust/Cargo.toml -p dungeon-android --lib
native="$(realpath "${CARGO_TARGET_DIR:-rust/target}/debug")"
for test_class in "${tests[@]}"; do
    mkdir -p "$work/$test_class"
    java -Xcheck:jni -Djava.library.path="$native" -cp "$work/classes:$FPS_TEST_CLASSPATH" \
        "com.shatteredpixel.shatteredpixeldungeon.scenes.$test_class" "$work/$test_class"
done
