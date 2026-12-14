# FPS jump and chasm hand-off

- Press **JUMP** on the landscape HUD or **J** on a keyboard. Space remains fire.
  The fixed-step Rust player capsule controls takeoff, air steering, gravity and
  touchdown. A second press in flight cannot add another impulse. The camera and
  aim follow actual player elevation; ordinary walking and enemy navigation are unchanged.
- A jump can clear a short gap. If the capsule descends past the lip over a real
  campaign chasm, Rust commits to that tile, animates the fall, and signals the
  exact source cell once ready. The map boundary, locked/boss transitions,
  levitation and non-campaign arenas do not gain a fall route. Touchdown processes
  original cell entry; merely flying over a tile does not trigger its trap.
- The Android bridge validates the original tile and delegates to
  `Chasm.heroFall` / `InterlevelScene.Mode.FALL`. The existing campaign owns
  the save, depth, same-seed next floor and landing location. Landing resolves
  in the original campaign host so Feather Fall, injuries and resurrection/death
  behavior are retained. A surviving hero automatically resumes FPS with the
  post-landing state; the old session is not reused.

The step ABI adds a packed input without a separate JNI call. The previous
3,030 snapshot offsets are unchanged. Five floats are appended: grounded
flag, world coordinates of this frame's touchdown (negative when absent),
fall-cover opacity (negative outside a committed fall), and the original
chasm cell (negative until complete).

Rust tests cover fixed-step jump height, ignored second presses, airborne
clearance, blocked walking, one-cell crossings, wider falls, overhead
clearance and wall collision. Android hardware should still be used to
evaluate touch comfort, animation framing and frame pacing.
