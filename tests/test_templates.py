"""Проверка JSON-шаблонов Waybar и .desktop реестра приложений kOS."""

from __future__ import annotations

import json
import re
import shlex
import unittest
from pathlib import Path

import common

APP_ID_RE = re.compile(r"^[A-Za-z0-9_-]+$")
KEY_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_-]*(?:\[(?:ru|en)\])?$")
WORKSPACE_RE = re.compile(r"^\d+:[A-Za-z0-9_-]+$")
TOKEN_RE = re.compile(r"@[A-Z][A-Z0-9_]*@")
HEX_COLOR_RE = re.compile(r"#[0-9a-fA-F]{6}\b")
USR_BIN_RE = re.compile(r"/usr/bin/[A-Za-z0-9._-]+")

TOP_MODULES_LEFT = ["custom/logo", "custom/termbox"]
TOP_MODULES_RIGHT = ["custom/lang", "custom/ip", "custom/volume", "custom/clock", "custom/power"]
DOCK_MODULES = [
    "custom/dock-term",
    "custom/dock-files",
    "custom/dock-web",
    "custom/dock-settings",
    "custom/dock-power",
]
SIDEBAR_MODULES = [
    "custom/festive-side",
    "custom/side-home",
    "custom/side-term",
    "custom/side-files",
    "custom/side-web",
    "custom/side-settings",
    "custom/side-solitaire",
    "custom/side-trash",
    "custom/side-doom",
]
PIXEL_MARKERS = ("custom/pin-", "custom/logo-icon", "custom/power-icon", "/usr/bin/kos-launch")


def parse_desktop(path: Path) -> dict[str, str]:
    text = path.read_text(encoding="utf-8")
    fields: dict[str, str] = {}
    in_entry = False
    for lineno, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if stripped.startswith("["):
            if stripped != "[Desktop Entry]":
                raise ValueError(f"строка {lineno}: неожиданная секция {stripped}")
            if in_entry:
                raise ValueError(f"строка {lineno}: повторная секция [Desktop Entry]")
            in_entry = True
            continue
        if not in_entry:
            raise ValueError(f"строка {lineno}: поле вне [Desktop Entry]")
        if "=" not in line:
            raise ValueError(f"строка {lineno}: нет '=' в строке {line!r}")
        key, value = line.split("=", 1)
        if key != key.strip() or not KEY_RE.match(key):
            raise ValueError(f"строка {lineno}: некорректный ключ {key!r}")
        if key in fields:
            raise ValueError(f"строка {lineno}: повторный ключ {key}")
        if value != value.strip():
            raise ValueError(f"строка {lineno}: пробелы по краям значения {key}")
        fields[key] = value
    if not in_entry:
        raise ValueError("нет секции [Desktop Entry]")
    return fields


def binary_exists(name: str) -> bool:
    for rootfs in ("rootfs-gfx", "rootfs"):
        if (common.ROOT / rootfs / "usr" / "bin" / name).is_file():
            return True
    return False


def load_waybar_translations() -> dict[str, str]:
    path = common.ROOT / "rootfs-gfx" / "usr" / "share" / "kos" / "i18n" / "waybar.tsv"
    translations: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) >= 2:
            translations[parts[0]] = parts[1]
    return translations


def load_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def module_lists(data: dict) -> dict[str, list[str]]:
    return {
        key: list(data.get(key, []))
        for key in ("modules-left", "modules-center", "modules-right")
    }


def listed_modules(data: dict) -> list[str]:
    return [
        module
        for key in ("modules-left", "modules-center", "modules-right")
        for module in data.get(key, [])
    ]


def defined_modules(data: dict) -> list[str]:
    return [key for key in data if key.startswith("custom/")]


def check_waybar_json(path: Path) -> None:
    raw = path.read_bytes()
    if b"\r" in raw:
        raise ValueError("CRLF в JSON-файле")
    data = json.loads(raw.decode("utf-8"))
    if not isinstance(data, dict) or not data:
        raise ValueError("ожидался непустой JSON-объект")
    for key in ("modules-left", "modules-center", "modules-right"):
        if key in data:
            value = data[key]
            if not isinstance(value, list) or not all(isinstance(item, str) and item for item in value):
                raise ValueError(f"{key} должен быть списком непустых строк")


