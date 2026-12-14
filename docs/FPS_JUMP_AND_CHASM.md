# FPS jump and chasm hand-off

- Press **JUMP** on the landscape HUD or **J** on a keyboard. Space remains fire.
  The fixed-step Rust player capsule controls takeoff, horizontal momentum, gravity and
  touchdown. A second press in flight cannot add another impulse. The camera and
  aim follow actual player elevation; ordinary walking and enemy navigation are unchanged.
- To sprint on Android, drag the movement stick straight forward to its edge until the stick indicator turns gold. On keyboard use Shift
  and forward. Build up speed before pressing jump, and jump before hitting the pit rim.
- A walking jump clears up to one pit tile, a fast run up to two, and a near-full
  sprint up to three. Rust measures actual speed at takeoff. Moving jumps keep their
  momentum even if the stick is released or the camera turns; slow hops retain
  limited air steering.
  The capsule sweeps the whole path and must actually reach walkable ground, not
  just touch a corner. Changing input in mid-air cannot add a longer jump tier.
  If the capsule descends past the lip over a real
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

Rust tests cover fixed-step jump height, ignored second presses, swept diagonal
limits, one/two/three-cell crossings, wider falls, overhead clearance and wall
collision. The Android runtime test covers the landing and fall snapshot fields
that cross the JNI bridge. Android hardware should still be used to evaluate
touch comfort, animation framing and frame pacing.
