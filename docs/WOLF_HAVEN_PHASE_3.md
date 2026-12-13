# Wolf Haven 3.0 — Living Town and FPS roadmap

Owner approved the concepts on 2026-12-13. Implementation is incremental; do not mark a feature complete until Rust/Android CI and device tests confirm it.

## Increment A — Town services (this PR)
- Medic: town-only 20 HP / 30 gold or 40 HP / 50 gold; no charge when full; disabled by NO_HEALING. FPS uses the authoritative native heal callback.
- Innkeeper: meal for 20 gold (180 hunger), rest and meal for 45 gold (up to 20 HP and 180 hunger). NO_FOOD reduces food by three, NO_HEALING disables the HP component. No free services.
- Quartermaster: 8 stored stacks per run, whole-stack transfer for ordinary food/potions/scrolls/medkits from the main backpack. Retain original item identity and quantity; never remove from storage on failed retrieval. Existing town saves retain their maps and acquire service NPCs only on unoccupied floor cells. Storage is per saved surface level; never account-global.
- Contract clerk: depth milestones 5/10/15/20/25 and kill milestones 10/30/60, claimed separately once per run. Explicitly exploration, not boss-kill rewards. Existing runs can claim achieved milestones.
- Localized shared 2D/FPS menus; no regeneration of old towns. NPCs reuse current neutral merchant sprites. Prices are initial tuning decisions, not final balance.

## Increment B — City art and amenities
- Real table, chair, counter, shelf, bed and crate geometry (Rust mesh materials, not flat floor sprites), seated residents, visible signs for market/clinic/inn/archive/warehouse, lanterns, outdoor sky, courtyard ambience.
- Weapon merchant and training room: prototype fictional game weapon upgrades and safe isolated target practice; no ammunition or rewards leaking into live campaign. Keep town free of hostile actors.
- Add personal storage support for other safe item families only after testing ownership, cursed/equipped restrictions and save compatibility.
- Add a status-treatment service only after Rust/Java status reconciliation can clear effects consistently.

## Increment C — Dungeon polish
- Verify all five boss encounters on Android in both views: trigger, phase change, damage, death, reward exactly once, exit, save/reload. Prioritize PR #604 (DM-300/chasm/stairs). Never bypass progression barriers.
- Extend existing Rust noise/perception, light-dependent stealth and door acoustics; do not create a duplicate AI or audio system.
- Optional heartbeat/low-health cues, fatigue breathing, readable poison feedback, reduced-motion/volume options.
- Introduce one destructible prop and one real-time trap at a time; preserve seeded map, collision, LOS and save state.
- Timed first-person item-use animations (medkits, potions, scrolls); exact one-time consumption and interruptible actions.
- Expand weapon variety and distinct game balance only after the existing combat loop is stable. Refer to EXPERIMENTAL_FUTURE_FPS_FEATURES.md for additional proposals.

## Validation gates
- Build Rust and Android; playtest on device before release. Old/new save, 2D/FPS switching, full health, insufficient funds, both challenge flags, full pack/storage, whole-stack roundtrip, quickslot cleanup, repeat claims, town exit/return, unchanged seed/map and no hostile town NPCs.
- Check NPC placement leaves each doorway and walking aisle open. Confirm city only, ordinary dungeon shops unaffected.
- No claim of device-tested implementation until actual results exist.
