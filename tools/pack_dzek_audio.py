#!/usr/bin/env python3
"""Bake the Dzek bank from owner-supplied recordings and the bundled CC0 take.

Run python3 tools/pack_dzek_audio.py /path/to/attachments with NumPy, SciPy
and FFmpeg. Android consumes the resulting Ogg directly.
"""
import base64
from hashlib import sha256
from pathlib import Path
import subprocess
import sys

import numpy as np
from scipy import signal

RATE = 48000
ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / "rust/crates/dungeon-audio-android/assets/jack_the_ripper.ogg"
SHOT = "Shotgun Shoot and Reload-(SoundEffectsFactory.com)_.mp3"
PUMPS = "Shotgun Pumps-(SoundEffectsFactory.com)_.mp3"


def decode(data, expected):
    if sha256(data).hexdigest() != expected:
        raise ValueError("Source recording has changed, recheck the cut points")
    pcm = subprocess.check_output(["ffmpeg", "-v", "error", "-i", "-", "-ar", str(RATE),
                                   "-ac", "2", "-f", "f32le", "-"], input=data)
    return np.frombuffer(pcm, "<f4").reshape(-1, 2).astype(np.float64)


def band(x, lo, hi):
    sos = signal.butter(2, [lo, hi], btype="bandpass", fs=RATE, output="sos")
    return signal.sosfilt(sos, x, axis=0)


def level(x, seconds):
    return x / np.mean(x[:round(seconds * RATE)] ** 2) ** .5


def ramp(t):
    return .5 - .5 * np.cos(np.pi * np.clip(t, 0, 1))


def report(original, texture, variant):
    """Keep the attack, replace the clipped sustain and clear space for the pump."""
    rng = np.random.default_rng(9012 + variant)
    t = np.arange(49920)[:, None] / RATE
    # End before the mechanical sound baked into the MP3 starts.
    src = original[round(.019*RATE):round(.39*RATE)]
    src = signal.resample_poly(src, 100, (95, 99, 92)[variant], axis=0)
    src *= ramp(np.arange(len(src))[::-1, None] / (.082*RATE))
    src = np.pad(src, ((0, len(t)-len(src)), (0, 0)))
    mid = src.mean(1, keepdims=True)
    direct = band(mid + .97 * (src - mid), 145, 9800)
    crack = level(direct, .04) * (.26*np.exp(-t/.035) + .087*np.exp(-t/.24))

    # A separate field-recorded layer supplies irregular detail in the mids.
    take = signal.resample_poly(texture[round(.003*RATE):], 100, (80, 73, 86)[variant], axis=0)
    take = take[:len(t)]
    body = level(band(take, 145, 2750), .095) * .128
    body += level(band(take, 1350, 12200), .025) * .205 * np.exp(-t/.020)
    body *= 1 - .53 * ramp((t-.07)/.13)
    body += .72 * band(take, 110, 4900) * ramp((t-.145)/.08)
    # Short, uneven low-frequency burst. Keep bass in the centre, and add
    # harmonics that remain audible through the phone's small speakers.
    noise = rng.standard_normal(t.shape)
    weight = level(band(mid, 49, 200), .080)
    rough = level(band(noise, 75, 350), .08)
    chest = level(band(noise, 190, 640), .06)
    boom = (.30*weight + .24*rough) * np.exp(-t/.098) + .145*chest*np.exp(-t/.072)
    boom += .17*np.tanh(3.2 * boom)
    # Give the leading edge of each take a short, distinct pressure transient.
    s = (t - .004) * (920, 1030, 875)[variant]
    punch = -1.15*s*np.exp(-.5*s*s)
    dry = band(crack + body + boom + punch, 38, 14600)
    dry *= ramp(t/.0015) * ramp((1.02-t)/.19)
    return .858 * np.tanh(1.21 * dry)


def reflection(report, onset, decay, volume, seed):
    """Render just the stereo return. Direct sound always stays centred."""
    rng = np.random.default_rng(seed)
    t = np.arange(len(report)) / RATE - onset
    src = report.mean(1) * ramp((.13 - np.arange(len(t))/RATE) / .07)
    tail = []
    for _channel in range(2):
        # Diffuse late field with a faster decay in the high band.
        grain = rng.standard_normal(len(t))
        diffuse = (band(grain, 100, 1700) + band(grain, 1700, 5100) *
                   np.exp(-np.maximum(t, 0) * 15/decay))
        impulse = diffuse * ramp(t/.012) * np.exp(-np.maximum(t, 0) * 6.91/decay)
        impulse = impulse / np.linalg.norm(impulse)
        # Three distinct early reflections with slightly different stereo arrivals.
        for delay, gain in [(0., .69), (.010, -.48), (.023, .37)]:
            index = round(RATE * (onset + delay + rng.uniform(0, .0017)))
            impulse[index] += gain
        tail.append(signal.fftconvolve(src, impulse)[:len(t)])
    y = band(np.array(tail).T, 105, 4600)
    y *= ramp((1.02-np.arange(len(t))/RATE)/.20)[:, None]
    return level(y, .24) * volume


