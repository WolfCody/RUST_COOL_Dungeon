# SPDX-License-Identifier: GPL-3.0-or-later
"""Run with python3 tools/test_optimize_android_music.py."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import optimize_android_music as music


class MusicBankTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.source = Path(tmp.name) / "original"
        self.target = Path(tmp.name) / "installed"
        self.source.mkdir()
        self.target.mkdir()

    def invoke(self, *options, success=True):
        result = subprocess.run(
            [sys.executable, music.__file__, self.source, self.target, *options],
            capture_output=True, text=True)
        self.assertEqual(result.returncode, 0 if success else 2, result.stderr)
        return result.stdout + result.stderr

    def test_repeat_apply(self):
        source = self.source / "sample.ogg"
        subprocess.run([
            "ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
            "aevalsrc=0.15*sin(2764*t)+0.015*random(1):s=48000:d=16",
            "-q:a", "10", source], check=True)
        original = source.read_bytes()
        target = self.target / "sample.mka"
        target.write_bytes(original)
        report = self.invoke()
        self.assertEqual(target.read_bytes(), original)
        self.assertEqual(report, self.invoke("--apply"))
        encoded = target.read_bytes()
        self.assertLess(len(encoded), len(original), report)
        self.assertEqual(music.info(target)[0], "opus")
        # A smaller installed asset must survive a larger candidate.
        target.write_bytes(encoded[:-1])
        size = len(encoded) - 1
        self.assertIn(f"Total: {size} -> {size} bytes", self.invoke("--apply"))
        self.assertEqual(target.read_bytes(), encoded[:-1])
        self.assertEqual(source.read_bytes(), original)

    def test_duplicate_original(self):
        for path in (self.source / "a.ogg", self.source / "a.mp3", self.target / "a.mka"):
            path.touch()
        self.assertIn("ambiguous originals", self.invoke("--apply", success=False))

    def test_linked_source(self):
        source = self.source / "a.ogg"
        source.touch()
        (self.target / "a.ogg").symlink_to(source)
        self.assertIn("independent regular files", self.invoke("--apply", success=False))

    def test_preserved_cues_count_installed_bytes(self):
        for name in music.UNCHANGED:
            (self.source / name).write_bytes(b"source")
            (self.target / name).write_bytes(b"keep")
        size = 4 * len(music.UNCHANGED)
        self.assertIn(f"Total: {size} -> {size} bytes", self.invoke("--apply"))
        for path in self.target.iterdir():
            self.assertEqual(path.read_bytes(), b"keep")


if __name__ == "__main__":
    unittest.main()
