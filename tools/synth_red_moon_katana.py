#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Regenerate the original Red Moon katana stems with Python and FFmpeg."""
import io
import math
import random
import struct
import subprocess
import wave
from pathlib import Path

RATE = 48_000
DEST = Path(__file__).resolve().parents[1] / "rust/crates/dungeon-audio-android/assets/red_moon_katana"


def render(cue, duration, seed, bend, peak):
    rng = random.Random(seed)
    points = []
    # Filtered noise, not pitch sweeps: breath, rough steel and contact grit.
    bands = [0.0] * 5
    poles = [1 - math.exp(-math.tau * hz / RATE) for hz in (65, 245, 690, 1830, 4400)]
    for i in range(round(RATE * duration)):
        t = i / RATE
        raw = rng.uniform(-1, 1)
        for j, a in enumerate(poles):
            bands[j] += a * (raw - bands[j])
        sub, low, body, mid, top = bands
        breath = low - sub
        grain = mid - body
        edges = top - mid

        def pulse(at, attack, decay):
            x = t - at
            return -math.expm1(-x / attack) * math.exp(-x / decay) if x > 0 else 0.0

        def steel(at, modes):
            x = t - at
            if x <= 0:
                return 0.0
            attack = -math.expm1(-x / .00048)
            return attack * sum(
                a * math.exp(-x / d) * math.sin(math.tau * hz * bend * x)
                for hz, a, d in modes
            )

        if cue == "draw":
            # Latch releases, uneven leather/metal drag, then the mouth of the scabbard.
            rub = pulse(.024, .038, .125) + .62 * pulse(.095, .018, .052)
            chatter = .75 + .25 * math.sin(math.tau * (46 * t + 39 * t * t))
            value = rub * chatter * (1.8 * grain + .84 * (body - low) + .18 * edges)
            value += pulse(.009, .0007, .008) * (1.55 * grain + .80 * (body - low))
            value += steel(.010, [(267, .27, .017), (547, .23, .014), (1027, .12, .009)])
            value += pulse(.218, .0014, .025) * (2.1 * grain + .42 * edges)
            value += steel(.219, [(317, .22, .023), (729, .17, .017), (1427, .09, .018)])
        elif cue == "sweep":
            # A wide, heavy rush, with a brief rough edge as the blade passes.
            x = max(t - .008, 0)
            width = .052 * bend
            gust = (x / width) ** 3 * math.exp(3 - 3 * x / width)
            value = gust * (3.9 * breath + 2.65 * (body - low) + .85 * grain)
            value += pulse(width, .004, .024) * (.68 * grain + .17 * edges)
        else:
            # Steel slams first. Inharmonic, rapidly damped modes add weight, not a bell note.
            value = pulse(.001, .00025, .0055) * (2.1 * grain + .8 * edges + 1.5 * breath)
            value += steel(.001, [(178, .52, .014), (281, .43, .020), (448, .38, .019),
                                   (717, .23, .023), (1127, .21, .024), (1699, .13, .018),
                                   (2477, .09, .012)])
            value += pulse(.017 * bend, .0009, .018) * (1.04 * grain + .23 * edges)
            value += steel(.019 * bend, [(231, .19, .014), (559, .14, .016), (933, .09, .009)])
        # Fixed cue endpoints prevent clicks or looping tails.
        points.append(value * min(1, (duration - t) / .028))

    gain = peak / max(map(abs, points))
    out = io.BytesIO()
    with wave.open(out, "wb") as wav:
        wav.setparams((1, 2, RATE, len(points), "NONE", "not compressed"))
        wav.writeframes(b"".join(struct.pack("<h", round(s * gain * 32767)) for s in points))
    return out.getvalue()


if __name__ == "__main__":
    DEST.mkdir(parents=True, exist_ok=True)
    for sound, duration, peak in [("draw", .360, .53), ("sweep", .220, .58), ("clang", .340, .64)]:
        for take, bend in enumerate((0.991, 1.018), 1):
            if sound == "draw" and take == 2:
                continue
            audio = render(sound, duration, take + 435, bend, peak)
            subprocess.run(
                ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", "pipe:0",
                 "-c:a", "libvorbis", "-q:a", "4", "-map_metadata", "-1",
                 str(DEST / f"{sound}_{take:02d}.ogg")], input=audio, check=True,
            )
