# Wolf Haven — Phase 2

Approved concept: make floor 0 a living settlement. The tavern replaces the shelter building; six original hero classes (Warrior, Mage, Rogue, Huntress, Duelist, Cleric) sit around tables and at the bar. The Wolf Operator remains the custom playable class. A barkeeper and archive librarian provide interactions. Each hero has rotating practical advice and flavor text. Reuse original sprites initially, with separate neutral NPC rendering so residents never enter Rust combat AI.

## Implementation increments
- Tavern layout, bar, tables and seats; six neutral hero residents, barkeeper and librarian.
- Contextual TALK interaction, localized dialogue in 2D and 3D. Add more character-specific lines and lore later.
- Experimental drinks: Ale (suggested 10 gold, 35 seconds, mild aim drift) and Green Jager (suggested 20 gold, 25 seconds, stronger aim drift and visual sway). No real-world alcohol brands or recipes needed. Prices and durations are provisional game balance.
- Rust-owned impairment: bounded deterministic aim sway, increased recoil and spread; camera roll with reduced-motion setting; no permanent effects or stacking exploits. Explicit purchase/consumption, insufficient-gold checks, visible timer, expiry, save/load and floor transitions. No required progression benefits.
- Custom seated sprites, proper furniture meshes and outdoor sky are follow-up art work.

## Validation
Keep existing city layout dimensions and gate compatibility. Test reachability, old town saves, neutral NPC handling, dialog cycling, purchases and expiry. Check that base radio/merchant prices and dungeon combat remain unchanged. Build and Android playtest before merging or releasing experimental content.

## Experimental drink prototype (implemented in PR #598)
The FPS barkeeper sells and immediately consumes Ale (10 gold, 35 simulated seconds) or Green Jager (20 gold, 25 simulated seconds). Purchases are rejected during an existing effect or with insufficient gold. Hero save data stores strength and remaining 120 Hz ticks; the HUD displays remaining time. Rust applies 1.10/1.25 spread multipliers, 1.15/1.30 camera recoil multipliers, bounded sinusoidal aim drift and additional bodycam roll. No damage or movement bonus. The effect timer pauses outside FPS simulation. Older Wolf Haven saves gain residents on load without replacing their map, visits or shop stock; new layouts appear only in freshly generated towns. Reduced-motion setting, 2D purchases and Android playtesting remain outstanding. Normal radio and merchant prices are unchanged.
