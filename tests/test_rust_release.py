"""Offline checks for the release policy."""
import runpy
import unittest
from pathlib import Path

check = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/check-rust-release.py"))["check"]


class RustReleaseTests(unittest.TestCase):
    pin = 'toolchain.channel = "1.101.0"'

    def test_exact_stable(self):
        manifest = 'pkg.rustc.version = "1.101.0 (abcdef 2026-12-22)"'
        self.assertEqual(check(self.pin, manifest), "1.101.0")

    def test_wrong_patch_prerelease_and_alias(self):
        for version in ("1.101.1", "1.101.0-beta.1", "stable"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                check(self.pin, f'pkg.rustc.version = "{version}"')

    def test_missing_or_invalid_manifest(self):
        for manifest in ("", "invalid", 'pkg.rustc.version = ""'):
            with self.subTest(manifest=manifest), self.assertRaises((ValueError, KeyError, IndexError)):
                check(self.pin, manifest)


if __name__ == "__main__":
    unittest.main()
