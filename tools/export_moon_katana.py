#!/usr/bin/env python3
"""Pack only Dzek's world-space katana and atlas from the author's GLB.

Positions are sword-bone-local (the inverse bind removes the first-person
display angle); +Y follows the blade. Original UVs and triangle order remain.
This intentionally excludes the first-person paws and outline duplicates.
"""
import argparse
import json
import math
from pathlib import Path
import struct

PARTS = ("Blade", "Grip", "Guard", "ClothA", "ClothB")


def export(source: Path, output: Path):
    raw = source.read_bytes()
    if len(raw) < 28 or struct.unpack_from("<4sII", raw) != (b"glTF", 2, len(raw)):
        raise ValueError("expected a complete glTF 2.0 binary")
    json_length, json_type = struct.unpack_from("<I4s", raw, 12)
    bin_offset = 20 + json_length
    if json_type != b"JSON":
        raise ValueError("missing GLB JSON")
    gltf = json.loads(raw[20:bin_offset])
    bin_length, bin_type = struct.unpack_from("<I4s", raw, bin_offset)
    if bin_type != b"BIN\0" or bin_offset + 8 + bin_length != len(raw):
        raise ValueError("missing or truncated GLB data")
    data = memoryview(raw)[bin_offset + 8:]

    def view(index):
        v = gltf["bufferViews"][index]
        offset = v.get("byteOffset", 0)
        if v["buffer"] or not 0 <= offset <= offset + v["byteLength"] <= len(data):
            raise ValueError("invalid buffer range")
        return data[offset:offset + v["byteLength"]], v

    def accessor(index):
        a = gltf["accessors"][index]
        buf, v = view(a["bufferView"])
        fmt = {5126: "f", 5123: "H", 5125: "I"}[a["componentType"]]
        count = {"VEC3": 3, "VEC2": 2, "MAT4": 16, "SCALAR": 1}[a["type"]]
        unpack = struct.Struct("<" + fmt * count)
        stride = v.get("byteStride", unpack.size)
        start = a.get("byteOffset", 0)
        n = a["count"]
        if "sparse" in a or not 0 < n <= 100_000 or stride < unpack.size:
            raise ValueError("unexpected accessor layout")
        if start < 0 or start + (n - 1) * stride + unpack.size > len(buf):
            raise ValueError("accessor lies outside buffer")
        return [unpack.unpack_from(buf, start + i * stride) for i in range(n)]

    skin, = gltf["skins"]
    sword_index, = (i for i, node in enumerate(skin["joints"])
                    if gltf["nodes"][node]["name"] == "sword")
    inv = accessor(skin["inverseBindMatrices"])[sword_index]
    by_name = {m["name"]: m for m in gltf["meshes"]}
    material = gltf["materials"]
    vertex = struct.Struct("<5f")
    triangles = bytearray()
    for name in PARTS:
        p, = (p for p in by_name[name]["primitives"]
              if material[p["material"]]["name"] == "JackKatana")
        if p.get("mode", 4) != 4:
            raise ValueError("triangle primitive required")
        positions = accessor(p["attributes"]["POSITION"])
        uv = accessor(p["attributes"]["TEXCOORD_0"])
        indices = accessor(p["indices"])
        if len(positions) != len(uv) or len(indices) % 3:
            raise ValueError("incomplete geometry")
        for i, in indices:
            pos = positions[i]
            local = tuple(sum(inv[c * 4 + r] * pos[c] for c in range(3)) + inv[12 + r]
                          for r in range(3))
            row = (*local, *uv[i])
            if not all(math.isfinite(x) for x in row) or max(map(abs, local)) > 2.0:
                raise ValueError("invalid source vertex")
            triangles.extend(vertex.pack(*row))

    base, = (m for m in material if m["name"] == "JackKatana")
    texture_id = base["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    tex = gltf["images"][gltf["textures"][texture_id]["source"]]
    atlas = bytes(view(tex["bufferView"])[0])
    if not atlas.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("expected an embedded PNG atlas")
    if len(triangles) != 1728 * 3 * vertex.size:
        raise ValueError("unexpected owner mesh topology; review source revision")
    output.mkdir(parents=True, exist_ok=True)
    (output / "katana_vertices.bin").write_bytes(triangles)
    (output / "jack_katana_texture.png").write_bytes(atlas)
    print(f"Packed {len(triangles) // (3 * vertex.size)} textured triangles; {len(atlas)} atlas bytes.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    export(args.source, args.output)
