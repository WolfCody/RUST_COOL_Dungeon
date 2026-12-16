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
- **Read directly:** Recharging (actual wand chargers, not ammunition),
  Teleportation, Lullaby, Magic Mapping, Retribution and Terror.
- **Not yet implemented:** Mirror Image and Rage. Leaving them unconsumed
  is intentional. Do not substitute an inert summon or a roar for actual
  targeting, damage and aggro diversion.

The Rust hands state owns the cast marker and the single-use receipt. Gear
and hero mutations are applied by the owner of those saved objects only after
the marker. Fixed-step 3D save state accepts older effect snapshots. Both
blades lower for the consumable animation without changing the active slot.
Tests cover the host/native boundary but do not replace Android playtesting.

## Direct exotic catalog

- **Drink:** Stamina gives 1.5× movement for 100 seconds. The 3D timer
  refreshes without stacking, survives 3D save/restore, and is independent of
  ordinary Haste. Stamina has a direct typed receipt; its color is cosmetic.
- **Throw:** No exotic throw effects are enabled. Unsupported items stay
  in the inventory and cannot resolve as the ordinary ingredient.

## Separate catalog still to port

| Family | Items |
| --- | --- |
| 11 exotic potions | Cleansing, Corrosive Gas, Divine Inspiration, Dragon's Breath, Earthen Armor, Magical Sight, Mastery, Shielding, Shrouding Fog, Snap Freeze, Storm Clouds |
| 12 exotic scrolls | Anti-Magic, Challenge, Dread, Divination, Enchantment, Foresight, Metamorphosis, Mystical Energy, Passage, Prismatic Image, Psionic Blast, Siren's Song |
| 6 brews | Aqua, Blizzard, Caustic, Infernal, Shocking, Unstable |
| 8 elixirs | Aquatic Rejuvenation, Arcane Armor, Dragon's Blood, Feather Fall, Honeyed Healing, Icy Touch, Might, Toxic Essence |

For the next combat slice, share a native target descriptor across hostile
and allied actors before enabling Mirror Image or Rage. Handle both melee
and projectiles, keep hostility/visibility checks and stable target order,
and run original death/loot handling only for original mobs. For each exotic effect, extend the disjoint direct catalog and test that
ordinary appearance, identification and historical save payloads still work. Permanent
equipment/talent and floor actions should reuse the existing campaign
authority, never invoke a turn-based window callback in the 3D simulation.
