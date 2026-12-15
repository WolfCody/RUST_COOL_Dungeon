#!/usr/bin/env python3
"""Bake the owner-supplied Blender GLB for the Android foreground pass.

Run python3 tools/pack_jack_the_ripper.py /path/to/jack_maw.glb with NumPy.
The game and Gradle build consume the checked-in outputs directly.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "rust/crates/dungeon-render/assets/models/jack_the_ripper"
TEXTURE = ROOT / "core/src/main/assets/fps_models/jack_maw_texture.png"
JOINTS = ["root", "gun", "pump", "paw_L", "trigger", "jaw", "shell", "flash", "muzzle", "paw_R"]
# glTF right/up/back to viewmodel forward/up/right. Centre the sight line on Y=0.
BASIS = np.array([[0, 0, -1, 0], [0, 1, 0, -0.068], [1, 0, 0, 0], [0, 0, 0, 1]])


def dzek(mesh):
    """Bake the Dzek signature into the rigid gun mesh. No per-frame text pass."""
    # Bold, chamfered strokes in local lettering coordinates, Y up.
    def bar(left, bottom, right, top):
        return [(left, bottom), (right, bottom), (right, top), (left, top)]

    strokes = [
        # D
        bar(0, 0, 2, 10), bar(2, 0, 6, 2), bar(2, 8, 6, 10),
        [(6, 0), (8, 2), (6, 3), (5, 2)], bar(6, 2, 8, 8),
        [(6, 7), (8, 8), (6, 10), (5, 8)],
        # z
        bar(9.5, 0, 16, 1.7), bar(9.5, 5.5, 16, 7.2),
        [(9.5, 1.7), (12, 1.7), (16, 5.5), (13.5, 5.5)],
        # e
        bar(17.5, 1, 19.4, 6.2), bar(18.5, 0, 24, 1.6),
        bar(18.5, 5.6, 23, 7.2), bar(19, 2.9, 24, 4.4), bar(22.2, 4, 24, 6.2),
        [(17.5, 1), (18.5, 0), (19.5, 1), (18.5, 2)],
        [(17.5, 6.2), (18.5, 5.2), (19.5, 6.2), (18.5, 7.2)],
        [(22, 6.2), (23, 5.2), (24, 6.2), (23, 7.2)],
        # k
        bar(25.5, 0, 27.5, 10),
        [(27, 2), (29, 3), (32.7, 7.2), (30.1, 7.2)],
        [(27, 3.3), (30.4, 0), (33, 0), (28.5, 4.8)],
    ]
    for top in (False, True):
        def draw(quad, backing=False):
            for i in (0, 1, 2, 0, 2, 3):
                x, y = quad[i]
                x, y = x - 16.4 + 0.12 * (y - 5), y - 5
                if top:
                    point = [(x + .23 * y) * .00185, .1126, .031 - y * .0032]
                else:
                    point = [.052 if backing else .0538, .023 + y * .003, -.052 - x * .003]
                atlas = (176, 16) if backing else (16, 80)
                mesh.extend(struct.pack("<3h2H2B", *np.rint(np.array(point)*32767).astype(int),
                                        atlas[0]*256, atlas[1]*256, JOINTS.index("gun"), 0))

        if not top:
            draw(bar(-1.5, -1, 34, 11), backing=True)
        for stroke in strokes:
            draw(stroke)


def matrix(translation, rotation, scale):
    x, y, z, w = rotation / np.linalg.norm(rotation)
    v = np.array([x, y, z])
    skew = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    out = np.eye(4)
    out[:3, :3] = ((w*w - v @ v)*np.eye(3) + 2*np.outer(v, v) + 2*w*skew) @ np.diag(scale)
    out[:3, 3] = translation
    return out


def read_glb(path):
    data = path.read_bytes()
    magic, version, size, length, kind = struct.unpack_from("<4sIII4s", data)
    assert (magic, version, size, kind) == (b"glTF", 2, len(data), b"JSON")
    doc = json.loads(data[20:20 + length])
    assert data[24 + length:28 + length] == b"BIN\0"
    binary = data[28 + length:]

    def view(index):
        desc = doc["bufferViews"][index]
        start = desc.get("byteOffset", 0)
        assert desc["buffer"] == 0 and "byteStride" not in desc
        return binary[start:start + desc["byteLength"]]

    def read(index):
        a = doc["accessors"][index]
        dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        assert "sparse" not in a
        values = np.frombuffer(view(a["bufferView"]), dtype, count=a["count"] * width,
                               offset=a.get("byteOffset", 0)).reshape(-1, width)
        assert np.isfinite(values).all()
        return values

    return doc, view, read


def pack(path):
    doc, view, read = read_glb(path)
    skin, = doc["skins"]
    nodes = doc["nodes"]
    joints = skin["joints"]
    assert [nodes[n]["name"] for n in joints] == JOINTS
    parents = {child: i for i, n in enumerate(nodes) for child in n.get("children", [])}
    bind = read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    mesh = bytearray()
    for node in nodes:
        if "mesh" not in node:
            continue
        assert node["skin"] == 0 and not {"matrix", "translation", "rotation", "scale"} & node.keys()
        for part in doc["meshes"][node["mesh"]]["primitives"]:
            assert part.get("mode", 4) == 4
            attr = part["attributes"]
            xyz, uv = read(attr["POSITION"]), read(attr["TEXCOORD_0"])
            indices = read(part["indices"]).ravel()
            bones = read(attr["JOINTS_0"])[:, 0]
            assert np.allclose(read(attr["WEIGHTS_0"]), [1, 0, 0, 0])
            assert np.max(bones) < len(joints) and len(indices) % 3 == 0
            assert np.max(np.abs(xyz)) < 1 and np.min(uv) >= 0 and np.max(uv) <= 1
            assert part["material"] in (0, 1)
            # One rigid joint per vertex. Retain inverted-hull winding and exact atlas pixels.
            positions = np.rint(xyz * 32767).astype(int)
            coords = np.minimum(65535, np.floor(uv * 65536)).astype(int)
            assert np.array_equal(np.floor(uv * 256), np.floor(coords / 256))
            if doc["meshes"][node["mesh"]]["name"] == "Receiver" and part["material"] == 0:
                # The old JACK lettering consists of 192 raised triangles, not atlas pixels.
                faces = indices.reshape(-1, 3)
                x, y, z = xyz[faces].transpose(2, 0, 1)
                old = ((x > .0505) & (y < .036) & (z > -.081) & (z < .014)).all(axis=1)
                assert old.sum() == 192 and np.all(bones[faces[old]] == JOINTS.index("gun"))
                indices = faces[~old].ravel()
            for i in indices:
                mesh.extend(struct.pack("<3h2H2B", *positions[i], *coords[i], bones[i], part["material"]))
    assert len(mesh) == (7828 - 192) * 3 * 12
    dzek(mesh)
    assert len(mesh) == 7718 * 3 * 12

    poses = bytearray()
    for name, count in [("Idle", 61), ("Fire", 13), ("Pump", 21)]:
        clip, = [a for a in doc["animations"] if a["name"] == name]
        tracks = {n: {} for n in joints}
        for channel in clip["channels"]:
            sampler = clip["samplers"][channel["sampler"]]
            times = read(sampler["input"]).ravel()
            values = read(sampler["output"]).astype(float)
            assert len(times) == len(values)
            if len(times) == 2:
                assert np.allclose(values[0], values[1])
                values = np.repeat(values[:1], count, axis=0)
            else:
                assert sampler.get("interpolation", "LINEAR") == "LINEAR"
                assert np.allclose(times * 30, np.arange(count))
            target = channel["target"]
            tracks[target["node"]][target["path"]] = values
        for frame in range(count):
            transforms = {}
            for n in joints:
                local = matrix(**{k: v[frame] for k, v in tracks[n].items()})
                transforms[n] = (BASIS if n == joints[0] else transforms[parents[n]]) @ local
            socket = transforms[joints[JOINTS.index("muzzle")]][:3, 3]
            palette = np.stack([transforms[n] for n in joints]) @ bind
            poses.extend(socket.astype("<f4").tobytes())
            poses.extend(palette.transpose(0, 2, 1).astype("<f4").tobytes())

    image, = doc["images"]
    assert image["mimeType"] == "image/png"
    ASSETS.mkdir(parents=True, exist_ok=True)
    TEXTURE.parent.mkdir(parents=True, exist_ok=True)
    TEXTURE.write_bytes(view(image["bufferView"]))
    (ASSETS / "vertices.bin").write_bytes(mesh)
    (ASSETS / "poses.bin").write_bytes(poses)


if __name__ == "__main__":
    pack(Path(sys.argv[1]))
