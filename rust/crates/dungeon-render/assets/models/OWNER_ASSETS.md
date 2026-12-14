# Owner-supplied low-poly game assets

These OBJ/MTL pairs are preserved byte-for-byte from the owner-supplied files. They are staged as source assets only; not registered as selectable weapons or items and not loaded by the active renderer yet.

| Asset | Vertices | Triangles |
| --- | ---: | ---: |
| makarov_pm | 582 | 984 |
| desert_eagle | 634 | 1068 |
| f1_grenade | 584 | 1140 |

All faces are triangles with valid positive vertex indices; materials use diffuse colors, with no external texture maps. The existing AK102/Saiga OBJ import and cached Rust viewmodel path remain unchanged. Future in-game integration must validate material mapping, transforms, hand pose, cached geometry, inventory compatibility, and Android rendering before enabling the assets.
