# Original Mob behavior inventory and Rust restoration plan

**Audit date:** 2026-12-10  
**Scope:** source-inspected ranged, beam, hazard and summoning behaviors that are not represented by the 23 visual archetypes alone.

This document separates three different kinds of progress:

1. **Visual registry:** the 77 scoped original Mob classes map to 23 low-poly procedural silhouette IDs.
2. **Combat profile:** Rust receives per-family tuning such as movement speed, collision radius, range, wind-up and damage.
3. **Behavior parity:** actual class-specific attacks, projectiles, terrain effects, status effects, summons, resistances, cooldowns and boss phases.

The first two are partly implemented. The third must be migrated and tested class-by-class. A visual ID or a family profile is not proof of behavior parity.

## First restored special attack: DM100 lightning bolt

### Original behavior observed in source

Source: [DM100.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/DM100.java)

- The class declares `TIME_TO_ZAP = 1f`.
- `canAttack` allows the normal adjacent attack or a line accepted by `Ballistica.MAGIC_BOLT`.
- `doAttack` falls back to the regular melee path when adjacent or when the magic-bolt path does not reach the target.
- Otherwise the DM100 spends one second on the zap, dispels invisibility and performs the original magical hit check.
- A successful zap rolls 3–10 damage and tags it with `LightningBolt`, allowing the original damage/resistance system to distinguish it from a melee hit.
- The normal adjacent melee fallback uses `damageRoll()` and therefore rolls 2–8 damage; it does not share the zap's 3–10 interval.
- The original visible effect is a sprite zap with lightning sparks/flash. Hero deaths also invoke original badge and run-failure callbacks.

### Current Rust adapter

The visual kind remains **9** (DM machines). A separate existing five-integer campaign Mob record now uses combat profile **3** for the exact Java class name `DM100`; no visual ID, JNI record stride or 551-float output-state offset changed.

Rust profile 3 currently specifies:
- sight range 10 cells and a maximum attack range of 7 cells;
- one-second telegraph and 0.9-second recovery;
- `attackSkill=11`, 2–8 melee damage and the original inclusive 3–10 `MAGIC_BOLT` damage interval;
- `EnemyAttackStyle::MagicBolt` outside the close-range melee fallback radius;
- a distinct `FpsDamageKind::EnemyMagicBolt` damage classification, retained through the authoritative Rust health/shield pipeline.

The Rust enemy brain uses its existing wall-occluded visibility snapshot before starting or completing the telegraph. Losing sight or changing the target cancels the pending wind-up. At close range the profile emits a melee-style attack event, preserving DM100's original melee fallback shape.

**Ported in PR #525:** the base `Char.hit` two-uniform-roll comparison for DM100, `attackSkill=11`, the 2x magic accuracy multiplier, the live Rust-backed Hero defense snapshot and no-riposte FPS adapter. The source's distinct 2–8 melee and 3–10 magic damage rolls are retained; misses consume no damage/status RNG and apply no damage.

**Completed in the current Ballistica slice:** the Java snapshot now transfers the exact `Level.solid`, `Level.passable` and `Level.avoid` arrays plus occupied cells for campaign actors that are not registered in Rust. The JNI signatures now consume those arrays in the same order as the Java declarations for both initial session creation and campaign reconciliation. Rust builds the live character-occupancy map from the player, active Rust mobs and the static campaign actor cells, then uses `dungeon_core::ballistics::Ballistica::build(..., MAGIC_BOLT)` to gate long-range caster wind-up/attack reach while preserving geometric sight. A blocked tile or intervening actor prevents the spell wind-up; close-range melee fallback remains separate.

**Still outstanding:** original campaign RNG sequence, `LightningBolt` damage-type/resistance handling, zap particles/audio/animation, death badges and original hero-failure callbacks. The deterministic per-enemy random stream is replay-stable but is not yet the original campaign RNG sequence. This remains partial DM100 parity.

## Source-inspected next behavior families

