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
    low = slow = 0.0
    for i in range(round(RATE * duration)):
        t = i / RATE
        # Two low passes form a band of air/scraping texture.
        white = rng.uniform(-1, 1)
        low += 0.55 * (white - low)
        slow += 0.095 * (white - slow)
        rasp = low - slow

        def pulse(at, attack, decay):
            x = t - at
            return (1 - math.exp(-x / attack)) * math.exp(-x / decay) if x > 0 else 0.0

        def ring(at, hz, amp, decay):
            x = t - at
            if x <= 0:
                return 0.0
            return amp * pulse(at, 0.0007, decay) * math.sin(math.tau * hz * bend * x)

        if cue == "draw":
            slide = pulse(0.008, 0.04, 0.10) * (0.19 + 0.06 * math.sin(math.tau * 73 * t))
            tone = math.sin(math.tau * bend * (1150 * t + 3100 * t * t))
            value = slide * (rasp + 0.53 * tone)
            for at, hz, a, d in [(0.009, 2710, .07, .014), (.096, 3580, .08, .031),
                                  (.172, 1920, .25, .041), (.174, 4090, .13, .025),
                                  (.177, 823, .10, .024)]:
                value += ring(at, hz, a, d)
        elif cue == "sweep":
            x = max(t - 0.006, 0)
            gust = (x / 0.038) ** 2 * math.exp(2 - 2 * x / 0.038)
            pitch = math.tau * bend * (2830 * t - 4800 * t * t)
            value = gust * (rasp * .68 + .165 * math.sin(pitch) + .14 * math.sin(pitch * .19))
            value += ring(.041, 3325, .14, .031) + ring(.048, 1573, .11, .043)
        else:
            value = rasp * pulse(0.001, .0003, .007) * .51
            for hz, a, d in [(487, .30, .027), (1041, .29, .054), (1651, .26, .088),
                             (2483, .29, .070), (3719, .19, .043), (5981, .12, .019)]:
                value += ring(.002, hz, a, d)
                value += ring(.026, hz * 1.011, a * .14, d * .8)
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
