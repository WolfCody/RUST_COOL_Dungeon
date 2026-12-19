#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Original stereo loops. Run offline with NumPy, SciPy and ffmpeg/libvorbis."""
import sys
import subprocess
from pathlib import Path
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from scipy.signal import butter, sosfilt

OUT = Path(__file__).resolve().parents[1] / 'core/src/main/assets/music'
SR = 32000
# File, title, bpm, tonic, meter, eight-bar bass, melodic intervals, voice, drum pattern.
# A small descending minor second and a rising fifth recur across the score.
PIECES = [
    ('night_signal', 'Ночной позывной', 74, 38, 4, [0,0,-4,-4,3,-2,-5,-5], [7,8,7,2,3,0,-2,0], 'bow', 1),
    ('ember', 'Уголёк', 66, 36, 3, [0,3,5,7,0,-2,-4,-2], [0,3,7,10,7,5,3,2], 'glass', 0),
    ('ink', 'Чёрные чернила', 68, 41, 3, [0,-2,-5,-5,3,-2,0,0], [3,2,0,-2,0,7,5,3], 'felt', 0),
    ('roll_call', 'Перекличка', 87, 38, 4, [0,0,5,3,-4,-4,-2,0], [0,7,5,3,7,10,8,7], 'horn', 2),
    ('splice', 'Склейка', 82, 33, 4, [0,3,0,-2,5,3,2,0], [12,7,3,2,0,3,2,7], 'wire', 1),
    ('horizon', 'Полоса рассвета', 72, 38, 3, [0,5,3,-2,0,7,5,0], [0,2,5,7,12,10,7,5], 'bow', 0),
    ('vigil', 'Обет', 64, 39, 4, [0,0,5,5,7,3,-2,0], [7,10,12,14,12,7,5,3], 'glass', 0),
    ('roster', 'Личные дела', 79, 36, 4, [0,0,3,5,3,0,-4,-2], [0,7,8,5,3,7,0,-2], 'felt', 1),
    ('muster', 'Сбор стаи', 94, 38, 4, [0,0,-2,-2,-4,3,5,0], [0,7,0,8,7,3,5,2], 'horn', 2),
    ('dry_range', 'Без патронов', 85, 40, 4, [0,-2,0,3,0,1,-2,-2], [3,7,5,1,0,7,3,0], 'wire', 1),
    ('blind_corner', 'Мёртвый угол', 104, 33, 4, [0,0,1,0,-2,3,1,0], [7,8,0,1,0,-5,-2,0], 'iron', 4),
    ('spillway', 'Водосброс', 67, 36, 3, [0,-2,0,5,3,1,0,-5], [7,3,0,1,3,0,-2,0], 'glass', 1),
    ('waterline', 'Ватерлиния', 76, 35, 4, [0,5,0,1,-2,3,1,0], [12,8,7,3,0,5,7,1], 'felt', 1),
    ('undertow', 'Обратное течение', 86, 38, 5, [0,1,0,-4,0,3,-2,-5], [1,0,-5,0,3,7,8,3], 'wire', 3),
    ('sludge', 'Чёрный ил', 111, 33, 4, [0,1,0,6,0,3,-2,1], [7,6,3,1,0,3,0,1], 'iron', 4),
    ('numbered', 'Без имени', 71, 37, 4, [0,3,-2,-2,0,1,3,-4], [7,3,1,0,1,3,0,-5], 'felt', 2),
    ('yard', 'Двор без неба', 80, 34, 3, [0,5,1,0,3,5,-2,0], [0,7,3,1,0,1,5,3], 'bow', 1),
    ('wiretap', 'Прослушка', 92, 39, 5, [0,-2,-4,0,1,3,0,-2], [0,1,7,8,7,1,3,0], 'iron', 3),
    ('sentence', 'Приговор', 118, 36, 4, [0,0,6,1,0,5,3,1], [0,3,6,7,6,1,0,-2], 'wire', 4),
    ('geode', 'Жеода', 62, 41, 3, [0,3,0,5,3,0,-2,-5], [12,7,10,5,7,3,5,0], 'glass', 0),
    ('bore', 'Буровая', 89, 35, 5, [0,-2,3,0,-4,-2,1,0], [7,0,1,3,0,-2,0,1], 'wire', 3),
    ('fault', 'Разлом', 77, 32, 4, [0,1,0,5,6,3,0,1], [6,7,3,1,0,-5,0,1], 'bow', 2),
    ('turbine', 'Турбина', 122, 38, 4, [0,0,-5,1,0,3,-4,-2], [12,8,7,0,7,6,3,0], 'iron', 4),
    ('balcony', 'Пустые балконы', 70, 40, 3, [0,-4,-2,3,5,3,1,0], [5,3,1,7,8,7,3,0], 'felt', 1),
    ('procession', 'Процессия', 84, 34, 4, [0,3,1,5,3,0,-2,0], [3,7,10,8,3,5,1,0], 'horn', 2),
    ('bell', 'Немой звон', 73, 38, 5, [0,0,-2,-5,0,1,3,1], [12,13,7,8,3,1,7,0], 'glass', 3),
    ('crown', 'Корона из золы', 108, 31, 4, [0,3,0,5,6,5,3,1], [0,7,12,8,7,3,1,0], 'horn', 4),
    ('exile', 'Изгнание', 64, 36, 4, [0,1,0,0,-5,1,0,-2], [8,7,3,1,7,0,-2,0], 'bow', 0),
    ('static', 'Помехи', 88, 33, 5, [0,0,1,-2,0,6,3,1], [0,1,6,3,1,7,6,0], 'iron', 3),
    ('eclipse', 'Перед затмением', 95, 37, 4, [0,-2,1,3,0,6,-2,1], [7,1,0,3,6,3,1,0], 'bow', 4),
    ('threshold', 'Порог Луны', 58, 38, 4, [0,0,1,1,-4,-5,0,0], [0,1,7,3,1,0,-5,-2], 'horn', 1),
    ('headlamp', 'Налобный свет', 86, 34, 3, [0,3,0,1,5,6,1,0], [7,1,3,0,5,3,1,0], 'wire', 2),
    ('shaft', 'Клеть', 78, 32, 5, [0,1,5,0,1,-2,0,0], [0,7,1,6,1,5,0,-2], 'iron', 1),
    ('seam', 'Жила', 83, 37, 4, [0,-5,1,0,-2,0,3,5], [1,3,7,5,3,1,0,7], 'glass', 2),
    ('coal', 'Угольная пыль', 92, 36, 4, [0,5,3,1,-5,0,-2,1], [0,5,7,6,3,7,1,0], 'iron', 3),
]


