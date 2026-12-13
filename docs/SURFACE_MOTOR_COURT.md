# Wolf Haven 3.1 — southern motor court

Integrates #605/#606 with #608/#609. New runs generate a 25x31 surface map; original buildings, NPC coordinates, fountain, gate, stock and services are unchanged. South of the gate is a 21x10 paved motor court with grass verges. Car parks at x=10..13, y=22..23. Legacy 25x19 saves retain their map and north parking bay. Both layouts supported in snapshot, Rust mesh and JNI. Driving still isolated and resets on exit.

Validation: old/new maps, transitions, services, collision, camera, frame pacing and saves. Melee deferred until city and vehicle work is stable. Next: animated wheels, engine audio, persistent parking, physical dismount, interiors and signs. Device testing pending.
