"""Проверка гигиены репозитория: нет служебных каталогов и подписей инструментов в коммитах."""

from __future__ import annotations

import os
import re
import unittest
from pathlib import Path

import common


def _rx(*parts: str) -> str:
    return "".join(parts)


_AGENTS = _rx(".", "agents")
_NAMES = [
    _rx("ca", "py"),
    _rx("clau", "de"),
    _rx("anthro", "pic"),
    _rx("chat", "gpt"),
    _rx("open", "ai"),
    _rx("co", "pilot"),
    _rx("cur", "sor"),
    _rx("gem", "ini"),
    _rx("deep", "seek"),
    _rx("co", "dex"),
    _rx("ai", "der"),
    _rx("wind", "surf"),
    _rx("de", "vin"),
    _rx("qw", "en"),
    _rx("lla", "ma"),
    _rx("mist", "ral"),
    _rx("ll", "m"),
]
_WORD = _rx("a", "i")
_ALT = "|".join(r"\b" + re.escape(n) + r"\b" for n in _NAMES)
_DOMAINS = "|".join(
    re.escape(d)
    for d in (
        _rx("ca", "py", ".", "ai"),
        _rx("clau", "de", ".", "com"),
        _rx("open", "ai", ".", "com"),
        _rx("noreply@anthro", "pic.com"),
    )
)
_ROBOT = chr(0x1F916)
TOOL_RE = re.compile(r"(?i)(?:" + _ALT + "|" + _DOMAINS + "|" + _ROBOT + ")")
TRAILER_RE = re.compile(r"^\s*([A-Za-z][A-Za-z0-9-]*)\s*:\s*(.+?)\s*$")
STRICT_KEYS = {"generated-by", "ai-generated-by", "ai-assisted-by", "ai-trailer", "ai-tool"}
VALUE_KEYS = {_rx("co-", "authored", "-by"), "assisted-by", "made-with", "written-by", "generator", "tool"}
PHRASE_RE = re.compile(
    r"(?i)(?:(?:generated|made|created|powered|written)\s+(?:with|by)\s+[^\n]*(?:"
    + _ALT
    + r"|\b"
    + _WORD
    + r"\b|\bllm\b|"
    + _DOMAINS
    + r"|"
    + _ROBOT
    + r")|"
    + _ROBOT
    + r")"
)
PRUNE_DIRS = {
    ".git",
    "build/out",
    "build/pkgs",
    "build/cache",
    "kosb/runtime",
    "rust/target",
    "node_modules",
}
DOC_MARK_RE = re.compile(r"(?i)(?:\b" + _rx("\u0418", "\u0418") + r"\b|\b" + _WORD + r"\b)")


def find_trailers(message: str) -> list[str]:
    hits: list[str] = []
    for raw_line in message.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        trailer = TRAILER_RE.match(raw_line)
        if trailer:
            key = trailer.group(1).lower()
            value = trailer.group(2)
            if key in STRICT_KEYS:
                hits.append(line)
                continue
            if key in VALUE_KEYS and TOOL_RE.search(value):
                hits.append(line)
                continue
            if key.endswith("-by") and TOOL_RE.search(value):
                hits.append(line)
                continue
        if PHRASE_RE.search(raw_line):
            hits.append(line)
    return hits


