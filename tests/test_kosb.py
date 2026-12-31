"""Проверки браузера kOSb: синхронность копий, правила, приватность и гигиена."""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

import common

KOSB_DIR = common.ROOT / "kosb"
EXT_DIR = KOSB_DIR / "extension"
RULES_DIR = EXT_DIR / "rules"
ROOTFS_KOSB = common.ROOT / "rootfs-gfx" / "etc" / "kosb"
ROOTFS_EXT = ROOTFS_KOSB / "extension"
LAUNCHER_PS1 = KOSB_DIR / "kOSb.ps1"
LAUNCHER_SH = common.ROOT / "rootfs-gfx" / "usr" / "bin" / "kos-browser"

RULE_FILES = ("ads.json", "trackers.json", "https.json", "referrer.json")
REQUIRED_FLAGS = (
    "--disable-sync",
    "--disable-background-networking",
    "--disable-component-update",
    "--no-pings",
    "--force-webrtc-ip-handling-policy",
    "--dns-over-https-mode",
    "--disable-features",
)
FINGERPRINT_MARKERS = (
    "toDataURL",
    "getImageData",
    "readPixels",
    "OfflineAudioContext",
    "hardwareConcurrency",
    "deviceMemory",
    "webdriver",
    "doNotTrack",
    "maxTouchPoints",
    "plugins",
    "getBattery",
    "enumerateDevices",
)
TOOL_MARKER_RE = re.compile(
    r"(?i)\b(?:chatgpt|openai|anthropic|claude|copilot|deepseek|gemini|windsurf|"
    r"devin|qwen|llama|mistral|llm|co-authored-by|generated\s+by)\b|"
    + chr(0x1F916)
)


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def files_under(root: Path) -> set[str]:
    return {
        path.relative_to(root).as_posix()
        for path in root.rglob("*")
        if path.is_file()
    }


class TestKosb(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.manifest = load_json(EXT_DIR / "manifest.json")
        cls.rules = {
            name: load_json(RULES_DIR / name) for name in RULE_FILES
        }

    def test_extension_copies_are_in_sync(self) -> None:
        self.assertTrue(EXT_DIR.is_dir())
        self.assertTrue(ROOTFS_EXT.is_dir())
        src_files = files_under(EXT_DIR)
        dst_files = files_under(ROOTFS_EXT)
        self.assertEqual(
            sorted(src_files - dst_files),
            [],
            "В rootfs-gfx/etc/kosb/extension не хватает файлов",
        )
        self.assertEqual(
            sorted(dst_files - src_files),
            [],
            "В rootfs-gfx/etc/kosb/extension есть лишние файлы",
        )
        for rel in sorted(src_files):
            with self.subTest(file=rel):
                self.assertEqual(
                    (EXT_DIR / rel).read_bytes(),
                    (ROOTFS_EXT / rel).read_bytes(),
                    f"копии {rel} различаются",
                )

    def test_manifest_is_valid_mv3(self) -> None:
        m = self.manifest
        self.assertEqual(m.get("manifest_version"), 3)
        self.assertTrue(m.get("name"))
        self.assertTrue(m.get("version"))
        permissions = set(m.get("permissions", []))
        for perm in (
            "storage",
            "declarativeNetRequest",
            "privacy",
            "contentSettings",
            "scripting",
            "browsingData",
        ):
            self.assertIn(perm, permissions)
        self.assertIn("<all_urls>", m.get("host_permissions", []))
        self.assertEqual(m.get("background", {}).get("service_worker"), "background.js")
        self.assertEqual(m.get("chrome_url_overrides", {}).get("newtab"), "start.html")
        self.assertEqual(m.get("side_panel", {}).get("default_path"), "sidepanel.html")
        content_scripts = m.get("content_scripts", [])
        self.assertTrue(content_scripts)
        self.assertEqual(content_scripts[0].get("matches"), ["<all_urls>"])
        self.assertIn("content.js", content_scripts[0].get("js", []))
        rule_resources = m.get("declarative_net_request", {}).get("rule_resources", [])
        self.assertEqual(
            [r.get("id") for r in rule_resources],
            ["ads", "trackers", "https", "referrer"],
        )
        for res in rule_resources:
            path = EXT_DIR / res["path"]
            self.assertTrue(path.is_file(), res["path"])
            self.assertTrue(res.get("enabled"))

    def test_rule_files_are_valid_json_and_nonempty(self) -> None:
        for filename in RULE_FILES:
            with self.subTest(file=filename):
                path = RULES_DIR / filename
                self.assertTrue(path.is_file(), filename)
                rules = self.rules[filename]
                self.assertIsInstance(rules, list)
                self.assertGreater(len(rules), 0, filename)
                for rule in rules:
                    self.assertIsInstance(rule.get("id"), int)
                    self.assertGreater(rule["id"], 0)
                    self.assertIn(
                        rule.get("action", {}).get("type"),
                        {"block", "redirect", "modifyHeaders", "allow"},
                    )
                    condition = rule.get("condition", {})
                    self.assertTrue(condition.get("resourceTypes"))
                    criteria = set(condition) - {"resourceTypes", "excludedResourceTypes"}
                    self.assertTrue(criteria, f"{filename}:{rule['id']}")

    def test_fingerprint_contains_key_protections(self) -> None:
        text = (EXT_DIR / "fingerprint.js").read_text(encoding="utf-8")
        for marker in FINGERPRINT_MARKERS:
            with self.subTest(marker=marker):
                self.assertIn(marker, text)

    def test_launchers_enable_privacy_flags(self) -> None:
        for path in (LAUNCHER_PS1, LAUNCHER_SH):
            with self.subTest(file=path.name):
                self.assertTrue(path.is_file(), path)
                text = path.read_text(encoding="utf-8", errors="replace")
                for flag in REQUIRED_FLAGS:
                    with self.subTest(flag=flag):
                        self.assertIn(flag, text)

    def test_no_tool_markers_in_extension_and_launchers(self) -> None:
        paths = [LAUNCHER_PS1, LAUNCHER_SH]
        paths.extend(
            path
            for path in EXT_DIR.rglob("*")
            if path.is_file() and path.suffix.lower() in {".js", ".html", ".css", ".json"}
        )
        issues: list[str] = []
        for path in paths:
            if not path.is_file():
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(text.splitlines(), 1):
                if TOOL_MARKER_RE.search(line):
                    issues.append(
                        f"{path.relative_to(common.ROOT).as_posix()}:{lineno}: "
                        f"{line.strip()[:120]}"
                    )
        self.assertEqual([], issues, "Служебные подписи:\n" + "\n".join(issues))


if __name__ == "__main__":
    unittest.main()
