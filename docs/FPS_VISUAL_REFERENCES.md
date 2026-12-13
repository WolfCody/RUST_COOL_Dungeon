# FPS camera and character references

These images are project **Reference** material. They describe the first-person experience the FPS scene should work toward; they are not instructions to copy another game's protected assets or exact composition.

## Camera, controls and weapon presentation
# FPS camera and Wolf Operator references

This document preserves the user's four supplied images as project **Reference** assets. These are authoritative visual targets for the FPS camera framing and the Wolf Operator character. The images are stored under `docs/references/` so the repository retains the references with the design notes.

## FPS camera references

### Reference 01 — Bodycam first-person weapon framing

![Reference 01 — Bodycam first-person weapon framing](references/fps-bodycam-reference-01.jpg)

**Reference:** close first-person AK presentation, operator's arms/paws visibly supporting the weapon, muzzle flash readable in the space, and the weapon occupying the lower-right field without blocking the center of view.

### Reference 02 — Fisheye / body-worn camera perspective

![Reference 02 — Fisheye and body-worn camera perspective](references/fps-fisheye-aim-reference-02.jpg)

**Reference:** wide-angle bodycam impression, natural peripheral distortion, imperfect handheld roll and strong sense of depth. Keep the horizon fundamentally stable; use roll and lens distortion as restrained camera behaviour, not as a permanently tilted or inverted view.

### Reference 03 — First-person environment framing

![Reference 03 — First-person room framing](references/fps-pov-framing-reference-03.jpg)

**Reference:** room-scale visibility, weapon silhouette and hands/paws aligned with the camera, and enough central screen space to read corridors and threats. Touch controls should remain comfortable and unobtrusive on mobile.

## Player character — Wolf Operator
Target: natural operator POV, weapon held low-right, visible furry forearm/paw supporting the weapon, clear corridor read, physically plausible muzzle flash and shell casing. Use the image for composition and camera feel only.

### Reference 02 — Fisheye and body-worn camera aiming

![Reference 02 — Fisheye and body-worn camera aiming](references/fps-fisheye-aim-reference-02.jpg)

Target: wide-angle bodycam/FOV impression, peripheral distortion, subtle handheld roll and a strong feeling of depth. Keep camera up direction and horizon mathematically stable; fish-eye distortion must never cause a permanently rotated or inverted world.

### Reference 03 — First-person environment and weapon framing

![Reference 03 — First-person environment and weapon framing](references/fps-pov-framing-reference-03.jpg)

Target: strong sense of room scale, weapon silhouette in lower-right, arms/paws aligned with the view, enough center-screen room to read navigation and enemies. Mobile controls should be ergonomic and visually unobtrusive.

## Wolf Operator

### Reference 04 — User's original character

![Reference 04 — Wolf Operator character reference](references/wolf-operator-character-reference-01.jpg)

This is the user's character reference, not a third-party game asset. Preserve the following identifying design features in future original game assets:

- dark charcoal / black anthropomorphic wolf;
- vivid red eyes, pointed ears, dark muzzle and shaggy head/neck fur;
- dark paws and large bushy tail;
- olive camouflage shirt and trousers with dark tactical boots.

### Current implementation

The FPS first-person viewmodel now uses the supplied Black Wolf avatar's camo sleeves, dark furry forearms and paws as a 920-triangle arm-only mesh attached to the weapon. The source has a 62-bone rig but no animation clips; the weapon-ready arm pose is baked, while the existing weapon bob/recoil and support-arm reload motion remain active. Both arm groups are expanded 1.20× from their weapon-contact anchors. Fur swatches are remapped to the darkest charcoal values already present in the supplied 1024×1024 avatar atlas (8/7/10, 19/18/20, 30/28/32 and 62/59/67), then compensated for the foreground pass's 3.2× gain; olive camouflage swatches are not remapped. The AK finish, world lighting, camera and post-processing are unchanged. This does not add the full body to the FPS camera. A square portrait icon asset is included at `core/src/main/assets/sprites/wolf_operator_portrait.png` and can be used by the FPS HUD. The AK-102 loadout in FPS mode now uses an unlimited reserve; the HUD displays `INF`.

The portrait asset is available for future normal-game UI integration. It is not yet wired into the regular game's hero/class selection screen.

## Future character and weapon milestone

The full Wolf Operator must be added to the normal game as an original **low-poly 3D character model** in a future milestone. Do not treat the portrait or first-person arms as a completed full-body model.

Required future work:

1. Build a rigged, low-poly full-body wolf operator with the reference's head, ears, muzzle, mane, tail, camo uniform, paws and boots.
2. Add the character to regular gameplay and its character/hero presentation UI using the new portrait icon.
3. Reuse the supplied 62-bone arm rig for the first-person viewmodel so the player sees **the Black Wolf's camo sleeves and paws instead of generic hands** while holding, aiming, firing and reloading. The weapon-ready pose is now integrated; joint-level idle/walk animation remains future work because the supplied GLB has no animation clips.
4. Keep the current FPS weapon as the **AK-102 with unlimited reserve** for the current implementation.
5. In a later weapon milestone, transition the Wolf Operator's signature weapon to the **AK-12**. This is a future change; do not silently replace the current AK-102 now.

## Visual compatibility rule

The references are guidance for camera geometry, first-person staging and controls only. They do **not** request a new overall art style. Keep the current game's textures, world materials, lighting, shaders, render resolution, grain, colour grading, fisheye/post-processing treatment and HUD appearance unchanged unless a separate task explicitly authorizes a visual-style change.
Identity markers to preserve:
- dark charcoal/black anthropomorphic wolf with pointed ears, dark muzzle and shaggy mane;
- narrowed vivid red eyes;
- large bushy tail and dark wolf paws;
- olive camouflage shirt/trousers and dark tactical boots.

## Current implementation and next milestone

The FPS loadout uses the AK-102 with unlimited reserve; the HUD displays `INF`. The FPS viewmodel uses the imported Black Wolf arm subset (camo sleeves, black fur forearms and paws); the full-body model is not rendered in the first-person pass. The 96x96 portrait asset is at `core/src/main/assets/sprites/wolf_operator_portrait.png`.

The full Wolf Operator still needs to be integrated into the **ordinary turn-based mode**. That mode uses 2D pixel-art sprite sheets, not a free-standing 3D scene. The correct implementation is an original animated pixel-art sprite sheet for normal gameplay, plus the portrait in the class-selection/character UI. A future FPS milestone can continue toward a complete low-poly 3D body/rig. Do not describe the portrait or first-person arms as a completed full-body 3D model.

## Signature equipment and abilities

- Ordinary-mode starting weapon: a game-balanced AK-102-themed ranged weapon abstraction. Preserve the project's normal turn-based rules; it is not intended to turn the dungeon mode into a real-time shooter.
- FPS mode: retain the current AK-102 and infinite reserve.
- Future weapon progression: AK-12 remains a later signature-weapon milestone, not a silent replacement for the current AK-102.
- Proposed operator identity abilities: **Combat Focus** (brief accuracy/aim stability bonus after waiting/holding position), **Tactical Sprint** (short burst of movement speed with a hunger/energy trade-off), and **Field Dressing** (limited self-recovery with a cooldown/resource cost). Tune these to existing balance conventions and expose them through the normal ability/talent systems.

## Visual compatibility rules

These references guide the camera framing, control ergonomics and character silhouette. They do not authorize a wholesale visual redesign. Preserve the existing dungeon textures, materials, lighting, shaders, render resolution, grain, colour grading, lens/post-processing values and established HUD styling. Do not copy third-party game content; create original models, spritework, effects and audio.
