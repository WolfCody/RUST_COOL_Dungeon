# 3D campaign consumable coverage

The list is a compatibility ledger, not a promise that every 2D item works in
3D. The standard randomized appearance tables belong to the saved campaign.
Do not assign an exotic or crafted item the standard identity of the potion
or scroll used in its recipe.

## Standard catalog (12 potions, 12 scrolls)

- **Drink:** Strength, Healing, Mind Vision, Frost, Liquid Flame, Toxic Gas,
  Haste, Invisibility, Levitation, Paralytic Gas, Purity, Experience.
- **Throw:** Frost, Liquid Flame, Toxic Gas, Levitation (confusion),
  Paralytic Gas and Purity have their 3D impact behavior. Strength, Healing,
  Mind Vision, Haste, Invisibility and Experience shatter without providing
  their drink effect. These six ordinary splashes do not identify the item.
- **Read on an item:** Upgrade, Identify, Remove Curse and Transmutation.
  Adjacent Tormented Spirits use the original Remove Curse reward instead
  of the item picker. Equipment mutations go through the campaign objects.
  A successful Upgrade or Remove Curse also clears native Degrade; canceled
  or rejected targets do not.
- **Read directly:** Recharging (actual wand chargers, not ammunition),
  Mirror Image, Teleportation, Lullaby, Magic Mapping, Rage, Retribution
  and Terror. Magic Mapping reveals the campaign floor and discoverable
  secret terrain persistently, while retaining the brief Rust scanner pulse.

Mirror Image places up to two one-HP copies near the hero. They pursue
nearby visible hostiles, investigate their last sighting, and regroup with
the hero when no enemy is present. Rust publishes their running and strike
poses; they deal two damage per hit. After their first
strike, they can divert actual enemy attacks and projectiles. Copies are
session-local and do not inherit the equipped 2D weapon's enchantments,
damage rolls or talent procs.

Rage beckons live hostiles and applies five seconds of Amok to visible ones.
Recognized hostile rivals take priority over the hero. Melee, magic bolts
and travelling projectiles can damage rivals or revealed Mirror Images.
Rival direct attacks use neutral
defense instead of incorrectly applying the hero's defense and status data.
World geometry blocks rival magic sight; exact actor-cell MagicBolt parity
and rival debuffs are not yet implemented. Legacy boss callbacks reconcile
an aggregated HP delta with the latest HP-changing attacker, not separate
per-attacker deltas from each fixed tick.

The Rust hands state owns the cast marker and the single-use receipt. Gear
and hero mutations are applied by the owner of those saved objects only after
the marker. Fixed-step 3D save state accepts older effect snapshots. Both
blades lower for the consumable animation without changing the active slot.
For a repeatable host run, use `bash tools/test_fps_consumables.sh`. Its
catalog matrix walks all 12 ordinary potions and all 12 ordinary scrolls
through the Java scene and Rust JNI, checking the animation marker, the exact
debit and identification. The dedicated upgrade regression also checks
equipped armor, wands, rings, canceled or removed stacks, and a real save
round-trip. Specific effect suites cover behavior beyond the catalog smoke
test. Android CI runs the same suite through `:core:testCampaignJni`.
These checks do not replace Android playtesting.

## Direct exotic catalog

- **Drink:** Stamina gives 1.5× movement for 100 seconds. The 3D timer
  refreshes without stacking, survives 3D save/restore, and is independent of
  ordinary Haste. Stamina has a direct typed receipt; its color is cosmetic.
- **Use on gear:** Mastery permanently lowers the strength requirement of an eligible weapon or armor by 2. The bottle is retained if canceled or if the target leaves inventory; already-mastered gear and Spirit Bow are excluded.
- **Drink:** Divine Inspiration offers a paused 3D tier picker and adds two
  permanent talent points to a chosen tier (available when that tier unlocks).
  Already boosted tiers are disabled. Canceling even an unidentified potion
  keeps the bottle and its label; only the confirmed drink identifies and
  debits it. The original saved talent tracker works in either mode.