def render(piece):
    name, title, bpm, base, meter, bass, melody, voice, drums = piece
    rng = np.random.default_rng(sum(map(ord, name)))
    beat = 60 / bpm
    bars = 24 if meter == 3 or bpm > 90 or name == 'night_signal' else 16
    n = round(SR * beat * meter * bars)
    audio = np.zeros((n, 2))
    wet = np.zeros_like(audio)

    def put(pos, x, gain, pan=0., echo=.2):
        start = round(pos * SR * beat) % n
        wave = x[:, None] * (gain * np.sqrt([1 - pan, 1 + pan]))
        end = min(n - start, len(x))
        for buf, amount in [(audio, 1.), (wet, echo)]:
            buf[start:start + end] += wave[:end] * amount
            buf[:len(x) - end] += wave[end:] * amount

    def note(pos, key, beats, amp, kind, pan=0.):
        length = beat * beats
        t = np.arange(round(length * SR)) / SR
        f = 440 * 2 ** ((key - 69) / 12)
        p = 2 * np.pi * f * t
        sin = np.sin
        end = np.minimum(1., (length - t) / min(.32, length * .35))
        vibrato = .12 * sin(t * 28.1) * (1 - np.exp(-t * 2))
        if kind in ('bow', 'horn', 'choir'):
            phase = p + vibrato + .15 * sin(t * 3)
            x = sin(phase) + .54 * sin(phase * 1.003) + .32 * sin(phase * 2.001)
            x += (.36 if kind == 'horn' else .18) * sin(3 * phase + .3)
            if kind == 'bow':
                x += .12 * sin(p * 4.012) + .08 * sin(5 * phase) + .052 * sin(7 * phase)
            x *= (1 - np.exp(-t * (9 if kind != 'choir' else 2.5))) * (.76 + .24 * sin(4*t))
        elif kind == 'sub':
            x = np.tanh(1.4*sin(p) + .62*sin(2*p) + .21*sin(3*p)) * np.exp(-t * .62)
        elif kind in ('wire', 'iron'):
            x = np.tanh(2*sin(p + .44 * sin(p*2.01) * np.exp(-t*3)) + sin(p*1.5))
            x += .28 * sin(p * (4.01 if kind == 'wire' else 2.701)) * np.exp(-t*5)
            x *= np.exp(-t * (2.4 if kind == 'wire' else 4.5))
        else:
            x = sin(p + .24 * sin(2.001*p) * np.exp(-t*3)) + .36*sin(p*1.0023)
            x += (.43*sin(2.718*p) + .17*sin(5.4*p)) * np.exp(-t*3) if kind == 'glass' else .35*sin(2.002*p)
            x *= np.exp(-t * (1.24 if kind == 'glass' else 2.5))
        put(pos, x * end * np.minimum(1., t * 180), amp, pan, .08 if kind == 'sub' else .52)

    def drum(pos, pitch, power, metal=False):
        t = np.arange(SR) / SR
        dry = rng.normal(size=SR)
        body = np.sin(2*np.pi*(pitch*t + (2.6 if not metal else 0.5)*(1-np.exp(-55*t))))
        grit = sosfilt(butter(2, [800, 4900] if metal else [80, 1200], fs=SR, btype='bandpass', output='sos'), dry)
        x = (.45 if metal else 1.) * body * np.exp(-t*8) + grit * np.exp(-t*(19 if metal else 40))
        put(pos, x*np.minimum(1., t*1200), power, rng.uniform(-.45,.45) if metal else 0, .48 if metal else .14)

    for b in range(bars):
        p, root = b * meter, base + bass[b % 8]
        swell = .74 if b < 4 or b >= bars-2 else 1.
        note(p, root, meter+.1, .23*swell, 'sub')
        note(p-.13, root+12, meter+1, .078, 'choir', -.48)
        note(p+.04, root+19, meter+.7, .053, 'choir', .57)
        if b % 2 == 0:
            for i in range(4):
                at = [0, .75, 1.17, 1.5][i] * meter
                if (b//2 + i) % 5 == 3:
                    continue
                key = base + (12 if voice in ('horn','iron') else 24) + melody[(i + 2*b) % 8]
                note(p + at, key, meter * (.76 if i == 0 else .51), .116*swell, voice, -.22+i*.13)
        if 4 <= b < bars-2:
            key = base + 24 + melody[(b*3+1)%8]
            note(p + .5, key, meter*.6, .064, 'glass' if voice != 'glass' else 'felt', .58)
            note(p + meter - .52, root + 19, 1.24, .086, 'felt', -.6)
        if drums > 0:
            drum(p, 52+drums*3, .38*swell)
            if b % 4 != 3:
                drum(p+meter*.5, 170+base, .13*swell, True)
            if drums >= 2:
                drum(p+meter-.75, 86, .24)
                note(p+1.5, root+12, .77, .146, 'wire', -.12)
            if drums >= 3 and b % 8 != 7:
                for k in range(meter*2):
                    if k%3 != 0:
                        drum(p+k*.5+rng.uniform(-.014,.014), 472, rng.uniform(.025,.065), True)
                drum(p+1.5, 63, .31)
            if drums == 4 and b%8 in (2,3,4,5,6):
                for k in (0, .75, 1.5, 2.5, 3., 3.5):
                    note(p+k, root+12, .45, .128, 'iron', .2)
                drum(p+3, 162, .27, True)
        if b%8 == 7:
            t = np.arange(round(beat*SR*meter))/SR
            wind = sosfilt(butter(2, [200,2300], fs=SR, btype='bandpass', output='sos'), rng.normal(size=len(t)))
            put(p, wind*np.sin(np.pi*t/(meter*beat))**2, .072, -.3, .72)

    for i, delay in enumerate((.11, .17, .29, .75, 1.5, 2.25, 3.75)):
        audio += np.roll(wet[:, ::-1] if i%2 else wet, round(beat*SR*delay), axis=0)*(.31*.84**i)
    audio = np.tanh(audio * 1.46)
    audio *= min(.84/np.max(np.abs(audio)), .157/np.sqrt(np.mean(audio**2)))
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ar', str(SR), '-ac', '2',
                    '-i', '-', '-metadata', 'title='+title, '-c:a', 'libvorbis', '-q:a', '2.5',
                    str(OUT/(name+'.ogg'))], input=audio.astype('<f4').tobytes(), check=True)
    print(name, title, round(n/SR,2), flush=True)


if __name__ == '__main__':
    with ProcessPoolExecutor(4) as pool:
        list(pool.map(render, [t for t in PIECES if len(sys.argv)==1 or t[0] in sys.argv[1:]]))