| Original class | Original behavior observed | Current Rust state | Next migration |
|---|---|---|---|
| [Warlock.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Warlock.java) | One-second `MAGIC_BOLT` zap; 12–18 damage; 50% chance to apply Degrade to the Hero | Visual kind 17 + ability profile 4; Rust uses ranged magic, source-shaped damage roll and a 30-second Degrade timer | Finish exact hit/LOS parity, spell presentation and weapon-upgrade Degrade behavior |
| [Shaman.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Shaman.java) | One-second `MAGIC_BOLT`; 6–15 damage; 50% variant debuff: Red=Weakness, Blue=Vulnerable, Purple=Hex | Visual kind 17 + profiles 5/6/7; subtype effects and timed Rust player debuffs are wired | Finish exact hit/LOS parity, spell presentation and campaign RNG parity |
| [Eye.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Eye.java) | Charges a `STOP_SOLID` beam for twice its attack delay, then sweeps the beam path; 4–6 turn cooldown; 30–50 damage per hit; destroys flammable cells; while charged, incoming damage is quartered | Visual kind 14; generic family profile, no charge state/beam/cooldown | Dedicated charged-beam state, path hit list, terrain events, cooldown and charged damage modifier |
| [Scorpio.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Scorpio.java) | Cannot attack adjacent; tests `Ballistica.PROJECTILE`; retreats while hunting; 30–40 damage; 50% chance to Cripple for 10 seconds | Profile 8; Rust keep-away steering and ranged projectiles; source damage range and Cripple chance are applied through collision events | Exact discrete tile-step `Ballistica.PROJECTILE` parity, source attack accuracy/RNG, projectile visuals/audio and campaign death/loot callbacks |
| [DM200.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/DM200.java) | Vents ToxicGas along a `STOP_TARGET` path; 30-turn cooldown; can choose venting while pursuing | Visual kind 9; generic heavy melee profile | Gas area/field event, cooldown and path-to-terrain snapshot |
| [DM201.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/DM201.java) | Immovable unit; when threatened, creates CorrosiveGas at the target and adjacent cells; does not close distance or use the DM200 vent path | Visual kind 9; generic heavy melee profile | Stationary threat response, localized corrosive field and timed status effects |
| [Necromancer.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Necromancer.java) | Cannot attack directly; summons/teleports a NecroSkeleton, heals it or grants Adrenaline, and removes its owned skeleton on death | Visual kind 17; currently represented as a generic direct attacker | Summon ownership/identity, dynamic Rust actor registration, minion heal/buff events and death cleanup |

## Shaman and Warlock ability slice added on 2026-12-12

The five-integer campaign Mob record remains unchanged. The existing combat-profile slot now carries ability IDs 4–7 for Warlock, Red Shaman, Blue Shaman and Purple Shaman; visual kind 17 remains their shared low-poly silhouette and the generic profile remains the fallback for other members of this family.

Rust now models the source's one-second ranged attack wind-up and triangular inclusive damage ranges using the same two-uniform average as Java `Random.NormalIntRange`:
- Warlock: 12–18 damage and a 50% Degrade roll; the current close-range fallback also rolls 12–18.
- Shaman: 6–15 ranged damage and a 50% variant debuff; the close-range fallback rolls 5–10.
- Red, Blue and Purple variants map to Weakness, Vulnerable and Hex respectively.
- Per-enemy random streams are seeded from stable actor IDs, so an identical simulation replay reproduces damage and status rolls without depending on the Android global RNG call order.

The FPS runtime owns five real-time debuff timers, including Cripple's movement reduction. Weakness reduces operator firearm damage using the legacy 0.67 multiplier and Java rounding; Vulnerable increases subsequent incoming enemy damage by 1.33 through the shared damage pipeline; Hex increases projectile spread to represent the source's reduced hit accuracy. The timers are carried through the existing output state and shown on the FPS HUD. Weakness/Vulnerable last 20 real-time seconds; Hex/Degrade last 30.

**Known parity gaps:** Campaign Hero Weakness, Vulnerable, Hex, Degrade and Cripple timers are now snapshotted on FPS entry and restored into the five-slot Rust real-time status clock; remaining Rust durations continue to be reattached through the original `Buff.prolong` path on exit. Degrade remains tracked rather than applying weapon upgrade-level loss during FPS because the equipment snapshot does not contain campaign weapon upgrade levels. Exact Java hit RNG, source-class spell-path collision, visible zap projectile/particles/audio, and shared campaign RNG sequencing remain to be ported. This entry bridge covers only the five supported effects; other campaign buffs and the full turn-based scheduler remain outside the FPS adapter. These profiles are a gameplay slice, not full source-class parity.

## Required Rust architecture before broad behavior parity

- Keep visual archetype IDs separate from gameplay ability/profile IDs. Different source classes can share one silhouette and still have completely different behavior.
- Keep unknown and modded classes on the generic fallback; do not drop them because no specialized profile exists.
- Retain the current five-field Java-to-Rust Mob initialization record until a deliberately versioned ABI change is required. DM100, Warlock and Shaman ability profiles reuse the existing profile field and do not widen the record.
- Keep damage source-kind metadata in `FpsDamageEvent`. Add resistance/weakness modifiers by damage class through the existing shared damage pipeline; do not fork health logic for each Mob.
- Add projectiles/beams/fields/summons as typed simulation events. Rendering and audio consume those events but never decide collisions or apply damage.
- Preserve the stable Java Mob reference order, 32-enemy safety bound and original `Mob.die(hero)` reward/death callbacks. Newly summoned or spawned mobs require explicit dynamic actor registration before they can be considered restored.
- Preserve original class-specific terrain and status effects via explicit event adapters or verified Rust equivalents. A generic damage event must not silently become a complete gas, poison, beam or summon implementation.

## Suggested implementation order

