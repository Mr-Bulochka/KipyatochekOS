#!/usr/bin/env python3
"""Статические проверки kOSb: манифест, DNR-правила, лаунчеры, синхронизация копий."""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

KOSB = Path(__file__).resolve().parent
REPO = KOSB.parent
EXT = KOSB / "extension"
RULES = EXT / "rules"
ROOTFS = REPO / "rootfs-gfx" / "etc" / "kosb"
ROOTFS_EXT = ROOTFS / "extension"

DOMAIN_RE = re.compile(r"^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$")
HOST_RE = re.compile(r"^(?=.{1,253}$)[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*$")
RESOURCE_TYPES = {
    "main_frame", "sub_frame", "stylesheet", "script", "image", "font",
    "object", "xmlhttprequest", "ping", "csp_report", "media", "websocket",
    "other",
}
BLOCK_TYPES = RESOURCE_TYPES - {"main_frame"}


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


class TestExtension(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.manifest = load_json(EXT / "manifest.json")
        cls.rules = {
            name: load_json(RULES / f"{name}.json")
            for name in ("ads", "trackers", "https", "referrer")
        }

    def test_manifest_valid(self) -> None:
        m = self.manifest
        self.assertEqual(m["manifest_version"], 3)
        self.assertTrue(m["key"])
        for perm in ("storage", "declarativeNetRequest", "privacy", "contentSettings", "scripting", "browsingData"):
            self.assertIn(perm, m["permissions"])
        self.assertIn("<all_urls>", m["host_permissions"])
        self.assertEqual(m["background"]["service_worker"], "background.js")
        self.assertEqual(m["chrome_url_overrides"]["newtab"], "start.html")
        self.assertEqual(m["side_panel"]["default_path"], "sidepanel.html")
        cs = m["content_scripts"]
        self.assertEqual(cs[0]["js"], ["shared.js", "content.js"])
        self.assertEqual(cs[0]["matches"], ["<all_urls>"])
        ids = [r["id"] for r in m["declarative_net_request"]["rule_resources"]]
        self.assertEqual(ids, ["ads", "trackers", "https", "referrer"])
        for res in m["declarative_net_request"]["rule_resources"]:
            self.assertTrue((EXT / res["path"]).is_file(), res["path"])
            self.assertTrue(res["enabled"])

    def test_rules_structure(self) -> None:
        total = 0
        for name, rules in self.rules.items():
            self.assertIsInstance(rules, list)
            self.assertGreater(len(rules), 0, name)
            total += len(rules)
            seen = set()
            for rule in rules:
                rid = rule["id"]
                self.assertIsInstance(rid, int)
                self.assertGreater(rid, 0)
                self.assertNotIn(rid, seen, f"{name}: duplicate id {rid}")
                seen.add(rid)
                self.assertIsInstance(rule.get("priority", 1), int)
                action = rule["action"]
                cond = rule["condition"]
                self.assertIn(action["type"], {"block", "redirect", "modifyHeaders", "allow"})
                self.assertTrue(cond.get("resourceTypes"), f"{name}:{rid}")
                self.assertTrue(set(cond["resourceTypes"]) <= RESOURCE_TYPES, f"{name}:{rid}")
                if action["type"] == "block":
                    self.assertNotIn("main_frame", cond["resourceTypes"], f"{name}:{rid}")
                    self.assertNotIn("allow", action)
                for domain in cond.get("requestDomains", []):
                    self.assertRegex(domain, DOMAIN_RE, f"{name}:{rid}: {domain}")
                for domain in cond.get("excludedRequestDomains", []):
                    self.assertRegex(domain, HOST_RE, f"{name}:{rid}: {domain}")
                if cond.get("urlFilter") is not None:
                    self.assertIsInstance(cond["urlFilter"], str)
                    self.assertTrue(cond["urlFilter"])
        self.assertLessEqual(total, 30000, "превышен лимит статических правил DNR")
        self.assertGreaterEqual(len(self.rules["ads"]), 200)
        self.assertGreaterEqual(len(self.rules["trackers"]), 200)

    def test_special_rules(self) -> None:
        https = self.rules["https"]
        self.assertEqual(len(https), 1)
        self.assertEqual(https[0]["action"]["type"], "redirect")
        self.assertEqual(https[0]["action"]["redirect"]["transform"]["scheme"], "https")
        self.assertEqual(https[0]["condition"]["regexFilter"], "^http://")
        excluded = set(https[0]["condition"]["excludedRequestDomains"])
        self.assertTrue({"localhost", "127.0.0.1"} <= excluded)
        ref = self.rules["referrer"]
        self.assertEqual(len(ref), 1)
        self.assertEqual(ref[0]["action"]["type"], "modifyHeaders")
        headers = ref[0]["action"]["requestHeaders"]
        self.assertTrue(any(h["header"] == "Referer" and h["operation"] == "remove" for h in headers))

    def test_sync_copies(self) -> None:
        ext_files = sorted(p.relative_to(EXT) for p in EXT.rglob("*") if p.is_file())
        root_files = sorted(p.relative_to(ROOTFS_EXT) for p in ROOTFS_EXT.rglob("*") if p.is_file())
        self.assertEqual(ext_files, root_files)
        for rel in ext_files:
            self.assertEqual((EXT / rel).read_bytes(), (ROOTFS_EXT / rel).read_bytes(), str(rel))
        for name in ("start.html", "start.css", "start.js", "shared.js"):
            self.assertEqual((KOSB / name).read_bytes(), (ROOTFS / name).read_bytes(), name)

    def test_launcher_flags(self) -> None:
        ps1 = (KOSB / "kOSb.ps1").read_text(encoding="utf-8")
        sh = (REPO / "rootfs-gfx" / "usr" / "bin" / "kos-browser").read_text(encoding="utf-8")
        required = [
            "--no-pings",
            "--disable-sync",
            "--disable-background-networking",
            "--disable-domain-reliability",
            "--disable-breakpad",
            "--disable-client-side-phishing-detection",
            "--disable-component-update",
            "--no-first-run",
            "--no-default-browser-check",
            "--webrtc-ip-handling-policy=disable_non_proxied_udp",
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            "--autoplay-policy=document-user-activation-required",
            "--disable-background-mode",
            "--no-service-autorun",
            "NetworkPrediction",
            "PreconnectToSearch",
            "Translate",
            "OptimizationHints",
            "MediaRouter",
            "InterestFeedContentSuggestions",
        ]
        for flag in required:
            self.assertIn(flag, ps1, f"kOSb.ps1: нет {flag}")
            self.assertIn(flag, sh, f"kos-browser: нет {flag}")
        self.assertIn("umask 077", sh)
        self.assertIn('chmod 700 "$PROFILE_DIR"', sh)
        self.assertIn("icacls", ps1)
        self.assertIn("dns-over-https-mode", ps1)
        self.assertIn("dns-over-https-mode", sh)
        self.assertIn("host-resolver-rules", ps1)
        self.assertIn("host-resolver-rules", sh)

    def test_privacy_wiring(self) -> None:
        bg = (EXT / "background.js").read_text(encoding="utf-8")
        shared = (EXT / "shared.js").read_text(encoding="utf-8")
        fp = (EXT / "fingerprint.js").read_text(encoding="utf-8")
        self.assertIn("disable_non_proxied_udp", bg)
        self.assertIn("applyContentSettings", bg)
        self.assertIn("chrome.contentSettings", bg)
        for setting in ("location", "camera", "microphone", "notifications", "clipboard"):
            self.assertIn(setting, bg)
        self.assertIn("blockDangerousPermissions: true", shared)
        self.assertIn("world: 'MAIN'", bg)
        self.assertIn("runAt: 'document_start'", bg)
        self.assertIn("fingerprint.js", bg)
        self.assertIn("SHIELD_ALLOW_BASE", bg)
        for hook in (
            "getBattery",
            "enumerateDevices",
            "getBoundingClientRect",
            "getClientRects",
            "GPUAdapterInfo",
            "plugins",
            "mimeTypes",
            "getImageData",
            "Screen",
            "colorDepth",
        ):
            self.assertIn(hook, fp, f"fingerprint.js: нет {hook}")

    def test_ui_hooks(self) -> None:
        settings_html = (EXT / "settings.html").read_text(encoding="utf-8")
        settings_js = (EXT / "settings.js").read_text(encoding="utf-8")
        side_html = (EXT / "sidepanel.html").read_text(encoding="utf-8")
        tabs_html = (EXT / "tabs.html").read_text(encoding="utf-8")
        side_js = (EXT / "sidepanel.js").read_text(encoding="utf-8")
        self.assertIn('id="block-permissions"', settings_html)
        self.assertIn('id="site-overrides"', settings_html)
        self.assertIn("blockDangerousPermissions", settings_js)
        for html in (side_html, tabs_html):
            self.assertIn('id="sp-shield-toggle"', html)
            self.assertIn('id="sp-fp-toggle"', html)
            self.assertIn('id="sp-host"', html)
        self.assertIn("kosb:shield:", side_js)
        self.assertIn("kosb:fp:", side_js)
        for page in ("start.html", "settings.html", "sidepanel.html"):
            text = (EXT / page).read_text(encoding="utf-8")
            self.assertIn('name="referrer" content="no-referrer"', text, page)

    def test_start_page_no_external_assets(self) -> None:
        for base in (KOSB, EXT):
            html = (base / "start.html").read_text(encoding="utf-8")
            self.assertNotRegex(html, r'(?i)(?:src|href)\s*=\s*["\']https?://')
            css = (base / "start.css").read_text(encoding="utf-8")
            self.assertNotRegex(css, r"(?i)@import|url\(\s*['\"]?https?://")
            js = (base / "start.js").read_text(encoding="utf-8")
            self.assertNotRegex(js, r"\bfetch\s*\(|XMLHttpRequest|new\s+WebSocket|sendBeacon")

    def test_no_external_assets_in_extension_pages(self) -> None:
        for page in EXT.glob("*.html"):
            text = page.read_text(encoding="utf-8")
            self.assertNotRegex(text, r'(?i)(?:src|href)\s*=\s*["\']https?://', page.name)
        for css in EXT.glob("*.css"):
            text = css.read_text(encoding="utf-8")
            self.assertNotRegex(text, r"(?i)@import|url\(\s*['\"]?https?://", css.name)


if __name__ == "__main__":
    unittest.main()
