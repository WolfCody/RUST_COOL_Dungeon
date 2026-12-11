# FPS 3D Device Review and Fix Plan — 2026-12-11

## Scope and release gate

This work continues from `main0` commit `ad4fb342017748458b763be89e9e7346b3e55a3d` (PR #474). Keep all changes on `fix/fps-3d-device-review-20261211`. Do not merge this branch into `main` or `main0` until the user has installed and reviewed the generated APK. CI success is necessary, not a substitute for physical-device acceptance.

The user-provided source brief is `chatgpt_fix_3d.md`. It lists the sprite orientation/anchor, door orientation, chest-height camera, flashlight, AK-102, hitscan/tracer and campaign interaction requirements. Screenshots are referenced by the brief but were not included in this continuation upload; request/inspect fresh screenshots after the user tests the new APK rather than guessing at pixel-level issues.

## Source audit at the base commit

The world plane is X/Y and world up is +Z. This matters when translating the brief's floor/camera terminology: its floor-relative camera target is a +Z offset.

### 1. Rat sprite atlas orientation

In `FpsGpuRenderer.appendRatBillboard()`, `TextureFilm` defines atlas rows in top-down Pixmap coordinates and LibGDX uploads the first image row at GL V=0. Therefore the head/top vertices must sample `vTop` (the first row edge), while floor/bottom vertices sample `vBottom` (the last row edge). Keep horizontal U flipping independent. Do not alter the full-screen framebuffer UVs; PR #472 fixed that different issue.

Keep the lower quad edge exactly at the sampled per-cell floor height. The top is currently `floorZ + 0.86` and should remain floor-anchored unless a real device screenshot demonstrates that the rat sprite itself needs a different scale.

### 2. Door axis

The map uses X/Y as its floor plane. A doorway whose adjacent walls are north and south has a passage running along X, so the leaf's horizontal width must run along Y (with its height along Z). Rust `door_runs_along_y()` now exports that axis and has unit tests for both corridor directions. Java applies the axis using direct conditional world scaling (width on Y when `alongY`, otherwise width on X), avoiding rotation-order ambiguity with non-uniform scale. Keep the panel shift on the same width axis and the static frame/collision authoritative.

### 3. Camera height / shared aim origin

The current source has both:
- Rust `ControllerConfig::default().eye_height = 1.36`, used by `PlayerController::aim_ray()`;
- Java `FpsGpuRenderer.updateCamera()` uses `1.36 + PLAYER_FLOOR_HEIGHT + CAMERA_OFFSET_Y`.

The old PR #462 note describing a Rust 0.68 / Java 1.36 mismatch is stale for this base commit. Set both camera and aim origin to the requested `floor_height + 0.55`. Keep per-frame floor height sampling and the small camera bob/sway offset separate; never accumulate the prior frame's camera height or add floor elevation twice. The weapon camera copies the world camera and should remain attached. Keep the 100-degree horizontal world FOV and independent 60-degree weapon FOV unless device review establishes a separate defect.

### 4. Flashlight and normals

The current spotlight is hard and cool-blue: the world and rat shaders use a narrow `smoothstep(0.906, 0.970, ...)` cone, the volumetric beam has a short terminal fade and blue vertex colour, and ambient fill is very low. Soften/widen the cone, use warm neutral light, raise ambient fill modestly, and extend/fade the volumetric beam smoothly without a visible final ring/slice. Retain depth testing so walls occlude the beam, preserve the existing gritty retro look, and avoid washing out the palette.

The world shader transforms normals with `mat3(u_model)`; non-uniformly scaled door panels need an inverse-transpose normal transform. Audit face winding/normals before adding geometry: do not disable depth or invent extra faces to hide lighting errors. Keep the original campaign tiles/collision authoritative.

### 5. AK-102 viewmodel

PR #474 now parses the graphite OBJ from `rust/crates/dungeon-render/assets/models/ak102/ak102_v2.obj`, assigns dark graphite/polymer/steel material colours, separates the magazine and charging handle, and adds a compact light and muzzle socket. Its unit tests confirm the model and sub-parts exist; that does not prove the rendered model is legible on the phone.

Do not replace the asset or alter the world camera to make the AK visible. Verify imported bounds and visible triangle coverage, keep the foreground weapon pass and single model transform, and add tests against accidental white/unbounded vertex colours or degenerate/zero-area triangles where practical. If the OBJ parses and Rust output is plausible but the Android image still shows pixels, use a screenshot plus renderer/vertex diagnostics to isolate projection, depth, transform and device GL behaviour.

### 6. Hitscan, tracer and impacts

The base already uses a Rust-authoritative hitscan flow. The runtime previews the exact next controller aim ray, computes the nearest wall/floor/ceiling surface through `world_surface_distance()`, then steps the Rust weapon/enemy transaction. Tracer endpoint and impact sparks are visual-only; there are no physical bullet entities. Keep this separation. Do not replace the current vertical-aware collision query with a 2D-only ray when the player pitches up/down. Preserve the 30-round magazine/reload state and original hit/damage/XP/drop behaviour.

### 7. Java campaign callbacks and null sprites

The original Java level remains the campaign authority. Keep cell-entry callbacks, player-cell synchronization, heap pickup/open, door state, transition hand-off and original Mob death hooks intact. A missing legacy `CharSprite` in FPS mode must never suppress health/death, XP, loot or campaign state. Guard only presentation callbacks that require a sprite; do not wrap the whole shot/damage transaction in a blanket catch or silently swallow errors. Preserve complete diagnostic stack traces for any remaining crash.

## Required validation

Before offering the APK:
1. `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`
2. `cargo test --manifest-path rust/Cargo.toml --workspace --all-targets`
3. `cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings`
4. `python3 tools/rust_migration_metrics.py`
5. `./gradlew :android:assembleDebug` (or the repository's currently configured Android debug task if Gradle task names have changed).
6. Inspect the exact branch commit's GitHub Actions Rust and Android jobs, and retain the APK artifact.

## Physical-device acceptance checklist

- Rats stand on the floor, face upright, animate without atlas bleeding, and remain occluded by walls.
- Doors are perpendicular to the passage, fit their frames, open/close and do not block the passage after opening.
- Camera sits at the requested chest height on level ground and on raised floor/stairs; vertical aiming and shot hits remain aligned.
- Flashlight has warm, soft edges, readable ambient fill, no hard circular cutoff, missing-face blackouts or light leaking through walls.
- AK-102 reads as a complete graphite weapon rather than isolated pixels; magazine/bolt reload, muzzle flash, flashlight and both paws stay attached through aim/recoil.
- Hitscan reaches the nearest enemy or surface in the reticle, including floor/ceiling at steep pitch; tracers begin at the muzzle and terminate at the actual hit.
- Rat damage/death does not crash when a legacy sprite is absent; XP and drops still occur.
- Original heap interactions, stairs/transitions, floor identity, seed, player position and campaign save state remain intact.
- Check pause/resume, reload, empty magazine, flashlight toggle, multitouch, death/restart and both common landscape aspect ratios.

Do not mark physical acceptance complete until the user has tested the APK and supplied results/screenshots.


## User confirmation and active implementation (2026-12-11)

The user explicitly confirmed that the camera is still too high and the AK-102 is not visible at all. Treat both as confirmed defects, not merely optional tuning.

- Rust `ControllerConfig::eye_height`: change 1.36 -> 0.55. Keep the Rust hitscan aim origin tied to that exact value.
- Java `FpsGpuRenderer.updateCamera()`: change 1.36 -> 0.55 over the same sampled floor height, with `CAMERA_OFFSET_Y` still additive.
- Java AK/Saiga viewmodel anchor: the old transform put the model at 2.16 forward, 0.50 right, -0.78 up. On landscape with the 60-degree weapon camera this pushed most/all of the rifle below the bottom of the frame. Change to approximately 2.12 forward, 0.34 right, -0.45 up for AK (Saiga near-equivalent), retaining the same camera basis and shared rifle/paw matrix. Do not change the aim ray to fake weapon visibility.
- Add a Rust controller regression assertion for the 0.55 eye height and Rust door-axis unit tests for both corridor orientations.
- Correct per-frame rat UV assignment, warm/soften the flashlight and use inverse-transpose normal transformation for non-uniform door panels.
- APK acceptance is still pending. The user's phone screenshots/tests remain the final proof.



### Foreground visibility tuning follow-up

The first source estimate showed that merely raising the anchor to -0.45 still left a substantial portion of the OBJ's vertical bounds below the narrow 60-degree weapon camera on very wide landscape screens. The viewmodel lens is therefore widened to 72 degrees horizontal and the AK/Saiga anchor is raised to about -0.25/-0.27, with the lateral offset reduced to +0.30. World camera FOV and Rust aim ray remain unchanged. This is a screen-framing-only correction and must be validated on the actual phone.



### 8. Null legacy CharSprite during FPS combat

The base Java crash path was verified in source:
- `RustFpsScene.syncRustActorsToCampaign()` sets the original Mob HP to zero and calls `mob.die(hero)` to retain campaign XP/loot/badge callbacks.
- `Mob.die()` performs kill bookkeeping, XP and loot before `Char.die()`; the latter previously called `sprite.die()` without checking whether the 2D `CharSprite` existed.
- `Char.damage()` also contained optional-only sprite calls for invulnerability, shield, bleeding splash/status, Grim particles and damage text.
- `Mob.destroy()` tried to show floating XP through `Dungeon.hero.sprite` unconditionally.

Active correction: every presentation-only `CharSprite` use in the generic damage/death path is conditional on the sprite being present. The health/buff/bleed/destroy flow still runs. Mob XP is always passed to `Dungeon.hero.earnExp()`; only the floating text is conditional. Mob's legacy flair/alert effects are conditional too. Original loot remains in `Level.heaps`: `Level.drop()` already creates a `Heap.NoopItemSprite` when the active scene is not `GameScene`, so existing `.sprite.drop()` call sites stay harmless without discarding items. No blanket catch surrounds damage or death.



### 9. Follow-up null-sprite hardening

The guard pass also covers optional 2D presentation in `Char.attack()`: invulnerability text, attacker/defender hit effects and miss text do not assume a legacy sprite exists. `Char.add()` already guards buff status text. The generic `Char.damage()` and `Char.die()` paths now keep damage, HP changes, buffs, actor removal and death execution independent of the render sprite.

`Mob.destroy()` always calls `Dungeon.hero.earnExp()`; only the XP popup is skipped when the hero sprite is absent. Mob loot uses a small helper that calls `Level.drop(item, pos)` first and animates only when `Heap.sprite` exists. Thus the heap/item remains in the original level regardless of the 2D animation. Alert and bonus-drop flare effects are optional. No exception blanket was added.



### 10. Contextual campaign interaction in FPS

The FPS HUD now resolves one contextual target from the cell in front of the camera using the controller yaw convention (yaw zero faces world +Y). If there is no supported target in front, it checks `Dungeon.hero.pos`. The action control is hidden when no target exists.

- `ПОДНЯТЬ`: only for heap piles whose `doPickUp(Hero,int)` implementation is audited as sprite-safe. It calls the original item pickup override, then `Heap.pickUp()`, retaining the campaign inventory, stack and special item logic. Unreviewed one-off pickup overrides are hidden rather than allowed to crash.
- `ОТКРЫТЬ`: ordinary wooden doors use `openDoorForFps`; only normal non-haunted `CHEST` heaps call the original `Heap.open(hero)`. Skeleton/remains piles are deliberately hidden because their `CellEmitter.center()` effect routes through `GameScene`, which is not active in FPS. Changed tile/item snapshots are sent back to Rust.
- `ВНИЗ` / `ВВЕРХ` / `НАРУЖУ`: use the original `Level.activateTransition` path; FPS state is synchronized and the next generated campaign floor rebuilds its FPS snapshot.
- Haunted heaps and `TOMB` containers are intentionally not exposed: opening them can create new Wraith actors, while the current Rust snapshot keeps a fixed original-Mob roster. Locked and crystal chests also remain hidden until their original key-consumption/unlock logic is integrated. This avoids bypassing keys or creating Java-only enemies.
- The target label uses the system-font `RenderedTextBlock`, not the ASCII-only default BitmapFont, so the Russian action text can render.

Physical acceptance must verify: item underfoot pickup, item one cell ahead pickup, ordinary chest reveal, closed-door opening/orientation, stair transition/rebuild, and complete absence of the contextual button in empty space. Also verify that all original inventory contents and heaps persist after leaving/re-entering the floor.



### 11. Additional sprite-null audit

A second pass followed the less obvious campaign callbacks that can occur around combat, item drops and mob state changes:
- `Char.damage()` still applies HP/shield damage, deaths and buff effects when no 2D sprite is present; only damage floating text is conditional.
- `Char.interact()`, `Char.moveSprite()`, `Char.move()` and `Char.throwItems()` no longer require presentation sprites. Positions/cell occupancy and item drops remain authoritative; a dropped heap animation is optional.
- `Mob.defenseProc()` retains SoulMark healing and hunger effects while skipping only the healing popup if the hero sprite is absent.
- Mob alert/lost/investigate/rage/paralysis visuals and attack animation are conditional on the relevant actor sprites; combat and AI state transitions are not skipped.

This is still a source-level/CI validation. Physical campaign testing must confirm that original HP, buff, XP, inventory and heap state remain correct after FPS combat, pickups and transitions.



### 12. Pickup whitelist exclusions

The FPS contextual pickup allowlist deliberately excludes:
- `CorpseDust`: its pickup attaches `DustGhostSpawner`, which later creates `DustWraith` actors. Rust currently owns a fixed campaign enemy roster and cannot yet accept this new Java-spawned actor mid-session.
- `Noisemaker`: its active fuse calls `CellEmitter.center()` when the alarm repeats, but that emitter is backed by `GameScene`. It remains unavailable as an FPS pickup until a 3D-safe visual/alert path is supplied.

Keys, guidebook/document pages, DwarfToken and the specifically guarded common pickups remain in the audited allowlist. Unlisted pickup overrides remain hidden.



### 13. Runtime GameScene emitter guards

Added `GameScene.isGameSceneActive()` so campaign effects can distinguish the original 2D scene from the Rust FPS scene.
- `NoisemakerFuse` still plays its alert sound and beckons the existing Mob roster, but emits the ScreAM particle only while GameScene is active.
- `CorpseDust.DustGhostSpawner` pauses its turn and retains `spawnPower` while GameScene is inactive; it resumes its original spawn cadence when the 2D campaign scene returns. This prevents new Java-only DustWraith actors from appearing in the fixed Rust session.
- `Heap.open()` for skeleton/remains only emits the legacy RATTLE particle while GameScene is active. The FPS contextual HUD still hides these heap types.
These changes skip unsupported presentation/dynamic-spawn callbacks only; they do not delete existing items, heaps, buffs, or ordinary campaign state.



### 14. Hero actor and spell presentation without HeroSprite

The legacy Hero actor can still be scheduled by ordinary item turn-cost callbacks even while the FPS renderer owns movement and combat. Its optional presentation is now guarded:
- `Hero.speed()` applies HeroSprite sprint animation only when the sprite is actually a `HeroSprite`; speed modifiers still apply normally.
- `Hero.ready()`, `actInteract()` and `move()` update actor/action state while skipping missing turn/step visuals.
- Legacy chest/door animation calls dispatch the original `onOperateComplete()` immediately when there is no sprite. Key consumption, heap opening and terrain unlocks remain in the original callback. Crystal-door discovery particles are emitted only when GameScene is active.
- A stale mining action is canceled safely if no HeroSprite exists, because mining is not exposed by the current FPS interaction controls.
- `Hero.actAttack()` does not attempt an old melee sprite animation when sprite-less; Rust remains authoritative for FPS damage. The optional Aggressive Barrier popup is skipped while its actual buff is retained.
- `Hero.search()` retains the discovery/search calculation but omits its status/operate animation.
- `SpellSprite.show()` now returns when GameScene or the actor's CharSprite is absent.

The original turn-based actor scheduler, item pickup effects, key use, HP, buffs and Rust-authoritative FPS combat remain separate from these visuals.



### 15. Detached sprites after leaving GameScene

The visual guard is now stricter than a null check: actor/UI presentation runs only when both the legacy sprite exists and `GameScene.isGameSceneActive()` is true. This handles stale sprite objects that remain referenced after the 2D scene has been destroyed but no longer have a valid scene parent.
- `Char` status, blood, movement and death animations are skipped outside GameScene; movement, HP, buffs, actor removal and drop creation remain authoritative.
- `Mob` attack/alert/rage/paralysis indicators and stealth movement-shadow tweens are skipped outside GameScene; AI movement and state transitions continue.
- `Hero` speed/ready/interact/open/unlock/move/search visuals run only in GameScene. Without it, the original open/unlock completion callback executes synchronously, while unsupported mining is canceled.
- The sprite-less legacy Hero attack path clears its stale action and advances without calling Hero's Java melee completion handler; Rust remains the sole FPS damage authority.



### Screenshot regression follow-up (2026-12-11)

The user's latest device screenshots showed the rat billboard upside down again and the door leaf edge-on/parallel to the corridor. The prior successful compile did not prove either visual result on device.
- Corrected rat V mapping using the actual `TextureFilm` top-down atlas convention: head vertices sample `vTop`, floor vertices sample `vBottom`. The fullscreen framebuffer UVs are intentionally untouched.
- Replaced the door's rotate-then-nonuniform-scale matrix composition with explicit axis-specific scale. The source panel mesh width is local X; `alongY` now scales its width onto world Y, otherwise onto world X. Door opening translation follows that same width axis.
- Rust corridor-axis tests remain the source-of-truth regression tests. The new Android build and another physical-device screenshot are required before calling these visual bugs fixed.


### Screenshot follow-up correction (second pass)

The previous UV patch was still inverted: it assigned the atlas top row to the billboard floor. The correct mapping is now explicit: floor vertices sample `vBottom`, head vertices sample `vTop`. This accounts for OpenGL's lower-left texture coordinate origin after Pixmap upload. Horizontal facing flips remain independent.

Door-axis source audit on this branch:
- Rust `door_runs_along_y()` returns true when north/south walls bound an east/west passage, and false when west/east walls bound a north/south passage.
- Unit test `door_leaf_axis_is_perpendicular_to_the_passage` covers both cases.
- Rust exports the same `along_y` flag through `nativeCopyDoorPanelData`; Java scales the leaf's local-X width onto world Y when true, otherwise world X, and moves the opening leaf on that same axis.
- This is source-level agreement, not proof of the screenshot outcome. If the next device capture still shows an edge-on leaf, capture the actual door tile's four neighbor tile IDs and the exported `along_y` value; do not blindly invert the renderer again.

The prior APK predates this second-pass UV correction. A fresh Android build and physical-device review are required.
