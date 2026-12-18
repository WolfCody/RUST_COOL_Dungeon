#!/usr/bin/env python3
"""Render original dungeon and Red Moon loops. Requires NumPy, SciPy and FFmpeg.

The optional argument is the owner's licensed BaddySpring - Saiga Requiem
MP3. Never bundle the cover or private tags from the source recording.
"""
from pathlib import Path
import subprocess
import sys

import numpy as np
from scipy import signal

OUT = Path(__file__).resolve().parents[1] / 'core/src/main/assets/music'
SR = 32000
TAU = 2 * np.pi


# Title, tempo, eight-bar bass progression, answering phrase. Every second
# pass trades a quiet opening for a more pronounced counter-rhythm.
FLOORS = {
    'prison': ('Third Watch', 78, [38, 38, 39, 33, 38, 36, 34, 33], [62, 63, 69, 67, 62, 58, 63, 61]),
    'caves': ('Hollow Veins', 68, [31, 34, 36, 31, 39, 36, 34, 38], [67, 62, 60, 58, 63, 67, 65, 62]),
    'city': ('Ashen Foundry', 88, [38, 34, 31, 33, 38, 41, 39, 33], [62, 65, 67, 69, 74, 72, 70, 69]),
    'halls': ('No Sun Below', 72, [33, 34, 33, 29, 38, 36, 34, 33], [69, 70, 64, 65, 62, 60, 58, 61]),
    'eye': ('Blind Orbit', 96, [38, 39, 38, 32, 38, 36, 34, 33], [62, 63, 69, 68, 74, 75, 70, 69]),
    'amulet': ('First Light', 74, [38, 41, 36, 34, 31, 34, 36, 38], [62, 65, 67, 69, 70, 65, 64, 62]),
    'mine': ('Last Shift', 84, [36, 36, 32, 34, 36, 31, 32, 31], [60, 67, 68, 65, 63, 62, 60, 55]),
}


