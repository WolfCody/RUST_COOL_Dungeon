# Per-tile floor heights and stepped stairs — external proposal

**Source:** proposal supplied by the project owner from Claude on 2026-12-10.  
**Status:** saved for investigation; this is a design proposal, not an implemented or verified feature.

## Original proposal

The existing FPS debug line already reports `FLOOR` and `CAMZ`. Give each tile its own floor height and represent stairs as small height increments.

Illustrative Rust snippet from the source:

```rust
const EYE: f32 = 1.36;
const MAX_STEP: f32 = 0.3;

fn try_move(p: &mut Player, x: f32, y: f32, map: &Map, dt: f32) {
    if let Some(h) = map.floor_at(x, y) { // None = wall
        if h - p.floor <= MAX_STEP {
            p.x = x;
            p.y = y;
            p.floor = h;
        }
    }
    let target = p.floor + EYE;
    p.cam_z += (target - p.cam_z) * (dt * 12.0).min(1.0);
}
```

- **Shape:** split a stair tile into five strips with heights 0.2, 0.4, 0.6, 0.8 and 1.0.
- **Rendering:** draw the top of each step and its front face (riser), otherwise gaps/holes may be visible.
- **Level change:** when the player reaches the last step, load the next Pixel Dungeon floor. This is proposed as simpler than stacking two floors vertically.
- The original author notes that names are examples and should be adapted to the actual code. If the renderer is a raycaster, the floor/wall drawing function is needed to place the risers correctly.

## Engineering notes before implementation

The snippet is conceptual and must not be copied verbatim without adapting it to the current Rust movement, collision and renderer architecture.

1. **Step-up and drop limits:** `h - p.floor <= MAX_STEP` only limits upward movement. A large negative height difference passes this test. Define separate maximum step-up and safe drop/fall rules, or explicitly validate the full allowed height interval.
2. **Movement collision:** sample the destination and, where needed, intermediate points along the movement segment. Preserve wall collision and axis sliding; do not let diagonal movement skip a riser or wall corner.
3. **Stair geometry:** five strips are one possible representation. Ensure collision samples and rendered geometry use the same height profile and coordinate convention. Draw top surfaces and risers with correct face winding/normals and depth.
4. **Camera height:** derive eye height from the authoritative Rust player floor/elevation plus the shared eye-height constant. Smooth camera height per frame using frame delta, but initialize it correctly on spawn, floor transitions and teleports. Avoid a second Java-side floor-height authority.
5. **Vertical gameplay:** decide explicitly whether this first pass supports only walkable stepped elevation on one floor, or true vertical traversal. A stair reaching its endpoint and loading the next Pixel Dungeon floor is a floor transition, not simultaneous multi-storey geometry.
6. **Debugging:** extend diagnostics to show player floor/elevation, sampled destination floor, step delta, camera target Z and actual camera Z. This should make ceiling/floor inversion and incorrect height sampling easier to diagnose.
7. **Regression tests:** cover flat ground, each stair strip, ascending and descending, excessive step-up, safe/unsafe drop, walls beside stairs, diagonal movement, floor transition, spawn/return-to-2D synchronization and camera-height convergence.

## Integration targets

Adapt this proposal to the current Rust-owned FPS movement/collision and `dungeon-render` world-mesh pipeline. Inspect the actual movement, map snapshot, mesh generation and Android camera bridge before choosing types or function names. Keep the change compatible with the project's Android-only target and preserve the existing campaign tile/HP/door synchronization.

## Acceptance criteria

- Player feet remain on the walkable floor surface; the camera eye remains at the configured eye offset above that surface.
- The player cannot walk through walls or climb a vertical discontinuity above the configured step-up limit.
- Ascending and descending stairs are traversable and visually continuous, with no missing riser faces or visible holes.
- Weapon/viewmodel remains a stable screen-space overlay and does not inherit floor elevation or camera pitch.
- 2D ↔ FPS transitions preserve the correct campaign tile, HP and door state.
- Rust tests and Android build pass; physical-device verification confirms the player is on the floor rather than the ceiling.