- **Read on gear:** Enchantment offers three original campaign enchantments
  or glyphs for an eligible item. The choice applies after the regular 3D
  reading animation. Canceling either picker or losing the target retains
  the scroll. The original campaign item stores the enchantment; this does
  not port any remaining 2D-only combat procs to 3D.
- **Read:** Anti-Magic grants 20 seconds of magic immunity after the normal
  3D scroll animation. Native magic bolts and the corresponding negative
  effects are blocked; physical damage and ordinary healing are unchanged.
  Reading another scroll is blocked during immunity. Remaining time survives
  saves and campaign mode changes.
- **Read:** Divination reveals up to four unknown potion, scroll, and ring
  types using the original campaign knowledge selection. Its typed 450 ms
  receipt is independent of ordinary Identify; the original exotic/base
  knowledge link and randomized appearance labels are preserved.
- **Read:** Passage returns to the original region entrance through the real
  campaign transition, staying in 3D. Sealed floors, protected branches and
  ascension block the return as in 2D.
- **Read:** Foresight uses the original saved 400-turn buff and circular
  radius-eight search on cast and movement, revealing hidden doors/traps
  and mapping nearby cells. Its duration uses the 3D fixed-step clock.
- **Read:** Prismatic Image primes one durable reserve at the original
  level-based maximum HP. It projects only for nearby engaged enemies,
  prioritizes interception around the hero, chases and strikes through Rust,
  and takes real melee, bolt and projectile damage. When pressure subsides it
  returns its remaining HP to reserve. Reading another scroll replenishes
  the same reserve; no ordinary Mirror slot is used. Remaining HP survives
  save/floor changes and ordinary 2D reserve handoff. Active, empowered or
  Stasis-bound legacy 2D guardians are not converted or duplicated; casting
  is blocked with the scroll retained. Its deterministic native strike and
  defense do not execute 2D rings, armor glyphs, or the original death fade.
- **Read:** Metamorphosis opens a paused 3D picker for the hero's original
  class talents (not subclass or armor abilities), with one eligible
  replacement offered per other class. The rune marker preserves the old
  talent's slot and points and saves the replacement in the original
  campaign format. Canceling or invalidating the choice retains even an
  unknown scroll; it is revealed and spent only after a successful cast.
  Vision talents refresh campaign fog without invoking 2D auto-targeting.
- **Read:** Mystical Energy restores charges to uncursed equipped artifacts
  for 30 pulses, not to wands or firearms. Pending pulses are saved; a mode
  switch carries the remaining whole pulses through the original buff.
- **Crafted drink:** Aquatic Rejuvenation stores 150% of max HP as a finite reserve. The reserve heals only while injured and grounded on campaign water. NO_HEALING gives the same pharmacophobia response as ordinary Healing.
- **Crafted drink:** Arcane Armor grants `5 + hero level / 2` (integer)
  anti-magic armor with the original 79-second first decay and 80-second
  subsequent intervals. Only actual native enemy magic bolts and Psionic
  Blast backlash get this reduction; melee, physical projectiles, poison,
  and burning do not. Campaign-owned damage uses the original source
  whitelist through the mirrored buff, and the remaining phase survives
  save/load and 2D handoff. Other glyph reductions and boss AI parity are
  not supplied by this elixir.
- **Crafted drink:** Icy Touch grants 50 seconds of cold immunity and
  extinguishes a burning target on successful player melee hits. Hits
  apply the original three-second Chill and movement curve, adjusted for
  campaign resistance. It does not imbue firearm shots. The hero effect
  survives saves and mode changes; the brief enemy chill is session-local.
- **Crafted drink:** Might adds one permanent Strength and the original saved
  maximum-health boost, which decays over the next five level-ups. Current
  and maximum HP synchronize with Rust at the typed drink marker.
- **Crafted drink:** Feather Fall grants the original saved 50-turn protection. It ticks with the Rust simulation in 3D and the original landing spends 10 turns instead of applying chasm damage, bleeding or cripple.
- **Crafted drink:** Honeyed Healing cures and heals (or poisons under NO_HEALING), restores the original half-ration hunger value, and triggers food talents. Throwing it to tame a bee is still unsupported.
- **Drink:** Cleansing removes native and campaign debuffs, satisfies hunger
  and grants five seconds of immunity. The remaining duration carries across
  3D saves and mode changes. Thrown cleansing is still separate.
