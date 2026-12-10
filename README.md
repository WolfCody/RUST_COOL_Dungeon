# RUST COOL Dungeon

An independent fan-made game project in development: a **fast, hardcore, real-time first-person shooter** with an original gritty pseudo-3D retro-horror presentation and chaotic dungeon encounters. **Android is the only supported application platform.** The repository still contains inherited Shattered Pixel Dungeon Java code while the new Rust runtime is being built; see the [licensing and clean-rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md).

## Project direction

- **First-person real-time FPS:** continuous movement, responsive Android touch/gyro aiming, automatic and semi-automatic firearms, real-time reloads and enemies that act continuously. No turn-based player/enemy action queue.
- **Pseudo-3D world:** perspective first-person camera, grid DDA wall raycasting, depth-aware low-poly props/enemies and a dedicated 3D weapon viewmodel. The mandatory art direction is gritty, low-resolution retro-horror 3D inspired by the visual treatment of *Buckshot Roulette* (not its protected content); every contributor must follow the [Visual Style Guide](docs/VISUAL_STYLE_GUIDE.md).
- **Android-only:** Gradle application target is `:android`; desktop and iOS application targets are not supported.
- **Rust-first simulation:** the new Rust runtime is intended to own controller, weapon state, collision, enemy behavior, hit resolution and authoritative gameplay state.
- **Migration targets:** at least **75% Rust production SLOC** is the interim milestone; **100%** is the final goal. The repeatable SLOC report is the source of truth.
- **Original identity and content:** create original enemies, items, events, environments, UI, models, audio and narrative. Do not present this project as the official upstream game.
- **AK-47 viewmodel:** the repository now includes an original low-poly OBJ/MTL source and a compact glTF 2.0 binary (`ak47_lowpoly.glb`) split into `Receiver`, `Bolt` and `Magazine` nodes. Rust loads the GLB with the lightweight `gltf` crate and projects animated triangles into the Android foreground pass. The local mesh's upstream provenance and redistribution permission remain under review; technical integration does not imply license clearance. See [Asset Attribution](docs/ASSET_ATTRIBUTION.md).
- **Incremental transition:** retain Java/LibGDX compatibility code only while it has active Android production callers. Do not mechanically port the legacy turn scheduler into the FPS loop.

## Documentation

- [Real-time FPS gameplay and Rust architecture](docs/FPS_GAMEPLAY_DESIGN.md)
- [Android first-person pseudo-3D rendering and weapon assets](docs/PSEUDO_3D_DESIGN.md)
- [Mandatory visual style guide — Buckshot Roulette-inspired retro pseudo-3D](docs/VISUAL_STYLE_GUIDE.md)
- [Rust migration roadmap and 75%/100% gates](docs/RUST_MIGRATION.md)
- [Asset attribution and licensing register](docs/ASSET_ATTRIBUTION.md)
- [Licensing and clean-room rewrite plan](docs/LICENSING_AND_CLEAN_REWRITE.md)
- [Quick Android setup](docs/quick-setup.md)
- [Getting Started](docs/getting-started.md)
  - [Compiling for Android](docs/compiling-for-android.md)
- [Recommended changes](docs/recommended-changes.md)
- [Standalone Apache Rust core](standalone/README.md)

## Rust workspace checks

From the repository root:

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
python3 tools/rust_migration_metrics.py
```

The Rust `dungeon-fps` crate contains fixed-step timing, continuous movement/collision, touch/gyro-compatible look input, aim rays, real-time weapon fire/reload/recoil timers, a 50 ms bolt cycle and a 45 ms muzzle-flash envelope, 3D hitscan against cylindrical enemy hitboxes, target health/shield damage updates, and a continuous enemy brain with visibility/hearing inputs, pursuit, attack telegraphs and timed attack events. `dungeon-render` contains CPU-side DDA wall queries and the glTF-backed three-part AK viewmodel projection. `dungeon-core` includes Java-compatible `DungeonSeed` parsing, formatting, text-hashing and random-code utilities, plus shared gas and freezing-effect decision rules.

Several narrow Rust operations already have Android production callers through JNI: all four `DungeonSeed` conversion/formatting methods, the `ConfusionGas` Vertigo-duration decision, the `StenchGas` paralysis/quest-effect flags, and the `Freezing` Chill/Frost duration decision. Java still supplies live actors, immunity/buff snapshots, applies the resulting buffs and quest updates, and owns the LibGDX application lifecycle. The Rust FPS controller, weapon loop, enemy simulation and hit/attack event flow are **not yet** the authoritative Android game loop. The firearm is now integrated as a CPU-projected low-poly glTF viewmodel; a hardware-accelerated world renderer, general depth/occlusion pipeline, floor/ceiling casting and shader-based point lighting remain outstanding.

The SLOC report measures source volume, not runtime integration. A subsystem counts as migrated only after Android production callers use its Rust implementation and parity/integration tests pass.

## Licensing status

**The repository is Apache-2.0 licensed as a whole.** 🤗 The new `standalone/` package is separately marked Apache License 2.0; that license does not relicense the legacy application. See [LICENSING_AND_CLEAN_REWRITE.md](docs/LICENSING_AND_CLEAN_REWRITE.md) before changing distribution or asset licensing.
