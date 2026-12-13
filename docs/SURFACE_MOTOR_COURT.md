# Wolf Haven motor court

Wolf Haven now uses a 25×51 surface layout authored in Rust. The southern court expands from a 21×10 to a 21×30 envelope around a landscaped island, with a loop and turnarounds away from the shops. The car parks at x=10..13, y=22..23. The original town north of the court has the same buildings, gate and entity indices.

Recognized 25×19 and 25×31 saved towns are extended south without changing map width or re-indexing the hero, gate, NPCs, items, transitions or explored cells. The only changed old wall cells are the former southern boundary passage. Unknown layouts, custom tiles and active size-dependent map effects are left on their old layout. Dungeon generation is untouched.

See [driving controls and implementation](SURFACE_VEHICLE_DRIVING.md).
