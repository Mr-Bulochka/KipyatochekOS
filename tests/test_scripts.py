"""Проверка Unix-скриптов: shebang, отсутствие CRLF и синтаксис sh -n."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import common

SHEBANG_RE = re.compile(r"^#![ \t]*/\S+")
ROOTFS_BIN_RE = re.compile(r"^rootfs[^/]*/usr/bin/kos-")


def collect_scripts() -> dict[str, dict]:
    scripts: dict[str, dict] = {}
    for rel in common.repo_files():
        path = common.ROOT / rel
        if not path.is_file() or common.is_binary_file(path):
            continue
        data = path.read_bytes()
        is_rootfs_bin = bool(ROOTFS_BIN_RE.match(rel)) or rel == "rootfs/init"
        is_shell = path.suffix in (".sh", ".bash")
        is_python = path.suffix == ".py"
        has_shebang = data.startswith(b"#!") and not data.startswith(b"#![")
        in_tests = rel.startswith("tests/")
        if not (is_rootfs_bin or is_shell or is_python or has_shebang):
            continue
        scripts[rel] = {
            "path": path,
            "data": data,
            "rootfs_bin": is_rootfs_bin,
            "require_shebang": is_rootfs_bin or is_shell or (is_python and not in_tests) or has_shebang,
        }
    return scripts


class TestScripts(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.scripts = collect_scripts()

    def test_scripts_have_shebang(self) -> None:
        self.assertTrue(self.scripts, "не найдено ни одного скрипта")
        issues = []
        for rel in sorted(self.scripts):
            info = self.scripts[rel]
            if not info["require_shebang"]:
                continue
            data = info["data"]
            if data.startswith(b"\xef\xbb\xbf"):
                issues.append(f"{rel}: UTF-8 BOM перед shebang")
                continue
            first_line = data.split(b"\n", 1)[0].decode("utf-8", "replace")
            if not SHEBANG_RE.match(first_line):
                issues.append(f"{rel}: некорректный или отсутствующий shebang: {first_line!r}")
        self.assertEqual([], issues, "Проблемы с shebang:\n" + "\n".join(issues))

    def test_scripts_have_no_crlf(self) -> None:
        self.assertTrue(self.scripts, "не найдено ни одного скрипта")
        issues = []
        for rel in sorted(self.scripts):
            data = self.scripts[rel]["data"]
            if b"\r" in data:
                line_no = data[: data.index(b"\r")].count(b"\n") + 1
                issues.append(f"{rel}: CR в строке {line_no}")
        self.assertEqual([], issues, "В Unix-скриптах найден CRLF/CR:\n" + "\n".join(issues))

    def test_rootfs_bin_scripts_pass_sh_syntax(self) -> None:
        rootfs_scripts = sorted(rel for rel, info in self.scripts.items() if info["rootfs_bin"])
        self.assertGreaterEqual(len(rootfs_scripts), 10, "слишком мало rootfs-скриптов для проверки")
        self.assertIn("rootfs-gfx/usr/bin/kos-shortcuts", rootfs_scripts)
        failures = []
        for rel in rootfs_scripts:
            res = common.run_sh(["-n", rel], cwd=common.ROOT, timeout=30)
            if res.returncode != 0:
                detail = (res.stderr or res.stdout).strip()
                failures.append(f"{rel}: rc={res.returncode} {detail}")
        self.assertEqual([], failures, "sh -n нашёл ошибки:\n" + "\n".join(failures))


if __name__ == "__main__":
    unittest.main()
