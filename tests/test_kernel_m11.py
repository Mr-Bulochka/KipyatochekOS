"""Проверки milestone 11 ядра kOS: документация и файлы пользовательских сокетов."""

from __future__ import annotations

import unittest
from pathlib import Path

import common

KERNEL = common.ROOT / "kernel"
README = KERNEL / "README.md"
SOCKET_RS = KERNEL / "src" / "socket.rs"
DEMO_BINS = (
    KERNEL / "user" / "src" / "bin" / "tcpclient.rs",
    KERNEL / "user" / "src" / "bin" / "tcpdemo.rs",
    KERNEL / "user" / "src" / "bin" / "udpdemo.rs",
)


class TestKernelMilestone11(unittest.TestCase):
    def test_readme_mentions_milestone_11(self) -> None:
        self.assertTrue(README.is_file())
        text = README.read_text(encoding="utf-8", errors="replace").lower()
        self.assertIn("milestone 11", text)
        self.assertIn("0.11", text)
        self.assertIn("socket", text)

    def test_socket_and_demo_sources_exist(self) -> None:
        self.assertTrue(SOCKET_RS.is_file(), SOCKET_RS)
        socket_text = SOCKET_RS.read_text(encoding="utf-8", errors="replace")
        self.assertIn("socket", socket_text.lower())
        for path in DEMO_BINS:
            with self.subTest(file=path.name):
                self.assertTrue(path.is_file(), path)
                self.assertTrue(
                    path.read_text(encoding="utf-8", errors="replace").strip()
                )


if __name__ == "__main__":
    unittest.main()
