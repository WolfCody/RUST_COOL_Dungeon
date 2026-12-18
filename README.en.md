# Dzek: Beneath the Red Moon

[Русский](README.md) · **English**

**A dungeon. A flashlight. No turns to wait for.**

**Dzek: Beneath the Red Moon** is a fan-made 3D reimagining of **Shattered Pixel Dungeon** by **DzekiWolf**. Play a real-time bodycam horror FPS: explore the dungeon by flashlight, return to Wolf Haven between runs, and face the Great Wolf beneath the Red Moon. The game is in **Android alpha**. Rust powers the simulation; Java and LibGDX still handle parts of the interface and rendering.

*Previously known as Rust Dungeon (RUST COOL Dungeon).*

**[Download the Android alpha](https://github.com/WolfCody/RUST_COOL_Dungeon/releases)** · [Android builds](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/workflows/android.yml?query=branch%3Amain0) · [Report a bug](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/new) · [DzekiWolf on YouTube](https://youtube.com/@dzekiwolf)

<p align="center">
  <img src="docs/media/cover.svg" alt="Dzek: Beneath the Red Moon by DzekiWolf — Android retro-horror FPS" width="1200">
</p>

## Gameplay screenshots

Screenshots from Android development builds. The interface may change.

[![Great Wolf Dzek with a sword standing in a red rune circle](docs/media/red-moon-dzek.webp)](docs/media/red-moon-dzek.webp)

*Great Wolf Dzek in Red Moon. A clean screenshot from LAB with the interface hidden.*

[![Berserk sword and a red moon over the courtyard](docs/media/berserk-red-moon.webp)](docs/media/berserk-red-moon.webp)

*Berserk under the red moon.*

[![3D Wolf Operator character model in inspection mode](docs/media/wolf-operator-studio.webp)](docs/media/wolf-operator-studio.webp)

*Wolf Operator in the model viewer.*

<details>
<summary>Four more screenshots from the alpha</summary>

[![A flashlight-lit stone corridor with mobile touch controls](docs/media/dungeon-flashlight-corridor.webp)](docs/media/dungeon-flashlight-corridor.webp)

*Flashlight beam in the dungeon, with the first-person touch HUD.*

[![A flashlight illuminates a stone wall and dungeon doorway](docs/media/dungeon-flashlight-doorway.webp)](docs/media/dungeon-flashlight-doorway.webp)

*Flashlight at a dungeon doorway.*

[![Stone corridor with touch controls and a diagnostic overlay](docs/media/alpha-dungeon-hud.webp)](docs/media/alpha-dungeon-hud.webp)

*Touch controls and the developer overlay in the dungeon.*

[![First-person view of the lift shaft and its controls](docs/media/alpha-lift-approach.webp)](docs/media/alpha-lift-approach.webp)

*Approaching the lift in 3D.*

</details>

<details>
<summary>Earlier screenshots (7)</summary>

[![The Berserk sword and touch HUD in a dark dungeon](docs/media/berserk-dungeon.webp)](docs/media/berserk-dungeon.webp)

*Berserk in the dungeon: first-person view and touch controls.*

[![A dark corridor with a lit doorway and first-person HUD](docs/media/bodycam-corridor.webp)](docs/media/bodycam-corridor.webp)

*Bodycam grain and pockets of light in tight corridors.*

[![Berserk in a stone courtyard under a night sky](docs/media/berserk-courtyard.webp)](docs/media/berserk-courtyard.webp)

*A courtyard at night. These screenshots are from development builds; the interface may change.*

[![Looking down a dark shaft between stone walls](docs/media/stone-shaft.webp)](docs/media/stone-shaft.webp)

*Stone shaft.*

[![A narrow corridor and the red-accented Dzek viewmodel](docs/media/dzek-corridor.webp)](docs/media/dzek-corridor.webp)

*Dzek in a narrow corridor.*

[![A stone corridor with the minimap in the top-right corner](docs/media/minimap-corridor.webp)](docs/media/minimap-corridor.webp)

*FPS minimap.*

[![A striped car in a parking yard at night](docs/media/night-parking.webp)](docs/media/night-parking.webp)

*Night parking yard.*

</details>

## Eclipse Fang

Switch once past Berserk in 3D to draw the tungsten katana, forged with 50% meteoric iron. Hold Slash for crossing cuts, aim a Thrust at one target, or time a perfect parry for a stronger riposte. Try the duel in **LAB → Red Moon**. Keep the Dwarf King's crown for an extra choice.

**Final phase music** — “Saiga Requiem” by [BaddySpring on Yandex Music](https://share.google/7pVshyd8mbwNUsBZP). The original loops “Under the Stone” and “Blood Meridian” accompany exploration and the opening phases of the duel.

## What's inside

- **First-person 3D.** Retro graphics, a bodycam-style camera, and touch and gyro aiming.
- **Real-time combat.** In FPS mode, movement, enemies, and player actions run continuously rather than waiting for turns.
- **Wolf Haven.** Explore the town between dungeon runs and throw darts from first person at the Howling Wolf tavern in development builds.
- **Wolf Engine.** Rust handles simulation, collision, and geometry preparation. Android and LibGDX still handle parts of the interface and renderer. The original campaign generator and saves haven't been fully migrated.

## Play the alpha

1. Open [Releases](https://github.com/WolfCody/RUST_COOL_Dungeon/releases) and choose a published alpha.
2. Under **Assets**, download the `.apk` and install it on Android.
3. If something breaks, [open an issue](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/new) with your build version, phone model, and steps to reproduce it.

## For developers

[Architecture and validation commands](docs/PROJECT_OVERVIEW.md) · [Build for Android](docs/compiling-for-android.md) · [Rust migration roadmap](docs/RUST_MIGRATION.md) · [Visual style guide](docs/VISUAL_STYLE_GUIDE.md)

## Credits and licensing

**Dzek: Beneath the Red Moon** is not an official version of Shattered Pixel Dungeon. The repository includes inherited material under GPL-3.0-or-later. Independent components may have different terms; the license in `standalone/` does not apply to the entire repository. [Licensing overview](docs/LICENSING_AND_CLEAN_REWRITE.md) · [Asset credits](docs/ASSET_ATTRIBUTION.md).
