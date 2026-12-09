# Pseudo-3D rendering concept

## Status

**Design proposal only.** This document records a possible visual direction for the fork. It does not enable a 3D renderer, change the current camera, or alter gameplay. The existing 2D presentation remains the default until a prototype proves that the visual gain is worth the performance and compatibility cost.

## Goal

Explore a restrained pseudo-3D look while preserving the readable grid-based roguelike structure, pixel-art identity, and predictable tactical visibility. The first implementation should be an optional rendering layer, not a rewrite of dungeon simulation.

## Proposed visual model

### 1. Grid remains authoritative

Gameplay continues to use integer tile coordinates. Movement, collision, line of sight, pathfinding, and turn scheduling remain two-dimensional and deterministic. A render transform may add apparent height and depth, but must never change logical tile occupancy.

### 2. Depth and draw ordering

Each renderable object can expose:
- logical tile position (x, y);
- optional elevation z for stairs, platforms, flying effects, and decorative props;
- a stable layer/category;
- a depth key derived from the projected foot point.

The renderer should sort by projected foot position (typically increasing screen-space Y), then by explicit layer and stable object ID. Stable tie-breaking prevents flicker when entities share a depth coordinate.

### 3. Perspective scaling

Use a bounded scale function based on distance from a virtual camera horizon. Keep the scale range deliberately narrow so nearby and distant tiles remain legible. The grid and hit-testing continue to use unscaled world coordinates.

### 4. Parallax backgrounds

Optional background planes may move at different fractions of camera displacement:
- distant architecture: very low parallax;
- mid-distance structures: moderate parallax;
- foreground decoration: stronger parallax.

Parallax must be cosmetic and must not affect map navigation or screen-space input mapping.

### 5. Pseudo-volume and lighting

Candidate techniques:
- wall side faces generated from existing wall tiles;
- top/side shading with a small fixed palette;
- contact shadows beneath characters and props;
- subtle ambient occlusion at corners;
- directional light masks with a strict sprite-budget;
- height offsets for projectiles and flying entities.

Avoid expensive per-pixel effects on mobile devices. Prefer batched geometry, cached masks, and palette-aware shading.

## Projection and coordinate contract

The first prototype should use a fixed oblique/isometric projection with no perspective distortion. A grid cell at logical coordinate `(x, y)` and elevation `z` is projected as:

```
screen_x = origin_x + (x - y) * tile_width / 2
screen_y = origin_y + (x + y) * tile_height / 2 - z * elevation_pixels
```

Here, `tile_width` and `tile_height` are the full dimensions of a floor diamond. The projection is a presentation transform only: the simulation continues to store integer `(x, y)` cells, and save data does not store projected screen coordinates.

Pointer handling must apply the inverse ground-plane transform and then test candidate elevated surfaces from the topmost visual layer downward. The selected result must resolve to one logical cell before gameplay input is dispatched. Never infer collision, reachability, or attack range from projected pixel overlap.

Use a stable draw-order key such as:

```
(projected_foot_y, explicit_layer_priority, stable_entity_id)
```

The actor's foot point, not the top of its sprite, controls depth order. Elevation affects screen placement and occlusion, while the stable layer and ID break ties deterministically. The first prototype should not add camera rotation until inverse hit-testing is proven.

## Prototype acceptance tests

- Project known grid coordinates and compare them against fixed expected pixel coordinates.
- Invert the projection for cells at multiple elevations and verify that hit-testing resolves the expected logical cell.
- Render two actors crossing each other and assert stable, flicker-free draw ordering.
- Test wall occlusion while preserving a readable actor silhouette and a way to reveal a hidden player.
- Compare the same gameplay actions in flat 2D and pseudo-3D modes; the selected tile and simulation result must be identical.

## Rust architecture direction

Keep the future renderer isolated from gameplay:
- dungeon_core: authoritative grid, entities, and simulation state;
- dungeon_render: projection, depth keys, draw lists, lighting data, and render interpolation;
- platform adapter: graphics context, texture upload, input conversion, and lifecycle.

A future render item could carry world_x, world_y, elevation, layer, and a stable ID. Projection converts this into screen coordinates and a sortable depth key. No renderer should mutate the simulation state.

## Prototype milestones

1. Add unit-tested projection and depth-sort math using synthetic scenes.
2. Render one room with optional wall side faces and contact shadows.
3. Add a toggle to compare the current 2D renderer and pseudo-3D prototype.
4. Test readability at small phone resolutions and on low-end Android hardware.
5. Profile frame time, memory, overdraw, and battery impact before expanding the effect.
6. Only then decide whether pseudo-3D should become a default visual mode.

## Risks and safeguards

- **Readability:** maintain clear tile boundaries, silhouettes, and attack ranges.
- **Input mismatch:** hit testing must invert the camera transform.
- **Performance:** cache static geometry and keep dynamic lighting bounded.
- **Accessibility:** preserve a flat 2D mode and avoid camera motion that can cause discomfort.
- **Scope creep:** do not mix renderer work into the first gameplay-logic migration milestones.