def insert(foley):
    t = np.arange(13440)/RATE
    click = foley[round(2.18*RATE):round(2.415*RATE)]
    click = signal.resample_poly(click, 100, 90, axis=0)
    click = np.pad(click, ((0, len(t)-len(click)), (0, 0)))
    y = band(click, 185, 11500) + band(click, 190, 2200)
    return .73*np.tanh(3.45*y)*ramp(t/.011)[:, None]*ramp((.256-t)/.055)[:, None]


# Anchors from independent takes. Each pair follows the two stops in the Pump clip.
CONTACTS = ((0.4120, 0.7177), (3.3070, 3.6061), (4.3016, 4.6134))


def _layer(audio, contact, time, speed, lo, hi):
    """Read around one contact. All layers line up at the same animation frame."""
    pivot = round(contact * RATE)
    # Keep the source pitch when speed is 1000. Discard neighboring contacts.
    span = round(.245 * RATE * speed / 1000)
    sample = signal.resample_poly(audio[pivot - span:pivot + span], 1000, speed)
    indices = np.rint(time * RATE).astype(int) + round(span * 1000 / speed)
    x = band(np.take(sample, indices, mode="clip"), lo, hi)
    rms = np.mean(x[np.abs(time) < .026] ** 2) ** .5
    return x / rms


def _stroke(audio, variant, stroke, timeline):
    t = timeline - (.225, .495)[stroke]
    # A slower second performance supplies the rough, lower midrange slide.
    detail = _layer(audio, CONTACTS[variant][stroke], t, (920, 949, 888)[variant], 370, 10900)
    drag = _layer(audio, CONTACTS[(variant + 1) % 3][stroke], t,
                  (528, 692)[stroke] + variant * 14, 190, 3750)

    # Pitch the contact itself down for weight. Keep it mono, brief and non-tonal.
    body = _layer(audio, CONTACTS[(variant + 2) % 3][stroke], t, 96 + 4 * variant, 94, 650)
    bass = _layer(audio, (2.2916, 2.5154)[stroke], t, 38 + variant * 2, 68, 305)
    thump = (.84 * body + .69 * bass) * np.exp(-np.maximum(-t / .013, t / .044))
    dry = detail + .78 * drag + thump
    # Each stroke has its own tail. Leave air in the middle of the cycle.
    onset = np.clip((t + .174) / .037, 0, 1)
    release = np.clip(((.108, .212)[stroke] - t) / .064, 0, 1)
    dry *= .5 - .5 * np.cos(np.pi * onset * release)
    return dry / np.mean(dry[np.abs(t) < .04] ** 2) ** .5


def build_pumps(audio):
    audio = audio.mean(1)
    t = np.arange(round(.720 * RATE)) / RATE
    pumps = []
    for i in range(3):
        mid = .91 * _stroke(audio, i, 0, t) + _stroke(audio, i, 1, t)
        # Early band-limited room reflections in the side channel only.
        room = band(mid, 500, 6300)
        side = np.zeros_like(mid)
        for delay, gain in [(377, .16), (596, -.13), (857, .11), (1158, -.085), (1523, .062)]:
            side[delay:] += gain * room[:-delay]
        wet = np.column_stack([mid + side, mid - side])
        wet = np.tanh(wet * .151)
        wet *= np.clip((.719 - t[:, None]) / .017, 0, 1)
        pumps.append(wet * (.83 / np.max(np.abs(wet))))
    return pumps


def bake(folder):
    original = decode((folder / SHOT).read_bytes(),
                      "7e0bc4be335f40b777a0fed814ad01d63b12b739f9c5a028742a3bee0f27548c")
    pumps = decode((folder / PUMPS).read_bytes(),
                   "b8552e7d5c8c49cb1c1bf2207a865d87409f233864065344fc0ae5a8d97496e2")
    cc0 = ROOT / "core/src/main/assets/fps_audio/saiga12_report.mp3.b64"
    texture = decode(base64.b64decode(cc0.read_bytes()),
                     "80d8ee2ee949df95a55a503146f0bb767c23ff6dc82ba40d3cd2388632b4b63b")
    shots = [report(original, texture, i) for i in range(3)]
    # Corresponds to RoomKind::Corridor, SmallRoom and Hall in dungeon-audio.
    returns = [reflection(shots[0], .035, .48, .043, 101),
               reflection(shots[1], .045, .82, .052, 102),
               reflection(shots[2], .075, 1.65, .061, 103)]
    clips = [*shots, *build_pumps(pumps), insert(pumps), *returns]
    pcm = np.concatenate([*clips, np.zeros((2400, 2))]).astype("<f4")
    assert pcm.shape == (419040, 2) and np.max(np.abs(pcm)) < .91
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
                    "-ac", "2", "-i", "-", "-c:a", "libvorbis", "-q:a", "7",
                    "-fflags", "+bitexact", "-serial_offset", "42", str(DEST)],
                   input=pcm.tobytes(), check=True)


if __name__ == "__main__":
    bake(Path(sys.argv[1]))
