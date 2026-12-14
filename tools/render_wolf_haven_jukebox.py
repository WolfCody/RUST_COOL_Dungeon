# SPDX-License-Identifier: GPL-3.0-or-later
"""Regenerate Wolf Haven’s original Ogg tracks (Python 3, NumPy, FFmpeg/libvorbis)."""
import math
import subprocess
import numpy as np
from pathlib import Path
SR = 32000
out = Path(__file__).resolve().parents[1] / "core/src/main/assets/music"

def render(name, bpm, bar, harmony, melody, style):
    beat = 60.0 / bpm
    length = round(SR * beat * bar * len(harmony))
    bus = np.zeros(length, dtype=np.float64)

    def note(kind, start, beats, midi, amp):
        secs = beats * beat
        n = max(2, int((secs + (0.44 if kind == 1 else 0.18)) * SR))
        t = np.arange(n) / SR
        frequency = 440.0 * 2.0**((midi - 69) / 12)
        if kind == 0:
            p = 2*np.pi*frequency*t + 0.009*np.sin(2*np.pi*4.2*t)
            wave = (np.sin(p) + 0.32*np.sin(2.002*p)*np.exp(-5.0*t)
                    + 0.18*np.sin(2.996*p)*np.exp(-8.0*t)
                    + 0.08*np.sin(4.005*p)*np.exp(-11.0*t))
            env = (1-np.exp(-t*260.0))*np.exp(-t*3.7)*np.clip((secs+0.12-t)/0.16,0,1)
        elif kind == 1:
            p = 2*np.pi*frequency*t + 0.18*np.sin(2*np.pi*4.6*t)*(1-np.exp(-3*t))
            wave = (np.sin(p) + 0.20*np.sin(p*2.0) + 0.07*np.sin(p*3.0))
            env = np.minimum(t/0.14,1.0)*np.clip((secs+0.38-t)/0.40,0,1)
        else:
            p = 2*np.pi*frequency*t
            wave = np.sin(p)*0.86 + 0.18*np.sin(p*2.0)*np.exp(-4*t)
            env = np.minimum(t/0.07,1.0)*np.exp(-t*1.7)*np.clip((secs+0.16-t)/0.2,0,1)
        pos = round(start * beat * SR)
        np.add.at(bus, (pos + np.arange(n)) % length, amp * wave * env)

    for i, chord in enumerate(harmony):
        off = i * bar
        for k,j in enumerate([0,2,1,2,0,2] if bar == 3 else [0,2,1,2,0,1,2,1]):
            note(0, off+0.5*k, 0.63, chord[j], (0.13 if style == 0 else 0.17)*[1,0.62,0.74,0.59][k%4])
        note(2,off,1.46 if bar==3 else 2.83,chord[0]-12,0.16)
        if bar==3:
            note(2,off+1.5,1.05,chord[2]-12,0.079)
        if style==0:
            note(1,off+0.01,bar-0.1,chord[1]-12,0.035)
        for start, duration, midi in melody[i]:
            note(1 if style==0 else 0,off+start,duration,midi,0.24 if style==0 else 0.29)
            if style==1 and duration>=0.8:
                note(1,off+start+0.04,duration-0.06,midi-12,0.069)

    mix=bus.copy()
    for delay, gain in [(0.047,0.17),(0.089,0.12),(0.143,0.09),(0.238,0.055)]:
        mix+=gain*np.roll(bus,round(delay*SR))
    mix-=mix.mean()
    peak=np.abs(mix).max()
    mix *= 0.64 / peak
    pcm=(mix*32766).astype("<i2")
    subprocess.run(["ffmpeg","-v","error","-y","-f","s16le","-ar",str(SR),"-ac","1","-i","pipe:0","-c:a","libvorbis","-q:a","0","-metadata",f"title={name}",str(out/("wolf_haven_"+["blue_hour","market_lanterns"][style]+".ogg"))],input=pcm.tobytes(),check=True)
    print(name, f"{length/SR:.2f}s, peak {20*math.log10(np.abs(mix).max()):.2f} dBFS, RMS {20*math.log10(np.sqrt(np.mean(mix*mix))):.2f} dBFS")

D = (50,53,57)
B = (46,53,58)
F = (53,57,60)
C = (48,52,55)
G = (43,50,55)
A = (45,52,55)
render("Blue Hour", 88, 4, [D,B,F,C,G,D,A,D], [
 [(0.5,1.0,69),(1.75,0.5,72),(2.5,1.25,74)],
 [(0.0,1.4,77),(1.75,0.75,74),(2.75,0.9,72)],
 [(0.25,1.0,69),(1.5,1.0,72),(2.75,1.0,77)],
 [(0.0,1.3,76),(1.5,0.65,74),(2.5,0.85,72)],
 [(0.5,0.95,67),(1.75,1.0,70),(3.0,0.72,74)],
 [(0.0,1.94,69),(2.25,0.6,65),(3.0,0.85,69)],
 [(0.5,0.67,72),(1.5,0.6,70),(2.25,1.46,69)],
 [(0.0,1.0,65),(1.25,2.45,62)],
], 0)
E = (52,55,59)
Cd = (48,55,60)
Ga = (43,50,55)
Dd = (50,54,57)
render("Market Lanterns", 106, 3, [E,Cd,Ga,Dd,E,Cd,Dd,E,E,Cd,Ga,Dd,E,Cd,Dd,E], [
 [(0,0.48,64),(.5,.48,67),(1,.91,71),(2,.75,69)],
 [(0,.9,67),(1,.44,64),(1.5,1.22,60)],
 [(0,.5,62),(.5,.45,67),(1,1.03,71),(2,.8,74)],
 [(0,.91,69),(1,.45,66),(1.5,1.05,62)],
 [(0,.44,64),(.5,.49,67),(1,.83,71),(2,.8,76)],
 [(0,.92,72),(1,.5,71),(1.5,1.16,67)],
 [(0,.55,69),(.75,.55,66),(1.5,1.32,62)],
 [(0,.9,64),(1,.6,67),(2,.64,64)],
 [(0,.9,71),(1,.48,67),(1.5,1.0,76)],
 [(0,.89,72),(1,.48,71),(1.5,1.24,67)],
 [(0,.91,74),(1,.47,71),(1.5,1.02,67)],
 [(0,.93,69),(1,.49,66),(1.5,1.05,62)],
 [(0,.47,64),(.5,.44,67),(1,.86,71),(2,.75,76)],
 [(0,.88,72),(1,.50,71),(1.5,1.0,67)],
 [(0,.48,69),(.5,.5,66),(1,1.75,62)],
 [(0,.87,64),(1,1.65,52)],
], 1)