class TestWaybarTemplates(unittest.TestCase):
    def test_template_json_files_are_valid(self) -> None:
        files = sorted(common.TEMPLATES_DIR.glob("*.json"))
        self.assertTrue(files, f"нет *.json в {common.TEMPLATES_DIR}")
        names = {path.name for path in files}
        self.assertIn("bottom.json", names)
        self.assertIn("sidebar.json", names)
        for path in files:
            with self.subTest(file=path.name):
                try:
                    check_waybar_json(path)
                except (ValueError, UnicodeDecodeError, json.JSONDecodeError) as exc:
                    self.fail(f"{path.name}: {exc}")

    def test_template_waybar_config_is_valid_json(self) -> None:
        path = common.TEMPLATES_DIR / "config"
        self.assertTrue(path.is_file(), f"нет {path}")
        try:
            check_waybar_json(path)
        except (ValueError, UnicodeDecodeError, json.JSONDecodeError) as exc:
            self.fail(f"{path.name}: {exc}")

    def test_installed_waybar_json_copies_are_valid(self) -> None:
        if not common.WAYBAR_RUNTIME_DIR.is_dir():
            self.skipTest("нет установленных копий waybar")
        files = sorted(common.WAYBAR_RUNTIME_DIR.glob("*.json"))
        self.assertTrue(files, f"нет *.json в {common.WAYBAR_RUNTIME_DIR}")
        for path in files:
            with self.subTest(file=path.name):
                try:
                    check_waybar_json(path)
                except (ValueError, UnicodeDecodeError, json.JSONDecodeError) as exc:
                    self.fail(f"{path.name}: {exc}")

    def test_old_waybar_module_layout(self) -> None:
        top = load_json(common.TEMPLATES_DIR / "config")
        self.assertEqual(top.get("position"), "top")
        self.assertEqual(top.get("height"), 32)
        self.assertEqual(top.get("spacing"), 0)
        self.assertEqual(top.get("modules-left"), TOP_MODULES_LEFT)
        self.assertEqual(top.get("modules-right"), TOP_MODULES_RIGHT)
        self.assertEqual(top.get("modules-center", []), [])

        bottom = load_json(common.TEMPLATES_DIR / "bottom.json")
        self.assertEqual(bottom.get("position"), "bottom")
        self.assertEqual(bottom.get("height"), 60)
        self.assertEqual(bottom.get("spacing"), 0)
        self.assertEqual(bottom.get("margin-bottom"), 16)
        self.assertEqual(bottom.get("modules-left"), [])
        self.assertEqual(bottom.get("modules-center"), DOCK_MODULES)
        self.assertEqual(bottom.get("modules-right"), ["custom/festive-dock", "custom/card"])
        card = bottom["custom/card"]
        self.assertIn("kOS", card["format"])
        self.assertIn("@T_CARD@", card["format"])
        self.assertEqual(card["on-click"], "kos-sidebar home")
        self.assertEqual(load_waybar_translations().get("card"), "Всё ещё кипяток.")

        sidebar = load_json(common.TEMPLATES_DIR / "sidebar.json")
        self.assertEqual(sidebar.get("position"), "left")
        self.assertEqual(sidebar.get("width"), 150)
        self.assertEqual(sidebar.get("spacing"), 0)
        self.assertIs(sidebar.get("exclusive"), False)
        self.assertEqual(sidebar.get("modules-left"), SIDEBAR_MODULES)
        self.assertEqual(sidebar.get("modules-center", []), [])
        self.assertEqual(sidebar.get("modules-right", []), [])

        for name in ("config", "bottom.json", "sidebar.json"):
            text = (common.TEMPLATES_DIR / name).read_text(encoding="utf-8")
            for marker in PIXEL_MARKERS:
                self.assertNotIn(marker, text, f"{name}: остался пиксельный маркер {marker!r}")

    def test_template_modules_are_consistent(self) -> None:
        for name in ("config", "bottom.json", "sidebar.json"):
            with self.subTest(file=name):
                data = load_json(common.TEMPLATES_DIR / name)
                listed = listed_modules(data)
                defined = defined_modules(data)
                self.assertEqual(len(listed), len(set(listed)), f"{name}: модуль указан дважды: {listed}")
                self.assertEqual(
                    sorted(listed),
                    sorted(defined),
                    f"{name}: modules-* и определения custom/* расходятся",
                )
                for module in defined:
                    spec = data[module]
                    self.assertIsInstance(spec, dict, f"{name}: {module} не JSON-объект")
                    if spec.get("return-type") == "json":
                        self.assertIn("exec", spec, f"{name}: у {module} с return-type=json нет exec")
                    else:
                        self.assertIn("format", spec, f"{name}: у {module} нет format")
                    if "format" in spec:
                        self.assertIsInstance(spec["format"], str, f"{name}: format у {module} не строка")
                        self.assertTrue(spec["format"].strip(), f"{name}: пустой format у {module}")
                    if "on-click" in spec:
                        self.assertTrue(spec["on-click"].strip(), f"{name}: пустой on-click у {module}")
                    if "exec" in spec:
                        self.assertTrue(
                            spec["exec"].startswith("/usr/bin/"),
                            f"{name}: exec у {module} не из /usr/bin",
                        )

    def test_template_css_matches_old_modules(self) -> None:
        css_by_name = {
            "style.css": (common.TEMPLATES_DIR / "style.css").read_text(encoding="utf-8"),
            "bottom.css": (common.TEMPLATES_DIR / "bottom.css").read_text(encoding="utf-8"),
            "sidebar.css": (common.TEMPLATES_DIR / "sidebar.css").read_text(encoding="utf-8"),
        }
        required_selectors = {
            "style.css": (
                "#custom-logo",
                "#custom-termbox",
                "#custom-lang",
                "#custom-ip",
                "#custom-volume",
                "#custom-clock",
                "#custom-power",
            ),
            "bottom.css": tuple(f"#{module.replace('custom/', 'custom-')}" for module in DOCK_MODULES)
            + ("#custom-card",),
            "sidebar.css": tuple(f"#{module.replace('custom/', 'custom-')}" for module in SIDEBAR_MODULES),
        }
        required_tokens = {
            "style.css": (
                "@BG@",
                "@TEXT@",
                "@BORDER@",
                "@TEXT_BRIGHT@",
                "@ACCENT@",
                "@PANEL@",
                "@ACCENT2@",
                "@BORDER_HI@",
                "@MUTED@",
            ),
            "bottom.css": ("@TEXT@", "@ACCENT@", "@PANEL@", "@BORDER@", "@ACCENT2@", "@MUTED@"),
            "sidebar.css": ("@MUTED@", "@TEXT_BRIGHT@", "@ACCENT@", "@ACCENT2@", "@PANEL@"),
        }
        for name, css in css_by_name.items():
            with self.subTest(file=name):
                for selector in required_selectors[name]:
                    self.assertIn(selector, css, f"{name}: нет стиля для {selector}")
                for token in required_tokens[name]:
                    self.assertIn(token, css, f"{name}: нет токена темы {token}")
                for marker in PIXEL_MARKERS:
                    selector = marker.replace("custom/", "#custom-")
                    self.assertNotIn(selector, css, f"{name}: остался пиксельный селектор {selector}")
                self.assertNotIn("kOS Pixel", css, f"{name}: остался пиксельный шрифт")
                self.assertNotIn("box-shadow", css, f"{name}: остался пиксельный box-shadow")
                self.assertNotIn("background-image", css, f"{name}: остались иконки через background-image")
                self.assertIsNone(
                    HEX_COLOR_RE.search(css),
                    f"{name}: в шаблоне жёстко задан цвет вместо @ТОКЕНА@",
                )
                self.assertIsNotNone(TOKEN_RE.search(css), f"{name}: шаблон не использует @ТОКЕНЫ@ темы")

    def test_installed_waybar_copies_match_rendered_templates(self) -> None:
        if not common.WAYBAR_RUNTIME_DIR.is_dir():
            self.skipTest("нет установленных копий waybar")
        template_names = sorted(p.name for p in common.TEMPLATES_DIR.iterdir() if p.is_file())
        installed_names = sorted(p.name for p in common.WAYBAR_RUNTIME_DIR.iterdir() if p.is_file())
        self.assertEqual(
            installed_names,
            template_names,
            "состав установленных копий waybar не совпадает с шаблонами",
        )
        for name in template_names:
            with self.subTest(file=name):
                template_text = (common.TEMPLATES_DIR / name).read_text(encoding="utf-8")
                installed_text = (common.WAYBAR_RUNTIME_DIR / name).read_text(encoding="utf-8")
                self.assertIsNone(
                    TOKEN_RE.search(installed_text),
                    f"{name}: нераскрытый @ТОКЕН@ в установленной копии",
                )
                expected = template_text.replace("@FESTIVE_GARLAND@", "")
                for key, value in load_waybar_translations().items():
                    expected = expected.replace("@T_%s@" % key.upper(), value)
                expected = TOKEN_RE.sub("#COLOR#", expected)
                actual = HEX_COLOR_RE.sub("#COLOR#", installed_text)
                self.assertEqual(actual, expected, f"{name}: установленная копия не соответствует шаблону")
                if name.endswith(".json"):
                    self.assertEqual(
                        module_lists(load_json(common.WAYBAR_RUNTIME_DIR / name)),
                        module_lists(load_json(common.TEMPLATES_DIR / name)),
                        f"{name}: модули установленной копии отличаются от шаблона",
                    )

    def test_waybar_template_commands_reference_existing_binaries(self) -> None:
        expected = {
            "kos-browser",
            "kos-cal-toggle",
            "kos-clock",
            "kos-doom",
            "kos-doom-side",
            "kos-festive",
            "kos-files-gui",
            "kos-ip",
            "kos-lang-menu",
            "kos-lang-status",
            "kos-layout-toggle",
            "kos-net",
            "kos-power",
            "kos-salute",
            "kos-settings",
            "kos-side-solitaire",
            "kos-solitaire",
            "kos-term",
            "kos-volume",
            "kos-volume-menu",
        }
        referenced: set[str] = set()
        for name in ("config", "bottom.json", "sidebar.json"):
            text = (common.TEMPLATES_DIR / name).read_text(encoding="utf-8")
            for token in USR_BIN_RE.findall(text):
                binary = Path(token).name
                referenced.add(binary)
                with self.subTest(file=name, binary=binary):
                    self.assertTrue(
                        binary_exists(binary),
                        f"{name}: ссылка на несуществующий {token}",
                    )
        self.assertEqual(referenced, expected, "набор исполняемых файлов в шаблонах waybar изменился")

    def test_active_interface_uses_terminal_widgets_not_pixel_apps(self) -> None:
        root = common.ROOT
        sway_path = root / "rootfs-gfx" / "etc" / "kos" / "sway" / "config"
        sway = sway_path.read_text(encoding="utf-8")
        for expected in (
            "/usr/bin/kos-dash",
            "/usr/bin/kos-fetch",
            "/usr/bin/kos-sys",
            "/usr/bin/kos-menu-toggle",
            "/usr/bin/kos-arrange",
        ):
            self.assertIn(expected, sway, f"sway config не запускает штатный {expected}")

        pixel_apps = (
            "/usr/bin/kos-settings-pixel",
            "/usr/bin/kos-cal-pixel",
            "/usr/bin/kos-shortcuts",
            "/usr/bin/kos-launch",
        )
        active_files = [sway_path]
        for folder in (
            root / "rootfs-gfx" / "etc" / "kos" / "templates" / "waybar",
            root / "rootfs-gfx" / "etc" / "kos" / "waybar",
            root / "rootfs-gfx" / "etc" / "xdg" / "foot",
        ):
            if folder.is_dir():
                active_files.extend(sorted(path for path in folder.iterdir() if path.is_file()))
        for path in active_files:
            text = path.read_text(encoding="utf-8")
            rel = path.relative_to(root).as_posix()
            for marker in pixel_apps:
                self.assertNotIn(marker, text, f"{rel}: экспериментальный слой запущен по умолчанию ({marker})")
            for line in text.splitlines():
                if "/usr/bin/kos-desktop" in line:
                    self.assertIn(
                        "/usr/bin/kos-desktop --band",
                        line,
                        f"{rel}: kos-desktop запускается только полосой ярлыков --band",
                    )