1. Complete DM100 `Ballistica.MAGIC_BOLT` tile-path/collision parity, remaining `Char.hit` modifiers and campaign RNG; then add `LightningBolt` resistance/type, visible zap presentation/audio and original death/badge callbacks.
2. Finish Shaman/Warlock source parity: MAGIC_BOLT path collision and visible zap/audio, exact hit rolls and campaign RNG integration, and Degrade's item-upgrade reduction once upgrade levels are part of the Rust snapshot.
3. Complete Scorpio source parity: exact tile-step `Ballistica.PROJECTILE` collision, source attack accuracy/RNG and projectile visuals/audio.
4. Implement Eye's multi-target charged beam and DM200/DM201 gas fields.
5. Implement Necromancer's owned summon and healing/adrenaline behavior, including actor registration and death cleanup.
6. Port Tengu, Dwarf King, Yog and vault boss phases only after generic projectile/field/summon primitives have deterministic tests.

Each behavior slice needs Rust unit tests plus Java-source golden fixtures for timing, target selection, collision/LOS, damage classification, status duration, terrain changes and campaign death/loot synchronization.


## Scorpio Rust combat slice added on 2026-12-12

The existing five-integer campaign Mob record is unchanged. `FpsLevelSnapshot.enemyProfile` assigns gameplay profile 8 only to the exact `Scorpio` class, ahead of the generic high-HP profile. Rust now gives this profile keep-away movement while hunting, rejects projectile wind-up at melee distance, rolls the source 30–40 damage range and 50% Cripple chance, and advances a separately owned hostile projectile through the existing wall/actor collision system. Damage and the 10-second Cripple timer are applied only when the projectile reaches the player hitbox; the timer is exported through a trailing frame-state slot and restored to the Java Hero when leaving FPS mode.

This slice does not claim exact `Ballistica.PROJECTILE` parity: the continuous 3D segment uses Rust grid-height obstruction sampling and cylinder hitboxes, not the original discrete tile path. Source attack accuracy/RNG parity and Scorpio projectile presentation/audio remain outstanding.

### Scorpio profile validation correction — 2026-12-12

PR #521 fixes a separate JNI integration defect: both initial FPS enemy creation and campaign enemy reconciliation previously rejected profile IDs above 7, even though the exact `Scorpio` class already emitted profile 8 and Rust already defined its combat configuration. A shared validator now accepts the supported range 0..=8 in both paths. A regression test checks the bound and Scorpio's projectile, 30–40 damage, 50% Cripple chance and keep-away configuration. This does not change the five-integer Mob record or claim additional Scorpio behavior parity.


## DM100 base hit/defense parity added — 2026-12-12

PR #525 (`feat(fps): port DM100 source accuracy roll`) is merged to `main0` as `10699344e453f04e1b66e58ae9f9884f3caa73d1`.

- The Android adapter obtains a live `Hero.fpsDefenseSkill()` snapshot through the existing Rust-backed defense formula. It does not schedule the turn-based ParryTracker riposte from the FPS loop.
- Rust ports the base two-uniform-roll hit comparison for explicit `attack_skill` profiles. DM100 uses `attackSkill=11`; `MAGIC_BOLT` doubles attack accuracy, while adjacent melee uses the normal multiplier.
- DM100 damage remains source-distinct: 2–8 melee and 3–10 magic bolt. A miss produces no damage/status application and consumes no damage/status RNG.
- Regression coverage includes zero-defense hit, infinite-evasion miss, live defense propagation, magic-vs-melee accuracy multiplier and adjacent melee damage range.
- Rust workflow #1325 and Android workflow #1231 passed. Post-merge mainline Rust workflow #1331 passed; Android workflow #1238 was still running at this update.

This is not full DM100 parity. Exact discrete `Ballistica.MAGIC_BOLT` collision, the remaining `Char.hit` modifiers, campaign RNG sequence, electrical resistance/type, zap visuals/audio and original death/badge callbacks remain outstanding.

## Char.hit roll modifier bridge added on 2026-12-12

The Rust FPS hit check now receives the original campaign multipliers on both sides of the two-uniform-roll comparison, without changing the existing five-integer Mob snapshot or 551-float render-state ABI:

- `Char.fpsAccuracyRollMultiplier()` snapshots Bless (1.25), Hex (0.8), Daze (0.5), every `ChampionEnemy.evasionAndAccuracyFactor()`, Ascension's class modifier and the Hero's BLESS talent bonus for allies.
- `Hero.fpsDefenseRollMultiplier()` adds the current `FerretTuft.evasionMultiplier()` to the same defender-side effects.
- `FpsLevelSnapshot` transfers one attacker multiplier per original Mob in the exact stable `enemyRefs` order. The live Hero defense multiplier is transferred separately each frame.
- Rust still draws attack and defense rolls in the source order, then applies the respective multipliers. Infinite-evasion short-circuiting remains before either random draw; misses still consume no damage/status RNG.
- The JNI change is limited to the existing `nativeStep` input; campaign Mob record stride, output-state offsets, visual archetypes and campaign RNG ownership are unchanged.

Regression coverage checks exact multiplier application without changing the two-draw RNG progression, rejects non-finite modifiers, and verifies the DM100 Ascension factor changes a deterministic miss into a hit.

**Remaining parity gap:** Rust still uses a stable per-enemy random stream rather than the original campaign-wide Java RNG sequence. This slice completes the `Char.hit` multiplier math, not full campaign RNG parity.
