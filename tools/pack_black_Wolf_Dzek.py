#!/usr/bin/env python3
"""Bake the owner's black_wolf_v2_preview.glb for the GLES viewmodel.
Run: blender -b -t 2 --python tools/pack_black_Wolf_Dzek.py -- /path/to/black_wolf_v2_preview.glb
No Blender dependency is needed at runtime. UVs remain on the supplied atlas.
"""
import collections
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "rust/crates/dungeon-render/assets/models/black_Wolf_Dzek"
SCALE = 2.4


def basis(forward, normal):
    f = Vector(forward).normalized()
    n = (Vector(normal) - f * f.dot(Vector(normal))).normalized()
    return Matrix((f, n, f.cross(n))).transposed()


def bake(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    body = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    rig = next(o for o in bpy.context.scene.objects if o.type == "ARMATURE")
    mesh = body.data
    bones = rig.data.bones
    groups = {g.index: g.name for g in body.vertex_groups}
    assert body.matrix_world == Matrix.Identity(4) and rig.matrix_world == Matrix.Identity(4)
    mesh.calc_loop_triangles()

    # Weld by position only to identify disconnected accessories across UV seams.
    parents = list(range(len(mesh.vertices)))
    def find(i):
        while parents[i] != i:
            parents[i] = parents[parents[i]]
            i = parents[i]
        return i

    def union(a, b):
        parents[find(a)] = find(b)

    coords = {}
    for vertex in mesh.vertices:
        key = tuple(round(x, 5) for x in vertex.co)
        if key in coords:
            union(vertex.index, coords[key])
        coords[key] = vertex.index
    for edge in mesh.edges:
        union(*edge.vertices)

    image = next(i for i in bpy.data.images if i.name.startswith("black_wolf_v2_texture"))
    w, h = image.size
    pixels = np.empty(w * h * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(h, w, 4)
    uv = mesh.uv_layers.active.data

    def red_face(tri):
        u, v = sum((uv[l].uv for l in tri.loops), Vector((0, 0))) / 3
        r, g, b, _ = pixels[min(h-1, int(v*h)), min(w-1, int(u*w))]
        return r > 0.20 and r > 3.0*g and r > 2.5*b

    def arm_side(name):
        for side in ("Right", "Left"):
            if name.startswith(side) and any(s in name for s in (
                "Shoulder", "UpperArm", "LowerArm", "Hand", "Thumb", "Index", "Middle", "Ring"
            )):
                return side
        return None

    components = collections.defaultdict(list)
    for tri in mesh.loop_triangles:
        components[find(tri.vertices[0])].append(tri)

    selected = {"Right": [], "Left": []}
    removed = 0
    removed_components = set()
    for tris in components.values():
        votes = collections.Counter()
        for tri in tris:
            for i in tri.vertices:
                g = max(mesh.vertices[i].groups, key=lambda g: g.weight, default=None)
                if g is not None:
                    votes[arm_side(groups[g.group])] += 1
        if not votes:
            continue
        side = votes.most_common(1)[0][0]
        if side is None:
            continue
        # The two nested rings on each forearm are entirely red atlas swatches.
        if all(red_face(t) for t in tris):
            assert len(tris) == 28, "unexpected red arm component"
            removed += len(tris)
            removed_components.add(find(tris[0].vertices[0]))
            continue
        # Detached fur wisps are invisible at bodycam scale and would push the
        # Mk14 + rune page over the shared 8192-triangle mobile buffer.
        # Keep the main paw, sleeve, fingers, claw tips and sleeve pad.
        if len(tris) in (3, 16):
            continue
        selected[side].extend(tris)
    assert removed == 112, f"expected four red disk components, removed {removed}"

    def posed(side):
        right = side == "Right"
        # Model-space +X muzzle, +Y up, +Z right. Contact is the origin.
        # Palm sits outside the contact; fingers curl inward toward it.
        forward = Vector((0.84, 0.54, 0.0) if right else (0.28, 0.14, 0.95)).normalized()
        normal = Vector((0, 0, -1) if right else (0, 1, 0))
        source_normal = Vector((1 if right else -1, 0, 0))
        wrist = -forward * 0.105 - normal * 0.055
        lower = Vector((0.62, 0.71, -0.33) if right else (0.76, 0.53, 0.37)).normalized()
        upper = Vector((0.52, 0.77, -0.37) if right else (0.44, 0.77, 0.46)).normalized()
        elbow = wrist - lower * bones[side+"LowerArm"].length * SCALE
        shoulder = elbow - upper * bones[side+"UpperArm"].length * SCALE
        transforms = {}

        def place(name, head, direction, n):
            bone = bones[name]
            rotation = basis(direction, n) @ basis(bone.tail_local-bone.head_local, source_normal).transposed()
            transforms[name] = (rotation, Vector(head))
            return rotation

        place(side+"UpperArm", shoulder, upper, normal)
        transforms[side+"Shoulder"] = (
            transforms[side+"UpperArm"][0],
            shoulder + transforms[side+"UpperArm"][0] @
            ((bones[side+"Shoulder"].head_local-bones[side+"UpperArm"].head_local)*SCALE)
        )
        place(side+"LowerArm", elbow, lower, normal)
        hand_rot = place(side+"Hand", wrist, forward, normal)
        for digit in ("Thumb", "Index", "Middle", "Ring"):
            parent = side+"Hand"
            for joint, degrees in zip(("Proximal", "Intermediate", "Distal"), (25, 58, 82)):
                name = side+digit+joint
                bone = bones[name]
                rot, head = transforms[parent]
                pos = head + rot @ ((bone.head_local-bones[parent].head_local)*SCALE)
                # Keep source finger splay; rotate toward the palm to close the grip.
                original = hand_rot @ (bone.tail_local-bone.head_local).normalized()
                axis = original.cross(normal).normalized()
                angle = degrees * np.pi / 180 * (0.55 if digit == "Thumb" else 1.0)
                direction = Matrix.Rotation(angle, 3, axis) @ original
                place(name, pos, direction, normal)
                parent = name

        def point(vertex):
            v = mesh.vertices[vertex]
            result = Vector((0, 0, 0))
            total = 0.
            for g in v.groups:
                name = groups[g.group]
                if name in transforms and g.weight > 0:
                    rot, head = transforms[name]
                    result += (head + rot @ ((v.co-bones[name].head_local)*SCALE)) * g.weight
                    total += g.weight
            assert total > 0.05
            return result / total
        return point

    packed = bytearray()
    counts = []
    for side in ("Right", "Left"):
        point = posed(side)
        count = 0
        for tri in selected[side]:
            vertices = [point(i) for i in tri.vertices]
            if (vertices[1]-vertices[0]).cross(vertices[2]-vertices[0]).length < 1e-6:
                continue
            for xyz, loop in zip(vertices, tri.loops):
                u, v = uv[loop].uv
                # GL texture coordinates use the source image's top-left origin.
                packed.extend(struct.pack("<3h2H", *(round(x*8192) for x in xyz),
                                          round(min(1,max(0,u))*65535),
                                          round(min(1,max(0,1-v))*65535)))
            count += 1
        counts.append(count)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "arms.bin").write_bytes(struct.pack("<4s2H", b"DWZ2", *counts)+packed)
    print("black_Wolf_Dzek", counts, "removed", removed, "bytes", len(packed)+8)

    # Full source rest pose for the developer spectator only. Preserve all
    # body, face, ears, paws, equipment and tail triangles, including the fur
    # details omitted from the first-person arm budget. Only the four detached
    # red disks are omitted. Do not import Blender's unrelated helper object.
    body_packed = bytearray()
    count = 0
    for tri in mesh.loop_triangles:
        if find(tri.vertices[0]) in removed_components:
            continue
        xyz = [mesh.vertices[i].co for i in tri.vertices]
        if (xyz[1]-xyz[0]).cross(xyz[2]-xyz[0]).length < 1e-9:
            continue
        for point, loop in zip(xyz, tri.loops):
            u, v = uv[loop].uv
            body_packed.extend(struct.pack("<3h2H",
                                          *(round(x*8192) for x in point),
                                          round(min(1,max(0,u))*65535),
                                          round(min(1,max(0,1-v))*65535)))
        count += 1
    (OUT / "body.bin").write_bytes(struct.pack("<4sI", b"DWB1", count)+body_packed)
    print("black_Wolf_Dzek full body", count, "triangles", len(body_packed)+8, "bytes")


if __name__ == "__main__":
    bake(Path(sys.argv[-1]))
