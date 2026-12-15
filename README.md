# Rust Dungeon

An independent fan-made game project in development: a **fast, hardcore, real-time first-person shooter** with an original gritty retro-horror 3D presentation and chaotic dungeon encounters. **Android is the only supported application platform.** The repository still contains inherited Shattered Pixel Dungeon Java code while the Rust runtime and campaign migration are in progress; see the [licensing and clean-rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md).

## Project direction

- **First-person real-time FPS:** continuous movement, responsive Android touch/gyro aiming, automatic and semi-automatic firearms, real-time reloads and continuously acting enemies. No turn-based player/enemy action queue in FPS mode.
- **GLES3 3D world:** the Android FPS path has a perspective/depth world renderer hosted in the existing LibGDX EGL context. Rust builds cached world geometry and supplies real-time simulation, enemy and viewmodel data; Java/LibGDX currently submits GLES3 draw calls. Rust DDA remains required for gameplay hitscan/occlusion/line-of-sight, not screen-column presentation.
- **Bodycam visual direction:** camera sway/impact, shared fisheye lens, low-resolution retro-horror post-processing, low-poly world/enemy proxies and a dedicated first-person weapon pass. Follow the [Visual Style Guide](docs/VISUAL_STYLE_GUIDE.md).
- **Android-only:** Gradle application target is `:android`; desktop and iOS application targets are not supported.
- **Rust-first simulation:** the active FPS session uses Rust for fixed-step movement/collision, camera/aim state, weapon/reload/hitscan, tracked enemy behavior, world mesh and viewmodel state. Android/Java still owns platform lifecycle, HUD/input adapters, GLES3 command submission and the original campaign generator/save objects.
- **Migration targets:** at least **75% Rust production SLOC** is the interim milestone; **100%** is the final goal. The repeatable SLOC report is the source of truth. A subsystem only counts as migrated after its Android production path uses Rust and parity/integration tests pass.
- **Seed-preserving campaign:** the original generated Java campaign floor remains authoritative. Each FPS snapshot is bound to its exact `Level` object and seed/depth/branch identity; stale-floor state cannot overwrite the next floor. FPS movement invokes original `Level.occupyCell(hero)` callbacks, and Chasm falls resume FPS only after the original `InterlevelScene` has loaded the next floor. This preserves the original fall/seed path; blocked pit cells are not yet ordinary walkable FPS space. See [Seed Preservation and 3D Levels](docs/SEED_PRESERVATION_AND_3D_LEVELS.md).
- **Original identity and content:** create original enemies, items, events, environments, UI, models, audio and narrative. Do not present this project as the official upstream game.
- **Original weapon viewmodels:** Rust imports and adapts the owner-supplied graphite AK-102 and Saiga-12 OBJ meshes, animates separate bolt/magazine groups, and attaches Rust-authored graphite wolf paws and a tactical light. Unverified third-party firearm candidates remain excluded. See [Weapon Viewmodel Rebuild](docs/WEAPON_VIEWMODEL_REBUILD.md) and [Asset Attribution](docs/ASSET_ATTRIBUTION.md).
- **Джек Потрошитель** occupies FPS slot six after the Mk14. Select it with the on-screen switch control or `T`. The animated wolf model carries the red **Dzek** signature. Its 6/36 ammo counter, reload progress and firing cycle are independent of the other slots. Each shot produces ten independently resolved contacts or misses. The impact marks follow the changing pattern and fade over half a second. The [Dzek mix](docs/FPS_AUDIO_ASSETS.md#dzek-audio) varies the report and pump sounds and uses the room around the player.
- **Incremental transition:** retain Java/LibGDX compatibility code only while it has active Android production callers. Do not mechanically port the legacy turn scheduler into the FPS loop.

## Documentation

- **[Project context and continuation guide](docs/PROJECT_CONTEXT_AND_CONTINUATION.md)** — read first; current architecture, key decisions, verified state, limitations, PR history and ordered work plan.
- [Seed preservation and 3D level conversion](docs/SEED_PRESERVATION_AND_3D_LEVELS.md)
- [Original Mob class to 23 visual archetype coverage](docs/MOB_ARCHETYPE_COVERAGE.md)
- [Android GLES3 renderer design](docs/GPU_RENDERER_DESIGN.md)
- [Real-time FPS gameplay and Rust architecture](docs/FPS_GAMEPLAY_DESIGN.md)
- [Android first-person pseudo-3D rendering and weapon assets](docs/PSEUDO_3D_DESIGN.md)
- [Mandatory visual style guide](docs/VISUAL_STYLE_GUIDE.md)
- [Weapon viewmodel rebuild](docs/WEAPON_VIEWMODEL_REBUILD.md)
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

**This repository is currently a mixed-license derivative and must not be described as Apache-2.0 licensed as a whole.** The inherited Shattered Pixel Dungeon application contains GPL-3.0-or-later material and its original notices must remain intact. New, genuinely independent components may use Apache License 2.0 only after their provenance, dependencies and assets have been reviewed and their licensing is documented separately. The `standalone/` Rust package has its own Apache-2.0 designation; that does not relicense the inherited application or other GPL-covered files.

The long-term goal is a clean, independently authored Apache-2.0 project. Repository-wide relicensing is gated on replacing/removing GPL-derived implementation and incompatible assets, preserving required notices, and completing a documented rights review. See [LICENSING_AND_CLEAN_REWRITE.md](docs/LICENSING_AND_CLEAN_REWRITE.md) before changing distribution or asset licensing.
