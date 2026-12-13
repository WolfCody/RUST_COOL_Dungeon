# Experimental future FPS features

**Recorded:** 2026-12-13  
**Status:** EXPERIMENTAL PROPOSALS ONLY — not approved for production or scheduled. Some related baseline mechanics already exist; see the notes in each section.  
**Project:** RUST_COOL_Dungeon (Android real-time bodycam horror FPS)

These eleven concepts were proposed by the project owner. Barony, Delver, Escape from Tarkov and Unrecord are design references named in the proposal, not specifications to copy or independently verified descriptions of those games. Adapt the ideas to the existing campaign and Rust-first architecture; do not import assets or code from those titles.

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

## 5. Acoustic ecosystem — noise as a resource

- Gunshots attract enemies from adjacent rooms. In narrow corridors with echoes, a loud AK-47 report could draw a substantial portion of a floor into combat. Players must weigh loud firefights against ammunition conservation, melee combat or potential suppressors.
- Tactical listening: footsteps, growls and armor rattling reveal enemies in darkness or behind walls. A partly open door transmits sound better than a closed door.

**Existing baseline:** [Rust FPS gameplay mechanics](RUST_FPS_GAMEPLAY_MECHANICS_2026-12-13.md) documents gunshot investigation via Rust `NoiseStimulus`; [FPS gameplay design](FPS_GAMEPLAY_DESIGN.md) documents weapon report signatures and investigation sweeps. Extend these systems rather than implementing a second hearing model.

**Possible experiment:** Rust owns noise events, material/door-dependent acoustic transmission through the existing room and corridor graph, and AI investigation of last-known sound positions. Keep gameplay audibility and spatial audio consistent without revealing exact enemy locations through solid walls. Any suppressor mechanic remains a proposal, not an existing equipment feature. Preserve the approved recorded sound bank and audio requirements.

**Acceptance:** Test identical sound sources with open, partly open and closed doors; adjacent rooms, blocked routes, different weapon signatures and quiet actions. Confirm bounded propagation cost on Android and no duplicated alerts or unsupported enemy spawning.

## 6. Unidentified items and cursed weapons in bodycam style

- Preserve the real-time risk of unidentified Shattered PD potions and scrolls. A first-person inspection animation could show the operator turning a cloudy vial or examining a worn scroll without automatically revealing its identity. Drinking an unknown potion during combat could cause fire or blindness at a dangerous moment, according to its actual campaign effect.
- Experiment with cursed firearms: in addition to original equipment restrictions, a cursed rifle or pistol might experience more frequent stoppages or overheating, requiring a manual clearing action.

**Existing baseline:** Rust already has a heat-induced stoppage mechanic and a clearing action via reload, as documented in [Rust FPS gameplay mechanics](RUST_FPS_GAMEPLAY_MECHANICS_2026-12-13.md). Curse-specific reliability modifiers and inspection presentation are experimental extensions, not confirmed features.

**Possible experiment:** Keep identification and curse identity tied to the original item and campaign data. Extend the item-use action phases from section 4 and existing Rust weapon reliability state; do not leak hidden identities through animations, HUD labels, or item previews. No new probability or heat values are approved.

**Acceptance:** Known and unknown instances of the same item retain their actual effects, identification state persists, and cursed/uncursed weapon behavior is distinguishable without double-consuming ammo or duplicating existing jam logic. Test interruption and save/reload.

## 7. Destructible cover and tactical door breaching

- Wooden doors and old crates may be penetrable or break into splinters under fire; stone columns should provide meaningful cover against hostile projectiles and magic where appropriate.
- Experiment with a running kick to breach a door rather than only using an open interaction. Enemies immediately behind the door could be briefly staggered or knocked down.

**Possible experiment:** Extend section 2 with Rust-owned material resistance, door/prop damage state, collision and sight updates, and a bounded breach action. Visual debris is presentation driven by simulation events; inspect existing fragment support before relying on it. Distinguish ordinary doors from progression locks, boss seals, secret doors and puzzle barriers; do not bypass mandatory campaign progression. Breaching must use the existing touch input model without accidental activation.

**Acceptance:** Compare wood and stone cover, clear versus obstructed impact paths, and enemy positions near or away from a door. Confirm mesh, collision, navigation and save state update together and that protected barriers remain intact. Measure debris/rendering cost on the target phone.

## 8. Character condition feedback and hardcore HUD

