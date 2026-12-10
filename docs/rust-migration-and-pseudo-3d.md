# Current Rust migration and pseudo-3D direction

> This is the status index. The canonical gameplay, rendering and art-direction specifications are linked below. If older documents or historical text disagree with these decisions, follow the current specifications.

## Binding project decisions

- **Platform:** Android only. Do not restore an iOS or desktop application target.
- **Gameplay:** continuous real-time first-person movement and camera control. Do not bring the legacy turn scheduler into the new real-time loop.
- **Main camera:** perspective first person with continuous yaw and pitch. Oblique projection is reserved for a minimap or debug overlay.
- **Visual direction:** original gritty retro pseudo-3D horror, using the broad art direction of *Buckshot Roulette* as an aesthetic reference only. See [VISUAL_STYLE_GUIDE.md](VISUAL_STYLE_GUIDE.md). Do not copy protected scenes, compositions, models, characters, UI, textures, effects or audio.
- **Rendering:** combine Rust DDA wall queries with depth-aware scene rendering and original low-poly meshes/billboards. The grid remains the source of truth for world/gameplay data.
- **Rust migration:** reach at least 75% of maintained production SLOC as the interim milestone and 100% as the final target. Measure only with `tools/rust_migration_metrics.py`; do not inflate the numerator with disconnected or duplicate code.
- **Production integration:** a subsystem is migrated only when Android production code actually calls the Rust implementation and parity/integration tests pass.

## Verified repository status

The status below reflects `main0` at the time of this update:

- Android is the only supported application target; no iOS or desktop application target is maintained.
- The inherited Dungeon remains the default. `FPS MODE` opens the separate `RustFpsScene` test arena.
- The Rust FPS runtime is connected to Android through a handle-based JNI session. Rust owns movement/collision, camera yaw/pitch, weapon state, hitscan/occlusion, enemy AI, HP/damage and AK viewmodel projection/animation state.
- The repository contains a low-poly AK-pattern OBJ/MTL viewmodel loaded and projected by Rust, plus two procedural black-wolf paws (dark fur, digits and graphite claws) generated in Rust. Android renders the 12-float-per-triangle viewmodel stream through an isolated GLES depth-tested mesh pass and draws DDA wall data separately.
- `dungeon-render` provides CPU-side DDA wall queries and Rust viewmodel projection. The AK and paws now use a separate GLES2 foreground mesh with its own cleared depth buffer, per-vertex perspective depth and CCW back-face culling. The side-view projector now maps model X to horizontal, Y to vertical and Z exclusively to depth; procedural forearms and digits use rounded tapered segments rather than cuboid blocks. The HUD uses a generated outlined wolf silhouette beside a live HP bar. This is not a complete world GPU renderer: floor/ceiling casting, shared wall/actor depth occlusion, material atlases, localized GPU lighting and physical-device profiling remain open tasks.
- Android touch input is multi-pointer: movement, look and held fire are tracked independently, supporting simultaneous aim/fire and second-pointer aim handoff.
- The FPS arena still contains a Rust-generated synthetic map and one synthetic enemy. Live campaign levels, production `Char`/`Mob` snapshots, campaign persistence and level transitions have not been integrated.

## Production-SLOC status

The latest successful measured Rust workflow in the feature sequence is [run #48439198465](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48439198465), on commit `ec6301af07ad84019d27008989fd379dbd66e255`:

| Measure | Verified value |
|---|---:|
| Rust production SLOC | 12,316 |
| Non-Rust production SLOC | 166,279 |
| Total eligible production SLOC | 178,595 |
| Rust share | **6.90%** |
| Interim milestone | **75.00%** |
| Gap to interim milestone | **68.10 percentage points** |
| Final target | **100.00%** |

This is a measured baseline from that exact successful commit, not a claim that later multi-touch sensitivity changes have already passed Rust CI. Those changes alter a numeric default, not the number of production lines; the updated Rust look tests must pass before treating that latest change as verified.

## Required checks for Rust changes

Run from the repository root before each Rust code commit:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

Keep unit/regression tests with each migrated behavior. Compare deterministic results against legacy fixtures where practical. Avoid mechanical translation of the old turn-based scheduler.

## Incremental implementation order

1. Continue small, complete Rust gameplay slices with regression coverage and real Android production callers.
2. Complete the first-person renderer in layers: wall depth, floor/ceiling, scene depth/occlusion, lighting, then post-processing.
3. Create a compact Android greybox room that validates the visual style guide before building a larger environment catalogue.
4. Add original or correctly licensed 3D assets through a documented provenance/attribution process. A model file being present does not by itself mean it is loaded or displayed by the game.
5. Validate Android builds, touch responsiveness, frame pacing, memory use, thermal behaviour and deterministic gameplay before calling a milestone complete.

## Canonical documents

- [Real-time gameplay architecture](FPS_GAMEPLAY_DESIGN.md)
- [Pseudo-3D renderer specification and technical status](PSEUDO_3D_DESIGN.md)
- [Visual style guide](VISUAL_STYLE_GUIDE.md)
- [Rust migration roadmap and module inventory](RUST_MIGRATION.md)
- [Asset provenance and licence register](ASSET_ATTRIBUTION.md)
- [Game concept](MOD_CONCEPT.md)
- [Android build guide](compiling-for-android.md)
