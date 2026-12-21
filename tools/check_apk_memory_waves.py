#!/usr/bin/env python3
"""Keep APK audio compression lossless and prevent duplicate packaged takes."""
from check_apk_jni import check_jni
import base64
import io
import wave
import re
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

NAMES = (
    "mk14_mechanical.wav",
    "mk14_report.wav",
    "mk14_report_soft_ping.wav",
    "weapon_switch.wav",
)
SOURCE = Path(__file__).resolve().parents[1] / "core/src/main/assets/fps_audio"


def check_score(names):
    # Cover the cue table, jukebox, menus and legacy level/boss callbacks.
    java = SOURCE.parents[1] / "java"
    required = set()
    for source in java.rglob("*.java"):
        required.update(re.findall(r'"(music/[\w.-]+\.(?:ogg|mp3))"', source.read_text(encoding="utf-8")))
    packed = {n.removeprefix("assets/") for n in names if n.startswith("assets/music/")}
    missing = required - packed
    retired = {n for n in packed if re.fullmatch(
        r"music/(?:theme_finale|(?:sewers|prison|caves|city|halls)_(?:[123]|tense|boss|boss_finale))\.ogg", n)}
    if not required or missing or retired:
        raise ValueError(f"Invalid score: missing={sorted(missing)}, retired={sorted(retired)}")
    print(f"Checked {len(required)} music paths against packaged assets")


def check_apk(apk, public_alpha=False):
    before = after = 0
    with ZipFile(apk) as package:
        names = package.namelist()
        check_score(names)
        total = 0
        for cue in ("click", "scan", "alert", "health_warn", "health_critical", "descend"):
            key = "assets/sounds/" + cue
            if key + ".mp3" in names or names.count(key + ".wav") != 1:
                raise ValueError(f"Missing or duplicated Rust signal {cue}")
            data = package.read(key + ".wav")
            total += len(data)
            with wave.open(io.BytesIO(data)) as wav:
                if wav.getparams()[:3] != (1, 2, 12000) or not any(wav.readframes(wav.getnframes())):
                    raise ValueError(f"Invalid PCM signal {cue}")
        if total >= 45000:
            raise ValueError("Signal bank over budget")
        print(f"Verified six Rust signals occupying {total} bytes")
        check_jni(package, public_alpha=public_alpha)
        clips = list(SOURCE.glob("*.ogg.b64")) + [SOURCE / "saiga12_report.mp3.b64"]
        for clip in clips:
            key = "assets/fps_audio/" + clip.stem
            original = base64.b64decode(b"".join(clip.read_bytes().split()), validate=True)
            if key + ".b64" in names or names.count(key) != 1 or package.read(key) != original:
                raise ValueError(f"Incorrect clip packaging: {clip.name}")
        print(f"Verified {len(clips)} decoded effects")
        for name in NAMES:
            key = "assets/fps_audio/" + name
            packed = key + ".pcmwave"
            if key in names or names.count(packed) != 1:
                raise ValueError(f"{apk}: expected one packed take and no loose copy: {name}")
            entry = package.getinfo(packed)
            original = (SOURCE / name).read_bytes()
            if entry.compress_type != ZIP_DEFLATED or entry.compress_size >= len(original):
                raise ValueError(f"{apk}: AAPT did not compress {name}")
            if package.read(entry) != original:
                raise ValueError(f"{apk}: source audio mismatch: {name}")
            before += len(original)
            after += entry.compress_size
    print(f"{apk}: {before:,} -> {after:,} bytes for the same four WAVs "
          f"(saved {before-after:,} bytes); APK {Path(apk).stat().st_size:,} bytes")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--public-alpha", action="store_true")
    parser.add_argument("apk", nargs="+")
    args = parser.parse_args()
    for path in args.apk:
        check_apk(path, public_alpha=args.public_alpha)