def render(battle=False, floor=None):
    rng = np.random.default_rng(2612 + (sum(map(ord, floor)) if floor else 0))
    if floor:
        title, tempo, roots, call = FLOORS[floor]
        beat, bars = 60 / tempo, 16
    else:
        beat = 60 / (150 if battle else 80)
        bars = 48 if battle else 24
    n = int(SR * bars * 4 * beat)
    mix = np.zeros(n)
    room = np.zeros(n)
    duck = np.ones(n)

    def put(start, wave, send=0.15):
        # Spill ambience and sustains across the loop seam.
        offset = round(start * beat * SR) % n
        count = min(len(wave), n - offset)
        for dest, gain in [(mix, 1), (room, send)]:
            dest[offset:offset + count] += wave[:count] * gain
            dest[:len(wave) - count] += wave[count:] * gain

    def shape(wave, low, high):
        sos = signal.butter(2, (low, high), btype='bandpass', fs=SR, output='sos')
        return signal.sosfilt(sos, wave)

    def seconds(length):
        return np.arange(round(length * SR)) / SR

    def note(start, key, length, gain, voice):
        f = 440 * 2 ** ((key - 69) / 12)
        dur = beat * length
        t = seconds(dur)
        p = TAU * f * t
        if voice == 'glass':
            x = np.sin(p + .15*np.sin(4.2*t)) + .32*np.sin(p*2.71)*np.exp(-4*t)
            put(start, gain*x*np.exp(-2.4*t)*np.minimum(1, 60*t)*np.minimum(1, (dur-t)*10), .94)
            return
        if voice == 'iron':
            # FM struck metal with inharmonic upper partials.
            x = np.sin(p + 2.6*np.exp(-8*t)*np.sin(2.73*p))
            x += .43*np.sin(2.003*p) + .21*np.sin(4.17*p)*np.exp(-2*t)
            put(start, gain*x*np.exp(-1.8*t)*np.minimum(1, 250*t), .85)
            return
        if voice == 'chug':
            strings = p * (1 + .009*np.exp(-33*t))
            x = sum(np.sin(r*strings) for r in [1, 1.499, 2.003, 3.009, 4.02])
            x += .5*rng.normal(size=len(t))*np.exp(-130*t)
            x = shape(np.tanh(2.8*x), 90, 3300)
            x *= (.34 + .66*np.exp(-13*t))*np.minimum(1, t*600)
            put(start, x*gain*np.minimum(1,(dur-t)*70), .08)
            return
        phases = p + .07*np.sin(31*t) + rng.uniform(0, TAU)
        if voice == 'bass':
            x = np.tanh(1.5*np.sin(p) + .22*np.sin(2*p))
            attack, release = .012, .08
        elif voice == 'bow':
            x = sum(np.sin(k*phases)/k for k in range(1, 10))
            x += .54*np.sin(.995*phases) + .35*np.sin(2.01*phases)
            attack, release = .036, dur*.52
        else:
            x = sum(np.sin(phases*r + .18*np.sin(t*r*2)) for r in [.994,1,1.006])*.33
            x += .34*np.sin(2.002*phases) + .12*np.sin(3.01*phases)
            attack, release = dur*.36, dur*.48
        env = np.minimum(1,t/attack)*np.minimum(1,(dur-t)/release)
        put(start, gain*x*env, .04 if voice == 'bass' else .58)

    def drum(start, kind, gain):
        t = seconds(1.6 if kind == 'crash' else .64)
        noise = rng.normal(size=len(t))
        if kind == 'kick':
            x = np.sin(TAU*(50*t + 4.2*(1-np.exp(-36*t))))*np.exp(-11*t)
            x += .23*noise*np.exp(-240*t)
            pos = round(start*beat*SR)
            duck[pos:pos+3200] *= 1 - .37*np.exp(-30*t[:len(duck[pos:pos+3200])])
        elif kind == 'snare':
            x = .58*np.sin(TAU*(172*t+.86*(1-np.exp(-65*t))))*np.exp(-23*t)
            x += shape(noise, 980, 7600)*np.exp(-16*t)
        elif kind == 'tom':
            x = np.sin(TAU*(76*t+2.9*(1-np.exp(-18*t))))*np.exp(-7*t)
            x += .33*shape(noise, 330, 2100)*np.exp(-16*t)
        else:
            x = shape(noise, 6200, 13100)*np.exp((-3.7 if kind=='crash' else -50)*t)
        put(start, gain*x, .05 if kind=='kick' else .48)

    # D, Eb, Bb, A. The same four-note call recurs at twice the pace in the duel.
    if not floor:
        roots = [38,38,39,38,34,31,39,33]
        call = [74,75,81,79,77,74,73,69]
    for bar in range(bars):
        at = bar*4
        section = bar//8
        root = roots[bar%8]
        third = 4 if root in (39,34,33) else 3
        if floor:
            melody = call[bar % 8]
            note(at-.55, root-12, 5.6, .23, 'choir')
            for i, offset in enumerate([12, 19, 24]):
                note(at-.35, root+offset, 5.3, .137/(1+.42*i), 'choir')
            if floor in ('caves', 'amulet'):
                for i, delay in enumerate((.25, 1.75, 3, 3.5)):
                    if i < 2 or section:
                        note(at+delay, melody+[0, 7, 12, 7][i], 4, .19/(1+i*.4), 'glass')
                if floor == 'caves':
                    t = seconds(3)
                    put(at, shape(rng.normal(size=len(t)), 400, 1450)*np.sin(np.pi*t/3)**2*.08, .8)
                    if bar % 4 == 3:
                        drum(at+2, 'tom', .22)
                else:
                    note(at, melody-12, 3.8, .085, 'bow')
                    note(at, root+24+(3 if root in (38,31) else 4), 4.3, .12, 'choir')
            elif floor in ('mine', 'prison', 'city'):
                steps = {'mine': [0, .75, 2.25, 3], 'prison': [0, 2.5],
                         'city': [0, 1.5, 2, 3.5]}[floor]
                for i, step in enumerate(steps):
                    drum(at+step, 'tom' if i%2 == 0 else 'snare', .28 if i == 0 else .12)
                    note(at+step, root+(12 if i%2 else 0), 2.4, .12 if i%2 else .17, 'iron')
                if floor == 'city' or section:
                    note(at+.25, melody-12, 2.9, .105, 'bow')
                    note(at+2.75, call[(bar+1)%8], 2, .078, 'glass')
                if bar%4 == 3 or floor == 'mine':
                    for i in range(3):
                        drum(at+3+i*.25, 'hat', .075)
            else:
                for step in ([0, .75, 2, 2.75] if floor == 'eye' else [0, .75]):
                    drum(at+step, 'kick', .29 if step % 2 == 0 else .16)
                note(at-.6, melody, 6, .14, 'choir')
                note(at+2.5, melody+1, 3, .096, 'iron')
                if floor == 'eye':
                    for i in range(8):
                        note(at+i*.5, root+[12, 19, 13, 19][i%4], .48, .093, 'bow')
                    if section:
                        for i in [0, 1.5, 2.75]:
                            note(at+i, root, .46, .16, 'chug')
                elif section or bar%2 == 0:
                    note(at, melody-12, 3.9, .085, 'bow')
            continue
        for i, interval in enumerate([12,19,24+third,31]):
            note(at-.3,root+interval,5.2,(.098 if battle else .15)/(1+.28*i),'choir')
        if not battle:
            note(at-.5,root-12,5.2,.24,'choir')
            if bar%2==0:
                note(at+.25,call[bar%8]-12,7,.14,'iron')
                note(at+2.75,call[bar%8+1],5,.072,'iron')
            if section==1 or bar%4==3:
                for i in [0, .75, 2.5]:
                    drum(at+i,'tom',.23 if i==0 else .10)
            if bar%4==0:
                t = seconds(9)
                wind = shape(rng.normal(size=len(t)),200,970)
                put(at,wind*np.sin(np.pi*t/9)**2*.15,.68)
            continue
        breakbeat = section == 3
        peak = section in (2,5)
        note(at, root-12, 3.98,.33,'bass')
        if bar%4 == 0:
            drum(at,'crash',.25)
            note(at,root+36,5,.26,'iron')
        if breakbeat:
            for i in (0,1.5,3):
                drum(at+i,'tom',.6)
                note(at+i,root,1,.33,'chug')
        else:
            kicks = [0,.75,1.5,2,2.5,3.25] if bar%2==0 else [0,.5,1.25,2,2.75,3.5]
            if peak:
                kicks += [.25,1.75,3.75]
            for i in kicks:
                drum(at+i,'kick',.86)
                note(at+i,root+(1 if i==2.75 else 0),.23 if peak else .36,.42,'chug')
            for i in ([1,3] if section else [2]):
                drum(at+i,'snare',.73)
            for i in range(8):
                drum(at+i/2,'hat',.15 if i%2 else .22)
            if bar%4==3:
                for i in range(4):
                    drum(at+3+i*.25,'tom' if i<2 else 'snare',.32+i*.09)
        for i, interval in enumerate([0,7,12,7,third,7,12,14]):
            note(at+.5*i,root+12+interval,.46,.13 if not breakbeat else .065,'bow')
        if section>=1:
            for i, offset in enumerate([0,1.5,2.5]):
                key = call[(bar+i)%8] - (0 if peak else 12)
                note(at+offset,key,[1.55,1,1.55][i],.19 if peak else .13,'bow')
                if peak:
                    note(at+offset,key-12,1.4,.10,'bow')
            if bar%2==0:
                note(at,call[bar%8],4,.17,'iron')

    t = seconds(2.8)
    impulse = shape(rng.normal(size=len(t)),270,4600)*np.exp(-2.6*t)
    impulse[:850] = 0
    impulse *= .5/np.linalg.norm(impulse)
    tail = signal.fftconvolve(room,impulse)
    tail[:len(tail)-n] += tail[n:]
    master = mix + tail[:n] + .16*np.roll(room,round(SR*beat*.75))
    master = np.tanh(master*duck*(1.12 if battle else 1.75))*.73
    assert np.isfinite(master).all()
    if not floor:
        title = 'Blood Meridian' if battle else 'Under the Stone'
    filename = OUT / (title.lower().replace(' ','_')+'.ogg')
    subprocess.run(['ffmpeg','-loglevel','error','-y','-f','f32le','-ar',str(SR),
                    '-ac','1','-i','-', '-metadata','title='+title,
                    '-c:a','libvorbis','-q:a','3',str(filename)],
                   input=master.astype('<f4').tobytes(),check=True)


if __name__ == '__main__':
    render(False)
    render(True)
    for zone in FLOORS:
        render(floor=zone)
    if len(sys.argv)>1:
        subprocess.run(['ffmpeg','-loglevel','error','-y','-i',sys.argv[1],'-vn',
                        '-map_metadata','-1','-metadata','artist=BaddySpring',
                        '-metadata','title=Saiga Requiem','-ac','1','-ar','32000',
                        '-af','volume=-6dB','-c:a','libvorbis','-q:a','2',
                        str(OUT/'saiga_requiem.ogg')],check=True)
