# Red Moon Courtyard — Dzek, final boss

In the main campaign, floor 26 is the Red Moon Courtyard. Both stairways remain sealed until the duel is won or Dzek grants safe passage. Dzek now bestows the Amulet at the end of the duel on floor 26. Floor 27 remains compatible with old saves and is a fallback for a full backpack; it does not generate a duplicate Amulet after the gift. Old saves which already generated the former floor-26 Amulet room keep that room and their original route. The return journey through a cleared court does not respawn the boss.

Open **LAB → Red Moon** from the title screen to practice the same duel with the Berserk sword and 100 player HP, independent of the Wolf Live option. MENU returns to the title. LAB does not alter the campaign or its save.

## Encounter

- **100,000 HP**, four escalating phases (66,000, 30,000 and 15,000 HP thresholds). Regeneration starts after 2.75 seconds without damage in phases I–III: 43, 58 and 73 HP/s. The final bell disables regeneration; phase IV improves decisions, not damage or armor.
- A mandatory 4.6-second disarm ritual after the opening dialogue: camera dolly, letterbox, rising red sigils, firearms/grenades/throwing weapons/wands drawn into the wolf's spell and reduced to ash. The player cannot attack or move during the ritual.
- The duel offers a borrowed Berserk blade, or the operator may keep their own personal blade at the opening audience (the Wolf can keep the paired Klyki). Eclipse Fang is the katana option for its specialist. The original weapon choice remains checkpointed. Rust seals all firearm slots, reloads and thrown payloads from the opening dialogue until victory. Actual campaign firearms, grenades, bombs, missile weapons and wands (including wands embedded in a mage staff; the melee staff itself survives) in carried gear and quickslots are removed at the cast. The separate fixed FPS arsenal is sealed rather than deleted from the game's hardcoded roster; its stowed ammo snapshot survives for the return journey. Melee items, quest items and drinkable potions are preserved. Healing outside the cinematic remains possible.
- Explicit immunity to all generic status effects and non-blade damage. Close circle-strafing triggers a fast, 3.15 m radial reprisal, while directional windups track until late commitment. Faster aim-triggered evasion (0.27 s lateral burst, cooldowns 1.55/1.325/1.1 s), movement prediction, rapid chain attacks, and an immediate guard against slow or stationary swings when the wolf has a ready defense. A committed attack or successful player parry still leaves an opening.
- Red curse (narrow directional line, Weakness), expanding red wave (area, Vulnerable), reactive counter and fast dash slash join the original four attacks. These attacks reuse existing Rust status/armor/parry resolution. Phase II also introduces the Scarlet Crown: a dangerous annulus from 2.1 to 5.6 metres that inflicts Cripple, with a safe inner zone and a safe outer zone. In phase III, the Phantom Crescent answers repeated parries and circle-strafing with a lateral feint followed by a committed, parryable blade cut. The warning and the contact geometry are deterministic.
- Original black_Wolf_Dzek body with fitted black meteorite armor and crimson trim, and Berserk sword textures; ten-matrix GPU palette, procedural animations for the ritual, attacks and endings and bounded red-magic geometry in the existing additive GLES pass. The open 32×30 arena is unchanged.
- Thirty-three localized dialogue lines with choices, ritual captions, phase transitions, tactical remarks and endings, in Russian and English. Version-11 32-word Rust checkpoints preserve v2–v10 encounters and rescale unfinished v1 duels, requiring their ritual without respawning cleared fights.

- The knight kneels, extends the Amulet in a spell, and waits indefinitely for the player's choice. Accepting bestows the real campaign Amulet (existing victory/ascension flow). Alternatively a carried Scroll of Remove Curse is consumed once to break his oath: white-gold light, a rising and bowing pose, and a separate farewell. LAB has a virtual scroll and no campaign reward. All ending clocks and choices are native and checkpointed. A full bag keeps floor 27 as the fallback.

## Eclipse Fang and the Great Wolf

The katana uses the JackBlade hilt, paw rig and atlas with a narrower curved blade, bright bevel and crimson spine. Its two diagonals alternate on held attack (19 damage per target within 2 m). Thrust hits the nearest target in a narrow arc at up to 2.45 m for 46 damage. A parry answers with 44 damage, or 82 in the perfect window. Slot 7 shares the four-finger sword controls and adds no ammo words.

From phase II, Dzek can lead a retreat or strafe with three parallel claw lanes. He locks direction after 45% of the warning. The gaps remain safe. In phase III, a repeated guard after Phantom Crescent can draw a delayed Moonfall. Leave the 3.65 m ring or parry on landing. The three lanes score a single magic hit and the landing scores a single physical hit.

### Secret ending (spoilers)

Carry the unused King's Crown in the backpack to the first greeting. Choose **Show the crown** and **Give the crown**. Backing out costs nothing. The three shots follow the saved boss clock for 8.8 seconds. Dzek spares the operator, leaves all ordnance intact, unlocks the stairs and grants 1,000,000 gold plus the usual Amulet. The existing full-pack fallback still applies. This does not recruit the freed knight. LAB simulates the crown without touching the campaign.

## Final-bell movement and decision polish

The final phase uses the six most recent resolved exchanges consistently for
movement prediction, escape weighting and two-contact forecasts, including the
actual three-move combo cap against habitual parries. Earlier phases retain the
three-observation decision policy. Near the court walls and corners, Dzek's
movement projects onto a legal point outside the player's separation circle
instead of pushing away and then clamping back into the player. Both the actual
movement and the forecast use the same bounded geometry. No additional save
words, HP, damage, regeneration, faster attacks or hidden invulnerability.

## Dual-blade pressure in phases III–IV

Dzek now evaluates recent resolved guards, wards, retreats and movement while
selecting a combo. Repeated early guards draw delayed overheads or the new
**Double Crescent**: a two-blade frontal sweep with a 3.45-unit warning sector.
The same sector is used by the simulation and the ground effect. A held or
mistimed guard can break on contact, while a precisely timed deflection or
leaving the marked area remains a valid response. The red warning text changes
with the phase. Pursuit, cross-seals and radial sweeps can follow different
openings instead of repeating the same clockwise pattern. The phase thresholds,
maximum HP and existing saves are preserved.

## Verification

Run the workspace Cargo checks and `tools/test_fps_consumables.sh`. The latter includes `FpsRedMoonTest` and `FpsRedMoonFloorTest` for live JNI, cinematic packet, LAB isolation, enforced sword-only combat, actual inventory disarm, stairs, save restoration and legacy Amulet saves. FpsRedMoonHudTest checks localizations and layouts. Rust tests exercise a complete perfect-guard duel, defeat of an idle player, immune opening, aim evasion, instant counters, magic contacts and debuffs, regeneration, checkpoint replay, bounded FX and skinning.

On Android, enter LAB, inspect the dialogue and the sword grip, aim at the wolf while moving, defeat him using timed guards, exit and verify the campaign save. In a new campaign, progress from 25 to 26, save during combat, resume, win and descend to 27.

### Clean screenshots in LAB

Tap the camera button at the bottom of the Red Moon LAB screen. The game
renders a one-off high-resolution PNG of the current 3D frame before any HUD,
dialogue, credits or developer overlay. The bodycam look and visible 3D models
remain. Choose **Share** to open the Android sharesheet, or **Save** for
Downloads on Android 10+, or the system file picker on older Android.
No storage permission or campaign save is needed.
