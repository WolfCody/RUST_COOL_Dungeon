# SPDX-License-Identifier: GPL-3.0-or-later
"""Render two 16-second instrumental cues from traditional melodies. No sample files."""
from pathlib import Path
import subprocess
import numpy as np

OUT = Path(__file__).resolve().parents[1] / "core/src/main/assets/music"
SR = 32000
C, G, F, Am = (48, 55, 60, 64), (43, 55, 59, 62), (41, 53, 57, 60), (45, 52, 57, 60)


def render(name, meter, chords, tune):
    # Eight bars. The sleigh enters on the second phrase.
    beat = 2 / meter
    bus = np.zeros((16 * SR, 2))

    def note(at, midi, duration, level, pan=0, voice="bell"):
        start = round(at * beat * SR)
        size = min(len(bus) - start, round((duration * beat + 1.2) * SR))
        t = np.arange(size) / SR
        phase = 2 * np.pi * 440 * 2 ** ((midi - 69) / 12) * t
        if voice == "bow":
            p = phase + 0.13 * np.sin(2 * np.pi * 4.8 * t)
            wave = np.sin(p) + .28*np.sin(2*p) + .13*np.sin(3*p) + .16*np.sin(phase*1.004)
            env = (1 - np.exp(-9*t)) * np.exp(-.32*t)
        elif voice == "harp":
            wave = np.sin(phase) + .4*np.sin(2*phase) + .18*np.sin(3*phase)
            env = (1 - np.exp(-160*t)) * np.exp(-4.4*t)
        else:
            wave = (np.sin(phase) + .24*np.sin(2.003*phase)*np.exp(-2*t)
                    + .15*np.sin(3.008*phase)*np.exp(-4*t)
                    + .12*np.sin(4.17*phase)*np.exp(-6*t))
            env = (1 - np.exp(-240*t)) * np.exp(-2.7*t)
        env *= np.clip((duration*beat + .42 - t) / .46, 0, 1)
        bus[start:start+size] += (level*wave*env)[:, None] * np.sqrt([1-pan, 1+pan])

    for bar, chord in enumerate(chords):
        at = meter * bar
        note(at, chord[0]-12, meter-.08, .11, voice="bow")
        for i, key in enumerate(chord[1:]):
            note(at+.025*i, key, meter-.12, .049, (i-1)*.52, "bow")
        for i, key in enumerate([0, 1, 2, 3, 2, 1, 3, 1][:2*meter]):
            note(at+.5*i, chord[key], .56, .12 if i%2 == 0 else .069,
                 (-1)**i * .43, "harp")
        if bar in (2, 4, 6):
            for i, key in enumerate(chord[1:]):
                note(at+.12*i, key+24, .65, .041, (i-1)*.63)
    at = 0
    for midi, duration in tune:
        note(at, midi, duration, .295)
        note(at+.024, midi-12, duration*.91, .104, .11, "bow")
        at += duration
    assert at == meter * 8
    mix = bus.copy()
    for i, seconds in enumerate([.043, .081, .142, .225, .343, .512, .735]):
        d = round(seconds * SR)
        mix[d:] += .17 * .78**i * bus[:-d, ::-1 if i%2 else 1]
    t = np.arange(len(bus)) / SR
    mix *= (np.minimum(1, t/.014)*np.clip((15.94-t)/1.06, 0, 1)**2)[:, None]
    mix *= .73 / np.max(np.abs(mix))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR),
                    "-ac", "2", "-i", "pipe:0", "-c:a", "libvorbis", "-q:a", "1",
                    str(OUT / ("wolf_haven_" + name + ".ogg"))],
                   input=mix.astype("<f4").tobytes(), check=True)


if __name__ == "__main__":
    render("new_year", 4, [C, G, C, F, Am, G, F, C], [
        (67, 1), (72, 1.5), (72, .5), (72, 1),
        (76, 1), (74, 1.5), (72, .5), (74, 1),
        (76, 1), (72, 1.5), (72, .5), (76, 1),
        (79, 1), (81, 2), (79, 1),
        (76, 1), (76, 1.5), (72, .5), (72, 1),
        (74, 1), (74, 1.5), (72, .5), (74, 1),
        (76, 1), (72, 1.5), (69, .5), (69, 1),
        (67, 1), (72, 3)])
    render("silent_night", 3, [C, C, C, C, G, G, C, C], [
        (67, 1.5), (69, .5), (67, 1), (64, 3),
        (67, 1.5), (69, .5), (67, 1), (64, 3),
        (74, 2), (74, 1), (71, 3), (72, 2), (72, 1), (67, 3)])
