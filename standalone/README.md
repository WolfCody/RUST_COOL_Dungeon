# Standalone Rust core

This directory is the beginning of the independently authored game runtime.
It is a separate Cargo package under Apache License 2.0 and does not link to,
import, or mechanically translate the inherited application.

The initial vertical slice provides:

- checked integer tile coordinates and a safe tile map;
- deterministic turn accounting and player movement;
- an oblique pseudo-3D projection with inverse ground-plane mapping;
- unit tests for bounds, movement, turns and projection invariants.

## Test

From the repository root:

```sh
cargo test --manifest-path standalone/Cargo.toml
cargo fmt --manifest-path standalone/Cargo.toml --all -- --check
cargo clippy --manifest-path standalone/Cargo.toml --all-targets -- -D warnings
```

This package is intentionally small. It is not yet connected to the inherited
application and does not claim save compatibility or a finished renderer.
Keep new work here independently specified and record provenance before
adding third-party code or assets.
