"""Проверки браузера kOSb: честный Chromium без расширения, стартовая страница и приватность."""

from __future__ import annotations

import json
import re
import struct
import unittest
from pathlib import Path

import common

KOSB_DIR = common.ROOT / "kosb"
START_DIR = common.ROOT / "rootfs-gfx" / "usr" / "share" / "kosb"
BRAND_LOGO = common.ROOT / "rootfs-gfx" / "usr" / "share" / "kos" / "brand" / "kos-mug-128.png"
POLICY = common.ROOT / "rootfs-gfx" / "etc" / "chromium" / "policies" / "managed" / "kosb.json"
LAUNCHER_PS1 = KOSB_DIR / "kOSb.ps1"
LAUNCHER_SH = common.ROOT / "rootfs-gfx" / "usr" / "bin" / "kos-browser"
START_FILES = ("start.html", "start.css", "start.js", "logo.png")
REQUIRED_FLAGS = (
    "--disable-sync",
    "--disable-background-networking",
    "--disable-component-update",
    "--no-pings",
    "--force-webrtc-ip-handling-policy",
    "--dns-over-https-mode",
    "--disable-features",
)
OLD_MARKERS = (
    "chrome-extension://",
    "--load-extension",
    "Shield & Keyboard",
    "Shield &amp; Keyboard",
    "Helium",
    "helium",
)
TOOL_MARKER_RE = re.compile(
    r"(?i)\b(?:chatgpt|openai|anthropic|claude|copilot|deepseek|gemini|windsurf|"
    r"devin|qwen|llama|mistral|llm|co-authored-by|generated\s+by)\b|"
    + chr(0x1F916)
)


def files_under(root: Path) -> set[str]:
    return {
        path.relative_to(root).as_posix()
        for path in root.rglob("*")
        if path.is_file()
    }


def png_size(path: Path) -> tuple[int, int, int, int]:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise AssertionError(f"{path}: не PNG")
    length, chunk = struct.unpack(">I4s", data[8:16])
    if chunk != b"IHDR" or length < 13:
        raise AssertionError(f"{path}: нет IHDR")
    width, height, bit_depth, color_type = struct.unpack(">IIBB", data[16:26])
    return width, height, bit_depth, color_type


class TestKosb(unittest.TestCase):
    def test_extension_is_removed(self) -> None:
        self.assertFalse((KOSB_DIR / "extension").exists(), "kosb/extension ещё существует")
        self.assertFalse(
            (common.ROOT / "rootfs-gfx" / "etc" / "kosb" / "extension").exists(),
            "rootfs-gfx/etc/kosb/extension ещё существует",
        )
        self.assertFalse((KOSB_DIR / "test_extension.py").exists())
        checked = [LAUNCHER_PS1, LAUNCHER_SH, KOSB_DIR / "README.md"]
        checked.extend(START_DIR / name for name in START_FILES if name != "logo.png")
        checked.append(POLICY)
        issues: list[str] = []
        for path in checked:
            if not path.is_file():
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(text.splitlines(), 1):
                for marker in OLD_MARKERS:
                    if marker in line:
                        issues.append(
                            f"{path.relative_to(common.ROOT).as_posix()}:{lineno}: {marker}"
                        )
        self.assertEqual([], issues, "Остались следы старого расширения:\n" + "\n".join(issues))

    def test_start_page_copies_are_in_sync(self) -> None:
        self.assertTrue(START_DIR.is_dir())
        for name in START_FILES:
            with self.subTest(file=name):
                src = KOSB_DIR / name
                dst = START_DIR / name
                self.assertTrue(src.is_file(), f"нет kosb/{name}")
                self.assertTrue(dst.is_file(), f"нет rootfs-gfx/usr/share/kosb/{name}")
                self.assertEqual(src.read_bytes(), dst.read_bytes(), f"{name} различаются")

    def test_logo_is_canonical_transparent_pixel_sprite(self) -> None:
        self.assertTrue(BRAND_LOGO.is_file())
        self.assertEqual((KOSB_DIR / "logo.png").read_bytes(), BRAND_LOGO.read_bytes())
        width, height, bit_depth, color_type = png_size(KOSB_DIR / "logo.png")
        self.assertEqual((width, height), (128, 128))
        self.assertEqual(bit_depth, 8)
        self.assertEqual(color_type, 6, "logo.png должен быть RGBA с alpha-каналом")

    def test_start_page_is_clean_pixel_page_with_png_logo(self) -> None:
        html = (START_DIR / "start.html").read_text(encoding="utf-8")
        css = (START_DIR / "start.css").read_text(encoding="utf-8")
        self.assertIn('<img class="logo" src="logo.png"', html)
        self.assertNotIn("<svg", html.lower())
        self.assertNotIn("chrome-extension", html.lower())
        for marker in ("gradient", "box-shadow", "backdrop-filter", "border-radius"):
            self.assertNotIn(marker, css.lower(), f"В start.css не должно быть {marker}")
        self.assertIn("браузер kOS на базе Chromium", html)

    def test_launchers_enable_privacy_flags_and_local_start(self) -> None:
        for path in (LAUNCHER_PS1, LAUNCHER_SH):
            with self.subTest(file=path.name):
                self.assertTrue(path.is_file(), path)
                text = path.read_text(encoding="utf-8", errors="replace")
                for flag in REQUIRED_FLAGS:
                    with self.subTest(flag=flag):
                        self.assertIn(flag, text)
                self.assertNotIn("--load-extension", text)
                self.assertNotIn("chrome-extension://", text)
        sh_text = LAUNCHER_SH.read_text(encoding="utf-8", errors="replace")
        self.assertIn("file:///usr/share/kosb/start.html", sh_text)
        self.assertIn("--homepage=", sh_text)
        ps_text = LAUNCHER_PS1.read_text(encoding="utf-8", errors="replace")
        self.assertIn("start.html", ps_text)
        self.assertIn("--homepage=", ps_text)

    def test_chromium_policies_use_local_start_and_builtin_privacy(self) -> None:
        policy = json.loads(POLICY.read_text(encoding="utf-8"))
        start = "file:///usr/share/kosb/start.html"
        self.assertEqual(policy.get("HomepageLocation"), start)
        self.assertEqual(policy.get("NewTabPageLocation"), start)
        self.assertEqual(policy.get("RestoreOnStartup"), 4)
        self.assertEqual(policy.get("RestoreOnStartupURLs"), [start])
        self.assertEqual(policy.get("HttpsOnlyMode"), "force_enabled")
        self.assertTrue(policy.get("HttpsUpgradesEnabled"))
        self.assertTrue(policy.get("BlockThirdPartyCookies"))
        self.assertEqual(policy.get("WebRtcIPHandling"), "disable_non_proxied_udp")
        self.assertEqual(policy.get("DefaultGeolocationSetting"), 2)
        self.assertEqual(policy.get("DefaultNotificationsSetting"), 2)
        self.assertEqual(policy.get("DefaultMediaStreamSetting"), 2)
        self.assertFalse(policy.get("PrivacySandboxAdTopicsEnabled"))
        self.assertFalse(policy.get("PrivacySandboxSiteEnabledAdsEnabled"))
        self.assertFalse(policy.get("PrivacySandboxAdMeasurementEnabled"))

    def test_no_tool_markers_in_kosb_files(self) -> None:
        paths = [LAUNCHER_PS1, LAUNCHER_SH, KOSB_DIR / "README.md"]
        paths.extend(START_DIR / name for name in START_FILES if name != "logo.png")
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
