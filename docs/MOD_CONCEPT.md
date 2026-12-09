# RUST COOL Dungeon — mod concept

> Working title: RUST COOL Dungeon. The name, icon, and final store branding can be changed later.

## Core identity

An unofficial, fan-made roguelike mod fork built around **absurd humor, unpredictable surprises, and memorable dungeon stories**. The joke should come from the world and its systems, not from making controls confusing or punishing the player without warning.

The mod should feel playful and chaotic while keeping the tactical clarity and turn-based rules that make a dungeon crawler readable.

## Gameplay ideas

These are design proposals, not implemented features.

### 1. Chaos events

Occasional dungeon-wide events can temporarily change the rules:

- gravity takes a coffee break: thrown objects follow unusual but telegraphed arcs;
- suspiciously lucky hour: a harmless bonus may appear, followed by a silly drawback;
- floor-wide hiccup: nearby props animate or shift cosmetically;
- the dungeon announcer comments on a strange streak of player actions.

Events should announce themselves, have a defined duration, and never silently corrupt a save or make a required route impossible.

### 2. Absurd equipment and consumables

Add items with clear, funny trade-offs rather than random unavoidable punishment:

- a dramatic spoon that is surprisingly effective against one very specific enemy;
- boots that loudly announce each step and attract attention;
- a cardboard shield that is weak, cheap, and occasionally embarrassing;
- a potion whose side effect is cosmetic but whose main effect remains understandable.

Descriptions should explain the actual mechanics. Random effects need visible limits and should be testable.

### 3. Unusual enemies and bosses

Give selected enemies a recognizable gag and a readable combat identity:

- a mimic that is terrible at pretending to be a chest;
- a skeleton that pauses to complain before attacking;
- a tiny miniboss with an unnecessarily grand title;
- a boss whose phases have exaggerated announcements and clear attack tells.

Humor must not hide danger indicators or obscure attack timing.

### 4. Traps, secrets, and dialogue

- harmless fake traps that reward curiosity;
- rare hidden rooms with visual jokes and optional loot;
- short reactive lines for unusual player behavior;
- joke descriptions, item names, and bestiary entries;
- occasional environmental scenes that tell a tiny story without interrupting play.

### 5. Player-controlled chaos

Add settings for event frequency and joke intensity, including a quiet/vanilla-like option. Keep accessibility options and a readable classic 2D view.

## Technical direction

- Move deterministic gameplay rules into Rust in cohesive, testable slices.
- Keep the current Java/Gradle runtime working until equivalent Rust systems are integrated.
- Keep pseudo-3D cosmetic and optional: the tile grid remains authoritative for movement, collision, targeting, and saves.
- Add a content registry for new items, enemies, events, and dialogue only after the core data model is stable.
- Preserve the upstream license, notices, and attribution.

## First design milestone

Before adding large batches of jokes, choose a small vertical slice: one chaos event, one unusual item, one enemy gag, and one optional setting. Define exact balance rules and write gameplay tests for every mechanical effect.
