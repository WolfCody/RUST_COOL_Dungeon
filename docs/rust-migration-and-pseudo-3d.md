# Current Rust migration and pseudo-3D direction

> This file is an index to the canonical specifications. Older text in its Git history proposed optional isometric rendering and turn-based gameplay; those proposals are superseded and must not be used for new implementation work.

## Binding project decisions

- **Platform:** Android only. Do not restore the removed desktop or iOS application targets.
- **Game:** real-time first-person FPS, not a faster turn-based roguelike. Player movement, looking, aiming, firing, reloading and enemy combat run continuously.
- **Visuals:** gritty retro-horror pseudo-3D in the broad visual spirit of *Buckshot Roulette*: low-poly forms, industrial materials, strong localized light/shadow and restrained retro post-processing. Use original or properly licensed content; do not copy protected game assets.
- **Rendering:** perspective first-person camera, Rust DDA wall queries, depth-aware world rendering and a separate 3D firearm viewmodel. Oblique projection is reserved for minimap/debug use.
- **Rust migration:** reach at least 75% of maintained production SLOC as the interim milestone and 100% as the final goal. Measure with `tools/rust_migration_metrics.py`; do not treat file counts or disconnected parallel implementations as migrated code.
- **AK-47:** the Astrien Sketchfab Low Poly AK-47 is an external candidate only. It is not committed or integrated; verify its exact CC BY-NC terms and compatibility before downloading, converting or bundling it.

## Canonical implementation documents

- [Real-time FPS gameplay and simulation architecture](FPS_GAMEPLAY_DESIGN.md)
- [Android first-person pseudo-3D rendering and weapon pipeline](PSEUDO_3D_DESIGN.md)
- [Rust migration roadmap and 75%/100% gates](RUST_MIGRATION.md)
- [Asset audit, attribution and licensing gate](ASSET_ATTRIBUTION.md)
- [Android build instructions](compiling-for-android.md)

## Non-negotiable engineering constraints

1. No turn queue, tile-action wait or legacy actor scheduler in the new FPS game loop.
2. Rust owns authoritative movement, collision, aiming, weapon state, hit resolution, health and damage for migrated runtime paths.
3. Rendering never confirms hits, changes ammunition or mutates gameplay state.
4. Keep Rust simulation platform-independent; Android owns touch/gyro input, lifecycle, surface and device APIs through a narrow adapter.
5. Do not declare the 3D model, renderer, Android integration or migration complete without committed implementation and passing tests.
