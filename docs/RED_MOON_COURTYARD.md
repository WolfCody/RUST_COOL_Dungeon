# Red Moon Courtyard — Dzek, final boss

In the main campaign, floor 26 is the Red Moon Courtyard. Both stairways remain sealed until the duel is won. Floor 27 contains the original Amulet room. Old saves which already generated the former floor-26 Amulet room keep that room and their original route. The return journey through a cleared court does not respawn the boss.

Open **LAB → Red Moon** from the title screen to practice the same duel with the Berserk sword and 100 player HP, independent of the Wolf Live option. MENU returns to the title. LAB does not alter the campaign or its save.

## Encounter

- **100,000 HP**, three escalating phases (66,000 and 30,000 HP thresholds). Regeneration starts after 2.75 seconds without damage: 34, 46 and 58 HP/s.
- A mandatory 4.6-second disarm ritual after the opening dialogue: camera dolly, letterbox, rising red sigils, firearms/grenades/throwing weapons drawn into the wolf's spell and reduced to ash. The player cannot attack or move during the ritual.
- The duel lends the player a Berserk blade. Rust seals all firearm slots, reloads and thrown payloads from the opening dialogue until victory. Actual campaign firearms, grenades, bombs and missile weapons in carried gear and quickslots are removed at the cast. The separate fixed FPS arsenal is sealed rather than deleted from the game's hardcoded roster; its stowed ammo snapshot survives for the return journey. Melee items, quest items and drinkable potions are preserved. Healing outside the cinematic remains possible.
- Faster aim-triggered evasion (0.27 s lateral burst, cooldowns 1.55/1.325/1.1 s), movement prediction, rapid chain attacks, and an immediate guard against slow or stationary swings when the wolf has a ready defense. A committed attack or successful player parry still leaves an opening.
- Red curse (narrow directional line, Weakness), expanding red wave (area, Vulnerable), reactive counter and fast dash slash join the original four attacks. These attacks reuse existing Rust status/armor/parry resolution. Phase II also introduces the Scarlet Crown: a dangerous annulus from 2.1 to 5.6 metres that inflicts Cripple, with a safe inner zone and a safe outer zone. In phase III, the Phantom Crescent answers repeated parries and circle-strafing with a lateral feint followed by a committed, parryable blade cut. The warning and the contact geometry are deterministic.
- Original black_Wolf_Dzek body and Berserk sword textures; ten-matrix GPU palette, sixteen new procedural animation IDs (20–35) and bounded red-magic geometry in the existing additive GLES pass. The open 32×30 arena is unchanged.
- Twenty-two localized dialogue lines with choices, ritual captions, phase transitions, tactical remarks and endings, in Russian and English. Version-3 32-word Rust checkpoints preserve v2 encounters exactly and rescale unfinished v1 duels, requiring their ritual without respawning cleared fights.

## Verification

Run the workspace Cargo checks and `tools/test_fps_consumables.sh`. The latter includes `FpsRedMoonTest` and `FpsRedMoonFloorTest` for live JNI, cinematic packet, LAB isolation, enforced sword-only combat, actual inventory disarm, stairs, save restoration and legacy Amulet saves. FpsRedMoonHudTest checks localizations and layouts. Rust tests exercise a complete perfect-guard duel, defeat of an idle player, immune opening, aim evasion, instant counters, magic contacts and debuffs, regeneration, checkpoint replay, bounded FX and skinning.

On Android, enter LAB, inspect the dialogue and the sword grip, aim at the wolf while moving, defeat him using timed guards, exit and verify the campaign save. In a new campaign, progress from 25 to 26, save during combat, resume, win and descend to 27.
