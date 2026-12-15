# Wolf Verticality — first campaign slice

This branch enables a seed-selected raised corridor on normal sewer floors 1–4, branch zero, only when a five- to nine-cell straight plain-floor corridor or hall with real walls on both flanks exists. Width may be one, three or five cells. The inner rows form a full-width four-tread rise, 0.60 m raised landing (up to 25 cells), and four-tread descent. Prefer a wider then longer suitable hall; keep the outer approach rows flat. Side exits, secret doors, pits, and special terrain cannot be used as supporting walls. Rust owns selection and elevations. The Java snapshot merely copies the rows into the existing height-field JNI path. No map IDs, room topology, campaign RNG, saved indices, bosses, Surface or save format are changed. No suitable passage means a flat original floor.

The existing movement controller, stair mesh, enemy/item render heights, and vertical ray checks consume the same height field. This is single-layer terrain, not simultaneous floors. Re-entering the same unchanged map with the same seed reproduces the patch. If terrain topology changes, a later snapshot may select another suitable corridor; the current live session retains its authored metadata. The restriction to plain floor and real side walls is intended to minimize that possibility. A fixed-step controller regression walks and sprints through the generated long passage in both directions. Device acceptance must verify ascent/descent, low-speed walking and sprint, enemies and loot on the landing, floor reload and 2D fallback.

## Next vertical milestones

1. Wider raised halls now share the same height-field projection as corridors. Next: authored longer stair flights, more varied rooms, explicit navigation and clearance parity.
2. Add layer-qualified room/cell identity, floor spans and portal graph in Rust; represent two traversable elevations at the same XY.
3. Layer-aware capsule collision, enemy navigation, hitscan and projectiles, mesh visibility and independent lighting per layer; retain old floor-index save compatibility through a versioned mapping.
4. Introduce the first true stacked room behind a lab flag; migrate to campaign only after Android device and save/load checks.

Do not describe the first slice as full multi-storey support. Do not merge before Rust/Android CI and visual acceptance. Independent from #672's lift transition.
