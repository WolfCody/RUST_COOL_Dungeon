# Weapon Viewmodel Rebuild

**Branch:** `feature/original-weapon-viewmodels-20261210`  
**Base:** `main0` after PR #442  
**Runtime owner:** `rust/crates/dungeon-render/src/viewmodel.rs`

## Goal

Replace the inherited, visually inconsistent weapon mesh with original, cohesive low-poly geometry. Preserve the Bodycam-style lower-right chest-mounted presentation, shared fisheye/post-processing, immediate Rust aim ray, and the existing Android GLES3 vertex-buffer contract.

## Weapon construction

### AK-102-style rifle

The active AK-102 mesh is parsed at compile time from the owner-supplied `rust/crates/dungeon-render/assets/models/ak102/ak102_v2.obj` with its companion `ak102_v2.mtl`. Rust converts the source axes into the shared model-space frame and maps named magazine/charging-handle groups into independently animated parts. A procedural AK-102-style mesh remains a defensive fallback if the imported asset fails validation. Its authored geometry provides:

- one continuous lower receiver and raised dust-cover shoulder;
- a barrel aligned to the muzzle socket;
- a separate bolt-carrier/charging-handle group;
- a curved, segmented polymer magazine that moves as one reload part;
- an angled pistol grip, trigger-guard details and continuous stock tang;
- original rail, sight, gas-tube, handguard, receiver-pin, selector, muzzle-device and flashlight details.

The model is intentionally stylized to the game's gritty low-poly art direction. It is not presented as an engineering-accurate firearm CAD model.

### Saiga-12

The active Saiga-12 mesh is parsed from the owner-supplied `rust/crates/dungeon-render/assets/models/saiga12/saiga12.obj` and its companion MTL. It has its own receiver, barrel, gas block, thicker muzzle, handguard/fore-end and straight detachable magazine; it does not clone or scale the AK receiver. Rust maps its named magazine and charging-handle groups into the shared reload animation. A separate procedural Saiga remains a defensive fallback if the imported asset fails validation.

## Coordinate and animation contract

- `+X`: stock to muzzle.
- `+Y`: up.
- `+Z`: weapon width.
- Both weapons and both paws receive the same orthonormal Android model transform.
- The right graphite wolf paw stays planted around the pistol grip.
- The left support paw maintains the handguard grip at rest, reaches the magazine during the magazine exchange, reaches the charging handle in the final reload phase, then returns to the handguard.
- Bolt and magazine geometry remain separate animated groups; the muzzle socket remains an explicit model-space point.

The support-paw trajectory is tested against the magazine and charging-handle contact targets rather than only checking that the paw moves by some arbitrary amount.

## Mobile constraints and regression gates

- Keep both complete viewmodels below `MAX_VIEWMODEL_TRIANGLES = 4,096`.
- Preserve finite vertex values and the right-handed forward/up/width basis.
- Preserve the existing screen-space and GPU model-space output contracts.
- Keep the world/FPS camera, gameplay hitscan, recoil authority, flashlight state and shared post-process unchanged.
- Keep reload animation deterministic and bounded for progress values outside `[0, 1]`.

The unit suite covers independent AK/Saiga silhouettes, the visibly wider Saiga muzzle, presence of receiver/bolt/magazine/paw groups, handedness, mobile triangle limits and support-paw contact points. The workspace formatting, tests, clippy and Android debug build remain required CI checks.

## Asset provenance

The previous `ak47_lowpoly.obj`, `ak47_lowpoly.mtl` and `ak47_lowpoly.glb` candidate files had unresolved provenance/redistribution status and were removed from the Android asset tree. The active graphite AK-102 and Saiga-12 OBJ/MTL sources are owner-supplied assets recorded in `docs/ASSET_ATTRIBUTION.md`; do not replace them with the unverified third-party candidate. Rust-authored procedural geometry remains a validated fallback.

## Device acceptance still required

CI can verify geometry data, coordinate math and compilation, but cannot prove that the composition looks correct on a physical phone. On-device review must still confirm:

- the broad side profile remains readable in portrait and landscape;
- the barrel and stock form a continuous, non-collapsed silhouette;
- the two graphite paws visibly contact the pistol grip and handguard;
- the left paw contacts the magazine and charging handle during reload;
- the flashlight remains attached to its lens socket;
- the model stays inside the frame during recoil, movement and camera turns.

Do not describe this device-level acceptance as complete until an Android gameplay screenshot/video has been inspected.
