#!/usr/bin/env python3
"""Pack owner-supplied Klyki GLB without regenerating or reducing geometry.
The source scene's posing and showcase moon are retained in art/source.
The two weapon/jaw assemblies and reusable chain link are in the combat rig.
"""
import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
src = ROOT / 'art/source/klyki/klyki.glb'
data = src.read_bytes()
magic, version, size, json_size, chunk_type = struct.unpack_from('<5I', data)
assert (magic, version, size, chunk_type) == (0x46546c67, 2, len(data), 0x4e4f534a)
doc = json.loads(data[20:20+json_size])
length, kind = struct.unpack_from('<II',data,20+json_size)
assert kind == 0x004e4942
binary = data[28+json_size:28+json_size+length]

def accessor(index):
    a = doc['accessors'][index]
    v = doc['bufferViews'][a['bufferView']]
    assert v.get('buffer', 0) == 0
    count = {'VEC4':4,'VEC3':3,'VEC2':2,'SCALAR':1}[a['type']]
    fmt = '<'+{5126:'f',5123:'H',5125:'I',5121:'B'}[a['componentType']]*count
    start = v.get('byteOffset',0)+a.get('byteOffset',0)
    return [struct.unpack_from(fmt,binary,start+i*v.get('byteStride',struct.calcsize(fmt))) for i in range(a['count'])]

def mesh(index, offset=(0,0,0)):
    out = bytearray()
    for prim in doc['meshes'][index]['primitives']:
        assert prim.get('mode', 4) == 4
        p = accessor(prim['attributes']['POSITION'])
        uv = accessor(prim['attributes']['TEXCOORD_0'])
        for (i,) in accessor(prim['indices']):
            a = [p[i][j]+offset[j] for j in range(3)]
            out += struct.pack('<5f',*a,*uv[i])
    return out

nodes = {n['name']: n for n in doc['nodes'] if 'name' in n}
hati,skoll = [mesh(nodes['sickle_'+name]['mesh'])+
              mesh(nodes['jaw_'+name]['mesh'],nodes['jaw_'+name]['translation']) for name in ('hati','skoll')]
link = mesh(nodes['link_00']['mesh'])
counts = [len(p)//60 for p in (hati,skoll,link)]
assert counts == [1167,1091,56], counts
destination = ROOT/'rust/crates/dungeon-render/assets/models/klyki/parts.bin'
destination.write_bytes(struct.pack('<4s3I',b'KLY1',*counts)+hati+skoll+link)
# Preserve the 91 authored 30-Hz transform keys for the two sickles,
# jaws and actual moon. Chain links use the original mesh, procedurally
# kept between the two moving ring sockets during gameplay.
animation = next(a for a in doc['animations'] if a['name'] == 'blood_moon')
channels = {}
for c in animation['channels']:
    target = c['target']
    name = doc['nodes'][target['node']]['name']
    if name.startswith('link_'):
        continue
    sampler = animation['samplers'][c['sampler']]
    assert len(accessor(sampler['input'])) == 91
    channels[name, target['path']] = accessor(sampler['output'])
moon = mesh(nodes['blood_moon']['mesh'])
assert len(moon)//60 == 270
keys = bytearray()
for i in range(91):
    values = []
    for name in ('hati','skoll'):
        values.extend(channels['sickle_'+name,'translation'][i])
        values.extend(channels['sickle_'+name,'rotation'][i])
        values.extend(channels['jaw_'+name,'rotation'][i])
    values.append(channels['blood_moon','scale'][i][0])
    assert len(values) == 23
    keys += struct.pack('<23f',*values)
moon_destination = destination.with_name('moon.bin')
moon_destination.write_bytes(struct.pack('<4s2I',b'KLM1',270,91)+moon+keys)
img = doc['images'][0]
assert img['mimeType']=='image/png'
v = doc['bufferViews'][img['bufferView']]
texture=ROOT/'core/src/main/assets/fps_models/klyki_atlas.png'
texture.write_bytes(binary[v['byteOffset']:v['byteOffset']+v['byteLength']])
print(f'Klyki {counts}; {destination.stat().st_size} bytes mesh, {texture.stat().st_size} bytes original atlas')
