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
- The original visible effect is a sprite zap with lightning sparks/flash. Hero deaths also invoke original badge and run-failure callbacks.

### Current Rust adapter

The visual kind remains **9** (DM machines). A separate existing five-integer campaign Mob record now uses combat profile **3** for the exact Java class name `DM100`; no visual ID, JNI record stride or 551-float output-state offset changed.

Rust profile 3 currently specifies:
- sight range 10 cells and a maximum attack range of 7 cells;
- one-second telegraph, 0.9-second recovery and a deterministic 7-damage placeholder;
- `EnemyAttackStyle::MagicBolt` outside the close-range melee fallback radius;
- a distinct `FpsDamageKind::EnemyMagicBolt` damage classification, retained through the authoritative Rust health/shield pipeline.

The Rust enemy brain uses its existing wall-occluded visibility snapshot before starting or completing the telegraph. Losing sight or changing the target cancels the pending wind-up. At close range the profile emits a melee-style attack event, preserving DM100's original melee fallback shape.

**Not yet ported:** the source's accuracy/hit RNG, the exact 3–10 damage distribution, electrical-specific resistances, exact Ballistica MAGIC_BOLT collision semantics, zap particles/audio/animation, death badges and original hero-failure callbacks. The deterministic 7 damage is a first real-time gameplay slice, not an assertion of full DM100 parity. The damage-kind metadata is groundwork for class-specific resistance and presentation adapters.

## Source-inspected next behavior families

| Original class | Original behavior observed | Current Rust state | Next migration |
|---|---|---|---|
| [Warlock.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Warlock.java) | One-second `MAGIC_BOLT` zap; 12–18 damage; 50% chance to apply Degrade to the Hero | Visual kind 17; currently generic close-range profile | Reuse ranged magic event, then add Degrade timer and original hit/damage RNG |
| [Shaman.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Shaman.java) | One-second `MAGIC_BOLT`; 6–15 damage; 50% variant debuff: Red=Weakness, Blue=Vulnerable, Purple=Hex | Visual kind 17; variant identity and debuffs are not separately transferred | Add stable subtype/ability IDs, ranged event and timed debuff effects |
| [Eye.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Eye.java) | Charges a `STOP_SOLID` beam for twice its attack delay, then sweeps the beam path; 4–6 turn cooldown; 30–50 damage per hit; destroys flammable cells; while charged, incoming damage is quartered | Visual kind 14; generic family profile, no charge state/beam/cooldown | Dedicated charged-beam state, path hit list, terrain events, cooldown and charged damage modifier |
| [Scorpio.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Scorpio.java) | Cannot use its attack adjacent; tests `Ballistica.PROJECTILE`; retreats while hunting; 30–40 damage; 50% chance to Cripple | Visual kind 13; generic short lunge profile, no retreat or projectile event | Projectile trajectory/collision event, keep-distance steering and Cripple duration |
| [DM200.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/DM200.java) | Vents ToxicGas along a `STOP_TARGET` path; 30-turn cooldown; can choose venting while pursuing | Visual kind 9; generic heavy melee profile | Gas area/field event, cooldown and path-to-terrain snapshot |
| [DM201.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/DM201.java) | Immovable unit; when threatened, creates CorrosiveGas at the target and adjacent cells; does not close distance or use the DM200 vent path | Visual kind 9; generic heavy melee profile | Stationary threat response, localized corrosive field and timed status effects |
| [Necromancer.java](../core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/actors/mobs/Necromancer.java) | Cannot attack directly; summons/teleports a NecroSkeleton, heals it or grants Adrenaline, and removes its owned skeleton on death | Visual kind 17; currently represented as a generic direct attacker | Summon ownership/identity, dynamic Rust actor registration, minion heal/buff events and death cleanup |

## Required Rust architecture before broad behavior parity

- Keep visual archetype IDs separate from gameplay ability/profile IDs. Different source classes can share one silhouette and still have completely different behavior.
- Keep unknown and modded classes on the generic fallback; do not drop them because no specialized profile exists.
- Retain the current five-field Java-to-Rust Mob initialization record until a deliberately versioned ABI change is required. The new DM100 profile uses an existing field value and does not widen the record.
- Keep damage source-kind metadata in `FpsDamageEvent`. Add resistance/weakness modifiers by damage class through the existing shared damage pipeline; do not fork health logic for each Mob.
- Add projectiles/beams/fields/summons as typed simulation events. Rendering and audio consume those events but never decide collisions or apply damage.
- Preserve the stable Java Mob reference order, 32-enemy safety bound and original `Mob.die(hero)` reward/death callbacks. Newly summoned or spawned mobs require explicit dynamic actor registration before they can be considered restored.
- Preserve original class-specific terrain and status effects via explicit event adapters or verified Rust equivalents. A generic damage event must not silently become a complete gas, poison, beam or summon implementation.

## Suggested implementation order

1. Complete DM100 accuracy/damage parity and visible lightning zap presentation on top of the current ranged attack event.
2. Generalize the event for Warlock and the three Shaman variants; add the corresponding timed debuffs.
3. Implement Scorpio projectile collision and retreat behavior.
4. Implement Eye's multi-target charged beam and DM200/DM201 gas fields.
5. Implement Necromancer's owned summon and healing/adrenaline behavior, including actor registration and death cleanup.
6. Port Tengu, Dwarf King, Yog and vault boss phases only after generic projectile/field/summon primitives have deterministic tests.

Each behavior slice needs Rust unit tests plus Java-source golden fixtures for timing, target selection, collision/LOS, damage classification, status duration, terrain changes and campaign death/loot synchronization.
