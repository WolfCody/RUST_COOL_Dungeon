# Original Mob Class to FPS Visual Archetype Coverage

**Audit date:** 2026-12-10  
**Source branch at audit:** `main0`  
**Mapping source:** `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/fps/FpsLevelSnapshot.java`, method `enemyVisualKind(Mob)`.

## Scope and result

The source tree contains 96 Java files under `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/` at the time of this audit:

- 77 non-NPC Mob source-file entries outside the `npcs/` subdirectory, forming the ordinary/variant/quest/boss candidate inventory.
- 16 files under `npcs/`, which represent NPCs, allies or special vault actors rather than the ordinary-enemy class inventory. Runtime selection still checks `Char.Alignment.ENEMY`; the package path alone is not the runtime selector.
- 3 base/tool source files excluded from the candidate inventory: `Mob`, `MobSpawner` and `DelayedRockFall`.

**All 77 non-NPC top-level source-file candidate entries are explicitly covered by the current 23 visual IDs.** In addition, the three concrete nested variants `Shaman.RedShaman`, `Shaman.BlueShaman` and `Shaman.PurpleShaman` are explicitly mapped to visual kind 17. They live in `Shaman.java` rather than separate source files, so they were not separate rows in the 77-file inventory. Unknown, modded or future classes still fall back to visual kind 0.

This is a source-name/visual-registry coverage result only. It does not prove every actor is spawned, selected into a particular session, rendered at all times or behaviorally restored.

## Class registry

| Visual ID | Family | Source classes | Count |
|---:|---|---|---:|
| 1 | Rats and rat variants | `Albino`, `FetidRat`, `Rat`, `VaultRat` | 4 |
| 2 | Snake | `Snake` | 1 |
| 3 | Gnolls | `Gnoll`, `GnollExile`, `GnollGeomancer`, `GnollGuard`, `GnollSapper`, `GnollTrickster` | 6 |
| 4 | Crabs | `Crab`, `GreatCrab`, `HermitCrab` | 3 |
| 5 | Bats | `Bat` | 1 |
| 6 | Bees | `Bee` | 1 |
| 7 | Brutes, statues and golems | `ArmoredBrute`, `ArmoredStatue`, `Brute`, `Golem`, `VaultGolem` | 5 |
| 8 | Undead | `Ghoul`, `Skeleton`, `VaultGhoul`, `VaultSkeleton`, `Wraith` | 5 |
| 9 | DM machines | `DM100`, `DM200`, `DM201`, `DM300`, `VaultDM100`, `VaultDM200` | 6 |
| 10 | Slimes, Goo and acidic/fungal core | `Acidic`, `CausticSlime`, `FungalCore`, `Goo`, `Slime` | 5 |
| 11 | Mimics | `CrystalMimic`, `EbonyMimic`, `GoldenMimic`, `Mimic` | 4 |
| 12 | Piranhas | `PhantomPiranha`, `Piranha` | 2 |
| 13 | Scorpions | `Scorpio` | 1 |
| 14 | Floating eyes and wisps | `CrystalWisp`, `Eye` | 2 |
| 15 | Thieves and bandits | `Bandit`, `Thief` | 2 |
| 16 | Elementals | `Elemental`, `VaultBossElemental`, `VaultElemental` | 3 |
| 17 | Necromancers, shamans and warlocks | `Necromancer`, `Shaman`, `SpectralNecromancer`, `VaultShaman`, `Warlock` | 5 |
| 18 | Elite humanoids | `Guard`, `Monk`, `Senior`, `Succubus` | 4 |
| 19 | Fungal and rot creatures | `FungalSentry`, `FungalSpinner`, `RotHeart`, `RotLasher` | 4 |
| 20 | Crystal guardians and statues | `CrystalGuardian`, `CrystalSpire`, `Pylon`, `Statue` | 4 |
| 21 | Demons and tormented spirits | `DemonSpawner`, `RipperDemon`, `TormentedSpirit` | 3 |
| 22 | Named bosses | `DwarfKing`, `Tengu`, `YogDzewa`, `YogFist` | 4 |
| 23 | Swarms and spinners | `Spinner`, `Swarm` | 2 |
| | **Total** | **77 source-file entries** | **77** |

## What is and is not restored

### Verified by source inspection

- The Java adapter has an explicit simple-class-name mapping for the top-level class entries listed above, plus the three nested concrete Shaman variants noted in the scope section.
- The Rust/renderer side accepts visual IDs 0 through 23.
- Kind 0 remains the generic fallback for unknown classes.
- The scene has distinct procedural low-poly silhouette branches for the 23 nonzero IDs.
- The source audit counts classes, not runtime instances.

### Not implied by this table

A visual family is not an individual enemy model or complete implementation of its original game behavior. In particular:

- Many source classes share one procedural low-poly proxy silhouette.
- Current family movement/attack tuning is coarse (balanced/default, fast and heavy categories).
- Unique enemy attack patterns, projectiles, ranged AI, summoning, status effects, immunities/resistances, phase changes, boss arena mechanics and death scripts are not all ported.
- Unique imported 3D models, skeleton rigs and animation for each class are not present.
- The FPS snapshot transfers at most 32 living enemy actors, selected by proximity. The campaign still owns unselected actors.
- The existing actor-reference ordering is part of the synchronization contract. Preserve it when changing snapshot contents.

Do not describe all original mobs as "fully restored" until their gameplay and campaign effects are migrated and tested class-by-class.

## Recommended next implementation order

1. Create a behavior inventory for each class: movement type/speed, detection, target choice, melee/ranged attack, wind-up, cooldown, damage, status effects, summons, immunities, loot and death callback.
2. Add stable explicit IDs/metadata rather than treating simple class names as the long-term registry ABI. Keep kind 0 for unknown content.
3. Extend `EnemyConfig` and the Rust enemy brain with cohesive behavior families and special ability events.
4. Add Java/Rust golden fixtures for each behavior family, then for every named boss/variant with non-default mechanics.
5. Keep gameplay and visual work independently testable. Improve unique silhouettes and animations without counting them as behavioral migration.
6. Verify original actor synchronization, XP, loot, badges and death hooks in a real seeded campaign.
7. Re-run this source inventory whenever upstream/mod content adds, removes or renames Mob classes.

## Related architecture documents

- [Project context and continuation guide](PROJECT_CONTEXT_AND_CONTINUATION.md)
- [Seed-preserving 3D levels](SEED_PRESERVATION_AND_3D_LEVELS.md)
- [Rust migration roadmap](RUST_MIGRATION.md)