- **Drink:** Magical Sight clears blindness and protects against it for 50
  seconds, marks occluded contacts inside the 12-tile radius, and reveals
  discoverable campaign fog without uncovering traps or secret doors. The
  remaining duration survives saves and 2D/3D mode changes.
- **Drink:** Earthen Armor applies the original level-scaled potion Barkskin.
  Native melee and physical projectiles roll mitigation before Vulnerable;
  magic, poison and burning are not reduced. Its strength and time to the next
  decay survive saves and a return to 2D. Other campaign Barkskin sources
  retain their existing slots.
- **Drink:** Shielding creates a non-stacking Barrier worth 60% of maximum
  HP plus 10 at the confirmed use marker; under NO_HEALING it uses the
  original pharmacophobia outcome instead. Native hits and original trap
  damage share the pool. It decays on the fixed-step clock and persists
  across floor changes and saves. Throwing it is not supported.
- **Read:** Psionic Blast damages visible hostiles using their native current
  and maximum HP, adjusted by the original campaign resistances. Its own
  backlash decreases as more targets are hit, and applies weakness and
  blindness unless protected.

- **Read:** Siren's Song uses the 3D crosshair to select a living enemy
  in the active native roster. Walls and closed door panels block selection;
  cancelling or losing the original target retains the scroll. The typed
  450 ms cast permanently enthralls the actual actor if eligible, and grants
  the original loot and experience once. Rust simulates allied movement,
  attacks, and retaliation; the original saved buff preserves allegiance
  across scene changes. A conversion-immune foe and other visible foes
  receive a 10-second charm only if susceptible (damage shortens it). This
  temporary charm does not survive native session recreation. Neutral NPCs,
  off-roster mobs, and actor types outside the active native roster are not
  available as 3D targets; the ordinary 2D selection remains unchanged.

- **Read:** Challenge beckons hostiles to the caster and marks the original
  passable/avoid arena footprint in red. Rust applies the 0.67× damage
  factor before armor, and tracks 100 active seconds while the player
  remains inside. Saving on the same floor preserves the arena; leaving
  it or changing floors ends it. Cancelled/stale casts do not start an arena.

- **Throw:** No exotic throw effects are enabled. Unsupported items stay
  in the inventory and cannot resolve as the ordinary ingredient.

- **Read:** Dread uses a typed rune receipt. Visible hostile targets flee
  at twice their movement rate for up to 20 seconds; damage subtracts five
  seconds of panic. A target outside sight at least six cells away escapes,
  granting the original half XP via campaign destruction, with no death loot
  or FPS salvage. Dread-immune targets fall back to non-lethal Terror if
  eligible. Boss/quest protections are preserved. Active flight is mirrored
  to the original saved mob buff and can continue in 2D. Steering and sight
  use the current 3D simulation; this does not reproduce 2D tile pathfinding
  or apply to neutral NPCs excluded from the native hostile roster.

- **Corrosive Gas:** throwing the exotic bottle or deliberately drinking it
  releases corrosive gas at impact or at the player's tile. Its disjoint
  receipt uses the original Rust blob diffusion and Corrosion ramp, including
  depth-scaled strength, instead of Poison. Walls block diffusion, captured
  campaign gas/corrosion immunities apply, and Purity can clear reachable gas.
  The native cloud and damage-over-time are session-local; this does not
  import legacy blobs, persist native gas/Corrosion through mode changes,
  or run legacy trap/Well/pit and talent hooks for thrown potions.

## Separate catalog still to port

| Family | Items |
| --- | --- |
| 4 exotic potions | Dragon's Breath, Shrouding Fog, Snap Freeze, Storm Clouds |
| 6 brews | Aqua, Blizzard, Caustic, Infernal, Shocking, Unstable |
| 2 elixirs | Dragon's Blood, Toxic Essence |

For each exotic effect, extend
the disjoint direct catalog and check ordinary appearance, identification
and historical save compatibility. Permanent
equipment/talent and floor actions should reuse the existing campaign
authority, never invoke a turn-based window callback in the 3D simulation.
