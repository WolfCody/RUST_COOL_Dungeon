# FPS camera and character references

These images are project **Reference** material. They describe the first-person experience the FPS scene should work toward; they are not instructions to copy another game's protected assets or exact composition.

## Camera, controls and weapon presentation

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

### Reference 04 — User's original character

![Reference 04 — Wolf Operator character reference](references/wolf-operator-character-reference-01.jpg)

This is the user's character reference, not a third-party game asset. Preserve the following identifying design features in future original game assets:

- dark charcoal / black anthropomorphic wolf;
- vivid red eyes, pointed ears, dark muzzle and shaggy head/neck fur;
- dark paws and large bushy tail;
- olive camouflage shirt and trousers with dark tactical boots.

### Current implementation

The FPS first-person weapon viewmodel already has wolf-themed forearms/paws attached to the weapon presentation. A square portrait icon asset is included at `core/src/main/assets/sprites/wolf_operator_portrait.png` and can be used by the FPS HUD. The AK-102 loadout in FPS mode now uses an unlimited reserve; the HUD displays `INF`.

The portrait asset is available for future normal-game UI integration. It is not yet wired into the regular game's hero/class selection screen.

## Future character and weapon milestone

The full Wolf Operator must be added to the normal game as an original **low-poly 3D character model** in a future milestone. Do not treat the portrait or first-person arms as a completed full-body model.

Required future work:

1. Build a rigged, low-poly full-body wolf operator with the reference's head, ears, muzzle, mane, tail, camo uniform, paws and boots.
2. Add the character to regular gameplay and its character/hero presentation UI using the new portrait icon.
3. Reuse a coherent arm/paw rig for the first-person viewmodel so the player sees **wolf paws instead of human hands** while holding, aiming, firing and reloading.
4. Keep the current FPS weapon as the **AK-102 with unlimited reserve** for the current implementation.
5. In a later weapon milestone, transition the Wolf Operator's signature weapon to the **AK-12**. This is a future change; do not silently replace the current AK-102 now.

## Visual compatibility rule

The references are guidance for camera geometry, first-person staging and controls only. They do **not** request a new overall art style. Keep the current game's textures, world materials, lighting, shaders, render resolution, grain, colour grading, fisheye/post-processing treatment and HUD appearance unchanged unless a separate task explicitly authorizes a visual-style change.
