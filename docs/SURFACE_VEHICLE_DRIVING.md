# Surface vehicle driving

Approach the parked VAZ-2109 in the southern motor court and tap Drive (G / Enter on a keyboard). Steer with the broad **left/right** touch pads and tap or hold **gas** or **brake / R** with the other thumb. Slide between controls on the same side or release to coast. **Brake / R** stops the car first, then engages reverse after a short hold. WASD/arrows work too; Space brakes without reversing. The camera button (F / V) switches between chase and hood views.

The campaign is paused while driving. No weapons, inventory or campaign progress change while seated. Exit (G / Enter / Escape) returns you to the original spot on foot and parks the car back in its bay. Backgrounding also ends the drive without leaving the engine sound running. This is not persistent parking or dismounting at the car's new position.

The Rust controller keeps its 120 Hz state and obstacle grid for the full drive. It uses smoothed steering, lower steering gain at speed, coasting, separated forward/reverse ranges, oriented grid collision and a wall-aware chase camera. JNI sends input and a compact render frame, not the full map every frame. The Rust low-poly hatchback keeps its three stripes and has shaped wheel arches, rims, mirrors, lights and trim. It reuses a static GPU mesh as the car moves.

The motor loop, door and bump sounds are synthesized in Rust and mixed by the Android native SFX backend, obeying the existing sound setting. If that backend is unavailable, driving works silently; there is no packaged fallback audio. Town music is unchanged by this feature.

Tests cover a full lap on the actual Rust court, collision, low-speed reverse, frame-rate partitioning, camera clearance, terrain and old-save extension, the rendered car and the touch targets. Physical Android driving feel and speaker balance need a device playtest.

The black adidas edition has three diagonal stripes on each door panel,
matching roof and bonnet bands, a rear visor, scarlet trim and a lettered
rear plate. The straight west of the supermarket provides a full run to
120 km/h (33⅓ m/s). Brake before the southern turnaround. The native test
drives out of the original bay, holds top speed for a second and stops
before the far wall. The HUD reads the simulated speed.
