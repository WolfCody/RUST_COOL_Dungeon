#!/usr/bin/env python3
"""Keep APK audio compression lossless and prevent duplicate packaged takes."""
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

NAMES = (
    "mk14_mechanical.wav",
    "mk14_report.wav",
    "mk14_report_soft_ping.wav",
    "weapon_switch.wav",
)
SOURCE = Path(__file__).resolve().parents[1] / "core/src/main/assets/fps_audio"


def check_apk(apk):
    before = after = 0
    with ZipFile(apk) as package:
        names = package.namelist()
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
    if len(sys.argv) < 2:
        sys.exit("Usage: check_apk_memory_waves.py APK [APK ...]")
    for path in sys.argv[1:]:
        check_apk(path)
