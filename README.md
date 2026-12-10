# RUST COOL Dungeon

An independent fan-made game project in development: a **fast, hardcore, real-time first-person shooter** with an original gritty retro-horror 3D presentation and chaotic dungeon encounters. **Android is the only supported application platform.** The repository still contains inherited Shattered Pixel Dungeon Java code while the Rust runtime and campaign migration are in progress; see the [licensing and clean-rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md).

## Project direction

- **First-person real-time FPS:** continuous movement, responsive Android touch/gyro aiming, automatic and semi-automatic firearms, real-time reloads and continuously acting enemies. No turn-based player/enemy action queue in FPS mode.
- **GLES3 3D world:** the Android FPS path has a perspective/depth world renderer hosted in the existing LibGDX EGL context. Rust builds cached world geometry and supplies real-time simulation, enemy and viewmodel data; Java/LibGDX currently submits GLES3 draw calls. Rust DDA remains required for gameplay hitscan/occlusion/line-of-sight, not screen-column presentation.
- **Bodycam visual direction:** camera sway/impact, shared fisheye lens, low-resolution retro-horror post-processing, low-poly world/enemy proxies and a dedicated first-person weapon pass. Follow the [Visual Style Guide](docs/VISUAL_STYLE_GUIDE.md).
- **Android-only:** Gradle application target is `:android`; desktop and iOS application targets are not supported.
- **Rust-first simulation:** the active FPS session uses Rust for fixed-step movement/collision, camera/aim state, weapon/reload/hitscan, tracked enemy behavior, world mesh and viewmodel state. Android/Java still owns platform lifecycle, HUD/input adapters, GLES3 command submission and the original campaign generator/save objects.
- **Migration targets:** at least **75% Rust production SLOC** is the interim milestone; **100%** is the final goal. The repeatable SLOC report is the source of truth. A subsystem only counts as migrated after its Android production path uses Rust and parity/integration tests pass.
- **Seed-preserving campaign:** the original generated Java campaign floor is currently the source of truth. `FpsLevelSnapshot` transfers the existing map, seed/depth/branch and selected actors/items to Rust for 3D conversion; do not regenerate the floor just to render it in 3D. FPS movement now invokes the original `Level.occupyCell(hero)` callback for newly entered cells and reconciles resulting terrain/actor/heap changes back into Rust; this restores original cell-entry effects without implying that all turn-based ticks or Mob abilities are migrated. See [Seed Preservation and 3D Levels](docs/SEED_PRESERVATION_AND_3D_LEVELS.md).
- **Original identity and content:** create original enemies, items, events, environments, UI, models, audio and narrative. Do not present this project as the official upstream game.
- **AK-102-style viewmodel:** Rust processes the repository's low-poly glTF weapon asset into model-space foreground geometry, with a matte-black finish, attached wolf paws and a mounted tactical light. Its provenance and redistribution permission remain under review; technical integration does not imply license clearance. See [Asset Attribution](docs/ASSET_ATTRIBUTION.md).
- **Incremental transition:** retain Java/LibGDX compatibility code only while it has active Android production callers. Do not mechanically port the legacy turn scheduler into the FPS loop.

## Documentation

- **[Project context and continuation guide](docs/PROJECT_CONTEXT_AND_CONTINUATION.md)** — read first; current architecture, key decisions, verified state, limitations, PR history and ordered work plan.
- [Seed preservation and 3D level conversion](docs/SEED_PRESERVATION_AND_3D_LEVELS.md)
- [Original Mob class to 23 visual archetype coverage](docs/MOB_ARCHETYPE_COVERAGE.md)
- [Android GLES3 renderer design](docs/GPU_RENDERER_DESIGN.md)
- [Real-time FPS gameplay and Rust architecture](docs/FPS_GAMEPLAY_DESIGN.md)
- [Android first-person pseudo-3D rendering and weapon assets](docs/PSEUDO_3D_DESIGN.md)
- [Mandatory visual style guide](docs/VISUAL_STYLE_GUIDE.md)
- [Rust migration roadmap and 75%/100% gates](docs/RUST_MIGRATION.md)
- [Asset attribution and licensing register](docs/ASSET_ATTRIBUTION.md)
- [Licensing and clean-room rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md)
- [Quick Android setup](docs/quick-setup.md)
- [Getting Started](docs/getting-started.md)
  - [Compiling for Android](docs/compiling-for-android.md)
- [Recommended changes](docs/recommended-changes.md)
- [Standalone Apache Rust core](standalone/README.md)

## Rust and Android validation

From the repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
./gradlew :android:assembleDebug
```

The Rust `dungeon-fps` crate contains fixed-step timing, continuous movement/collision, touch/gyro-compatible look input, aim rays, real-time weapon fire/reload/recoil timers, a 50 ms bolt cycle and a 45 ms muzzle-flash envelope, 3D hitscan against cylindrical enemy hitboxes, target health/shield damage updates, and a continuous enemy brain with visibility/hearing inputs, pursuit, attack telegraphs and timed attack events. `dungeon-render` contains gameplay DDA queries, a cached triangle world-mesh builder, and the glTF-backed model-space AK/wolf-paw viewmodel pipeline. `dungeon-core` includes Java-compatible `DungeonSeed` parsing, formatting, text-hashing and random-code utilities, plus shared combat, gas and freezing-effect decision rules.

The active FPS runtime is Rust-owned while the FPS scene is running, but the project is not yet a complete Rust migration. The legacy Java campaign generator, original actor/loot/save semantics, many item and boss abilities, and Android/LibGDX platform/render-command glue still exist. In particular, the current seed bridge preserves and converts the already-generated legacy map; it does **not** yet provide a fully parity-tested Rust dungeon generator. Enemy visuals currently use 23 low-poly archetype IDs/proxies rather than unique imported models and fully ported behavior for every original Mob class.

The SLOC report measures source volume, not runtime integration. Never copy a historical percentage forward; run `tools/rust_migration_metrics.py` on the exact commit being reported.

## Licensing status

**The repository is Apache-2.0 licensed as a whole.** 🤗 The new `standalone/` package is separately marked Apache License 2.0; that license does not relicense the legacy application. See [LICENSING_AND_CLEAN_REWRITE.md](docs/LICENSING_AND_CLEAN_REWRITE.md) before changing distribution or asset licensing.
