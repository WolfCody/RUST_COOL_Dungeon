# Experimental future FPS features

**Recorded:** 2026-12-13  
**Status:** PROPOSAL ONLY — not implemented, approved for production, or scheduled.  
**Project:** RUST_COOL_Dungeon (Android real-time bodycam horror FPS)

These four concepts were proposed by the project owner. Barony, Delver and Escape from Tarkov are design references named in the proposal, not specifications to copy or independently verified descriptions of those games. Adapt the ideas to the existing campaign and Rust-first architecture; do not import assets or code from those titles.

## 1. Light-dependent stealth and tactical flashlight

**Inspiration:** Barony.

- Player visibility depends on whether they are standing in light or shadow.
- Switching the flashlight on improves the operator's ability to see but also makes the operator more noticeable to enemies.
- Switching it off enables cautious movement in darkness, using sound to locate threats.

**Possible experiment:** Rust owns light exposure, line-of-sight and enemy detection state. Combine a bounded exposure model with existing visual and hearing perception; use the same flashlight state for gameplay and rendering. Walls must occlude light and sight. Darkness must not make the player invisible at all distances; noise and close-range detection remain meaningful. Java/GLES3 presents the authoritative state.

**Acceptance:** Compare the same player/enemy positions in light and shadow, flashlight on/off, behind cover and while making noise; confirm predictable detection changes and no regression of existing AI or mobile frame pacing.

## 2. Real-time physical traps and environmental interactions

**Inspiration:** Delver.

- Pressure plates, spike traps, wall-fired projectiles and explosive barrels operate on the real-time simulation clock.
- Traps and explosions can affect enemies as well as the player, allowing enemies to be lured onto plates or near barrels.
- Experiment with shooting barrels and destroying selected cover.

**Possible experiment:** Use existing campaign trap and prop identities rather than replacing seeded floors. Rust owns trigger/cooldown state, damage, area/occlusion checks, destructible state and collision updates. Route enemy deaths, drops and map changes through existing campaign synchronization hooks. Start with one trap and one destructible prop before generalizing. Preserve genuine locked doors and special-room rules.

**Acceptance:** Player and enemy activation, damage to both sides where appropriate, obstruction, no repeated damage from duplicate events, updated collision/rendering, correct persistence across save/reload and 2D/FPS transitions. Check existing campaign traps for double application.

## 3. Equipment and inventory interaction without pausing

**Inspiration:** Barony and Escape from Tarkov.

- Inspecting equipment and rummaging through the backpack should not freeze the real-time world.
- Nearby enemies, movement and audible footsteps continue while the player uses inventory.
- Consumables and magazine handling should encourage finding cover rather than using a safe pause screen.

**Possible experiment:** Audit the current field-pack and quick-slot adapters in [FPS_GAMEPLAY_DESIGN.md](FPS_GAMEPLAY_DESIGN.md) before implementing anything; extend working behavior instead of duplicating it. Rust owns action timing and interruption. The Android UI forwards intent and shows progress while input routing prevents accidental firing or touch conflicts. Preserve Android lifecycle safety (backgrounding the app is distinct from opening the backpack).

**Acceptance:** Hostiles continue acting while the backpack is open, simulation time advances consistently, closing inventory restores input, and inventory operations neither lose nor duplicate items. Test combat, interruption, touch controls, background/resume and floor transitions.

## 4. Tactile first-person use of original Shattered PD items

**Inspiration:** Adapt Shattered Pixel Dungeon item mechanics to the FPS bodycam experience.

- Instead of instantaneous menu clicks, present physical first-person item-use animations.
- Examples: pull the pin on a bomb, drink a potion over a short duration, read a scroll aloud while enemies can react to the noise.
- Maintain vulnerability during the action so players choose when and where to use items.

**Possible experiment:** Extend the existing real-time consumable adapters with Rust action phases (start, use/commit, finish, interruption). Export progress and events for the viewmodel, sound and HUD. Decide the actual consume/effect moment per item, and preserve original item effects, inventory counts, curse interactions and campaign bookkeeping. Use approved original or appropriately licensed audio only; animation and sound are presentation, not the source of gameplay timing.

**Acceptance:** Successful use applies the original effect and consumes the item exactly once; interruption and cancellation follow documented rules, noise affects AI where intended, death/floor transition cannot duplicate effects. Test representative potion, scroll and bomb independently before expanding.

## Shared experimental gates

- These ideas do not override [AGENTS.md](../AGENTS.md), the current stability work, the Rust migration roadmap or the existing seed-preserving campaign contract.
- Verify existing implementations first. Keep new gameplay logic, timers, AI and state machines in Rust, with minimal Java/JNI presentation and platform glue.
- Treat gameplay values, animation timing, detection thresholds and destructibility as undecided tuning parameters until tested; no implementation or deadlines are implied.
- Preserve campaign seed/floor identity and saves; keep deliberate gameplay changes separate from generation parity checks.
- Prototype each feature as a small integrated vertical slice on its own branch; add deterministic regression tests, run Rust check/test/Clippy and Android APK/JNI CI, and test on the target phone before production integration.
- Keep real-time controls, bodycam presentation, audio assets and the stable renderer intact. Measure mobile performance and avoid introducing mandatory tutorial gates.

**Suggested evaluation order (not a commitment):** audit inventory/consumable behavior first, prototype light-based perception next, then one trap/prop interaction and item-use presentation. The owner can reorder or reject any experiment.
