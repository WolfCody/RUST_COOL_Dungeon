# Red Moon Courtyard — Dzek, final boss

In the main campaign, floor 26 is the Red Moon Courtyard. Both stairways remain sealed until the duel is won. Floor 27 contains the original Amulet room. Old saves which already generated the former floor-26 Amulet room keep that room and their original route. The return journey through a cleared court does not respawn the boss.

Open **LAB → Red Moon** from the title screen to practice the same duel with the Berserk sword and 100 player HP, independent of the Wolf Live option. MENU returns to the title. LAB does not alter the campaign or its save.

## Encounter

- 10,000 HP, three escalating phases (6,600 and 3,000 HP thresholds).
- Regeneration after 3.5 seconds without damage: 20, 28 and 36 HP/s.
- Uses the real aiming ray and body hit cylinder to evade, with a 0.35 s lateral burst and cooldowns of 1.9, 1.65 and 1.4 s. Committed attacks and stagger remain punishable.
- Tracks movement and repeated parries; selects sweeps, overhead strikes, thrusts and spinning attacks. Attack warnings and recovery create counterplay.
- Existing firearm and Berserk hit resolution feed the same Rust damage state. Ordinary weapon damage is multiplied by eight for this encounter; guarding and dodging reduce damage. A skilled player can win with the sword alone.
- Original black_Wolf_Dzek body and Berserk sword textures; ten-matrix GPU palette, twenty procedural pose IDs, arm IK, lunar light and attack glow. The seven black monoliths, sky shell and ash court remain.
- Two dialogue choices, three end lines, localized Russian and English HUD. Choices and combat state are retained in a versioned 32-word Rust checkpoint on the campaign floor.

## Verification

Run the workspace Cargo checks and `tools/test_fps_consumables.sh`. The latter includes `FpsRedMoonTest` and `FpsRedMoonFloorTest` for live JNI, LAB isolation, stairs, save restoration and legacy Amulet saves. Rust tests exercise a complete perfect-guard duel, hitscan and lethal shotgun volleys, aim evasion, regeneration, attack timing, checkpoint replay and skinning.

On Android, enter LAB, inspect the dialogue and the sword grip, aim at the wolf while moving, defeat him using timed guards, exit and verify the campaign save. In a new campaign, progress from 25 to 26, save during combat, resume, win and descend to 27.