- Replace excessive status-icon clutter with restrained bodycam feedback: poison could blur the edges and add a green haze, low health could muffle audio and emphasize a heartbeat, and hunger could introduce slight hand tremor during aiming.
- Experiment with optional manual ammunition checking rather than an exact always-visible count, inspired by Escape from Tarkov and Unrecord. A magazine inspection animation could provide an approximate remaining-ammo indication; tracer visibility may supply additional feedback where appropriate.

**Possible experiment:** Rust owns actual condition severity, aim effects, ammunition and inspection timing; Java/GLES3 and audio present bounded outputs. Audit existing stamina, suppression, aim-stability and bodycam effects first. Avoid excessive blur, camera shake or color-only cues; retain readable status/ammunition alternatives and accessibility settings. An approximate display must never change the real magazine count. No existing HUD feature should be removed merely to prototype this.

**Acceptance:** Effects reflect real status and clear on recovery, compose safely with existing camera/audio effects, and preserve visibility and frame pacing. Test manual checks during reload, interruption, empty/partial/full magazines, and accessibility alternatives.

## 9. Adaptation of magic and wands into FPS special weapons

- Reimagine Shattered PD wands (lightning, disintegration, frost) as anomalous firearms or railgun-like special weapons with rechargeable charges.
- Explore area attacks, armor penetration and distinctive first-person presentation where consistent with the source spell's identity.

**Possible experiment:** Start with one wand and audit its existing campaign behavior before designing the Rust firing, charge/recharge, damage and targeting state machine. Preserve item identity, charge counts, upgrade level, resistances and original progression unless a deliberate balance change is documented and approved. Reuse existing Rust ballistics, collision and status effects rather than treating all magic as generic bullets. Distinct effects and viewmodels are presentation, not a substitute for gameplay.

**Acceptance:** Test charge exhaustion/recovery, target obstruction, armor/resistance interactions, source-specific effects and persistence. Verify Android performance and no duplicated damage or charge consumption between Rust and campaign callbacks.

## 10. PM (Makarov) as a secondary FPS weapon

Owner proposal: add a recognizable PM pistol as a compact sidearm alongside the existing firearms. Design a distinct low-poly bodycam viewmodel, first-person wolf-paw animations, inventory icon and appropriately licensed game audio. Integrate through the existing Rust weapon state, switching, reload, ammunition and inventory interfaces rather than creating a separate simulation. Use game-balanced values, not real-world engineering specifications. No placeholder model or silent weapon should ship as a finished feature.

**Acceptance:** Select and switch between the existing weapons and PM, fire in the game, reload, save/reload and transition floors without losing or duplicating items. Validate touch controls, viewmodel, sound and mobile performance. The PM is a proposal, not an implemented weapon.

## 11. Throwable grenades

Owner proposal: add throwable grenades as a real-time FPS consumable. Explore a first-person throw animation, a visible in-game projectile, collision with dungeon geometry and an area effect using the existing game damage and noise systems. Audit the original Shattered PD Bomb item and existing FPS adapters before adding a separate item. Rust owns game action state, projectile lifetime and effects; Java presents the animation, HUD and sound. Use fictional gameplay tuning, preserve progression locks and avoid duplicate application of effects.

**Acceptance:** Test inventory consumption once, cancellation, collision, area effects, player/enemy interactions, floor transition and persistence. Start with a single grenade type before considering variants. No real-world construction or explosive specifications are part of this proposal.

## Shared experimental gates

- These ideas do not override [AGENTS.md](../AGENTS.md), the current stability work, the Rust migration roadmap or the existing seed-preserving campaign contract.
- Verify existing implementations first. Keep new gameplay logic, timers, AI and state machines in Rust, with minimal Java/JNI presentation and platform glue.
- Treat gameplay values, animation timing, detection thresholds and destructibility as undecided tuning parameters until tested; no implementation or deadlines are implied.
- Preserve campaign seed/floor identity and saves; keep deliberate gameplay changes separate from generation parity checks.
- Prototype each feature as a small integrated vertical slice on its own branch; add deterministic regression tests, run Rust check/test/Clippy and Android APK/JNI CI, and test on the target phone before production integration.
- Keep real-time controls, bodycam presentation, audio assets and the stable renderer intact. Measure mobile performance and avoid introducing mandatory tutorial gates.

**Suggested evaluation order (not a commitment):** audit inventory/consumable behavior first, prototype light-based perception next, then one trap/prop interaction and item-use presentation. The owner can reorder or reject any experiment.
