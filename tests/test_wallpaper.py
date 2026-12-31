"""Проверка генератора обоев: плавный фон и пиксельные солнце, луна и свечение."""

from __future__ import annotations

import re
import unittest

import common

GENERATOR = common.ROOT / "build" / "gen_wallpaper.py"

SMOOTH_FILTER_RE = re.compile(r"\b(?:LANCZOS|BICUBIC)\b")
PIXEL_DRAW_RE = re.compile(r"(?i)(?:\b(?:putpixel|put_disc|draw_pixel|pixel_disc)\b|\bpx\s*\[)")
BLUR_RE = re.compile(r"GaussianBlur|ImageFilter\s*\.\s*BLUR")


class TestWallpaperGenerator(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = GENERATOR.read_text(encoding="utf-8")

    def test_generator_is_smooth_1920x1080_with_theme(self) -> None:
        self.assertTrue(GENERATOR.is_file(), f"нет {GENERATOR}")
        self.assertIn("1920", self.source, "обои должны оставаться 1920x1080")
        self.assertIn("1080", self.source, "обои должны оставаться 1920x1080")
        self.assertIn("kos_theme", self.source, "палитра обоев должна браться из theme.conf")
        self.assertIsNotNone(
            SMOOTH_FILTER_RE.search(self.source),
            "в генераторе обоев не найден плавный фильтр (LANCZOS/BICUBIC) для фона",
        )

    def test_luminary_is_drawn_pixel_style(self) -> None:
        self.assertIn("NEAREST", self.source, "пиксельное светило должно растягиваться NEAREST")
        self.assertIsNotNone(
            PIXEL_DRAW_RE.search(self.source),
            "в генераторе обоев не найдена пиксельная отрисовка светила (putpixel/put_disc)",
        )

    def test_luminary_has_no_blur(self) -> None:
        hits = [
            f"{lineno}: {line.strip()}"
            for lineno, line in enumerate(self.source.splitlines(), 1)
            if BLUR_RE.search(line)
        ]
        self.assertEqual([], hits, "у солнца/луны/свечения осталось размытие:\n" + "\n".join(hits))


if __name__ == "__main__":
    unittest.main()
