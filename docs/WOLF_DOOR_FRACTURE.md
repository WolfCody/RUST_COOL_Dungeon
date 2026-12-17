# Wolf Fracture Engine — Voronoi door panels

The current live campaign scope is recorded below. Earlier sections describe
the staged prototype and are historical. The existing surface destruction
system remains untouched. A panel is divided into 96 independent convex Voronoi prisms using seeded jittered sites and half-plane clipping. Geometry is generated once in normalized X/Z space and extruded to panel thickness. The contact removes the struck piece and dents adjacent
pieces; later neighbouring contacts remove previously dented pieces. Distant
pieces and the static frame are not affected. The render generator emits actual
holes with exposed edges. The same state provides a nearest convex prism contact query,
including oblique contact with the edge of a hole. It reuses the existing
destruction Stage enum, not a second whole-door HP system.

## Integration contract (not implemented in this draft)

- Keep an intact shared panel for undamaged doors. Allocate per-cell fracture state
  lazily only for normal wooden DOOR / OPEN_DOOR tiles; never locked, quest, secret,
  crystal or boss barriers. Preserve the original tile as the 2D projection while
  the remaining panel blocks walking. Do not use destruction to bypass keys.
- Transform world queries into the exact panel-local space of the existing moving
  door, including the slide offset, axis, height and thickness. Replace whole-cell
  projectile occlusion only for that eligible panel, keeping jambs and lintels
  solid. Use the same query for single and pellet traces, update only on confirmed
  contacts, and retain original enemy/terrain ordering.
- Generate a separate cached Rust mesh on a revision change, send only changed
  panel data over JNI, and retain the existing intact model path. Use the current
  bounded fragment pool for new debris. Do not rebuild the world mesh for one hole.
- Keep walking/AI conservative until a full body opening is validated. Synchronize
  the 2D tile and passability via the campaign owner when fully cleared, and save
  partial state under a separate versioned per-floor key. Do not allow auto-open,
  reload, or scene transitions to restore missing pieces.
- Verify 2D fallback, original quest doors, reload, both axes/open progress,
  shadow/visibility parity, and Android performance before enabling in campaign.

The prototype is deliberately bounded (96 pieces per damaged panel). The same convex polygon drives contact, adjacency and exposed-edge rendering. This is a planar Voronoi partition extruded through the panel, not volumetric 3D fracture for arbitrary meshes. Adaptive density, grain-specific anisotropy, and dynamic debris are follow-up work. No runtime activation, JNI, save schema or Android scene
changes are present yet.

## World adapter and compact state

`door_fracture_world::PanelPose` mirrors the animated GLES door's transform, including raised floors, both axes and the slide offset. Inverse ray transformation preserves world ray distance. `FracturedPanel` caches local mesh data by revision; opening a panel only changes its transform. `DoorFracture::encode_stages` emits 24 bytes per panel and `restore_stages` validates atomically. These are tested Rust interfaces, not yet wired to the campaign save owner or FPS session. The existing door frame remains a separate mesh and needs independent collision integration.

## Session visual integration (draft)

Normal closed wooden doors on live branch-zero sewer depths 1–4 now receive session-local fracture contacts from confirmed world impacts. One confirmed panel contact per volley for now. A separate revisioned JNI buffer feeds cached damaged-panel VBOs; the static frame and shared intact panel are unchanged. Max 16 damaged panels per session. At this first integration stage ballistic parity was still missing; see the newer section below. Walking collision, persistence across session reload and debris remain unimplemented. Legacy 2D and protected doors are deliberately unchanged. Do not merge or release this partial integration; collision parity and persistence are required.

## Ballistic parity in the draft

The FPS centre-ray and volley occlusion paths now consult occupied Voronoi prisms for damaged closed wooden doors, using their actual animated pose. Static frame boxes remain opaque. Other tiles retain legacy DDA behavior. Walking, AI, 2D state and campaign persistence still remain conservative and unchanged; open doors retain legacy projectile behavior. Frame dimensions are mirrored from the existing frame mesh and must stay synchronized. No release until end-to-end testing.

## Detached prism debris