class TestRepoHygiene(unittest.TestCase):
    def test_tool_trailer_detector(self) -> None:
        co = _rx("Co-", "authored", "-by")
        gen = _rx("Generated", "-by")
        assisted = _rx("Assisted", "-by")
        made = _rx("Made", " with ")
        gen_with = _rx("Generated", " with ")
        bot = _rx("Ca", "py")
        bot_mail = _rx("ca", "py") + ".ai"
        other = _rx("Clau", "de")
        other_mail = _rx("noreply@anthro", "pic") + ".com"
        other_site = _rx("clau", "de") + ".com"
        other_code = _rx("clau", "de") + "-code"
        pilot = _rx("GitHub ", "Co", "pilot")
        bad_messages = [
            "feat: x\n\n" + co + ": " + bot + " <bot@" + bot_mail + ">",
            "fix: y\n\n" + co + ": " + other + " <" + other_mail + ">",
            "feat: z\n\n" + gen + ": SomeTool",
            "feat: w\n\n" + assisted + ": " + pilot,
            "feat: v\n\n" + gen_with + "[" + other + " Code](https://" + other_site + "/" + other_code + ")",
            "feat: u\n\n" + made + bot,
            "feat: t\n\n" + _ROBOT + " " + gen_with + "something",
        ]
        for message in bad_messages:
            with self.subTest(message=message):
                self.assertTrue(find_trailers(message), f"не распознан служебный трейлер: {message!r}")

        good_messages = [
            "Pixel app menu in Rust SDL2 (kos-menu)",
            "Docs: update README, CHANGELOG and guides",
            "kernel: milestone 5 - ring 3 user programs and syscalls",
            "feat: x\n\n" + co + ": Mr-Bulochka <205314486+Mr-Bulochka@users.noreply.github.com>",
            "fix: y\n\nSigned-off-by: Alex <alex@example.com>",
        ]
        for message in good_messages:
            with self.subTest(message=message):
                self.assertEqual([], find_trailers(message), f"ложное срабатывание: {message!r}")

    def test_no_agents_entries(self) -> None:
        issues: list[str] = []
        for rel in common.repo_files():
            if _AGENTS in rel.split("/"):
                issues.append(f"git: {rel}")

        root = common.ROOT
        for dirpath, dirnames, filenames in os.walk(root):
            rel_dir = Path(dirpath).relative_to(root).as_posix()
            keep = []
            for dirname in dirnames:
                rel = dirname if rel_dir == "." else f"{rel_dir}/{dirname}"
                if rel in PRUNE_DIRS:
                    continue
                if dirname == _AGENTS:
                    issues.append(f"dir: {rel}")
                    continue
                keep.append(dirname)
            dirnames[:] = keep
            for filename in filenames:
                if filename == _AGENTS:
                    rel = filename if rel_dir == "." else f"{rel_dir}/{filename}"
                    issues.append(f"file: {rel}")

        history = common.run_git(["log", "--all", "--name-only", "--format="]).stdout
        for line in history.decode("utf-8", "replace").splitlines():
            if _AGENTS in line.split("/"):
                issues.append(f"history: {line}")

        self.assertEqual([], sorted(set(issues)), "В репозитории найден служебный каталог:\n" + "\n".join(sorted(set(issues))))

    def test_no_tool_markers_in_docs(self) -> None:
        docs = [
            common.ROOT / "README.md",
            common.ROOT / "CHANGELOG.md",
            common.ROOT / "tests" / "README.md",
            *sorted((common.ROOT / "docs").glob("*.md")),
        ]
        issues: list[str] = []
        for path in docs:
            if not path.is_file():
                continue
            rel = path.relative_to(common.ROOT).as_posix()
            for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if TOOL_RE.search(line) or PHRASE_RE.search(line) or DOC_MARK_RE.search(line):
                    issues.append(f"{rel}:{lineno}: {line.strip()}")
        self.assertEqual([], issues, "В документации найдены служебные подписи инструментов:\n" + "\n".join(issues))

    def test_no_tool_trailers_in_git_history(self) -> None:
        res = common.run_git(["log", "--all", "--format=%H%x1f%B%x1e"])
        records = [rec for rec in res.stdout.split(b"\x1e") if rec.strip()]
        self.assertTrue(records, "git log не вернул ни одного коммита")
        issues = []
        for record in records:
            if b"\x1f" not in record:
                continue
            commit_raw, message_raw = record.split(b"\x1f", 1)
            commit = commit_raw.decode("ascii", "replace").strip()
            message = message_raw.decode("utf-8", "replace")
            hits = find_trailers(message)
            if hits:
                issues.append(f"{commit}: {hits}")
        self.assertEqual([], issues, "В истории git найдены служебные трейлеры:\n" + "\n".join(issues))


if __name__ == "__main__":
    unittest.main()
