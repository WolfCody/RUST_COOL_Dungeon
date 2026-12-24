#!/usr/bin/env python3
"""Verify the score assets, cue order and full stereo decode before shipping."""
from pathlib import Path
from hashlib import sha256
import re
import subprocess
import numpy as np
from render_night_score import OUT, PIECES, SR

scenes = OUT.parents[1] / 'java/com/shatteredpixel/shatteredpixeldungeon/scenes'
entries = re.findall(r'"music/(\w+)\.(ogg|mka)"', (scenes / 'FpsScore.java').read_text())
table = [name for name, _ in entries]
extensions = dict(entries)
assert len(table) == len(set(table)) == 36
assert table[10:] == [p[0] for p in PIECES[9:]]
assert all((OUT / (name+'.'+extensions[name])).is_file() for name in table)
tracks = set()
for idx, (name, _, bpm, _, meter, *rest) in enumerate(PIECES):
    if idx < 9:
        scene = 'Title Welcome Journal Rankings Retired Surface Amulet Start HeroSelect'.split()[idx]
        if scene == "Retired":
            assert name == "splice"  # archived master, excluded from the Android build
        else:
            assert f'music/{name}.ogg' in (scenes / (scene + 'Scene.java')).read_text()
    path = OUT / (name + '.' + extensions.get(name, 'ogg'))
    pcm = subprocess.check_output(['ffmpeg', '-v', 'error', '-i', str(path),
                                   '-f', 'f32le', '-ar', str(SR), '-ac', '2', '-'])
    signal = np.frombuffer(pcm, '<f4').reshape(-1, 2)
    assert len(signal) > SR*35 and abs(signal).max() < 1 and signal.std() > .04, name
    assert (signal[:,0]-signal[:,1]).std() > .003, name
    assert max(abs(signal[0]-signal[-1])) < .15, name
    tracks.add(sha256(pcm).digest())
assert len(tracks) == len(PIECES)
print(len(tracks), 'distinct stereo loops, cue table and menu routes OK')
