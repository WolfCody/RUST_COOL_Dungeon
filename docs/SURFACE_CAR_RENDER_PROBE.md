# Surface car — VAZ-2109-inspired render probe

Static original procedural low-poly hatchback in black and three white side stripes, requested for testing the 3D engine. It is parked in the north courtyard between the market and archive, at x=10..13, y=4..5 on the 25x19 Wolf Haven map.

Rust builds the colored body, sloping cabin, opaque tinted windows, four 12-sided wheels, hubcaps, lamps, bumpers, grille, trim and plates into the cached world mesh. Uses existing opaque prop material and lighting; no external model, logo texture, new renderer or per-frame geometry. Eight cells are conservative solid collision in FPS, also included in Ballistica. Original Java terrain, 2D gameplay and saved map are unchanged. Skip installation for older maps with loot, traps, plants or live mobs in the reserved bay. If the 2D hero was standing there, normal safe FPS entry relocation applies. The model is not drivable, destructible, or a loot source.

## Device acceptance
- Start on surface; walk all around the car and crouch/look up if supported. Inspect wheels, front/rear, roof, windows, stripes, wall occlusion, lighting and clipping.
- Verify collision from each side, no blocked building doors or gate, and no car on other floors.
- Switch 2D/FPS, reload and return to the city; no save changes or duplicated cars.
- Measure frame pacing on the target Android device, compare baseline and new mesh. Review the existing chasm/stair fix independently. Rust unit test checks surface-only geometry and finite bounds; Android/device testing is still required.
