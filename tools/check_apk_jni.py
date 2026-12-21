# SPDX-License-Identifier: GPL-3.0-or-later
"""Verify the short JNI names used by the two Wolf libraries for each APK ABI."""
import re
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
LIBRARIES = ("libdungeon_android.so", "libdungeon_audio_android.so")


def java_names():
    names = set()
    for module in ("core", "SPD-classes"):
        for path in (ROOT / module / "src/main/java").rglob("*.java"):
            text = path.read_text(encoding="utf-8")
            methods = re.findall(r"\bnative\s+[\w.\[\]]+\s+(\w+)\s*\(", text)
            if not methods:
                continue
            # Wolf uses top-level classes and no native overloads.
            package = re.search(r"(?m)^package\s+([\w.]+);", text).group(1)
            for method in methods:
                key = ".".join((package, path.stem, method))
                name = "Java_" + key.replace("_", "_1").replace(".", "_")
                if name in names:
                    raise ValueError(f"Ambiguous short JNI name {name}")
                names.add(name)
    if not names:
        raise ValueError("No Java JNI declarations found")
    return names


def exports(path):
    symbols = subprocess.check_output(
        ["readelf", "--dyn-syms", "--wide", str(path)], text=True)
    return {line.split()[7] for line in symbols.splitlines()
            if " Java_" in line and " UND " not in line}


def check_jni(package, public_alpha=False):
    expected = java_names()
    if public_alpha:
        # Public builds deliberately leave these Java declarations unreachable
        # and compile out their native implementation. Check all other names.
        prefix = "Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_native"
        disabled = {prefix + method for method in (
            "CreateV2", "CreateRedMoon", "DevGrant", "DevPreview",
            "DzekInspect", "DzekFly", "DzekBody",
        )}
        if not disabled <= expected:
            raise ValueError("Update the explicit public alpha JNI policy")
        expected -= disabled
    abis = {p.split("/")[1] for p in package.namelist()
            if p.startswith("lib/") and p.split("/")[-1] in LIBRARIES}
    if not abis:
        raise ValueError("No Wolf JNI libraries in APK")
    with TemporaryDirectory() as tmp:
        for abi in sorted(abis):
            found = set()
            for lib in LIBRARIES:
                path = Path(tmp) / lib
                path.write_bytes(package.read(f"lib/{abi}/{lib}"))
                actual = exports(path)
                if not actual or actual & found:
                    raise ValueError(f"{abi}/{lib}: empty or duplicate JNI exports")
                found.update(actual)
            if expected != found:
                raise ValueError(f"{abi}: missing {sorted(expected-found)}, stale {sorted(found-expected)}")
            print(f"Verified {len(found)} JNI names for {abi}")
