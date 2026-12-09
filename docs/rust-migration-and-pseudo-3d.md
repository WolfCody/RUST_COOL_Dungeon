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

The following inventory was checked against the complete recursive `main0` Git tree at commit `f9cbd323fe9976a079fd8a31420df2b2cd508cad` (before the documentation-only commits that add this index and the visual guide):

- **No committed 3D mesh/model file was found.** No `.glb`, `.gltf`, `.obj`, `.fbx`, `.blend`, `.dae`, `.ply`, `.stl` or equivalent scene/model file appears in the tree.
- The repository does contain 2D PNG sprite sheets, textures and interface assets. Those are not 3D models.
- **No `ios/` directory exists.** Android is the only supported application target.
- `dungeon-render` contains projection math and CPU-side DDA grid raycasting. It is not yet a complete GPU renderer, mesh loader or Android scene pipeline.
- The Android application still starts the inherited Java/LibGDX runtime. The newer Rust gameplay/rendering foundations are not yet the authoritative Android runtime.

Repeat the inventory when original mesh assets or the Android renderer are added. Do not mark 3D integration complete until source assets, a runtime loading path, rendering tests and provenance records are present.

## Production-SLOC status

The latest successful full Rust workflow verified in the current history is [run #48401433964](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/48401433964), on commit `c54ee457a99211f4b7d8c731690b6629f9605c56`. It passed formatting, workspace tests, Clippy with warnings denied and the migration metrics script. That commit's recorded Rust share was **4.60%**.

Since that validated baseline, the `main0` code diff added **74 production SLOC** in `dungeon-fps/src/combat.rs` and **4 production SLOC** in `dungeon-fps/src/lib.rs`; no non-Rust production source changed, and the metrics script itself is unchanged. Applying its existing counting rules gives the current source-tree estimate:

| Measure | Current `main0` estimate |
|---|---:|
| Rust production SLOC | 8,058 |
| Non-Rust production SLOC | 165,437 |
| Total eligible production SLOC | 173,495 |
| Rust share | **4.64%** |
| Interim milestone | **75.00%** |
| Gap to interim milestone | **70.36 percentage points** |
| Final target | **100.00%** |

This 4.64% value is recalculated from the last passing metrics baseline and the complete subsequent source diff; it is not a claim that a newer full workflow has already passed on the current head. Re-run the metric script on the exact commit before publishing the next report:

```sh
python3 tools/rust_migration_metrics.py
```

The 75% interim milestone and 100% final goal remain future targets. File counts, documentation and unconnected Rust kernels do not count as production integration.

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
