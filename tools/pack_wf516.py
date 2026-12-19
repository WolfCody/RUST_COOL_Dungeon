"""Bake WF516's original game mix from the project's CC0 recordings.

Run with NumPy, SciPy and ffmpeg. Source credits in docs/FPS_AUDIO_ASSETS.md.
No source file is changed. The samples are designed effects, not HK416 takes.
"""
import base64
from pathlib import Path
import subprocess
import zipfile

import numpy as np
from scipy.signal import butter, resample_poly, sosfilt, fftconvolve

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "core/src/main/assets"
AUDIO = ASSETS / "fps_audio"
RATE = 48000


def read(data):
    raw = subprocess.check_output([
        "ffmpeg", "-loglevel", "error", "-i", "pipe:0", "-ar", str(RATE),
        "-ac", "2", "-f", "f32le", "pipe:1"], input=data)
    return np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float)


def save(path, frames, codec):
    subprocess.run([
        "ffmpeg", "-y", "-loglevel", "error", "-f", "f32le", "-ar", str(RATE),
        "-ac", "2", "-i", "pipe:0", *codec, str(path)],
        input=np.asarray(frames, dtype="<f4").tobytes(), check=True)


def band(signal, lo, hi):
    return sosfilt(butter(2, [lo, hi], fs=RATE, btype="bandpass", output="sos"),
                   signal, axis=0)


def peak(x, gain):
    return x * (gain / np.max(np.abs(x)))


def layer(dst, src, start, end, at, speed, gain):
    cut = src[round(start * RATE):round(end * RATE)]
    cut = resample_poly(cut, 100, speed, axis=0)
    cut[:48] *= np.linspace(0, 1, 48)[:, None]
    cut[-720:] *= np.linspace(1, 0, 720)[:, None]
    offset = round(at * RATE)
    dst[offset:offset + len(cut)] += peak(cut, gain)


def onset(x):
    return np.flatnonzero(np.max(abs(x), axis=1) > 0.08)[0] / RATE - 0.0015


def report(i, near, field, action):
    # Tight high-frequency crack, a second low pressure front, then the
    # actual outdoor decay. Stop before the next range impulse.
    dry = np.zeros((RATE, 2))
    layer(dry, band(near, 240, 15400), onset(near), 0.67, 0, 119 + i, 0.91)
    layer(dry, band(field, 55, 4800), onset(field), 0.91, 0.002, 103 - i, 0.74)
    layer(dry, band(near, 67, 315), onset(near), 0.35, 0.003, 96 + i, 0.51)
    layer(dry, band(action, 450, 6700), 0.476, 0.569, 0.036, 122 + i, 0.071)
    layer(dry, action, 1.770, 1.824, 0.069, 104 + i, 0.051)
    t = np.arange(RATE)[:, None] / RATE
    # A dry, short chest-mic thump that remains audible in the phone band.
    dry += 0.20 * np.sin(2 * np.pi * ((98 + i) * t + 1.7 * (1 - np.exp(-85*t)))) * np.exp(-57*t)
    return peak(np.tanh(2.3 * band(dry, 49, 16800)), 0.80)


def room_return(dry):
    # Asymmetric wall arrivals and a diffuse, progressively darker return.
    impulse = np.zeros_like(dry)
    for ms, gain in [(9, .18), (16, -.14), (31, .12), (47, .09), (73, -.07), (115, .04)]:
        impulse[ms*48, 0] += gain
        impulse[ms*48 + (51 if ms % 2 else -86), 1] += gain * .87
    t = np.arange(RATE)[:, None] / RATE
    impulse += np.random.default_rng(516).normal(size=dry.shape) * .006 * np.exp(-6*t) * (t > .03)
    wet = fftconvolve(dry, impulse, axes=0)[:RATE]
    wet = band(wet, 90, 5200) * np.exp(-3*t) + band(wet, 90, 1500) * (1-np.exp(-3*t))
    shot = peak(dry + wet, .81)
    shot[-1600:] *= np.linspace(1, 0, 1600)[:, None]
    return shot


def main():
    action = read((AUDIO / "mk14_mechanical.wav").read_bytes())
    mag = read((AUDIO / "ak47_reload.ogg").read_bytes())
    shots = []
    with zipfile.ZipFile(AUDIO / "ak102_bodycam_bank.zip") as bank:
        for i in range(4):
            data = (AUDIO / f"ak47_near_take_{i+1:02}.wav.b64").read_bytes()
            field = read(bank.read(f"ak102_range_{i%2+1:02}.wav"))
            shots.append(report(i, read(base64.b64decode(data)), field, action))

    release, insert, bolt = [np.zeros((RATE//2, 2)) for _ in range(3)]
    layer(release, action, 2.565, 2.810, 0, 115, .30)
    layer(release, mag, .099, .392, .082, 96, .45)
    layer(insert, mag, 1.012, 1.259, 0, 113, .54)
    layer(insert, action, 3.895, 4.082, .017, 84, .32)
    layer(bolt, action, 5.296, 5.703, 0, 126, .46)
    layer(bolt, mag, 2.002, 2.133, .133, 118, .27)
    bank = np.vstack(shots + list(map(room_return, shots)) + [
        release, insert, bolt, np.zeros((2400, 2))])
    save(ROOT / "rust/crates/dungeon-audio-android/assets/wf516.ogg",
         bank, ["-c:a", "libvorbis", "-q:a", "6"])
    save(ASSETS / "sounds/atk_wf516.wav", room_return(shots[0]),
         ["-ar", "24000", "-ac", "1", "-c:a", "pcm_s16le"])


if __name__ == "__main__":
    main()
