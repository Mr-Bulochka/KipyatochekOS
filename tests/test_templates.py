"""Проверка JSON-шаблонов Waybar и .desktop реестра приложений kOS."""

from __future__ import annotations

import json
import re
import shlex
import unittest
from pathlib import Path

import common

APP_ID_RE = re.compile(r"^[A-Za-z0-9_-]+$")
KEY_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_-]*$")
WORKSPACE_RE = re.compile(r"^\d+:[A-Za-z0-9_-]+$")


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


if __name__ == "__main__":
    unittest.main()
