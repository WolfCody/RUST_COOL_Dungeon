# Standalone Rust core

This directory is the beginning of the independently authored game runtime.
It is a separate Cargo package under Apache License 2.0 and does not link to,
import, or mechanically translate the inherited application.

## Current vertical slice

- **Grid model:** checked integer tile coordinates and a safe row-major map.
- **Procedural levels:** seeded room placement, one-tile room clearance,
  connected L-shaped corridors, fixed outer walls and designated entrance
  and exit cells. The generator rejects invalid settings and reports when it
  cannot place the requested number of rooms.
- **Actors and combat:** stable actor IDs, logical-grid positions, faction checks, health and armor state, deterministic damage reports, capped healing, and defeated-actor rules.
- **Turn loop:** deterministic player movement, explicit turn accounting,
  exit detection and diagonal corner blocking. Generated floors can be consumed
  directly into a playable `GameState`.
- **Combat prototype:** uniquely identified enemies occupy walkable cells,
  block movement while alive, and can be attacked at Chebyshev distance one.
  Damage is deterministic, capped by remaining health, and a defeated enemy
  releases its tile. Adjacent enemies receive a response phase, with diagonal
  attacks blocked by walls and player defeat stopping further attacks.
- **Pathfinding:** deterministic A* over eight directions. Straight steps cost
  10, diagonal steps cost 14, and diagonal corner cutting is forbidden.
- **Pseudo-3D projection:** oblique grid projection plus inverse ground-plane
  mapping for pointer picking.
- **Draw ordering:** stable back-to-front sorting by projected foot position,
  render layer and entity ID. This affects presentation only.
- **Quality:** unit tests cover map bounds, movement, deterministic generation,
  entrance-to-exit reachability, a full generated-floor playthrough, enemy
  spawning, melee combat and enemy response phases, pathfinding, projection
  and depth ordering.
  A dedicated workflow checks formatting, tests and Clippy.

The game grid remains authoritative. Render coordinates, depth sorting and
screen-space overlap never determine movement, collision or attack validity.
A fixed seed makes a generated floor reproducible, which is useful for bug
reports and deterministic test fixtures.

## Test

From the repository root:

```sh
cargo fmt --manifest-path standalone/Cargo.toml --all -- --check
cargo test --manifest-path standalone/Cargo.toml --all-targets
cargo clippy --manifest-path standalone/Cargo.toml --all-targets -- -D warnings
```

GitHub Actions runs the same three gates for changes under `standalone/`.

This package is not yet connected to the inherited application and does not
claim save compatibility, content parity or a finished renderer. Keep new work
here independently specified and record provenance before adding third-party
code or assets.
