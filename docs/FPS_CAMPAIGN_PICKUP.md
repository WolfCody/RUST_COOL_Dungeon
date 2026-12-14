# FPS campaign pickup and the key journal

In FPS, Rust's first crossed cell and the original hero's current cell delimit
pickup reach. The original campaign owns items, stacks, container types, pack
capacity, keys, saves and unlock rules. The 3D adapter exposes audited pickup
callbacks; it does not generate replacement items or bypass their effects.

- A visible ordinary heap can offer the original boss key even if salvage is
  above it or the pack is full. Only the chosen instance is removed after
  a successful pickup. Hidden heaps and wares cannot be picked up through
  this action, and unreviewed special overrides stay gated.
- Keys belong to the original journal, not to a backpack slot. The FPS pack
  shows the current floor's key count. A locked boss staircase offers Unlock
  before Travel, using the same depth-bound key rule as the original campaign.
- Mask, candles, dust and Amulet use their original pickup semantics. The first
  Amulet choice opens after the item is safely removed from the heap; continuing
  returns to FPS when it was collected there. The choice never ends the run
  automatically.
- A collected item is not necessarily usable in FPS. This change does not port
  subclass selection, spell targeting or the complete candle ritual.

Host checks exercise the real touch action and native-facing selection, a Goo
drop covered with salvage when the pack is full, correct-depth unlock, the
original dust/candle effects, denied stale/hidden pickups, intact piles on a
full pack, and the Amulet choice/return path.
