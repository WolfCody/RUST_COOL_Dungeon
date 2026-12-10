# Seed-preserving 3D levels and legacy gameplay restoration

## Non-negotiable compatibility rule

A campaign floor must not be regenerated just to render it in 3D. The active Shattered Pixel Dungeon Level remains the source of truth for its seed, tile map, room layout, transitions, mobs, heaps, traps, plants, blobs and custom tilemaps until each gameplay subsystem has a verified Rust equivalent.

The FPS transition is a read-only adapter: FpsLevelSnapshot.captureCurrentFloor() captures Dungeon.seed, Dungeon.depth and Dungeon.branch, clones Level.map, and passes the current collision grid and selected live mob/item snapshots to the Rust runtime. It does not roll a new seed or call the level generator. Returning to campaign mode synchronizes player/mob position and HP back into the original objects. Keep this flow intact.

## Current pipeline

1. The legacy campaign generator creates the floor using its existing seed and Java-compatible random stream.
2. FpsLevelSnapshot captures the already-generated floor and stable campaign identity.
3. RustFpsBridge.nativeCreateFromLevel transfers the tile grid, collision flags, entrance/exit, mobs, heaps and backpack snapshot once.
4. dungeon-android builds a cached WorldMesh from the original terrain IDs.
5. GLES3 uploads the mesh once and only refreshes it when the world-mesh revision changes (for example, a door changes state).

## Seed compatibility

dungeon-core::dungeon_seed already ports the legacy seed-code conversion rules: nine-letter base-26 codes, canonical formatting, Java UTF-16 string hashing and signed 64-bit wrapping behavior. This is seed identity/parsing support, not yet a complete replacement for every legacy floor-generation RNG call sequence.

Do not replace the active Java generator with a new Rust generator until golden fixtures prove parity for the same seed/depth/branch/challenge flags; identical room graph and bounds; identical terrain map, doors and transitions; identical trap/plant/blob/custom-tile placement; identical mob class, spawn cell and generated loot; and identical RNG stream state after generation.

Until then, the quickest and safest 3D conversion is to mesh the generated legacy Level.map directly. This preserves the seed exactly and avoids expensive or risky regeneration.

## 3D terrain conversion

dungeon-render::world_mesh::build_grid_mesh converts the tile map into a triangle list with position, normal, UV and RGBA attributes. It supports walls, doors, floor/ceiling surfaces, chasm basins, vertical transitions from explicit height arrays, and low-poly obstacle props.

The current FPS adapter still supplies a uniform floor height (0.0) and ceiling height (2.8) for walkable cells. Chasms are rendered as deep pits, but true stair/ramp elevations and multi-storey vertical traversal still require elevation metadata and matching collision/physics support.

Legacy terrain material restoration now distinguishes grass, water, embers, traps, entrances/exits, pedestals and wells. Passable pedestal/well tiles receive low-poly geometry without changing their original collision flags. The original tile IDs remain authoritative for gameplay interactions.

## Mob restoration

FpsLevelSnapshot retains live original Mob references and sends up to MAX_ENEMIES = 32 active enemy snapshots to Rust. The FPS runtime owns their real-time movement, perception, attack timing and health while the campaign adapter writes position/HP/death results back to the original Mob objects on exit. This preserves the legacy mob death hooks and their normal XP/loot/badge side effects.

The visual archetype adapter maps the common sewer, prison, caves, city and halls enemies to low-poly render kinds. Vault Shaman and Vault Sentry are now mapped to their matching necromancer/guardian visual families. Unknown or modded classes must keep the generic fallback instead of being silently dropped.

Current limits that must remain explicit:
- only the nearest 32 valid enemy mobs are transferred to the FPS session;
- the renderer uses compact procedural enemy meshes, not the original sprite/animation implementation for every Mob class;
- original NPCs/allies and special actor scripts are not yet fully represented as FPS AI;
- mob loot and special death effects must continue to route through the original campaign objects when synchronizing back.

## Next migration order

1. Extend the read-only level snapshot to include explicit floor/ceiling elevation, water/pit/grass flags, trap/plant/heap/custom-tile records and room/region material identifiers.
2. Add golden snapshot tests keyed by seed/depth/branch so the same legacy floor always yields the same mesh input and mob/item spawn records.
3. Expand the Rust FPS mob registry and visual archetypes while preserving unknown-class fallback and the 32-enemy safety bound.
4. Migrate pickups, heap contents, traps, plants, blobs, doors, transitions and region-specific interactions one subsystem at a time.
5. Only after parity fixtures pass, move generation ownership from Java to Rust. Keep the same seed parser, RNG algorithm and exact random draw order.
6. Add per-cell elevation and matching 3D collision before enabling jumps, stairs, ramps or multi-level rooms.

## Validation expectations

- Same campaign save and floor produce the same worldSeed, depth, branch, tile IDs, entrance/exit and mob spawn records before and after renderer changes.
- Re-entering the same seed produces identical legacy map data.
- Chasm cells remain non-walkable and render below the floor plane.
- Doors update collision and mesh revision together.
- Every mob snapshot maps back to the same original Mob reference.
- Rust formatting, workspace tests, Clippy and Android debug APK build pass.