# 3D Campaign World-Space, Doors, Stairs, Bodycam View and 2D Return

> Owner request captured on 2026-12-10 before implementation.
>
> Repository: [WolfCody/RUST_COOL_Dungeon](https://github.com/WolfCody/RUST_COOL_Dungeon)
> Base branch: `main0`
> Work branch: `fix/3d-worldspace-doors-return-20261210`

## Owner's request

The owner reports the following issues in the Android campaign FPS / pseudo-3D mode:

1. The converted 3D level is visually confusing: from the current screenshot it is not clear whether the player, enemies, or geometry are at the wrong height, or whether the camera is looking at an unintended ceiling/roof surface. Do not guess from the screenshot; inspect the world-space transforms, camera basis, floor/ceiling mesh, depth buffer and collision together.
2. The weapon/viewmodel sits too high and is uncomfortable to use. Rework its composition toward a chest-mounted body-camera perspective, inspired by the visual language of **Unrecord**: the camera leads, while the weapon and hands have restrained independent inertia. Keep the crosshair/aim ray authoritative and do not move gameplay aiming merely to make the model look aligned.
3. Doors look fused into walls or are not visibly represented in 3D, despite being present and openable in the original 2D campaign. Preserve the original door state and render distinguishable closed, locked and open door geometry. Keep collision, raycasts, mesh and original Java door callbacks consistent.
4. The long-term goal remains a traversable 3D campaign: stairs and other height transitions must be represented as real geometry and must agree with player/enemy collision, navigation and fall/transition rules. Do not fake stairs as decorative meshes over flat collision.
5. Returning from 3D to the original 2D campaign can produce a completely black screen, including the interface. Fix the renderer/scene hand-off so the normal 2D scene and HUD are fully restored after leaving FPS mode, including after an error, pause/resume or repeated mode switches.
6. Preserve the original generated floor and seed. 2D and 3D must refer to the same active campaign floor and campaign actors. Do not regenerate a level when changing the render mode. Kills, health, positions, opened doors and supported world changes made in FPS must survive the round trip.
7. Keep the implementation in Rust wherever the runtime/gameplay subsystem already has a Rust owner. Keep Android/Java code as the platform and legacy-campaign adapter where required. Preserve useful progress in Git with small, isolated commits and regression tests.

## Engineering constraints

- The original active Java `Level` remains authoritative for generation, seed, terrain IDs, original Mob/Heap instances and legacy gameplay callbacks until a Rust replacement is proven equivalent.
- A 3D session must remain bound to the exact captured level instance and its seed/depth/branch identity.
- Do not change aim rays, hitscan, collision or campaign progression as a side effect of viewmodel-only presentation changes.
- Do not remove depth testing, remove the ceiling, or hide geometry to disguise a coordinate or mesh defect.
- Every height transition must have matching render geometry, walkable/collision surfaces, navigation connectivity and fall/landing semantics.
- Doors must be visibly represented for all relevant terrain IDs, and the visual leaf/frame state must match the same terrain/collision state used by Rust and the Java campaign.
- Restore a known-safe LibGDX/OpenGL baseline before handing rendering back to the 2D scene. Resource disposal alone is not a graphics-state reset.
- Do not claim a physical Android validation unless the APK has actually been installed and tested on a device.

## Initial repository findings (2026-12-10)

- `rust/crates/dungeon-android/src/fps_runtime.rs` currently creates per-cell floor heights as all `0.0` and ceiling heights as all `2.8`. The mesh API accepts non-uniform heights, but campaign metadata is not yet supplying them.
- `rust/crates/dungeon-render/src/world_mesh.rs` treats terrain IDs `4, 5, 10, 12, 16, 21, 31, 38` as full-height walls. ID `5` is the ordinary closed door, and there is currently no dedicated door-leaf/frame assembly in the grid mesh path. This is a concrete visual defect candidate for the reported wall-fused doors.
- The world mesh and FPS collision are built from the same tile/collision snapshot, but a complete multi-level height-aware collision/navigation system is not present yet.
- `FpsGpuRenderer.drawRetroOutput()` binds the default framebuffer and changes viewport, depth, culling and blending state. `FpsGpuRenderer.close()` disposes GPU resources but does not explicitly restore a 2D-safe GL state. This is a concrete hand-off risk to investigate for the black 2D screen; it is not yet proven to be the only cause.
- The current viewmodel already has a chest-mounted offset and spring-lag. The next adjustment must be based on the actual projected screen-space bounds and must not regress the independent aim ray.

## Work order

1. Record this task and preserve the original seed/campaign hand-off contract.
2. Fix and test the FPS-to-2D renderer/GL-state restoration path first, because it blocks normal use of the original game.
3. Add explicit 3D door frame/leaf geometry for closed, locked and open states, with tests for visual and collision agreement.
4. Instrument and test the world-space basis and height convention (X/Y floor plane, +Z up), then add explicit per-cell floor/ceiling elevation metadata.
5. Implement real stairs/ramps and vertical movement only when geometry, collision, navigation, enemy movement, raycasting and transitions agree; add seeded fixtures.
6. Tune the weapon/paws using measured screen-space framing, preserve the camera/aim ray and add deterministic pose tests where practical.
7. Run Rust formatting, tests, Clippy and Android CI. Mark physical-device checks separately.
8. Commit every independently verified milestone to this work branch and open a PR against `main0`.

## Acceptance checklist

- [ ] Leaving FPS restores a working 2D scene and complete HUD; repeated 2D ↔ 3D switches do not leave stale FBO/viewport/GL state.
- [ ] Closed/locked/open doors have clear 3D silhouettes and match original campaign terrain/collision state.
- [ ] Camera, player, enemies, floor, ceiling and collision use the same documented world-space convention.
- [ ] Stair/ramp traversal has matching mesh, collision and navigation; no decorative-only stairs.
- [ ] The campaign seed, floor identity, actors, door states and supported changes survive 2D ↔ 3D round trips.
- [ ] The firearm and dark graphite wolf paws sit lower in a chest-mounted frame without changing the Rust aim ray.
- [ ] Rust tests, formatting, Clippy and Android CI pass; physical Android review is explicitly recorded.



## Implementation log

### 2026-12-10 — first committed checkpoint

- `d7f1bab`: captured this request in the repository before implementation.
- `d349cdd`: added explicit framebuffer, viewport, shader, texture, depth, culling, scissor and alpha-blend restoration when the FPS renderer is disposed.
- `408d2e0`: added dedicated door frame and leaf geometry for closed, open and locked campaign door terrain IDs, plus two Rust regression tests.
- Not yet verified: Rust formatting/tests/Clippy and Android debug APK. The repository CI is expected to run from the draft PR.
- Not yet verified on device: 2D return, door visibility, lighting, weapon framing, and full campaign traversal.


### 2026-12-10 — renderer hand-off hardening and screenshot-derived flashlight fix

- `de83a4c`: make FPS GPU resource disposal exception-safe; restore the default 2D GL baseline in a `finally` block.
- `2c4d697`: repeat the GL-state restoration after `RustFpsScene.super.destroy()`, so the reset is the final operation after all Noosa child visuals have been destroyed.
- Screenshot review (`1002804354.jpg`, supplied by the owner): the flashlight effect appears as a large blue-grey elliptical mass that obscures the central view. The beam builder was emitting separate annular cross-section discs rather than joining adjacent cross-sections.
- `0df9567`, refined in `55327c4`: replace the stacked disc geometry with connected, tapered cone-shell surfaces. This is a visual-only change; Rust gameplay aim, flashlight range checks and collision are unchanged.
- Rust CI passed on `109735a`: `cargo fmt`, full workspace tests, Clippy and migration metrics.
- Android debug APK CI passed on `109735a`; a fresh Android CI run is triggered for the latest Java renderer teardown changes and cone-shell update.


- `e44cb84`: narrow the rendered flashlight cone and tighten the world-light falloff; shift the LED tint from saturated blue toward cool white. This remains presentation-only and does not alter the Rust aim ray or gameplay light/range checks.


## Stair and elevation blocker confirmed in code

The current Rust gameplay path is still planar, not height-aware:

- `PlayerController` stores a 2D `Vec2` position and uses `GridCollision` built from a single `bool solid[]` map.
- `FpsEnemyUnit` and hitscan use fixed hitbox heights; campaign enemy rendering also uses hard-coded Z coordinates.
- `AndroidFpsSession::new()` currently creates `floor_heights = vec![0.0; area]` and `ceiling_heights = vec![2.8; area]`.
- The original campaign's entrance/exit are inter-floor transitions, not a per-cell elevation field. The Java `Level` terrain map does not currently provide arbitrary room-floor Z values.

Therefore a set of decorative stair triangles would not implement traversal. The next real stairs milestone requires one shared height contract across: per-cell elevation/ceiling metadata, Rust player vertical position and step/fall rules, collision, enemy navigation and hitboxes, raycasts, world mesh, and Android snapshot synchronization. Until that contract exists, the current exit-cell transition remains the campaign floor change and no fake in-place vertical traversal should be advertised.


### 2026-12-10 — shared bodycam projection for the weapon

- `1019501`: the world camera used a 100° horizontal FOV while the weapon camera used a separate 60° horizontal FOV, despite sharing the same position and orientation. This could make the rifle/paws appear detached from the bodycam perspective and distort their screen-space framing.
- The weapon camera now reuses `worldCamera.fieldOfView`. This changes only viewmodel projection; the world camera, player transforms, Rust aim ray, hitscan and collision are not modified.
- Device review is still required to judge the final AK size and lower-screen framing; no screenshot after this adjustment is available yet.


## Owner device-test report — 2026-12-10 (screenshots 1002804385.jpg / 1002804384.jpg)

### Confirmed successful behavior

- The owner opened a campaign door while in the 3D/FPS view, then used **RETURN 2D**. On returning to the 2D campaign, the same door was still open.
- This is direct device-test evidence that at least this door interaction is not merely a transient 3D visual: the open state survives the FPS-to-2D view transition and is reflected by the 2D campaign scene. Preserve this shared-state behavior in future renderer and scene changes.
- The 2D screenshot shows the campaign room with its central stair/transition tile and the green serpent-like enemy/character in the room. The FPS screenshot shows a highly corrupted/obscured central 3D view; the screenshots do not establish the camera's actual world-space height or prove that the player is on the ceiling.

### 2D interface restoration issue — reproducible owner workaround

- After returning from 3D to 2D, the world is visible but the full 2D interface does not restore correctly immediately.
- The owner reports that the interface becomes available after leaving the game and launching it again quickly, **without force-stopping/fully closing the application** (specifically, do not use the system's close-all-apps action).
- Treat this as an unresolved Android lifecycle / scene / GL-resource restoration bug. The workaround is diagnostic evidence only, not a fix and not an acceptable final UX.
- Reproduce and investigate the distinction between returning to the 2D scene in the same running session versus re-entering the game while the app process remains alive. Instrument scene creation/destruction, renderer ownership, GL surface/context recreation, and HUD initialization. Do not claim the interface bug fixed until the 2D HUD is restored immediately after pressing RETURN 2D on device.

### Vertical alignment: observation versus conclusion

- The owner suspects that the 3D camera/player may have been at ceiling height because the 3D view of the green serpent-like object and its 2D counterpart appear confusingly aligned.
- This is a useful hypothesis to test, not proof. The 2D screenshot alone cannot reveal the FPS camera's Z coordinate; the current Rust movement/collision path remains planar and the Android adapter still supplies uniform floor/ceiling heights as documented above.
- Next diagnostic: log or overlay the actual player/camera world Z, floor height, ceiling height, and target/entity Z in the same frame; compare these values at the stair/transition tile and near the green serpent. Verify coordinate-system conventions (world up axis, floor origin, camera eye height) before changing offsets. Do not blindly lower the camera or move the player based only on these screenshots.

### Next acceptance tests

1. Open a door in FPS, return to 2D, and verify the same door remains open (already passed once by owner; retain as regression test).
2. Press RETURN 2D and verify the entire 2D HUD/interface is visible immediately, without leaving/re-entering the game.
3. Repeat the transition after moving to different room tiles and after interacting with another door.
4. Capture camera/player Z, floor/ceiling Z, and target Z while looking at the green serpent and while standing on/near the stair tile.
5. Only after height telemetry confirms a mismatch, implement a shared camera/player elevation correction; do not treat the planar controller as true vertical traversal.


## Additional owner screenshots — green snake confirmation and camera/weapon diagnosis

- The newer 2D screenshot clearly shows **two green snake enemies** in the upper room, each with its own health bar/status marker. This identifies the target species in the owner's earlier report; the previous note saying "green serpent-like enemy/character" should be understood as these campaign snakes.
- The owner reports that the FPS screenshot was captured while looking toward the green snake(s). The 3D image still shows mostly dark/blue overhead geometry and a bright central flashlight/viewmodel shape; neither snake silhouette is visibly recognizable in the FPS frame.
- This strengthens the rendering diagnosis: inspect enemy world-space placement and visibility relative to the player's current yaw/pitch, not only the floor/ceiling mesh. The current Java enemy renderer places snake segments at fixed world Z values around 0.20–0.48, while the camera eye is hard-coded at Z=1.36 and the Android bridge supplies floor=0 / ceiling=2.8. These are internally plausible heights, but they do not prove the player's current campaign tile has the expected elevation or that the enemy is in front of the camera.
- The screenshot also confirms the held AK-102 is still not visually readable as a rifle: the central foreground silhouette is oversized/fragmented and competes with the flashlight beam. The shared FOV change alone was insufficient to achieve the intended low, compact bodycam weapon framing. The next viewmodel pass must inspect the actual transformed weapon bounds and muzzle/flashlight attachment, then lower/scale/offset the model based on the real mesh bounds rather than guessing from FOV.
- Next on-device diagnostic build should display a small optional telemetry line: player X/Y, yaw/pitch, camera eye Z, nominal floor/ceiling Z, and nearest enemy X/Y/Z/distance plus whether it falls inside the camera forward hemisphere. Keep it unobtrusive or toggleable; remove/disable it for release presentation. Use this to distinguish a coordinate/elevation bug from camera orientation, occlusion, or missing enemy mesh upload.


### Temporary camera/target telemetry added for the next device build

- `c1288c6` adds a small temporary HUD diagnostic line showing player XY, yaw/pitch, the current hard-coded camera eye Z (1.36), nominal floor/ceiling (0.0 / 2.8), and nearest living enemy visual kind, horizontal distance, and whether its horizontal direction is ahead of or behind the camera yaw.
- This is intentionally diagnostic only. It does not change camera transforms, enemy positions, aim, collision, or gameplay. It does not yet report per-cell elevation because the Android campaign snapshot has no elevation metadata.
- Use the overlay while facing the two green snakes. If the nearest target reports BEHIND, investigate campaign yaw / coordinate mapping. If it reports AHEAD but no snake is visible, investigate mesh upload, world occlusion, vertical camera pitch, and enemy Z placement. If the target kind is not the snake visual kind, record that value before drawing conclusions.
- Remove or gate `SHOW_WORLD_DIAGNOSTICS` behind a developer setting after the alignment issue is resolved.


### Campaign entry orientation fix

- `fb3e1da` replaces the hard-coded campaign FPS entry yaw of `0` with a deterministic bearing toward the nearest living enemy in the captured campaign snapshot. If no enemy is available, the fallback faces toward decreasing map-row Y (the top of the 2D map).
- This addresses a concrete coordinate convention mismatch: the renderer defines yaw 0 as world +Y, while 2D map row indices increase downward on screen. A hard-coded zero therefore initially points toward the lower rows, not toward the top of the displayed map.
- This changes only the initial FPS view direction when entering a campaign floor. It does not move the Hero, alter the Rust aim ray after entry, change enemy positions, or introduce vertical movement.
- Verify on device that the initial view faces the nearest snake in the supplied room screenshot. The temporary telemetry remains enabled to confirm target bearing.


- Follow-up correction in `824675c`: the captured enemy array contains only living enemies, and its fourth slot is a combat profile, not an alive flag. Profile 0 is valid for passive/other enemies, so the initial-bearing helper now considers every captured enemy instead of incorrectly skipping profile-0 targets.


## Owner device report — FPS target visibility and CharSprite crash (2026-12-10)

### Screenshot telemetry

The owner supplied two FPS screenshots while looking for the green campaign snakes:

- Screenshot A: player XY approximately (10.5, 3.3), yaw 178°, pitch -4°, camera eye Z 1.36, nominal floor 0 / ceiling 2.8; nearest target kind 1 at distance 10.0, classified BEHIND.
- Screenshot B: player XY approximately (9.3, 2.2), yaw 174°, pitch -3°, camera eye Z 1.36, nominal floor 0 / ceiling 2.8; nearest target kind 2 at distance 10.3, classified BEHIND.
- The center of the rendered world is dominated by dense blue/black noisy geometry; the target silhouettes are not legible. The held AK-102 is also not recognizable in the foreground.
- Since pitch is close to horizontal, these two captures do not support the earlier simple theory that the camera is looking straight at the ceiling. The repeated BEHIND result is more actionable: validate map-row/world-Y conversion, enemy center coordinates, camera yaw sign/forward basis, and the telemetry's ahead/behind dot against the actual renderer basis. Do not invert yaw or move enemies until that contract is proven.
- Next diagnostic should expose target delta X/Y and the computed forward dot (not just the BEHIND label), and optionally draw a small world-space marker at the nearest enemy's exact Rust coordinates. Compare it with the target's 2D tile and camera direction.

### Runtime error: likely detached campaign sprite

The owner reported a truncated message beginning:

`RUST FPS ERROR: Attempt to invoke virtual method 'void com.shatteredpixel.shatteredpixeldungeon.sprites.CharSp...`

Code inspection found a high-confidence null-sprite crash path during FPS campaign kill finalization:

1. `RustFpsScene.syncRustActorsToCampaign()` finalizes a Rust-killed original `Mob` by calling `mob.die(hero)`.
2. `Mob.destroy()` awards XP and unconditionally called `Dungeon.hero.sprite.showStatusWithIcon(...)`.
3. The FPS scene may run without an attached 2D Noosa Hero sprite. In that case the gameplay death/XP callback can throw a NullPointerException even though the actual XP award should still proceed.
4. Base `Char.die()` also unconditionally called `sprite.die()`, which is unsafe for any campaign actor whose visual sprite is detached.

### Defensive fixes committed

- `bc52d64`: guard optional XP/healing floating-text calls in `Mob` when `Dungeon.hero.sprite == null`. XP and healing state still update; only the optional visual popup is skipped.
- `5b618e0`: guard `Char.die()` against a null actor sprite while preserving the gameplay death/destroy path.
- These changes address the identified null-sprite paths, but the exact user crash is not fully confirmed because the supplied error text is truncated. Obtain the complete exception message and stack trace if it persists; search for any additional caller identified by the exact failing CharSprite method.

### Acceptance tests

1. Kill a campaign enemy in FPS with its 2D sprite detached. Confirm no CharSprite exception, XP is awarded once, loot/death callbacks run once, and the dead enemy stays dead after returning to 2D.
2. Trigger a campaign effect that kills an actor with a null sprite; confirm safe cleanup.
3. Confirm no XP/healing floating-text popup is expected during FPS; normal 2D popup behavior remains unchanged.
4. Verify the target direction marker and numeric delta agree with the snake's 2D tile before changing yaw or enemy transforms.
5. Confirm the noisy world pass is investigated independently (mesh/material upload, texture sampling, depth/normal/fog and framebuffer scaling); do not mistake flashlight grain for a world-space elevation measurement.


- `7d3e229` extends the temporary target telemetry to print target `DX`, `DY`, and the normalized camera-forward dot product. This allows the next device capture to distinguish a yaw/basis sign error from a target-coordinate conversion error; it still does not alter gameplay or enemy placement.


## Owner screenshot analysis — rat / suspected ceiling (2026-12-10)

Screenshots: `1002804403.jpg` (FPS) and `1002804402.jpg` (2D).

### Observed numeric telemetry

- Player world/grid position: approximately `(34.5, 13.5)`.
- Camera yaw/pitch: `190° / -5°`.
- Camera eye Z: `1.36`; nominal floor Z: `0.0`; nominal ceiling Z: `2.8`.
- Nearest target: visual kind `1` (Rat), range approximately `6.3`, relative displacement `DX=-6.0, DY=-2.0`.
- The 2D screenshot places the rat toward the upper-left of the player in the same long room/corridor composition.

### Geometric interpretation

- The target bearing under the renderer convention (`yaw=0` looks along world `+Y`, `yaw=90°` along `+X`) is `atan2(-6,-2) ≈ -108.4°`, normalized to `251.6°`.
- Current camera yaw is `190°`, so the target is about `+61.6°` away from the camera centreline.
- The renderer uses a 100° horizontal FOV (±50°). Therefore the target is outside the horizontal view frustum in this exact screenshot, even though the previous coarse diagnostic called it `AHEAD`.
- The old `AHEAD` rule used forward-dot > 0.25, which admits bearings up to about 75° off-axis and was therefore too permissive. Do not interpret `AHEAD` as "visible".
- Camera Z=1.36 is between the nominal floor 0.0 and ceiling 2.8, near mid-room height. The screenshot does not prove the player is on the ceiling. Per-cell elevations remain unavailable, so local height offsets are still unverified.
- The dark/bright central shape may combine nearby geometry, flashlight/post-process and the overlarge viewmodel; the current screenshot alone cannot identify it as a ceiling mesh.

### Diagnostic change

- `a3d1d5d` replaces the ambiguous `AHEAD/BEHIND` label with the target's true bearing, relative yaw offset and `IN FOV / OUT FOV`, using the same ±50° horizontal limit as the renderer.
- For this screenshot the next diagnostic should report approximately `BRG252 REL+62 OUT FOV`.
- This change is diagnostic only. It does not rotate the camera, move the player/enemy, alter the aim ray or collision.

### Next checks

1. Use a new APK to verify that the rat reports `OUT FOV` at the shown yaw, then rotate toward the reported bearing (about 252°) and check whether the rat becomes visible.
2. If the target reports `IN FOV` but remains invisible, test enemy mesh upload, face winding/culling, model height, world occlusion and lighting.
3. Compare the exact 2D rat cell with the Rust enemy `(x,y)` and a world-space marker. Do not change the global Y axis or floor height until this mapping is verified.
4. Fix the AK/viewmodel independently after obtaining target visibility, since its current foreground silhouette is still oversized and fragmented.


### Cross-check of world-facing convention

- Source inspection confirms the Rust movement controller derives horizontal forward as `(sin(yaw), cos(yaw))`, and the Java GLES renderer uses the same horizontal direction basis. The initial evidence does not justify globally flipping the world Y axis.
- The supplied screenshot's target delta is strongly left-of-centre relative to yaw 190°; the target bearing is about 252°. The next test should align yaw to the explicit bearing and confirm whether the rat enters the camera frustum.
- If alignment still fails with `IN FOV`, compare Rust enemy cell coordinates, Java map cell coordinates, and a temporary marker at the exact enemy centre. Only then consider coordinate transforms or view-projection changes.


## Owner device report — enemy elevation impression and round-trip position/HP sync (2026-12-10, ~21:35 local)

Screenshots provided by the owner through ibb.co:
- https://ibb.co/ZpTkBPnZ
- https://ibb.co/MkFwS6Rb
- Direct image URLs supplied in the chat:
  - https://i.ibb.co/Q3m1PR25/Screenshot-2026-12-10-21-35-48-679-com-shatteredpixel-shatteredpixeldungeon-indev.jpg
  - https://i.ibb.co/wh5GgsKT/Screenshot-2026-12-10-21-35-33-392-com-shatteredpixel-shatteredpixeldungeon-indev.jpg

The external image host could not be fetched by the development environment during this pass, so the exact pixels are not independently inspected here. Record the following as owner-reported observations, not tool-verified image conclusions:

### Confirmed by owner

- Rats/enemies still appear visually "above" the player / near the top of the 3D view, similar to the earlier snake issue. This remains an unresolved presentation/world-space bug.
- The owner moved through the level in 3D, returned to 2D, and found the Hero at the same campaign tile reached in 3D.
- Player HP also matched after returning to 2D.
- This is an additional on-device confirmation that FPS-to-campaign synchronization preserves the Hero's grid position and HP for this tested round trip. Retain it as a regression requirement, alongside the earlier confirmed open-door state synchronization.

### Source inspection: enemy model Z bounds

In `FpsGpuRenderer.appendEnemyArchetype()`, current rat and snake geometry uses explicit model-space Z values near the floor:

- Rat body center Z=0.43 with half-height 0.13; head center Z=0.47 with radius 0.14; leg boxes extend down close to the nominal floor.
- Snake body segment centers are roughly Z=0.20–0.335 with radii around 0.08–0.105; head center Z=0.48 with radius 0.12.
- Consequently, the current rat/snake mesh bounds are approximately Z=0.04–0.61, while the campaign snapshot still supplies a uniform floor Z=0.0 and ceiling Z=2.8.
- These model constants do not put either mesh near the ceiling height. The "above" appearance is therefore not explained by the explicit enemy model Z values alone.

### Next investigation

1. Keep the owner-confirmed round-trip guarantees: player tile, player HP, open-door terrain state, enemy deaths and supported campaign interactions must remain consistent across 3D ↔ 2D.
2. Add a temporary exact world-space marker at each selected enemy's Rust XY coordinate and show its computed model Z range, player eye Z and floor/ceiling Z in diagnostics.
3. Verify the 2D tile-to-world XY transform and world mesh floor surface under the enemy marker. Check whether the model base is actually over its floor tile or whether the camera projection/target bearing makes it appear at the top of the image.
4. Validate the view matrix's world-up axis (+Z), camera up vector, vertical FOV and framebuffer aspect using known points: player floor point, enemy foot point, wall top and ceiling plane.
5. Do not raise/lower all enemies or invert the world axes to compensate for an apparent screen-space offset. Only change enemy Z after telemetry proves the model base is not on the corresponding floor height.
6. Re-test the full return-to-2D interface immediately in the same application session; matching position/HP does not by itself prove that the HUD lifecycle defect is resolved.


### Follow-up height/frustum telemetry

- `712c879`, refined by `82127f7`, adds a vertical check for the nearest enemy in addition to the horizontal bearing.
- For the current rat and snake archetypes, the overlay displays their model-space Z bounds (rat approximately `0.04–0.61`, snake approximately `0.095–0.60`), the predicted relative vertical angle from the camera, and horizontal/vertical frustum membership.
- For other enemy kinds the overlay prints `ZUNKNOWN` / `V?` rather than inventing an elevation.
- This remains a diagnostic estimate under the present flat campaign floor (Z=0). It does not claim support for non-uniform floor heights and does not modify enemy geometry or gameplay.
- Next test: when a rat or snake looks like it is overhead, read both `H-IN/H-OUT` and `V-IN/V-OUT`. If both are in-frustum but the model is still rendered above the floor, inspect the exact projection and depth/floor contact; if it is out vertically, compare the computed elevation with the observed screen location before changing the camera.


## Full visual review of GitHub issue #463 — five owner screenshots (2026-12-10)

Source issue: https://github.com/WolfCody/RUST_COOL_Dungeon/issues/463

All five `user-attachments` images embedded in the issue were downloaded and visually inspected. The issue body contains no additional text beyond "Yo do you see it??" and the five screenshots; there are no comments.

### Screenshot-by-screenshot findings

1. **2D rat location** — `23a0c658-702c-4d76-82dd-d800b227534c.png`
   - Original 2D campaign room is visible with the Hero, a rat, a heap and surrounding water/stone terrain.
   - The owner's red annotation identifies the rat; a separate black/green campaign character is visible near the doorway.
   - This is the reference image for mapping the rat's original 2D cell to its FPS world-space centre.

2. **FPS rat on-axis** — `f1e94a6a-d1d2-494d-a00d-2a35c361dea9.png`
   - HUD: player approximately `(27.5,14.5)`, yaw `296°`, pitch `-9°`, camera Z `1.36`.
   - Target: rat kind `1`, distance `4.5`, bearing `297°`, relative yaw `0°`, relative vertical angle `-4°`, model Z bounds `0.04–0.61`, `H-IN`, `V-IN`.
   - Therefore the rat is numerically centred in both horizontal and vertical camera frusta in this capture. This disproves the earlier explanation that this particular frame is simply looking away from the rat.
   - The central visible shape is the owner's annotated rat, but it appears as an oversized, bright, fragmented/poorly readable silhouette rather than a recognizable low-poly rat standing on the floor.
   - Next investigation for this state: exact projected model bounds, camera-to-target distance and scale, mesh triangle winding/culling, face normals, shader lighting/exposure, and the ground-contact point. Do not change yaw for this capture; `REL 0` already confirms alignment.

3. **FPS view away from target / pale surface** — `e1d884b7-0cf8-4cd7-8b25-36b9d6542cc4.png`
   - HUD: player approximately `(18.7,18.2)`, yaw `9°`, pitch `+17°`.
   - Target rat: distance `4.8`, bearing `298°`, relative yaw `-71°`, relative vertical angle `-30°`, `H-OUT`, `V-OUT`.
   - This target is outside the frustum. The image is not valid evidence for rat mesh visibility in that frame.
   - The owner's annotation explicitly says the pale surface underfoot is a floor, not water. Compare this with the corresponding original 2D tile/material; do not relabel the tile from its screenshot colour alone.

4. **FPS view of blue/green surfaces** — `d0df7537-deed-4902-9793-57fd9c3684c5.png`
   - HUD: player approximately `(19.8,19.7)`, yaw `270°`, pitch `-63°`.
   - Target rat: distance `3.3`, bearing `266°`, relative yaw `-3°`, relative vertical angle `+45°`, `H-IN`, `V-OUT`.
   - Important camera convention confirmed in `FpsGpuRenderer.updateCamera()`: world direction is `(sin(yaw)*cos(pitch), cos(yaw)*cos(pitch), sin(pitch))`. Thus pitch `-63°` gives a strong negative Z component: this camera is looking steeply **down**, not up.
   - The nearest rat is almost centred horizontally but approximately 45° above the downward-pointing camera axis and outside the vertical frustum. It should not be expected to appear in the centre of this frame.
   - The broad blue/green visible patches in this capture are therefore consistent with looking down onto floor/water/terrain surfaces; the screenshot does not demonstrate that the player stands on a ceiling. Match the visible patches to the actual 2D cell materials before assigning them as water or stone.

5. **Original 2D muddy-water tile** — `7bc4d76f-289d-4e29-ae23-84bfa9a8de85.png`
   - The original game shows the tooltip `Мутная вода` over the highlighted water tile.
   - The owner's annotation marks the water location. This is the campaign reference for checking FPS water-floor colour and placement.
   - Rust currently renders terrain ID `29` as a floor tile with blue-green tint `[0.075, 0.105, 0.12]` and a small water detail/decal `[0.055, 0.15, 0.19]`; the geometry is at the cell's floor height, not ceiling height.

### Updated diagnosis

- **The owner is not proven to be on the ceiling.** The `-63°` capture explicitly looks down under the current camera convention. The `-9°` capture shows the rat on-axis and in both frusta.
- The primary confirmed visual defect is now clearer: when the rat is on-axis, its 3D representation is rendered in the central image but is abnormally bright/fragmented/poorly readable and lacks convincing floor contact. Treat this as an enemy mesh/material/projection/scale issue, not a simple yaw issue.
- The surface-material issue must be tested by mapping each FPS floor patch back to its source terrain ID. The 2D muddy-water tooltip is a trustworthy tile-type reference; visual blue/white colour by itself is not.
- Do not move the whole world, raise enemies to the ceiling, invert the global Y axis, or randomly rotate the camera based on these screenshots.

### Concrete next engineering steps

1. Add a debug marker at the rat's exact Rust `(x,y)` centre and a second marker at the floor contact point, with a small scale-independent axis cross (X red, Y green, Z blue) to validate +Z world up.
2. Add optional wireframe/bounds rendering around the rat. Compare the actual triangle bounds to the expected `~0.58`-unit body length and `Z=0.04–0.61` height at the measured 4.5-unit range.
3. Temporarily render the rat with unlit flat material and disable flashlight/post-process only for this debug mode. If the silhouette becomes correct, investigate normals, light uniforms, exposure and post-process; if not, investigate vertex transforms, FOV and scale.
4. Verify rat mesh face winding and normals with back-face culling enabled. Keep the production depth test/culling behavior; use a debug-only comparison to isolate the issue, not a permanent global culling disable.
5. Validate water/stone floor tiles by showing their original terrain IDs in the debug overlay and comparing them against the 2D map/tooltips.
6. Keep the tested campaign invariants: FPS-to-2D preserves Hero tile and HP; an opened door remains open. These are owner-confirmed successes and must not regress.


## Root-cause fix — enemy meshes were wound inside-out (2026-12-10)

### Exact defect found in source

- `FpsGpuRenderer.updateCamera()` / `updateDynamicEnemies()` use the horizontal basis:
  - forward = `(sin(yaw), cos(yaw))`
  - right = `(cos(yaw), -sin(yaw))`
  - up = `(0,0,1)`
- This basis has `cross(forward, right).z = -1`: it is left-handed when treated as local `(forward, right, up)`.
- The face index tables in `appendEnemyBox()` and `appendEnemyOctahedron()` were copied from a right-handed local basis. A direct signed-volume check at yaw=0 found all 12 box triangles and all 8 octahedron faces had a negative outward-facing dot product (box: -4 for each face in the test cube; octahedron: -1 for each face in the test octahedron).
- The FPS render pass enables `GL_CULL_FACE` and `GL_BACK` before drawing world and enemy meshes. Consequently, the exterior faces of the generated enemy models were back-face culled, leaving missing/interior-looking surfaces and abnormal silhouettes. This is a concrete explanation for the rat looking like a fragmented oversized bright mass even when telemetry reports `REL 0`, `H-IN` and `V-IN`.

### Fix committed

- `78d6121`: `appendEnemyTriangle()` now swaps its second and third vertices before calculating the face normal and emitting the triangle. This corrects the winding and normal direction for all box- and octahedron-based enemy archetypes without disabling back-face culling, changing the camera, scaling enemies, or altering gameplay.
- The change intentionally fixes the generator at the source rather than masking it by disabling `GL_CULL_FACE` for enemies.
- Expected result on device: rat/snake silhouettes should become closed and consistently visible, with lighting on their exterior surfaces. Their existing dimensions and floor-relative Z values remain unchanged.
- CI and physical-device validation are required before marking the rendering issue resolved.

### Suggested on-device acceptance check

1. Face the rat in the issue #463 setup where diagnostics showed `REL 0`, `H-IN`, `V-IN`.
2. Verify the rat is now a compact recognizable quadruped with visible head/body/legs and sits on the floor, not a bright broken shell.
3. Face a green snake and verify its segmented body and raised head remain visible from multiple yaw angles.
4. Rotate around each enemy: no entire sides should disappear as the view changes; silhouettes and lighting should remain coherent.
5. Confirm world walls still occlude enemies correctly and `GL_BACK` culling remains enabled for the normal world pass.


## Issue #464 — AK-102 bodycam framing and black 2D return (2026-12-10)

Source: https://github.com/WolfCody/RUST_COOL_Dungeon/issues/464

The issue contains five screenshots and the owner's annotation "мне кажется мы ходим по потолку" / "видишь оружие снова вот так". The issue text also explicitly reports the black-screen problem when returning from 3D to 2D.

### Visual/source analysis — AK-102

- Rust's procedural AK mesh has a clear local-space contract: `+X` stock-to-muzzle, `+Y` up, `+Z` weapon width.
- The legacy Rust screen-space projection already has a tested bodycam composition: muzzle in the central aiming lane (roughly 59% screen width) and stock at the lower-right (roughly 81%); see tests `muzzle_projects_left_of_stock_toward_the_aim_corridor` and `model_projection_remains_inside_portrait_and_landscape_viewports`.
- The Java GLES path had drifted from that contract: it mapped model `+X` almost directly along camera-forward and anchored the model at forward=2.16, right=0.50, up=-0.78, scale=0.45. This made the rifle appear nearly end-on, enlarged the close receiver, and pushed much of the buttstock/magazine down toward or below the bottom of the frame.
- Matching Rust's screen-space reference at a common 100° horizontal FOV gives a practical GPU framing: smaller model scale (~0.43), camera-forward offset ~2.25, lateral offset ~0.98, and up offset ~-0.42. A modest ~15° cant toward screen-left makes the muzzle stay near the central lane while the stock shifts right. This is a presentation transform only; Rust hitscan/aim remains camera-forward and is not modified.
- The flashlight beam must remain tied to the authoritative camera direction rather than the viewmodel's cosmetic cant. The new rig therefore points the world flashlight along `weaponCamera.direction`, not the model's canted local +X axis.
- Commit `f8ecc4c` applies this calibrated anchor, scale and side-profile cant. It is intended to restore a readable AK side silhouette in the lower-right bodycam composition rather than showing the receiver almost straight down its barrel. Physical-device review is still required.

### Exact black 2D return root cause

- `FpsGpuRenderer.restoreCampaign2DGlState()` intentionally calls `glUseProgram(0)` after the FPS renderer has used its own libGDX `ShaderProgram` objects.
- Noosa's `com.watabou.glscripts.Script` has a static `curScriptClass` / `curScript` cache. `Script.use(NoosaScript.class)` skips calling `NoosaScript.use()` when that class is already cached as current.
- The FPS renderer previously reset the actual GL program to 0 without invalidating this Noosa-side cache. If `NoosaScript` had been the last cached Noosa script before entering FPS, the next 2D draw could skip rebinding it, leaving the 2D campaign/HUD without its shader. This directly explains why the world/HUD could remain black until a later lifecycle/context reset.
- Commit `ce6921f` now calls `Script.unuse()` after restoring the GL baseline. The next 2D draw must therefore run `NoosaScript.use()` and bind its program/attributes again. This is a source-confirmed fix for the identified cache mismatch; immediate same-session Android verification remains required.

### Device acceptance for issue #464

1. Enter FPS, move/look, then press RETURN 2D. The original campaign scene and full HUD must render immediately in that same app session, without leaving/re-entering the game or restarting the EGL context.
2. Repeat this transition at least three times, including after toggling the flashlight and firing.
3. Confirm the AK is a recognizable side/three-quarter profile in the lower-right, with stock/magazine fully inside the viewport and muzzle near the aiming lane.
4. Confirm the AK's visual cant does not change Rust hitscan direction, crosshair, flashlight direction or campaign collision.
5. Compare flashlight ON/OFF: the AK should remain readable in both states and must not turn into an overexposed white shape.
6. Preserve already verified campaign invariants: Hero tile, HP and opened door state survive FPS → 2D.


### GPU framing calibration details

- Follow-up commit `a0c03f7` simplifies the shared AK/Saiga rig constants without changing the calibrated transform from `f8ecc4c`.
- With horizontal FOV 100°, aspect ratio about 2.22, scale 0.43, camera-forward offset 2.25, right offset 0.98, up offset -0.42 and local-X cant of about 15° toward screen-left, the AK muzzle socket projects to approximately `x=59%` of the screen and a representative stock point to approximately `x=80%`. Their vertical positions are approximately `41%` and `21%` from the bottom, respectively.
- These are calculated projection estimates from the source geometry and camera basis, not physical-device measurements. The next APK must be checked for the rifle being fully visible, readable and in the intended lower-right bodycam position.
- The visual cant does not change the Rust camera ray/hitscan. The flashlight remains aligned with camera-forward rather than following the cosmetic cant.

### Noosa shader-cache handoff patch

- Commit `ce6921f` adds `com.watabou.glscripts.Script.unuse()` to the final 2D-safe GL restoration method.
- This invalidates Noosa's cached current-script class after the FPS renderer unbinds the libGDX program, forcing the next 2D draw to re-run `NoosaScript.use()`.
- A final constant cleanup is committed as `a0c03f7`; it leaves the calibrated AK matrix values unchanged.


## Root cause — FPS camera eye height was doubled above the Rust aim/player height (TrashTest#35, 2026-12-10)

Source screenshots: https://github.com/WolfCody/TrashTest/issues/35

### Owner evidence

- The five screenshots show the original 2D Hero occupying the ordinary dungeon floor while the FPS view is dominated by overhead ceiling/upper-wall panels; the owner also reports that rats and snakes seem to be above the player and the flashlight does not illuminate the intended floor view.
- Relevant FPS captures show `CAMZ 1.36`, with yaw/pitch around `206°/-1°`, `59°/-16°`, and `82°/-10°`. These pitch values are near horizontal or slightly downward, so the overhead-heavy view is not explained by deliberately looking sharply upward.
- The corresponding 2D reference places the Hero and rat in a normal floor-level room. This confirms that the source campaign location is an ordinary walkable tile; the mismatch is in the FPS representation, not a campaign teleport to a ceiling tile.

### Exact code mismatch found

- Rust `ControllerConfig::default()` sets `eye_height = 0.68`.
- Rust `PlayerController::aim_ray()` constructs its origin at `z = self.config.eye_height`, i.e. `Z=0.68` above the current flat floor.
- Java `FpsGpuRenderer.updateCamera()` instead hard-coded the world camera at `Z=1.36 + CAMERA_OFFSET_Y`, exactly **twice** the Rust controller's eye height.
- The AK/viewmodel weapon camera copies this world camera position. The flashlight mount is derived from the viewmodel's world transform, so it also inherited the elevated camera anchor.
- Rat/snake model bounds top out around `Z=0.60–0.61`, while the room ceiling is `Z=2.8`. A camera at 1.36 sits much higher above those ground-level enemies and much closer to the ceiling than the Rust aim ray at 0.68. This is consistent with the owner seeing overhead surfaces dominate the view and the flashlight/weapon seeming detached from a normal floor-level operator position.
- The Rust player controller stores horizontal `Vec2` position and has no vertical movement or ceiling-walking state. Thus the player was not literally being moved to a ceiling floor by Rust simulation; the rendered camera was using the wrong vertical eye height.

### Fix committed

- `d7f1909`: expose `PlayerController::eye_height()` as the authoritative controller camera/aim height.
- `4c7007b`: append `PLAYER_EYE_HEIGHT_INDEX` to the Rust state snapshot and export the controller's exact configured eye height.
- `e778125`: update the Java JNI state layout so `RustFpsBridge.PLAYER_EYE_HEIGHT` reads the appended Rust value.
- `d217531`: remove the Java `1.36f` world-camera constant; the renderer now positions the camera at `PLAYER_EYE_HEIGHT + CAMERA_OFFSET_Y`. The weapon camera, weapon mount and flashlight derive from this corrected camera.
- `bd9e9bd`: change vertical target-frustum diagnostics to use the same live camera Z and print the actual `CAMZ`, rather than assuming 1.36.
- `1c65356`: add a Rust regression test asserting the exported controller eye height equals the Z origin of the authoritative aim ray.
- The campaign world currently uses a flat floor contract (`floor=0`, `ceiling=2.8`). The change aligns the FPS camera with the existing Rust height contract; it does not yet implement per-cell elevation or real stairs.

### Expected on-device result

- Diagnostic should now show `CAMZ 0.68` while stationary on the current flat floor (small camera bob/lean offsets may vary it slightly).
- The camera should sit much closer to the ground-level rat/snake models and farther from the ceiling plane; upper ceiling panels should no longer dominate the forward view at near-horizontal pitch.
- Weapon and flashlight mount positions should follow the corrected camera automatically. The beam should originate from the operator's lower chest/weapon position while remaining aligned to the camera's forward direction.
- Verify floor texture, water, grass and obstacle contact at several map locations. If a ceiling-looking surface remains after `CAMZ 0.68`, inspect the corresponding tile floor/ceiling winding and world mesh cell coordinates next; do not raise the camera again by guesswork.

### Required device regression tests

1. On the same 2D tile shown in TrashTest#35, enter FPS and verify `CAMZ` is close to 0.68.
2. Look straight ahead with pitch near zero. Floor tiles and enemies must appear at plausible ground-level positions; the ceiling should be above the normal field of view except when intentionally looking up or very near a low ceiling.
3. Toggle the flashlight ON/OFF and verify its hotspot lands on the floor/obstacles in front of the player, not the ceiling.
4. Fire/reload and verify the AK remains in the intended lower-right bodycam composition after the camera height change.
5. Return to 2D immediately; verify the existing Noosa shader-cache fix, Hero tile, HP and open-door state remain correct.
6. Re-test after turning and moving through a doorway; confirm no camera-height discontinuity.


### State-contract regression fix and CI validation

- The state snapshot originally ended at the active weapon field (`OUTPUT_FLOATS=552`). Exporting the authoritative eye height appends one final float at index `552`, so the new total is `553`.
- The first CI attempt correctly caught two unit tests that still asserted the old array length. Commit `7c6748c` updates those contract assertions and explicitly verifies that the snapshot eye-height field is `0.68`.
- Rust CI on `7c6748c` passed completely: formatting, all workspace tests, Clippy and migration metrics.
- The Android debug APK build for `7c6748c` is currently running. Do not distribute or install an earlier artifact as containing this eye-height correction.


## Issue #465 — AK-102 and wolf paws must be a fixed screen-space overlay (2026-12-10)

Source: https://github.com/WolfCody/RUST_COOL_Dungeon/issues/465

The issue explicitly limits this change to the first-person weapon and hands. It requires a bottom/right-of-centre screen anchor, barrel up-left toward the crosshair, muzzle just below/right of the crosshair, 40–50% screen-height size, no mirroring/upside-down orientation, independence from world camera yaw/pitch/position/CAMZ, lighting independent from world darkness, and HUD/buttons drawn afterwards.

### Visual review of all issue attachments

- The portrait screenshot from the other assistant is a prompt/summary image, not a separate game frame. It repeats the same requirements and includes thumbnails of the game captures.
- Game frame `becf69c7-f564-475e-b382-3e06f83ecadb.jpg`: HUD shows yaw `153°`, pitch `-10°`, CAMZ `1.36`; the weapon/paw silhouette is dark and clipped at the top-right of the rendered world rather than resting at the lower-right.
- Game frame `b5e0aecf-9a8b-456f-9b84-3a12d9d3cd80.jpg`: yaw `106°`, pitch `-83°`, CAMZ `1.36`; the same upper-edge weapon/paw cluster remains visible while the view is steeply pitched down.
- Game frame `154bffa8-5ec5-4ea8-8e78-637e46adb4ef.jpg`: yaw `295°`, pitch `-82°`, CAMZ `1.36`; the dark weapon/hands remain near the upper edge while the camera orientation is very different.
- Across these frames the viewmodel is visibly misplaced, dark and detached. Its screen position/orientation does not match a stable body-mounted screen overlay.

### Why the previous Java path failed

- The renderer used a second `PerspectiveCamera` for the weapon, but `configureWeaponCamera()` copied `worldCamera.position`, `worldCamera.direction` and `worldCamera.up`. That was a separate pass, not a screen-space overlay.
- `buildWeaponModelMatrix()` anchored `weaponPosition` from the copied camera position and camera direction/right/up vectors. It also calculated camera yaw/pitch deltas and added spring lag to `weaponForward` / `weaponUp`. Therefore yaw, pitch, camera position and CAMZ all affected the weapon transform; near-vertical pitch could send the rifle/hands toward the top edge or rotate them away from the intended bodycam pose.
- `drawWeaponMesh()` used the world shader and `setWorldUniforms()`, so the viewmodel inherited world sun direction, world fog, muzzle/flash and flashlight lighting. In the dark bodycam scene this could make the dark AK/paws nearly black.
- The weapon was drawn after the world and the depth buffer was cleared, but it still used a perspective camera and world-space transform. "Drawn last" alone did not make it screen-space.
- The old muzzle/flashlight mount was derived from the same world-attached weapon matrix, coupling the world lamp to viewmodel presentation. These responsibilities are now separated.

### Fixed screen-space overlay implemented

- Commit `bd4e117` replaces the perspective weapon camera with a dedicated `OrthographicCamera`. It is configured only from the low-resolution render target width/height and a fixed screen-facing direction; it never reads world yaw, pitch, player XYZ or CAMZ.
- The weapon model matrix is a fixed proper 3D rotation (positive determinant, no negative scale/mirror):
  - Local `+X` (stock-to-muzzle) projects up-left: `(-0.80, +0.60)`.
  - Local `+Y` projects up-right: `(+0.60, +0.80)`.
  - Local `+Z` faces the overlay camera.
- The actual Rust muzzle socket from the current weapon vertex stream is used to calculate the anchor. The target muzzle position is `53% width / 48% height`: just right and slightly below the crosshair. The stock projects lower-right; grip/support forearms extend toward the bottom edge.
- Model scale is `0.13 * renderTargetHeight`, not a fixed pixel size. With the current AK socket and the authored paw endpoints, the intended full composition is approximately 42–46% of target height. This is a source-derived layout estimate, not a measured handset result.
- A dedicated viewmodel shader applies only a stable, mild studio light and a minimum graphite visibility floor. It does not sample the world flashlight, fog, world sun, world muzzle flash or world darkness.
- Render order is now opaque world → world-space flashlight beam → screen-space AK/paws → screen-space muzzle flash → retro output. The Noosa FPS scene draws the HUD/buttons after the renderer output, so controls remain above the weapon.
- Only small Rust movement bob, recoil offset and reload dip affect the overlay anchor. Rust still animates magazine/bolt geometry. Camera yaw/pitch/position/CAMZ and camera angular velocity do not affect the overlay transform.
- The world flashlight stays a world-space effect: its source is derived near the authoritative world camera/body position and its direction remains `worldCamera.direction`. The visual AK cant cannot steer the flashlight or Rust hitscan.

### Acceptance tests for the next Android build

1. Look straight ahead, then pitch fully up and fully down. The AK and hands must remain in the same lower-right screen-space composition; only small bob/recoil/reload motions are allowed.
2. Rotate through 0°, 90°, 180° and 270° yaw. The weapon must not rotate or slide with the camera.
3. Move around, lean and verify world position/CAMZ changes do not move the overlay anchor.
4. Check the muzzle stays near `(53%,48%)`, just below/right of crosshair; the crosshair remains fully visible.
5. Check the rifle is not upside down or mirrored: muzzle points up-left, stock is lower-right, receiver is readable, magazine is below the receiver, both wolf forearms enter from the bottom.
6. Confirm total viewmodel height is 40–50% of the rendered screen height and that all paws/stock remain inside the frame on the POCO F6 landscape aspect ratio.
7. Toggle flashlight and rotate the camera. World beam direction must follow camera aim, while the AK remains screen-locked and legible; world lighting must not black out the viewmodel.
8. HUD, touch controls and reload/weapon buttons must remain drawn on top of the viewmodel.
9. Confirm Rust aim ray, hitscan, crosshair, movement and collision are unchanged. Confirm 2D return/Noosa shader restoration still works.

### Current validation status

- Source implementation and documentation are committed; Android compilation and physical-device visual verification are still required.
- Do not call the AK fixed until the next APK passes the above pitch/yaw/position checks on device.


### Final overlay ordering refinement

- Commit `8812ae4` moves the AK/paw pass out of the low-resolution world framebuffer entirely. The sequence is now: 3D world + world-space flashlight → bodycam retro/lens post-process to the native display framebuffer → fixed orthographic AK/paw overlay → native-resolution Noosa crosshair/HUD/buttons.
- The viewmodel orthographic camera and scale now use the actual display width/height, rather than the 480-pixel world render target. Thus the 0.13 × screen-height model scale targets a real 40–50% of display height and is independent of low-resolution framebuffer scaling.
- The weapon and muzzle flash are not affected by world vignette, sensor grain, lens warp, world light, fog or flashlight illumination. The separate world flashlight still follows the authoritative camera direction.
- Commit `7be6d79` updates the scene-layer comment to reflect the actual ordering: crosshair, touch hints and HUD are drawn after the screen-space overlay.
- Source-derived projection target for the AK muzzle remains `(53% width, 48% height)`, just right/below the centred crosshair; model local +X points up-left, the stock remains lower-right and wolf forearms extend toward the bottom edge.
- The new ordering is source-verified but still requires Android build success and physical-device acceptance tests from this section.


### Native-resolution final compositor pass (issue #465)

- `8812ae4` moves the AK/paw draw completely outside the low-resolution world framebuffer. The final order is now: render 3D world + world flashlight into low-res scene buffer → upscale/apply world-only bodycam post-process onto the native display framebuffer → draw AK/paws with the fixed orthographic overlay camera → draw muzzle flash at the exact overlay muzzle socket → the owning `FpsFrameLayer` draws crosshair, touch hints and HUD at native resolution.
- This is stricter than merely drawing after the world inside its framebuffer: the overlay no longer receives the world fisheye warp, vignette, sensor grain, scanlines, quantization, fog, flashlight or world lighting. It also uses actual `Gdx.graphics.getWidth()/getHeight()` dimensions for its orthographic viewport and scale.
- The overlay camera remains a fixed screen camera (`direction=(0,0,-1)`, `up=(0,1,0)`) with position derived only from screen dimensions. The fixed model basis is a proper rotation with determinant +1, so the AK is not mirrored even though the visible side is the local -Z side.
- The actual muzzle socket is placed at 53% of screen width and 48% of screen height. The model scale is 13% of native screen height. For the authored muzzle/stock/paw coordinates this produces a diagonal side-profile from the lower-right stock toward the up-left muzzle, with forearms extending to the lower edge.
- HUD render-order comments in `RustFpsScene.FpsFrameLayer.draw()` were updated in `7be6d79`: crosshair and HUD are drawn after the renderer's weapon overlay, so they remain on top.


### Viewmodel brightness and Android compile correction

- `83d0c70` lifts the dedicated screen-space studio shader's graphite palette (multiply authored RGB by 1.85 with a minimum of `[0.075, 0.082, 0.090]`). This is intentionally isolated to the overlay; it does not brighten the 3D world or HUD.
- The first Android build after moving the viewmodel out of the world framebuffer found a Java scope error: the muzzle-flash envelope `flash` was declared inside the FBO try block but read by the screen-space overlay after that block. This was the only reported Java compiler error in those builds (`FpsGpuRenderer.java:457–458`, missing symbol `flash`).
- `801b634` moves the flash-envelope calculation to the outer frame scope before beginning the world framebuffer, so both world muzzle illumination and the native-resolution muzzle overlay can read the same bounded per-frame value.
- Rust CI and Android CI have been triggered again for `801b634`. Do not install the earlier failed APK attempts; wait for the current run to complete its compile, JNI verification and artifact upload.
