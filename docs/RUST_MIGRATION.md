# Rust migration roadmap

## Product and platform contract

RUST COOL Dungeon is an **Android-only**, fast, hardcore, real-time first-person shooter. The new runtime must use continuous movement, free look/aim, real-time weapon handling and continuously updated enemies. The old tile-turn scheduler is legacy code and must not be copied into the FPS loop.

- **Interim Rust milestone: at least 75%** of maintained production SLOC.
- **Final Rust goal: 100%** of maintained production SLOC, except unavoidable Android bootstrap/platform glue where an explicit exception is documented.
- Android is the only supported application target. The desktop Gradle module and desktop build guides are being removed. Host Rust checks remain development checks, not another supported game platform.
- Every migration report must come from `tools/rust_migration_metrics.py` on the exact commit being reported. File counts are not a migration percentage.

## Current implementation state

The inherited Android app still launches the Java/LibGDX application. The Rust crates contain tested algorithm and FPS foundations, but the Rust runtime has **not yet replaced the Android application's authoritative game loop**. Do not claim a subsystem is migrated until its production callers use the Rust implementation.

| Crate | Existing responsibility | Remaining work |
|---|---|---|
| `dungeon-core` | Grid/geometry, Java-compatible RNG, visibility/shadow casting, ballistic tracing, combat arithmetic, HP/damage, inventory/buffs and reusable kernels | Complete Android caller adapters, parity fixtures and remaining gameplay/content systems |
| `dungeon-pathfinding` | Rust pathfinding and mob-pathing kernels | Connect real level/actor data and verify behavior against legacy fixtures |
| `dungeon-fps` | Fixed-step clock, continuous movement/collision, look input, aim ray and real-time weapon/reload/recoil timers | Add hit volumes/damage, enemy runtime, richer controller features and Android integration |
| `dungeon-render` | Oblique projection/debug math and CPU-side DDA grid raycasting | First-person wall/floor rendering, depth buffer, occlusion, lighting, viewmodel pass and Android GPU integration |
| `dungeon-content` (planned) | — | Versioned definitions for weapons, enemies, items, spawn rules and balance |
| `dungeon-save` (planned) | — | Versioned continuous-world/player/weapon saves and legacy save import/export |
| `dungeon-platform` (planned) | — | Android Activity/surface lifecycle, touch/gyro input, audio and device capabilities |
| `dungeon-app` (planned) | — | Android runtime orchestration and Rust entry point |

Keep simulation code independent of LibGDX, Android APIs and JNI. Connect it to Android through a narrow, coarse-grained boundary; do not make one JNI call per movement or weapon field.

## SLOC measurement and milestones

The scanner counts non-empty, non-comment-only production source lines and excludes tests, generated output, build folders, assets and documentation. Its maintained roots are:

- `rust/`
- `core/src/`
- `SPD-classes/src/`
- `android/src/`
- `services/`

The removed `desktop/src/` tree is not part of the Android-only product and must not remain in the measurement denominator. The separate `standalone/` clean-room package is excluded because it is not a port of the inherited Android runtime.

Run:

```sh
python3 tools/rust_migration_metrics.py
```

The report shows the current Rust share, the gap to the 75% interim milestone and the 100% final goal. Recalculate after every substantial migration or source-scope change. Historical percentages must not be copied forward as current measurements.

## Migration rules

1. **Preserve a working Android baseline.** Keep the current application buildable while Rust vertical slices are developed.
2. **Inventory before porting.** Map Java callers, platform dependencies, serialization formats, save compatibility and behavior.
3. **Port reusable deterministic systems first.** Geometry, grids, RNG, ray traversal, pathfinding, combat arithmetic and data transformations need Rust unit tests and Java golden fixtures.
4. **Build the real-time FPS loop separately.** Use a bounded fixed-step simulation and render independently. Do not port `Actor.act()`, `Actor.spend()` or tile-action queues into the FPS runtime.
5. **Connect complete vertical slices.** A player must be able to move, aim, fire and reload against an enemy in a first-person room before expanding content.
6. **Switch Android production callers one subsystem at a time.** Use a narrow adapter and retain Java rollback code only while it still has active callers.
7. **Migrate saves explicitly.** Use versioned Rust data models and round-trip fixtures. Never silently discard unknown fields or overwrite existing user saves.
8. **Remove Java only after replacement is complete.** Confirm no production caller remains, tests and parity fixtures pass, and Android build/device smoke tests succeed.
9. **Re-measure SLOC.** A parallel Rust reimplementation does not count as migrated until the Android production path calls it.

## Priority sequence

### A — FPS foundation
- Continuous player coordinates and movement/collision.
- Android touch-look, optional gyroscope, yaw/pitch limits and aim ray.
- Real-time weapon state, automatic/semi-automatic cadence, ammunition, reload and recoil.
- Hit volumes, deterministic hit resolution, health and damage events.

### B — First playable Android vertical slice
- One small room with DDA wall queries and first-person wall visibility.
- One player, one enemy, one weapon and real-time damage.
- Android touch controls, HUD, sound and lifecycle handling.
- Deterministic replay tests and a physical-device smoke test.

### C — Pseudo-3D renderer and content
- Perspective first-person camera; DDA wall projection and depth buffer.
- Floor/ceiling, low-poly props/enemies, occlusion and localized lighting.
- Dedicated weapon viewmodel pass; first model candidate only after licensing approval.
- Android performance, memory, heat and touch-to-view latency tests.

### D — Legacy gameplay migration
- Reusable inventory, items, buffs, room generation, enemy behavior, saves and UI models.
- Java/Rust compatibility fixtures for every switched subsystem.
- Delete obsolete Java gameplay classes only when all Android call sites are migrated.

### E — Completion gates
- At least 75% Rust production SLOC for the interim milestone.
- 100% Rust production SLOC for the final migration goal, with documented Android platform-glue exceptions only.
- Android debug/release Gradle builds and install/launch smoke tests pass.
- Rust formatting, tests and Clippy pass; no critical regressions, save loss or unresolved parity failures.
- The first-person renderer, weapon assets and performance claims are backed by committed files and reproducible tests.

## Licensing and provenance

The repository retains inherited Shattered Pixel Dungeon licensing obligations. A Rust rewrite or removal of a platform launcher does not relicense inherited Java/assets. Preserve upstream notices, track third-party assets and complete the separate review in [LICENSING_AND_CLEAN_REWRITE.md](LICENSING_AND_CLEAN_REWRITE.md) and [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md).