Removed cells now emit their actual closed Voronoi prism mesh, with all exposed fracture faces, into a bounded cosmetic pool (16 shards; oldest evicted). Rust advances gravity, tumbling, approximate sphere/grid deflection and raised-floor bounce at 120 Hz. The source doorway cell is exempted from debris grid collision. A reusable JNI prefix and one dynamic VBO deliver interpolated world-space vertices. Debris never changes passability or enters saves; it expires after 2.5 s. Collision is approximate, not a full rigid-body contact solver. Device profiling and visual validation remain necessary. Campaign persistence and 2D reconciliation are still pending.

## Campaign persistence (version 1)

The original Level stores an optional `wolf_fracture_v1` integer array, seven words per damaged door (cell plus 24 bytes of stages). Old saves without the key remain valid. Rust restores atomically, regenerating the seeded polygons, with bounds, duplicate, tile and reserved-code validation. Java filters stale non-door records. Fully cleared wooden panels switch the legacy tile to OPEN_DOOR and cannot be closed by Door.leave; the frame remains in 3D. Partial holes remain an FPS overlay; the 2D sprite remains the original door. No detached debris is saved. Requires Android device round-trip validation.

## Wood surface polish

Dented Voronoi cells now receive narrow coplanar dark seams along their actual polygon edges. The inset triangulation preserves the full face area; a regression verifies that only removed cells subtract area. Material tags 0.83 (face) and 0.84 (edge) select opaque procedural wood grain and panel recess shading with continuous local UVs, including detached shards. No external texture or new sampler. Both the ordinary 2D Door.leave and FpsLevelSnapshot.closeDoorForFps now preserve fully destroyed open doors. Device shader/appearance verification remains pending.

## Grain-aware damage and recovery hardening

Existing seed layout and saved piece indices are unchanged. Repeated adjacent damage splits weakened neighbours preferentially along vertical grain; cross-grain pieces still break on direct contact. A restored fully cleared door is normalized to OPEN_DOOR before flag maps are built. Level.set also prevents reclosure, including callers outside Door.leave. A rejected Rust restore is surfaced instead of silently overwriting saved damage. No claim of full material stress simulation.

## 2D projection

The original sprite remains the base, with a compact 8×12 elevation glyph for dented/gone piece indices; it is a symbolic pixel projection, not a rasterization of the exact irregular polygon outline. The overlay is under fog and updates on map changes. No partial hole changes 2D cell passability. HUD fit and fog appearance require device validation.

## Mobile allocation pass

Voronoi clipping reuses a scratch vector without changing seed geometry. Damaged panel meshes reuse their backing allocation; detached shards recycle vertex buffers after expiry/eviction. JNI debris capacity grows on demand and sends only the live prefix. GLES retains unchanged damaged-door VBOs and reuploads only changed geometry. Removed the save-word conversion unwrap. These changes bound allocations but do not constitute measured device FPS improvements.

## Stress and detached islands

A non-recursive, fixed-capacity support traversal removes islands no longer connected to the outer panel. Added a normalized area-event API for simulated blast stress (not a new live grenade integration), repeated area events across five seeds, all-piece ray checks after restore, heavily damaged mesh area checks, shard pool reuse and full 16-panel save capacity regression. This is a conservative graph model of structural support, not a stress tensor solver. Device testing and actual campaign explosion hookups are separate from these host stress tests.

## Pixel-accurate 2D projection

The 2D overlay now samples the actual seeded Voronoi layout at 12×14 pixel centres via an independent Rust JNI query (no FPS session). It uses the same world seed and cell key as the 3D panel. A legacy-only platform falls back to the previous bin glyph if JNI cannot be used. The low-resolution overlay still depicts damage as colored pixels rather than changing the original tile atlas. Added a ray-versus-projection and save round-trip test.

## Release-candidate validation

A rejected native restore disables further fracture damage for that FPS session and preserves the original Java floor record instead of crashing or replacing it with an empty snapshot. The standard CI runs fmt, cargo check, cargo test and Clippy -D warnings; the fracture branch additionally runs an ignored release-mode CPU benchmark for 64 layouts and 1536 area/ray events. Results are host-side and cannot substitute for device GPU timing.

Android acceptance (physical device, not yet performed):
- New sewer floor: shoot an ordinary closed door from each side; confirm holes, opaque jambs and actual shot continuation through an opening.
- Damage multiple panels; repeat with shotgun volleys; watch shard bounce, settling, lifetime, and frame-time stability.
- Walk through a fully cleared doorway, exit to 2D, re-enter FPS, leave/reload the floor, and confirm the cleared tile never closes. Partial damage retains the same projected shape.
- Verify locked, secret and quest doors, Surface and other branches retain their original behavior. Check 2D fog and HUD on 4:3 and wide phones.
- Compare P95/P99 CPU frame time and allocation churn before/after on the same phone; check GPU visuals, context recreation, suspend/resume and save compatibility.

