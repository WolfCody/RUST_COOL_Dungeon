#!/usr/bin/env python3
"""Export the owner's rigged cape to the Red Moon renderer's two-weight format.

Usage: python3 tools/export_red_moon_cape.py path/to/red_moon_cape.glb
The source is art/source/vr-dzek-v2/red_moon_cape.glb on art/vr-dzek-v2.
"""
import argparse
import json
import math
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent.parent
MESH = ROOT / "rust/crates/dungeon-render/assets/models/red_moon_cape/mesh.bin"
ATLAS = ROOT / "core/src/main/assets/fps_models/red_moon_cape.png"
CHAIN = [f"Cape_{side}_{joint:02}" for side in "LMR" for joint in range(1, 4)]
STATIC = {"Chest", "LeftShoulder", "RightShoulder"}


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return tuple(a[(i + 1) % 3] * b[(i + 2) % 3] -
                 a[(i + 2) % 3] * b[(i + 1) % 3] for i in range(3))


def origin(inverse):
    cols = [inverse[i:i + 3] for i in (0, 4, 8)]
    negatives = [-x for x in inverse[12:15]]
    det = dot(cols[0], cross(cols[1], cols[2]))
    if abs(det) < 1e-4:
        raise ValueError("singular cape joint")
    return tuple(dot(negatives, cross(cols[(i + 1) % 3], cols[(i + 2) % 3])) / det
                 for i in range(3))


def position(p):
    x, height, forward = p
    # Convert glTF Y-up. Nudge the cloth progressively behind the existing tail;
    # preserve the rigid mantle at the original shoulder/neck attachment.
    t = min(1., max(0., (1.37 - height) / .81))
    return (x, forward - .108 * t * t * (3. - 2. * t), height)


def export(source, mesh=MESH, atlas=ATLAS):
    raw = source.read_bytes()
    if len(raw) < 28 or struct.unpack_from("<4sII", raw) != (b"glTF", 2, len(raw)):
        raise ValueError("expected a complete GLB 2.0")
    length, kind = struct.unpack_from("<I4s", raw, 12)
    if kind != b"JSON":
        raise ValueError("expected a JSON chunk")
    model = json.loads(raw[20:20 + length])
    bin_start = 20 + length
    blen, bkind = struct.unpack_from("<I4s", raw, bin_start)
    if bkind != b"BIN\0" or bin_start + 8 + blen != len(raw):
        raise ValueError("missing or truncated BIN chunk")
    data = memoryview(raw)[bin_start + 8:]

    def view(i):
        v = model["bufferViews"][i]
        off = v.get("byteOffset", 0)
        end = off + v["byteLength"]
        if v["buffer"] != 0 or not 0 <= off <= end <= len(data):
            raise ValueError("invalid buffer range")
        return data[off:end], v

    def values(i):
        a = model["accessors"][i]
        buf, v = view(a["bufferView"])
        c = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        u = struct.Struct("<" + {5121: "B", 5123: "H", 5125: "I", 5126: "f"}[a["componentType"]] * c)
        stride = v.get("byteStride", u.size)
        off, n = a.get("byteOffset", 0), a["count"]
        if ("sparse" in a or not 0 < n <= 10_000 or stride < u.size or off < 0
                or off + (n - 1) * stride + u.size > len(buf)):
            raise ValueError("unexpected accessor bounds")
        return [u.unpack_from(buf, off + k * stride) for k in range(n)]

    skin, = model["skins"]
    names = [model["nodes"][j]["name"] for j in skin["joints"]]
    inverse = values(skin["inverseBindMatrices"])
    primitive, = model["meshes"][0]["primitives"]
    if model["meshes"][0]["name"] != "Red Moon Cape and Mantle" or primitive.get("mode", 4) != 4:
        raise ValueError("unexpected mesh layout")
    attrs = primitive["attributes"]
    loc, uv, bones, weights = [values(attrs[k]) for k in (
        "POSITION", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0")]
    indices = values(primitive["indices"])
    if len(indices) != 208 * 3 or len({len(loc), len(uv), len(bones), len(weights)}) != 1:
        raise ValueError("unexpected source cape topology")

    packed = bytearray(b"CAP1")
    for bone in CHAIN:
        packed.extend(struct.pack("<3f", *position(origin(inverse[names.index(bone)]))))
    discarded = 0.
    for i, in indices:
        totals = {}
        for j, w in zip(bones[i], weights[i]):
            if not math.isfinite(w) or not 0 <= w <= 1:
                raise ValueError("invalid authored weight")
            if w < 1e-6:
                continue
            name = names[j]
            key = 0 if name in STATIC else 1 + CHAIN.index(name)
            totals[key] = totals.get(key, 0.) + w
        top = sorted(totals.items(), key=lambda kv: (-kv[1], kv[0]))
        if not top:
            raise ValueError("unskinned cape vertex")
        discarded = max(discarded, sum(w for _, w in top[2:]))
        primary, w0 = top[0]
        secondary, w1 = top[1] if len(top) > 1 else (primary, 0.)
        pos = position(loc[i])
        if any(not math.isfinite(v) for v in (*pos, *uv[i])) or any(
                not 0 <= v <= 1 for v in uv[i]):
            raise ValueError("invalid cape position or UV")
        packed.extend(struct.pack("<3f2fBBf", *pos, *uv[i], primary, secondary, w1 / (w0 + w1)))
    if discarded > .08:
        raise ValueError("source too far from two-weight rig spec")
    mat = model["materials"][primitive["material"]]["pbrMetallicRoughness"]
    tex_index = mat["baseColorTexture"]["index"]
    image = model["images"][model["textures"][tex_index]["source"]]
    png = bytes(view(image["bufferView"])[0])
    if not png.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("expected embedded source atlas")
    mesh.parent.mkdir(parents=True, exist_ok=True)
    mesh.write_bytes(packed)
    atlas.write_bytes(png)
    print("208 triangles; 9 authored cape pivots; max dropped third influence %.4f" % discarded)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    export(parser.parse_args().source)