class TestDesktopApps(unittest.TestCase):
    def test_desktop_files_are_valid(self) -> None:
        files = sorted(common.APPS_DIR.glob("*.desktop"))
        self.assertTrue(files, f"нет *.desktop в {common.APPS_DIR}")
        for path in files:
            with self.subTest(file=path.name):
                raw = path.read_bytes()
                self.assertNotIn(b"\r", raw, f"{path.name}: CRLF в .desktop")
                self.assertFalse(raw.startswith(b"\xef\xbb\xbf"), f"{path.name}: UTF-8 BOM")
                self.assertRegex(path.stem, APP_ID_RE, f"{path.name}: некорректный id приложения")
                try:
                    fields = parse_desktop(path)
                except (ValueError, UnicodeDecodeError) as exc:
                    self.fail(f"{path.name}: {exc}")

                for key in ("Name", "Exec", "Icon", "Category"):
                    self.assertIn(key, fields, f"{path.name}: нет поля {key}")
                    self.assertTrue(fields[key].strip(), f"{path.name}: пустое поле {key}")

                icon = fields["Icon"]
                self.assertRegex(icon, APP_ID_RE, f"{path.name}: некорректное имя иконки {icon!r}")
                icon_file = common.ICONS_DIR / "32" / f"{icon}.xpm"
                self.assertTrue(icon_file.is_file(), f"{path.name}: нет иконки {icon_file}")

                try:
                    tokens = shlex.split(fields["Exec"])
                except ValueError as exc:
                    self.fail(f"{path.name}: не разобрать Exec: {exc}")
                self.assertTrue(tokens, f"{path.name}: пустой Exec")
                self.assertTrue(tokens[0].startswith("/usr/bin/"), f"{path.name}: Exec не из /usr/bin: {tokens[0]}")
                for token in tokens:
                    if token.startswith("/usr/bin/"):
                        name = Path(token).name
                        self.assertTrue(
                            binary_exists(name),
                            f"{path.name}: Exec ссылается на несуществующий {token}",
                        )

                if "Workspace" in fields:
                    self.assertRegex(fields["Workspace"], WORKSPACE_RE, f"{path.name}: Workspace")
                if "Hidden" in fields:
                    self.assertIn(fields["Hidden"], {"true", "false", "1", "0", "yes", "no"}, f"{path.name}: Hidden")
                if "Requires" in fields:
                    self.assertRegex(fields["Requires"], APP_ID_RE, f"{path.name}: Requires")

    def test_default_shortcut_apps_exist_and_are_visible(self) -> None:
        for item in common.DEFAULT_TASKBAR.split(","):
            app_id = item[len("app:"):] if item.startswith("app:") else item
            path = common.APPS_DIR / f"{app_id}.desktop"
            with self.subTest(app=app_id):
                self.assertTrue(path.is_file(), f"нет {path.name} для ярлыка по умолчанию")
                fields = parse_desktop(path)
                self.assertNotIn(fields.get("Hidden", ""), {"true", "1", "yes"})
                self.assertEqual(fields.get("Requires", ""), "")

    def test_desktop_workspaces_exist_in_sway_config(self) -> None:
        sway = (common.ROOT / "rootfs-gfx" / "etc" / "kos" / "sway" / "config").read_text(encoding="utf-8")
        workspaces = set(re.findall(r"^set \$ws\d+\s+(\S+)\s*$", sway, flags=re.MULTILINE))
        self.assertTrue(workspaces, "в sway config не найдено описание рабочих столов")
        files = sorted(common.APPS_DIR.glob("*.desktop"))
        self.assertTrue(files, f"нет *.desktop в {common.APPS_DIR}")
        for path in files:
            with self.subTest(file=path.name):
                fields = parse_desktop(path)
                if "Workspace" in fields:
                    self.assertIn(
                        fields["Workspace"],
                        workspaces,
                        f"{path.name}: рабочий стол {fields['Workspace']} не описан в sway config",
                    )


if __name__ == "__main__":
    unittest.main()
