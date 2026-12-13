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
