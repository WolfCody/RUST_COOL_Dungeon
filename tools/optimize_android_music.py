#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Prepare smaller Android music assets from a separate, unmodified source bank.

Requires FFmpeg (libopus, libvorbis and libmp3lame), FFprobe and NumPy. Run with --apply
to publish validated candidates to the destination (no runtime FFmpeg dependency).
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

import numpy as np

RATE = 48000
MIN_SAVING = 0.16
UNCHANGED = {
    "under_the_stone.ogg",
    "blood_meridian.ogg",
    "saiga_requiem.ogg",
}
VIKING = "wolf_haven_viking_intro.mp3"


def run(*args):
    return subprocess.check_output(args)


def info(path):
    data = json.loads(run("ffprobe", "-v", "error", "-show_streams", "-show_format",
                          "-of", "json", str(path)))
    stream = next(s for s in data["streams"] if s["codec_type"] == "audio")
    tags = {k.lower(): v for k, v in dict(data["format"].get("tags", {}),
                                         **stream.get("tags", {})).items()}
    return stream["codec_name"], int(stream["channels"]), tags


def pcm(path, channels):
    data = run("ffmpeg", "-nostdin", "-v", "error", "-xerror", "-threads", "1",
               "-i", str(path), "-map", "0:a:0", "-ar", str(RATE), "-c:a", "pcm_f32le",
               "-f", "f32le", "-")
    return np.frombuffer(data, dtype="<f4").reshape(-1, channels)


def level(a):
    return 10 * np.log10(max(float(np.mean(np.square(a), dtype=np.float64)), 1e-14))


def loop_jump(a):
    # Difference across the decoded seam, not across the container headers.
    return float(np.max(np.abs(a[0] - a[-1])))


def check(source, candidate, channels):
    a, b = pcm(source, channels), pcm(candidate, channels)
    if not a.size or not b.size or abs(len(a) - len(b)) > RATE * 0.002:
        return "duration"
    if not np.isfinite(b).all():
        return "nonfinite samples"
    if abs(level(a) - level(b)) > 0.45:
        return "level"
    if channels == 2 and abs(level(a[:, 0] - a[:, 1]) - level(b[:, 0] - b[:, 1])) > 2.0:
        return "stereo image"
    if loop_jump(b) > max(0.10, loop_jump(a) + 0.035):
        return "loop seam"
    if np.max(np.abs(a)) < 0.98 and np.max(np.abs(b)) >= 1.0:
        return "new clipping"
    # In addition to broadband level, protect spectral balance below 10 kHz.
    # Sample four passages across the track; ignore inaudibly quiet bands.
    window = np.hanning(4096).astype(np.float32)

    def spectrum(x):
        parts = [x[start:start+4096] for start in np.linspace(
            0, min(len(a), len(b))-4096, 96, dtype=int)]
        return np.mean(np.abs(np.fft.rfft(np.array(parts) * window[None, :, None], axis=1))**2,
                       axis=(0, 2))

    left, right = spectrum(a), spectrum(b)
    for lo, hi in ((35, 180), (180, 800), (800, 3500), (3500, 7000), (7000, 10000)):
        section = slice(lo * 4096 // RATE, hi * 4096 // RATE)
        original, encoded = left[section].sum(), right[section].sum()
        if original > left.sum() * 0.002 and abs(10*np.log10(max(encoded, 1e-14)/original)) > 1.7:
            return f"spectral balance {lo}-{hi} Hz"
    return ""


def optimize(source, destination, work):
    before = destination.stat().st_size
    original_size = source.stat().st_size
    if source.name in UNCHANGED:
        return destination.name, before, before, "original score preserved"
    codec, channels, tags = info(source)
    if (codec, source.suffix) not in {("vorbis", ".ogg"), ("mp3", ".mp3")} or channels not in (1, 2):
        return destination.name, before, before, "not an unmodified supported source"
    if original_size < 120000:
        return destination.name, before, before, "already small"
    # Respect the shipped filename layout. Ogg Opus is not supported by
    # stock Android 5's extractor. Only a Matroska file may contain Opus.
    if destination.suffix == ".mp3" and source.name == VIKING:
        expected, params = "mp3", ["-c:a", "libmp3lame", "-q:a", "5"]
    elif destination.suffix == ".mka":
        expected, params = "opus", [
            "-c:a", "libopus", "-b:a", "44k" if channels == 2 else "33k",
            "-vbr", "on", "-application", "audio", "-compression_level", "10"]
    elif destination.suffix == ".ogg":
        expected, params = "vorbis", ["-c:a", "libvorbis", "-q:a", "0.5"]
    else:
        raise ValueError(f"Unsupported score destination: {destination}")
    candidate = work / destination.name
    run("ffmpeg", "-nostdin", "-v", "error", "-xerror", "-threads", "1",
        "-i", str(source), "-map", "0:a:0", "-af", "asetpts=N/SR/TB",
        "-map_metadata", "0",
        "-map_metadata:s:a:0", "0:s:a:0", *params, str(candidate))
    after = candidate.stat().st_size
    if after >= before:
        return destination.name, before, before, "no reduction vs installed track"
    if after > original_size * (1 - MIN_SAVING):
        return destination.name, before, before, "less than 16% saving"
    new_codec, new_channels, new_tags = info(candidate)
    if new_codec != expected or channels != new_channels:
        raise RuntimeError(f"{source}: unexpected encoding")
    for key in {"title", "artist", "album", "comment", "license"} & tags.keys():
        if tags[key] != new_tags.get(key):
            raise RuntimeError(f"{source}: source metadata lost: {key}")
    if reason := check(source, candidate, channels):
        return destination.name, before, before, reason
    return destination.name, before, after, "optimized"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    if args.source.resolve() == args.target.resolve():
        parser.error("give a separate original source directory")
    originals = {}
    layout = sorted(p for p in args.target.iterdir() if p.suffix in {".mp3", ".ogg", ".mka"})
    stems = {p.stem for p in layout}
    for p in args.source.iterdir():
        if p.stem in stems and p.suffix in {".mp3", ".ogg"} and p.is_file():
            if p.stem in originals:
                parser.error(f"ambiguous originals for {p.stem}")
            originals[p.stem] = p
    if not layout or len(stems) != len(layout) or any(
            not p.is_file() or p.stem not in originals for p in layout):
        parser.error("each target cue must have one original .ogg or .mp3 and one destination")
    if any(p.is_symlink() or p.samefile(originals[p.stem]) for p in layout):
        parser.error("use independent regular files for the destination bank")
    with tempfile.TemporaryDirectory(prefix="dzek-music-") as tmp:
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            results = list(pool.map(
                lambda p: optimize(originals[p.stem], p, Path(tmp)), layout))
        if args.apply:
            for name, old, new, _ in results:
                if new < old:
                    target = args.target / name
                    # Stage on the target filesystem so interruption cannot truncate a cue.
                    with tempfile.TemporaryDirectory(dir=args.target) as staging:
                        staged = Path(staging) / name
                        shutil.copyfile(Path(tmp) / name, staged)
                        shutil.copymode(target, staged)
                        staged.replace(target)
    for name, old, new, outcome in results:
        print(f"{name:32} {old:>8} -> {new:>8}  {outcome}", flush=True)
    print(f"Total: {sum(t[1] for t in results)} -> {sum(t[2] for t in results)} bytes; "
          f"{sum(t[1] != t[2] for t in results)}/{len(results)} optimized")


if __name__ == "__main__":
    main()

