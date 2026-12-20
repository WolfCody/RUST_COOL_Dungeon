# Red Moon imported weapon assets
The authored models come from WolfCody's `art/vr-dzek-v2` commit
`3332b5b50a78a83dece63b57797d461683fea0fb` under `art/source/vr-dzek-v2`.
The author archive, VRChat settings and first-person arms are not added to the
Android APK. The katana exporter retains the original opaque sword geometry
and UVs, removes duplicate outlines, and transforms from glTF to sword-joint
bind space. It takes the PNG directly from the same GLB:

    python3 tools/export_moon_katana.py /path/to/jack_katana.glb /tmp/moon
    cp /tmp/moon/katana_vertices.bin rust/crates/dungeon-render/assets/models/moon_katana/
    cp /tmp/moon/jack_katana_texture.png core/src/main/assets/fps_models/moon_katana_texture.png

The cape exporter is `tools/export_red_moon_cape.py`. The runtime animates its
imported weights locally; this is bounded procedural cloth, not a cloth
collision simulator.

The matte scabbard is a separately authored low-poly attachment. The old
Java snapshot prefix and save size are unchanged. The Rust battle state
places the Berserk at the fixed arena center; the two swords' poses are
computed from the saved phase/action/progress. The new transition animations
do not insert damaging contacts. Existing campaign thresholds and parry/
counter timings are retained. The player-owned viewmodel stays untouched.
