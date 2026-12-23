# Клыки — Хати и Сколль / Fangs — Hati & Skoll

The two GLB files are the owner's supplied original source models, retained byte-for-byte:
- klyki.glb: separate twin-sickle display with jaw parts, 34 chain links, a moon and authored showcase animation.
- klyki_moon.glb: alternate blood-moon display arrangement.

The campaign's Wolf Operator (profile 7) uses the original two sickle/jaw meshes and the source link mesh, all original UVs and the extracted PNG atlas. The alternative moon arrangement stays in source art. The game uses its existing 30 Hz melee clock for alternating cuts, heavy attacks, parry and counter; independent rigid grip transforms and the procedural visual chain stay within the existing ten-matrix GPU ABI. This is not a new chain-physics simulation or a new inventory slot. Other operators and borrowed Berserk are unchanged. Run `python3 tools/pack_klyki.py` to regenerate the packed geometry and atlas.

Combat revision: the owner's 91-frame blood_moon sequence is now packed in moon.bin with the original disc mesh and sampled on the 30 Hz combat clock (3 seconds). Light strikes alternate direction; CHAIN casts one sickle, its blade detaches from the hand and returns, and the 34 original links are reconstructed along a socket-to-socket curve in the existing GPU skin shader. Hold CROSS and press CHAIN to use the Blood Moon combo. The game evaluates each timed hit in Rust using existing visibility and collision; no firearm or other class changes. The links are a visual tether, not a physical rigid-body simulation.

Rapid-cast revision: QUICK releases and recalls alternating sickles in 14 frames at 30 Hz (0.47 seconds), up to 3 game cells. FAR uses 30 frames (1 second), up to 6 game cells. Both use the same authoritative CastClip curve in dungeon-core: outgoing collision checks start when the blade is released, reach grows to the apex, only one contact per throw, no hits on the return. QUICK/FAR labels replace CROSS/CHAIN. The moon chord remains unchanged.

### Cast polish
Quick and far casts retain the shared contact clock and reach. The active wrist
flicks into an asymmetric outward/return arc, with recoil at the catch and a
small chain wave. A short, depth-tested translucent red blade ribbon is
rendered from recent actual blade-tip poses, never from the game hit volume.
It expires within 85 ms, resets on switching hands/rigs, and uses the
existing streaming effect mesh and shader without extra JNI packets.

### Twin cast and crossed guard
Hold QUICK and tap PARRY to queue the simultaneous attack (22 frames, about
0.73 seconds, up to four game cells). The two sickles fan out and return in
mirrored arcs, and each can catch one distinct visible target on its side.
Both show their own short red trail. Hold QUICK and tap FAR for the existing
Blood Moon. Tap PARRY alone to raise the crossed guard, including a buffered
guard after recall, a contact recoil and the existing successful riposte.
The existing guard timing and gameplay counter rules remain authoritative.

### Final presentation pass
The GPU opens the actual low-poly wolf fingers and opposing thumbs using
the live hilt-to-paw separation, and closes them at recall. No additional
bone palette, geometry upload or JNI packet is needed. The counter has a
mirrored two-hand follow-through aligned to the existing contact frame.
The mobile HUD displays sickle/chain glyphs and reveals TWIN/MOON labels
while QUICK is held, without changing the four-finger touch layout.

## Campaign cast tuning

The same authored 30 Hz keys drive the attack contact, visible chain extension
and return to the paw. The quick cast takes about 0.23 s (3.8 game units),
the long cast 0.53 s (7.5 units), the simultaneous twin cast 0.38 s (5 units),
and Blood Moon 1.94 s. Only the animation tempo and cast envelope changed;
the base damage per contact is unchanged. A cast can hit on extension but
cannot hit again on recall, and walls still stop contact. The active guard
window retains its duration; recovery is faster.

The red crescent trail is drawn from the recent blade matrices, with a soft
105 ms fade and a peak opacity of 0.54. It is separate from gameplay contact,
and the two blades have independent ribbons.
