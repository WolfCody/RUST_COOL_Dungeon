# Клыки — Хати и Сколль / Fangs — Hati & Skoll

The two GLB files are the owner's supplied original source models, retained byte-for-byte:
- klyki.glb: separate twin-sickle display with jaw parts, 34 chain links, a moon and authored showcase animation.
- klyki_moon.glb: alternate blood-moon display arrangement.

The campaign's Wolf Operator (profile 7) uses the original two sickle/jaw meshes and the source link mesh, all original UVs and the extracted PNG atlas. The alternative moon arrangement and showcase animation stay in source art, not the runtime. The game uses its existing 30 Hz melee clock for alternating cuts, heavy attacks, parry and counter; independent rigid grip transforms and a four-anchor visual chain skin stay within the existing ten-matrix GPU ABI. This is not a new chain-physics simulation or a new inventory slot. Other operators and borrowed Berserk are unchanged. Run `python3 tools/pack_klyki.py` to regenerate the packed geometry and atlas.