Do not label 1.0 or merge on CI alone. Live explosive item integration, arbitrary 3D fracture and a full rigid-body solver are outside this candidate.

## Native cleared-door authority

Fully removed leaves now open Rust movement and legacy ballistica flags immediately, including on restoration of a stale closed-tile record. Incoming campaign snapshots normalize a cleared ordinary door before occupancy/relocation validation. Non-door replacements remain authoritative. Regression covers restoring a fully cleared panel and receiving a stale closed-door echo.

## 2D open-door overlay polish

The 2D overlay tracks ordinary door open/closed changes independently of fracture bytes. Open damaged doors show a small edge glyph rather than damage floating over the walkable floor; closing restores the exact pixel projection. Native projection is cached across door animation/state changes. Removed terrain ignores stale damage in map presentation.

## First-contact broad phase and cleared frames

An allocation-free leaf bounds query now rejects off-leaf and frame-only contacts before generating the 96-cell layout. The static frame shares the validated slab helper. Fully cleared open door frames remain opaque to the FPS world ray while movement remains open. Regressions cover both orientations and slide offsets, invalid directions, and a frame hit after restore and stale campaign sync.

## Grain bonds and acceptance regressions

A weakened cell splits through a substantial shared edge along the grain, not through a barely touching edge. Existing layout seeds, piece IDs and save records are unchanged. Host regressions exercise repeated stale closed-door echoes through the same staging path used by JNI, a protected replacement tile, contact from inside and outside a cleared doorway, and angled rays against the intact broad phase on both axes and throughout the slide. These checks complement, but do not replace, Android playtesting.

## Repeat-damage polish

Area events append removed pieces into one bounded output vector, preserving the exact order and state of individual contacts. Interior cut faces distinguish brighter cross-grain end surfaces from longitudinal splits and darker original outside edges. Regression compares batch and sequential contact states and stresses eight complete panels through the same bounded shard pool while checking finite geometry, triangle alignment, expiry and recycled buffers. Area events remain a host-tested engine API, not a newly connected live explosive item.

## HUD scope correction

Removed the experimental FPS minimap at the owner's request. The existing dungeon layout, original 2D map, 2D damage projection and controls are unchanged. No extra HUD map or new location is introduced by this feature.

## Mobile polish after owner playtest

Removed the extra FPS minimap, retained 2D damage and original dungeon maps. Batched shard emission skips geometry that would be evicted before presentation; its output matches sequential eviction. Floor contact uses lower shard bounds, invalid motion is finite-safe, sleeping debris resumes falling when support lowers and expires if its cell is replaced. The source-cell exemption only applies to an ordinary door. Cached Voronoi cell bounds reject non-overlapping ray segments before exact prism clipping; the reference comparison covers 18,000 ray queries across five seeds and three damage phases. JNI now validates all save records before building seeded layouts, uses bounded stack input buffers, and reports required debris capacity without generating geometry for undersized arrays. No new dependency, map, level or save version. Real Android performance needs a fresh same-device measurement.

## Follow-up mobile hardening

The saved 2D projection now derives pixels directly from the seeded site array and decoded stages without building polygons; tests compare all damage steps across four seeds. Terrain records are preflighted before restore allocates layouts, and successful restores recycle transient shards. Mesh generation and contact share the same frame boxes, with invalid geometry rejected. JNI streams the existing packed headers and cached panel slices directly into the Java array, avoiding an intermediate concatenated Rust mesh; the wire format and Java rendering contract remain unchanged. The owner confirmed a prior Android build ran smoothly, but these follow-up changes need a fresh phone test. No minimap or map-layout changes.


## Campaign scope

In live 3D play, confirmed projectile and heavy blade contacts affect eligible
wooden doors at all positive dungeon depths, including side branches. The
surface town (depth 0) and non-live mode are excluded. Ordinary doors in the
underground Dwarven City are dungeon doors, not surface-town doors. Locked,
secret, crystal, barricade and boss progression terrain are not breakable;
partial damage keeps the normal collision contract and completely cleared
leaves stay open across saving and returning. The per-floor save format,
existing surface shelf interactions, and 2D gameplay rules are unchanged.
