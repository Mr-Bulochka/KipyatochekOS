#!/usr/bin/env python3
"""Автопроверки сборочных скриптов rust/build-*.py (без rustc и сборки)."""

import importlib.util
import io
import os
import sys
import tarfile
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = [
    "build-cal.py",
    "build-menu.py",
    "build-panel.py",
    "build-desktop.py",
    "build-settings.py",
    "build-snake.py",
]


def load_build_module(name):
    path = os.path.join(HERE, name)
    saved_argv = sys.argv
    sys.argv = [path]
    try:
        spec = importlib.util.spec_from_file_location("rust_" + name.replace("-", "_")[:-3], path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod
    finally:
        sys.argv = saved_argv


class BuildScriptsTest(unittest.TestCase):
    def setUp(self):
        self.modules = {name: load_build_module(name) for name in SCRIPTS}
        self.tmp = tempfile.TemporaryDirectory()
        self.pkgs = self.tmp.name
        for pkg in [
            "musl-1.2.6-r3.apk",
            "musl-fts-1.2.7-r7.apk",
            "sdl2-2.32.9-r0.apk",
            "sdl2-2.32.10-r0.apk",
            "sdl2_ttf-2.24.0-r0.apk",
            "sdl2_image-2.8.12-r0.apk",
        ]:
            open(os.path.join(self.pkgs, pkg), "wb").close()
        for mod in self.modules.values():
            mod.PKGS = self.pkgs

    def tearDown(self):
        self.tmp.cleanup()

    def test_sources_exist(self):
        for name, mod in self.modules.items():
            self.assertTrue(os.path.isfile(mod.SRC), "%s: нет %s" % (name, mod.SRC))

    def test_natural_package_sorting(self):
        for name, mod in self.modules.items():
            self.assertEqual(
                os.path.basename(mod.find_pkg("sdl2-*.apk")),
                "sdl2-2.32.10-r0.apk",
                name,
            )
            self.assertGreater(
                mod.pkg_sort_key("sdl2-2.32.10-r0.apk"),
                mod.pkg_sort_key("sdl2-2.32.9-r0.apk"),
                name,
            )

    def test_musl_package_ignores_musl_fts(self):
        for name, mod in self.modules.items():
            self.assertEqual(
                os.path.basename(mod.find_pkg("musl-[0-9]*.apk")),
                "musl-1.2.6-r3.apk",
                name,
            )
            with open(os.path.join(HERE, name), encoding="utf-8") as f:
                src = f.read()
            self.assertNotIn('find_pkg("musl-*.apk")', src, name)

    def test_extract_file_handles_missing_and_real_member(self):
        for name, mod in self.modules.items():
            dest = os.path.join(self.pkgs, name + ".so")
            apk = os.path.join(self.pkgs, "test.apk")
            with tarfile.open(apk, "w:gz") as tar:
                data = b"\x7fELF-test"
                ti = tarfile.TarInfo("./lib/ld-musl-x86_64.so.1")
                ti.size = len(data)
                ti.mode = 0o755
                tar.addfile(ti, io.BytesIO(data))
            self.assertTrue(
                mod.extract_file(apk, lambda n: n == "lib/ld-musl-x86_64.so.1", dest),
                name,
            )
            with open(dest, "rb") as f:
                self.assertEqual(f.read(), b"\x7fELF-test")
            self.assertFalse(
                mod.extract_file(apk, lambda n: n == "lib/other.so", dest),
                name,
            )

    def test_menu_default_output_does_not_clobber_classic_menu(self):
        out = self.modules["build-menu.py"].OUT
        self.assertEqual(os.path.basename(out), "kos-menu-pixel")
        self.assertNotEqual(os.path.basename(out), "kos-menu")

    def test_default_outputs_match_documented_binaries(self):
        expected = {
            "build-cal.py": "kos-cal-pixel",
            "build-menu.py": "kos-menu-pixel",
            "build-panel.py": "kos-panel-pixel",
            "build-desktop.py": "kos-desktop",
            "build-settings.py": "kos-settings-pixel",
            "build-snake.py": "kos-snake",
        }
        for name, binary in expected.items():
            self.assertEqual(os.path.basename(self.modules[name].OUT), binary, name)


if __name__ == "__main__":
    unittest.main()
