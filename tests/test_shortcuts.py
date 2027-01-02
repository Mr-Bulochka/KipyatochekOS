"""Тесты kos-shortcuts: render нижнего таскбара и ярлыки из конфигурации."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

import common


def write_bytes(path: Path, text: str | bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(text, str):
        text = text.encode("utf-8")
    path.write_bytes(text)


def make_app(apps_dir: Path, app_id: str, **fields: str) -> None:
    lines = ["[Desktop Entry]", *(f"{key}={value}" for key, value in fields.items())]
    write_bytes(apps_dir / f"{app_id}.desktop", "\n".join(lines) + "\n")


def make_fixture_apps(tmp: Path) -> Path:
    apps = tmp / "apps"
    apps.mkdir(parents=True, exist_ok=True)
    make_app(apps, "alpha", Name="Alpha App", Exec="/usr/bin/alpha", Icon="term", Category="Тест", Workspace="2:term")
    make_app(apps, "beta", Name='Beta "Quoted" \\ App', Exec="/usr/bin/beta", Icon="files", Category="Тест")
    make_app(apps, "hidden", Name="Hidden App", Exec="/usr/bin/hidden", Icon="term", Category="Тест", Hidden="true")
    make_app(apps, "requires", Name="Requires App", Exec="/usr/bin/requires", Icon="term", Category="Тест", Requires="feature")
    make_app(apps, "missing-icon", Name="Missing Icon", Exec="/usr/bin/x", Icon="no-such-icon", Category="Тест")
    make_app(apps, "no-icon", Name="No Icon Field", Exec="/usr/bin/x", Category="Тест")
    make_app(apps, "no-name", Exec="/usr/bin/x", Icon="term", Category="Тест")
    return apps


def sh_quote(value: str) -> str:
    return "'" + value.replace("'", "'\\''") + "'"


def assert_pin(
    case: unittest.TestCase,
    data: dict,
    index: int,
    *,
    tooltip: str,
    icon_path: str,
    click: str,
    css: str | None = None,
) -> None:
    key = f"custom/pin-{index}"
    case.assertIn(key, data, f"в bottom.json нет модуля {key}")
    pin = data[key]
    case.assertEqual(pin.get("format"), " ", key)
    case.assertEqual(pin.get("tooltip"), tooltip, key)
    case.assertEqual(pin.get("on-click"), click, key)
    if css is not None:
        case.assertIn(f"#custom-pin-{index} {{", css, f"в bottom.css нет стиля #custom-pin-{index}")
        case.assertIn(
            f'background-image: url("file://{icon_path}");',
            css,
            f"в bottom.css нет иконки {icon_path} для #custom-pin-{index}",
        )


class ShortcutsEnv:
    """Изолированное окружение KOS_* для kos-shortcuts."""

    def __init__(self, tmp: Path, apps_dir: Path | None = None, icons_dir: Path | None = None):
        self.tmp = tmp
        self.run_dir = tmp / "run"
        self.theme_dir = tmp / "theme"
        self.out_dir = tmp / "out"
        self.conf = self.run_dir / "kos-shortcuts.conf"
        self.run_dir.mkdir(parents=True, exist_ok=True)
        self.theme_dir.mkdir(parents=True, exist_ok=True)
        self.apps_dir = apps_dir if apps_dir is not None else common.APPS_DIR
        self.icons_dir = icons_dir if icons_dir is not None else common.ICONS_DIR
        self.apps_env = self._env_path(self.apps_dir)
        self.icons_env = self._env_path(self.icons_dir)
        self.env = common.clean_env(
            KOS_SHORTCUTS_NO_RELOAD="1",
            KOS_APPS_DIR=self.apps_env,
            KOS_ICONS_DIR=self.icons_env,
            KOS_RUN_DIR=self.run_dir.as_posix(),
            KOS_THEME_RUN=self.theme_dir.as_posix(),
            KOS_SHORTCUTS_USER=self.conf.as_posix(),
        )

    @staticmethod
    def _env_path(path: Path) -> str:
        resolved = path.resolve()
        try:
            return resolved.relative_to(common.ROOT.resolve()).as_posix()
        except ValueError:
            return resolved.as_posix()

    def run(self, *args: str, env: dict[str, str] | None = None):
        return common.run_shortcuts(list(args), env if env is not None else self.env)

    def write_conf(self, text: str, *, crlf: bool = False) -> None:
        if crlf:
            text = text.replace("\r\n", "\n").replace("\n", "\r\n")
        write_bytes(self.conf, text)

    def read_conf(self) -> str:
        return self.conf.read_text(encoding="utf-8")

    def conf_values(self) -> dict[str, str]:
        values: dict[str, str] = {}
        for line in self.read_conf().splitlines():
            if line.startswith("taskbar="):
                values["taskbar"] = line.split("=", 1)[1]
            elif line.startswith("desktop="):
                values["desktop"] = line.split("=", 1)[1]
        return values

    def bottom_json(self, out_dir: Path | None = None) -> dict:
        target = out_dir if out_dir is not None else self.out_dir
        return json.loads((target / "bottom.json").read_text(encoding="utf-8"))

    def bottom_css(self, out_dir: Path | None = None) -> str:
        target = out_dir if out_dir is not None else self.out_dir
        return (target / "bottom.css").read_text(encoding="utf-8")


class TestShortcutsRender(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="kos-tests-")
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)
        self.ctx = ShortcutsEnv(self.tmp)

    def make_fixture_ctx(self, name: str, *, custom_icons: bool = False) -> tuple[ShortcutsEnv, Path, Path]:
        fixture_tmp = self.tmp / name
        fixture_tmp.mkdir(parents=True, exist_ok=True)
        apps = make_fixture_apps(fixture_tmp)
        icons = None
        if custom_icons:
            icons = fixture_tmp / "icons"
            write_bytes(icons / "32" / "app.xpm", "/* XPM */")
            write_bytes(icons / "32" / "term.xpm", "/* XPM */")
        return ShortcutsEnv(fixture_tmp, apps_dir=apps, icons_dir=icons), fixture_tmp, apps

    def test_render_default_taskbar_from_repo_apps(self) -> None:
        res = self.ctx.run("render", self.ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(sorted(p.name for p in self.ctx.out_dir.iterdir()), ["bottom.css", "bottom.json"])

        data = self.ctx.bottom_json()
        self.assertEqual(data["layer"], "top")
        self.assertEqual(data["position"], "bottom")
        self.assertEqual(data["height"], 56)
        self.assertEqual(data["spacing"], 6)
        self.assertEqual(data["modules-left"], ["custom/pin-menu"])
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 5)])
        self.assertEqual(data["modules-right"], ["custom/card"])

        menu = data["custom/pin-menu"]
        self.assertEqual(menu["format"], " ")
        self.assertEqual(menu["tooltip"], "Меню kOS")
        self.assertEqual(menu["on-click"], "/usr/bin/kos-menu-toggle")

        expected = [
            ("Терминал", "term", "/usr/bin/kos-launch term"),
            ("Файлы", "files", "/usr/bin/kos-launch files"),
            ("Браузер", "web", "/usr/bin/kos-launch web"),
            ("Настройки", "settings", "/usr/bin/kos-launch settings"),
        ]
        for index, (tooltip, icon, click) in enumerate(expected, 1):
            assert_pin(
                self,
                data,
                index,
                tooltip=tooltip,
                icon_path=f"{self.ctx.icons_env}/32/{icon}.xpm",
                click=click,
                css=self.ctx.bottom_css(),
            )

        card = data["custom/card"]
        self.assertIs(card["tooltip"], False)
        self.assertEqual(card["on-click"], "kos-sidebar home")
        self.assertIn("<span foreground='#f1e8dd'>kOS</span>", card["format"])
        self.assertIn("<span foreground='#a6927e'>Всё ещё кипяток.</span>", card["format"])

        css = self.ctx.bottom_css()
        for needle in (
            "window#waybar",
            "background: #1a110b;",
            "color: #eadccb;",
            "border-top: 2px solid #3a2819;",
            "#custom-pin-menu {",
            f'background-image: url("file://{self.ctx.icons_env}/32/cup.xpm");',
            "background-color: #2a1d13;",
            "border-color: #583f2a;",
            "#custom-card",
            "color: #a6927e;",
            "box-shadow: 2px 2px 0 #080503;",
        ):
            self.assertIn(needle, css)
        self.assertNotIn("@", css)

    def test_render_default_output_dir_uses_run_dir(self) -> None:
        res = self.ctx.run("render")
        self.assertEqual(res.returncode, 0, res.stderr)
        waybar = self.ctx.run_dir / "waybar"
        self.assertEqual(sorted(p.name for p in waybar.iterdir()), ["bottom.css", "bottom.json"])
        data = self.ctx.bottom_json(waybar)
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 5)])

    def test_render_empty_taskbar_is_valid_json(self) -> None:
        self.ctx.write_conf("taskbar=\ndesktop=app:term\n")
        res = self.ctx.run("render", self.ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = self.ctx.bottom_json()
        self.assertEqual(data["modules-center"], [])
        self.assertNotIn("custom/pin-1", data)
        self.assertEqual(data["modules-left"], ["custom/pin-menu"])
        self.assertIn("window#waybar", self.ctx.bottom_css())
        self.assertEqual(sorted(p.name for p in self.ctx.out_dir.iterdir()), ["bottom.css", "bottom.json"])

    def test_render_theme_env_override(self) -> None:
        theme = self.ctx.theme_dir / "theme.env"
        write_bytes(
            theme,
            "\n".join(
                [
                    "KOS_BG=#010101",
                    "KOS_BG_DEEP=#020202",
                    "KOS_PANEL=#030303",
                    "KOS_PANEL_ALT=#040404",
                    "KOS_BORDER=#050505",
                    "KOS_BORDER_HI=#060606",
                    "KOS_ACCENT=#070707",
                    "KOS_ACCENT2=#080808",
                    "KOS_TEXT=#090909",
                    "KOS_TEXT_BRIGHT=#0a0a0a",
                    "KOS_MUTED=#0b0b0b",
                    "KOS_DIM=#0c0c0c",
                    "KOS_URGENT=#0d0d0d",
                ]
            )
            + "\n",
        )
        res = self.ctx.run("render", self.ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        css = self.ctx.bottom_css()
        for needle in (
            "background: #030303;",
            "color: #090909;",
            "border-top: 2px solid #050505;",
            "background-color: #040404;",
            "border-color: #060606;",
            "color: #0b0b0b;",
            "box-shadow: 2px 2px 0 #020202;",
        ):
            self.assertIn(needle, css)
        self.assertNotIn("#1a110b", css)
        fmt = self.ctx.bottom_json()["custom/card"]["format"]
        self.assertIn("#0a0a0a", fmt)
        self.assertIn("#0b0b0b", fmt)
        self.assertNotIn("#f1e8dd", fmt)

    def test_render_theme_env_falls_back_to_run_dir(self) -> None:
        write_bytes(
            self.ctx.run_dir / "theme.env",
            "KOS_PANEL=#112233\nKOS_TEXT=#445566\nKOS_TEXT_BRIGHT=#778899\nKOS_MUTED=#aabbcc\n",
        )
        env = dict(self.ctx.env)
        env.pop("KOS_THEME_RUN", None)
        res = self.ctx.run("render", self.ctx.out_dir.as_posix(), env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        css = self.ctx.bottom_css()
        self.assertIn("background: #112233;", css)
        self.assertIn("color: #445566;", css)
        self.assertIn("border-top: 2px solid #3a2819;", css)
        fmt = self.ctx.bottom_json()["custom/card"]["format"]
        self.assertIn("#778899", fmt)
        self.assertIn("#aabbcc", fmt)

    def test_render_filters_orders_and_escapes_items(self) -> None:
        ctx, tmp, _ = self.make_fixture_ctx("filter-fixture")
        docs = tmp / "Docs Folder"
        docs.mkdir()
        note = tmp / "it's a note.txt"
        write_bytes(note, "note")
        photo = tmp / "photo.PNG"
        write_bytes(photo, "png")
        blob = tmp / "data.bin"
        write_bytes(blob, "bin")
        raw_dir = tmp / "Raw Dir"
        raw_dir.mkdir()
        no_dir = tmp / "no-such-dir"
        no_file = tmp / "no-such-file.txt"

        ctx.write_conf(
            "# comment\n\n"
            f"taskbar=app:alpha, app:alpha ,app:beta, bad id,app:missing,app:hidden,app:requires,"
            f"dir:{no_dir.as_posix()},file:{no_file.as_posix()},dir:{docs.as_posix()},"
            f"file:{note.as_posix()},{photo.as_posix()},{raw_dir.as_posix()},file:{blob.as_posix()}\n"
            "desktop=app:beta\n"
        )
        res = ctx.run("render", ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = ctx.bottom_json()
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 8)])
        self.assertEqual(sorted(p.name for p in ctx.out_dir.iterdir()), ["bottom.css", "bottom.json"])

        expected = [
            ("Alpha App", "term", "/usr/bin/kos-launch alpha"),
            ('Beta "Quoted" \\ App', "files", "/usr/bin/kos-launch beta"),
            ("Docs Folder", "folder", f"/usr/bin/kos-open -- {sh_quote(docs.as_posix())}"),
            ("it's a note.txt", "file-text", f"/usr/bin/kos-open -- {sh_quote(note.as_posix())}"),
            ("photo.PNG", "file-image", f"/usr/bin/kos-open -- {sh_quote(photo.as_posix())}"),
            ("Raw Dir", "folder", f"/usr/bin/kos-open -- {sh_quote(raw_dir.as_posix())}"),
            ("data.bin", "file", f"/usr/bin/kos-open -- {sh_quote(blob.as_posix())}"),
        ]
        for index, (tooltip, icon, click) in enumerate(expected, 1):
            assert_pin(
                self,
                data,
                index,
                tooltip=tooltip,
                icon_path=f"{ctx.icons_env}/32/{icon}.xpm",
                click=click,
                css=ctx.bottom_css(),
            )

    def test_render_requires_flag_toggles_visibility(self) -> None:
        ctx, _, _ = self.make_fixture_ctx("requires-fixture")
        write_bytes(ctx.run_dir / "feature", "on\n")
        ctx.write_conf("taskbar=app:requires\ndesktop=app:alpha\n")
        res = ctx.run("render", ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = ctx.bottom_json()
        self.assertEqual(data["modules-center"], ["custom/pin-1"])
        self.assertEqual(data["custom/pin-1"]["tooltip"], "Requires App")

        write_bytes(ctx.run_dir / "feature", "off\n")
        res = ctx.run("render", ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(ctx.bottom_json()["modules-center"], [])

    def test_render_icon_fallbacks_with_custom_icons_dir(self) -> None:
        ctx, tmp, _ = self.make_fixture_ctx("icons-fixture", custom_icons=True)
        docs = tmp / "Docs"
        docs.mkdir()
        note = tmp / "note.txt"
        write_bytes(note, "x")
        ctx.write_conf(
            f"taskbar=app:alpha,app:missing-icon,app:no-icon,app:no-name,"
            f"dir:{docs.as_posix()},file:{note.as_posix()}\n"
        )
        res = ctx.run("render", ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = ctx.bottom_json()
        expected = [
            ("Alpha App", "term", "/usr/bin/kos-launch alpha"),
            ("Missing Icon", "app", "/usr/bin/kos-launch missing-icon"),
            ("No Icon Field", "app", "/usr/bin/kos-launch no-icon"),
            ("no-name", "term", "/usr/bin/kos-launch no-name"),
            ("Docs", "app", f"/usr/bin/kos-open -- {sh_quote(docs.as_posix())}"),
            ("note.txt", "app", f"/usr/bin/kos-open -- {sh_quote(note.as_posix())}"),
        ]
        for index, (tooltip, icon, click) in enumerate(expected, 1):
            assert_pin(
                self,
                data,
                index,
                tooltip=tooltip,
                icon_path=f"{ctx.icons_env}/32/{icon}.xpm",
                click=click,
                css=ctx.bottom_css(),
            )

    def test_render_invalid_output_dir_fails(self) -> None:
        blocker = self.tmp / "blocker"
        write_bytes(blocker, "not a directory")
        res = self.ctx.run("render", (blocker / "sub").as_posix())
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("Не удалось создать каталог", res.stderr)


class TestShortcutsConfig(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="kos-tests-")
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)
        self.ctx = ShortcutsEnv(self.tmp)

    def test_defaults_without_conf(self) -> None:
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), common.DEFAULT_TASKBAR)
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), common.DEFAULT_DESKTOP)
        self.assertFalse(self.ctx.conf.exists())

    def test_add_taskbar_updates_conf_and_bottom(self) -> None:
        res = self.ctx.run("add", "taskbar", "menu")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (taskbar): Меню", res.stdout)
        self.assertEqual(
            self.ctx.conf_values(),
            {"taskbar": common.DEFAULT_TASKBAR + ",app:menu", "desktop": common.DEFAULT_DESKTOP},
        )
        waybar = self.ctx.run_dir / "waybar"
        data = self.ctx.bottom_json(waybar)
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 6)])
        assert_pin(
            self,
            data,
            5,
            tooltip="Меню",
            icon_path=f"{self.ctx.icons_env}/32/cup.xpm",
            click="/usr/bin/kos-launch menu",
            css=self.ctx.bottom_css(waybar),
        )

    def test_toggle_taskbar_updates_conf_and_bottom(self) -> None:
        res = self.ctx.run("toggle", "taskbar", "menu")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (taskbar): Меню", res.stdout)
        self.assertEqual(self.ctx.conf_values()["taskbar"], common.DEFAULT_TASKBAR + ",app:menu")
        waybar = self.ctx.run_dir / "waybar"
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 5)

        res = self.ctx.run("toggle", "taskbar", "menu")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Откреплено (taskbar): Меню", res.stdout)
        self.assertEqual(self.ctx.conf_values()["taskbar"], common.DEFAULT_TASKBAR)
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

    def test_add_desktop_updates_conf_only(self) -> None:
        res = self.ctx.run("add", "desktop", "menu")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (desktop): Меню", res.stdout)
        self.assertEqual(
            self.ctx.conf_values(),
            {"taskbar": common.DEFAULT_TASKBAR, "desktop": common.DEFAULT_DESKTOP + ",app:menu"},
        )
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), common.DEFAULT_DESKTOP + ",app:menu")
        waybar = self.ctx.run_dir / "waybar"
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

    def test_toggle_and_remove_desktop_updates_conf_only(self) -> None:
        res = self.ctx.run("toggle", "desktop", "web")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Откреплено (desktop): Браузер", res.stdout)
        self.assertEqual(self.ctx.conf_values()["desktop"], "app:term,app:files,app:settings")
        waybar = self.ctx.run_dir / "waybar"
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

        res = self.ctx.run("remove", "desktop", "files")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Откреплено (desktop): Файлы", res.stdout)
        self.assertEqual(self.ctx.conf_values()["desktop"], "app:term,app:settings")
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), "app:term,app:settings")
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

    def test_add_dir_and_file_to_desktop(self) -> None:
        docs = self.tmp / "Docs Folder"
        docs.mkdir()
        note = self.tmp / "it's a note.txt"
        write_bytes(note, "note")
        waybar = self.ctx.run_dir / "waybar"

        res = self.ctx.run("add", "desktop", docs.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (desktop): Docs Folder", res.stdout)
        self.assertEqual(
            self.ctx.conf_values()["desktop"],
            common.DEFAULT_DESKTOP + f",dir:{docs.as_posix()}",
        )
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

        res = self.ctx.run("add", "desktop", note.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (desktop): it's a note.txt", res.stdout)
        self.assertEqual(
            self.ctx.conf_values()["desktop"],
            common.DEFAULT_DESKTOP + f",dir:{docs.as_posix()},file:{note.as_posix()}",
        )
        self.assertEqual(
            self.ctx.run("get", "desktop").stdout.strip(),
            common.DEFAULT_DESKTOP + f",dir:{docs.as_posix()},file:{note.as_posix()}",
        )
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 4)

    def test_add_dir_and_file_to_taskbar(self) -> None:
        docs = self.tmp / "Docs Folder"
        docs.mkdir()
        note = self.tmp / "it's a note.txt"
        write_bytes(note, "note")
        waybar = self.ctx.run_dir / "waybar"

        res = self.ctx.run("add", "taskbar", docs.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (taskbar): Docs Folder", res.stdout)
        data = self.ctx.bottom_json(waybar)
        self.assertEqual(len(data["modules-center"]), 5)
        assert_pin(
            self,
            data,
            5,
            tooltip="Docs Folder",
            icon_path=f"{self.ctx.icons_env}/32/folder.xpm",
            click=f"/usr/bin/kos-open -- {sh_quote(docs.as_posix())}",
            css=self.ctx.bottom_css(waybar),
        )

        res = self.ctx.run("add", "taskbar", note.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = self.ctx.bottom_json(waybar)
        self.assertEqual(len(data["modules-center"]), 6)
        assert_pin(
            self,
            data,
            6,
            tooltip="it's a note.txt",
            icon_path=f"{self.ctx.icons_env}/32/file-text.xpm",
            click=f"/usr/bin/kos-open -- {sh_quote(note.as_posix())}",
            css=self.ctx.bottom_css(waybar),
        )

    def test_add_duplicate_shortcut_is_ignored(self) -> None:
        docs = self.tmp / "Docs"
        docs.mkdir()
        self.ctx.write_conf(
            f"taskbar={common.DEFAULT_TASKBAR},dir:{docs.as_posix()}\ndesktop={common.DEFAULT_DESKTOP}\n"
        )
        res = self.ctx.run("add", "taskbar", docs.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Закреплено (taskbar): Docs", res.stdout)
        self.assertEqual(
            self.ctx.conf_values()["taskbar"],
            common.DEFAULT_TASKBAR + f",dir:{docs.as_posix()}",
        )
        waybar = self.ctx.run_dir / "waybar"
        self.assertEqual(len(self.ctx.bottom_json(waybar)["modules-center"]), 5)

    def test_add_rejects_unavailable_missing_and_bad_args(self) -> None:
        res = self.ctx.run("add", "taskbar", "games")
        self.assertEqual(res.returncode, 1)
        self.assertIn("Сейчас недоступно", res.stderr)
        self.assertFalse(self.ctx.conf.exists())

        res = self.ctx.run("add", "desktop", "app:games")
        self.assertEqual(res.returncode, 1)
        self.assertIn("Сейчас недоступно", res.stderr)

        res = self.ctx.run("add", "taskbar", "nope")
        self.assertEqual(res.returncode, 1)
        self.assertIn("Не найдено", res.stderr)

        res = self.ctx.run("add", "taskbar", "")
        self.assertEqual(res.returncode, 2)
        self.assertIn("Что закрепить", res.stderr)

        res = self.ctx.run("add", "nowhere", "menu")
        self.assertEqual(res.returncode, 2)
        self.assertIn("Куда: taskbar или desktop", res.stderr)

        res = self.ctx.run("get", "bogus")
        self.assertEqual(res.returncode, 2)
        self.assertIn("Использование", res.stderr)

        res = self.ctx.run("bogus-command")
        self.assertEqual(res.returncode, 2)
        self.assertIn("неизвестная команда", res.stderr)
        self.assertFalse(self.ctx.conf.exists())

    def test_reset_restores_defaults_and_renders(self) -> None:
        self.ctx.write_conf("taskbar=app:menu\ndesktop=app:menu\n")
        res = self.ctx.run("reset")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("сброшены", res.stdout)
        self.assertEqual(
            self.ctx.conf_values(),
            {"taskbar": common.DEFAULT_TASKBAR, "desktop": common.DEFAULT_DESKTOP},
        )
        waybar = self.ctx.run_dir / "waybar"
        data = self.ctx.bottom_json(waybar)
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 5)])
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), common.DEFAULT_TASKBAR)
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), common.DEFAULT_DESKTOP)

    def test_conf_custom_filtering_renders_and_handles_crlf(self) -> None:
        docs = self.tmp / "Docs"
        docs.mkdir()
        note = self.tmp / "note.txt"
        write_bytes(note, "x")
        conf = (
            "# комментарий\n\n"
            f"  taskbar = app:term, app:menu , app:term, app:games, app:missing, "
            f"dir:{docs.as_posix()}, file:{note.as_posix()}\n"
            f"desktop=app:files, dir:{docs.as_posix()}, file:{note.as_posix()}, app:term\n"
            "unknown=ignored\n"
        )
        self.ctx.write_conf(conf, crlf=True)
        self.assertEqual(
            self.ctx.run("get", "taskbar").stdout.strip(),
            f"app:term,app:menu,dir:{docs.as_posix()},file:{note.as_posix()}",
        )
        self.assertEqual(
            self.ctx.run("get", "desktop").stdout.strip(),
            f"app:files,dir:{docs.as_posix()},file:{note.as_posix()},app:term",
        )
        res = self.ctx.run("render", self.ctx.out_dir.as_posix())
        self.assertEqual(res.returncode, 0, res.stderr)
        data = self.ctx.bottom_json()
        self.assertEqual(data["modules-center"], [f"custom/pin-{i}" for i in range(1, 5)])
        self.assertEqual(
            [data[f"custom/pin-{i}"]["tooltip"] for i in range(1, 5)],
            ["Терминал", "Меню", "Docs", "note.txt"],
        )

    def test_conf_missing_keys_use_defaults(self) -> None:
        self.ctx.write_conf("taskbar=app:menu\n")
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), "app:menu")
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), common.DEFAULT_DESKTOP)

        self.ctx.write_conf("desktop=app:menu\n")
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), common.DEFAULT_TASKBAR)
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), "app:menu")

    def test_conf_duplicate_keys_empty_and_comments(self) -> None:
        self.ctx.write_conf("taskbar=app:term\ntaskbar=app:menu\n")
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), "app:menu")

        self.ctx.write_conf("taskbar=\ndesktop=\n")
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), "")
        self.assertEqual(self.ctx.run("get", "desktop").stdout.strip(), "")

        self.ctx.write_conf("# taskbar=app:menu\n\n")
        self.assertEqual(self.ctx.run("get", "taskbar").stdout.strip(), common.DEFAULT_TASKBAR)

    def test_icon_and_name_commands(self) -> None:
        docs = self.tmp / "Docs Folder"
        docs.mkdir()
        note = self.tmp / "it's a note.txt"
        write_bytes(note, "x")
        photo = self.tmp / "photo.PNG"
        write_bytes(photo, "x")
        blob = self.tmp / "data.bin"
        write_bytes(blob, "x")
        noext = self.tmp / "README"
        write_bytes(noext, "x")

        cases = [
            (("icon", "app:term"), "term"),
            (("name", "app:term"), "Терминал"),
            (("icon", "app:menu"), "cup"),
            (("name", "app:menu"), "Меню"),
            (("icon", f"dir:{docs.as_posix()}"), "folder"),
            (("name", f"dir:{docs.as_posix()}"), "Docs Folder"),
            (("icon", f"file:{note.as_posix()}"), "file-text"),
            (("name", f"file:{note.as_posix()}"), "it's a note.txt"),
            (("icon", f"file:{photo.as_posix()}"), "file-image"),
            (("icon", f"file:{blob.as_posix()}"), "file"),
            (("icon", f"file:{noext.as_posix()}"), "file"),
        ]
        for args, expected in cases:
            with self.subTest(args=args):
                res = self.ctx.run(*args)
                self.assertEqual(res.returncode, 0, res.stderr)
                self.assertEqual(res.stdout.strip(), expected)

        fixture_tmp = self.tmp / "icon-fixture"
        fixture_tmp.mkdir()
        apps = make_fixture_apps(fixture_tmp)
        fctx = ShortcutsEnv(fixture_tmp, apps_dir=apps)
        fallback_cases = [
            (("icon", "app:missing-icon"), "app"),
            (("icon", "app:no-icon"), "app"),
            (("icon", "app:no-name"), "term"),
            (("name", "app:no-name"), "no-name"),
            (("icon", "nope"), "app"),
            (("name", "nope"), "nope"),
        ]
        for args, expected in fallback_cases:
            with self.subTest(args=args):
                res = fctx.run(*args)
                self.assertEqual(res.returncode, 0, res.stderr)
                self.assertEqual(res.stdout.strip(), expected)

    def test_usage_help_and_unknown_command(self) -> None:
        res = self.ctx.run()
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("kos-shortcuts render", res.stdout)
        res = self.ctx.run("help")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("kos-shortcuts list", res.stdout)

    def test_list_reports_apps_and_flags(self) -> None:
        res = self.ctx.run("list")
        self.assertEqual(res.returncode, 0, res.stderr)
        lines = [line for line in res.stdout.splitlines() if line.strip()]
        self.assertTrue(
            lines,
            "kos-shortcuts list не вывел приложения (проверьте разворачивание *.desktop в cmd_list)",
        )
        rows = {}
        for line in lines:
            parts = line.split("|")
            self.assertEqual(len(parts), 5, line)
            rows[parts[0]] = parts
        expected_visible = {
            "files": ("Файлы", "files", "1", "1"),
            "install": ("Установка", "install", "0", "0"),
            "menu": ("Меню", "cup", "0", "0"),
            "monitor": ("Монитор", "monitor", "0", "0"),
            "music": ("Музыка", "music", "0", "0"),
            "settings": ("Настройки", "settings", "1", "1"),
            "term": ("Терминал", "term", "1", "1"),
            "web": ("Браузер", "web", "1", "1"),
        }
        for app_id, (name, icon, tb, dt) in expected_visible.items():
            self.assertIn(app_id, rows, f"нет строки list для {app_id}: {lines}")
            self.assertEqual(rows[app_id][1:], [name, icon, tb, dt], app_id)
        for hidden_id in ("games", "snake"):
            self.assertNotIn(hidden_id, rows)

        self.ctx.write_conf("taskbar=app:menu\ndesktop=app:files\n")
        res = self.ctx.run("list")
        self.assertEqual(res.returncode, 0, res.stderr)
        rows = {}
        for line in res.stdout.splitlines():
            if line.strip():
                parts = line.split("|")
                self.assertEqual(len(parts), 5, line)
                rows[parts[0]] = parts
        self.assertEqual(rows["menu"][1:], ["Меню", "cup", "1", "0"])
        self.assertEqual(rows["files"][1:], ["Файлы", "files", "0", "1"])
        self.assertEqual(rows["term"][1:], ["Терминал", "term", "0", "0"])


class TestShortcutsCustom(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="kos-tests-")
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)
        self.ctx = ShortcutsEnv(self.tmp)
        self.user_dir = self.ctx.run_dir / "shortcuts"

    def create_ok(self, ctx: ShortcutsEnv, *args: str, env: dict[str, str] | None = None) -> tuple[str, object]:
        res = ctx.run("create", *args, env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("(app:", res.stdout)
        app_id = res.stdout.strip().rsplit("(app:", 1)[1].rstrip(")")
        self.assertTrue(app_id.startswith("custom-"), res.stdout)
        self.assertNotEqual(app_id, "settings", res.stdout)
        return app_id, res

    def read_desktop(self, ctx: ShortcutsEnv, app_id: str, user_dir: Path | None = None) -> dict[str, str]:
        directory = user_dir if user_dir is not None else ctx.run_dir / "shortcuts"
        path = directory / f"{app_id}.desktop"
        self.assertTrue(path.is_file(), f"нет файла ярлыка {path}")
        fields: dict[str, str] = {}
        for line in path.read_text(encoding="utf-8").splitlines():
            if "=" in line:
                key, value = line.split("=", 1)
                fields[key] = value
        return fields

    def test_create_command_reports_real_id_and_saves_desktop(self) -> None:
        res = self.ctx.run("create", "command", "/usr/bin/kos-term -e top", "Мой top")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Создан ярлык: Мой top (app:", res.stdout)
        self.assertNotIn("app:settings", res.stdout)
        app_id = res.stdout.strip().rsplit("(app:", 1)[1].rstrip(")")
        self.assertTrue(app_id.startswith("custom-"), res.stdout)

        fields = self.read_desktop(self.ctx, app_id)
        self.assertEqual(fields["Type"], "Application")
        self.assertEqual(fields["Name"], "Мой top")
        self.assertEqual(fields["Name[ru]"], "Мой top")
        self.assertEqual(fields["Name[en]"], "Мой top")
        self.assertEqual(fields["Exec"], "/usr/bin/kos-term -e top")
        self.assertEqual(fields["Icon"], "term")
        self.assertEqual(fields["X-KOS-Custom"], "true")
        self.assertEqual(fields["X-KOS-Kind"], "command")

        self.assertEqual(
            self.ctx.conf_values(),
            {
                "taskbar": common.DEFAULT_TASKBAR,
                "desktop": common.DEFAULT_DESKTOP + f",app:{app_id}",
            },
        )
        self.assertIn(f"{app_id}|Мой top|term|0|1", self.ctx.run("list").stdout.splitlines())
        self.assertEqual(self.ctx.run("name", f"app:{app_id}").stdout.strip(), "Мой top")
        self.assertEqual(self.ctx.run("icon", f"app:{app_id}").stdout.strip(), "term")
        self.assertEqual(self.ctx.run("is-custom", f"app:{app_id}").stdout.strip(), "1")

        app_id2, _ = self.create_ok(self.ctx, "command", "/usr/bin/kos-term -e htop")
        self.assertNotEqual(app_id, app_id2)
        self.assertEqual(self.ctx.run("name", f"app:{app_id2}").stdout.strip(), "kos-term")
        self.assertIn(f"app:{app_id}", self.ctx.conf_values()["desktop"])
        self.assertIn(f"app:{app_id2}", self.ctx.conf_values()["desktop"])

    def test_create_app_folder_and_file_shortcuts(self) -> None:
        fixture_tmp = self.tmp / "fixture"
        fixture_tmp.mkdir()
        apps = make_fixture_apps(fixture_tmp)
        ctx = ShortcutsEnv(fixture_tmp, apps_dir=apps)
        docs = fixture_tmp / "Docs Folder"
        docs.mkdir()
        note = fixture_tmp / "note.txt"
        write_bytes(note, "note")

        app_id, res = self.create_ok(ctx, "app", "alpha", "Альфа")
        self.assertIn("Создан ярлык: Альфа", res.stdout)
        fields = self.read_desktop(ctx, app_id)
        self.assertEqual(fields["Exec"], "/usr/bin/alpha")
        self.assertEqual(fields["Icon"], "term")
        self.assertEqual(fields["X-KOS-Kind"], "app")
        self.assertEqual(fields["Name"], "Альфа")
        self.assertIn(f"{app_id}|Альфа|term|0|1", ctx.run("list").stdout.splitlines())

        app_default_id, _ = self.create_ok(ctx, "app", "alpha")
        self.assertEqual(self.read_desktop(ctx, app_default_id)["Name"], "Alpha App")

        folder_id, _ = self.create_ok(ctx, "folder", docs.as_posix(), "Документы")
        fields = self.read_desktop(ctx, folder_id)
        self.assertEqual(fields["Exec"], f"/usr/bin/kos-open -- {sh_quote(docs.as_posix())}")
        self.assertEqual(fields["Icon"], "folder")
        self.assertEqual(fields["X-KOS-Kind"], "folder")
        self.assertEqual(fields["Name"], "Документы")
        self.assertIn(f"{folder_id}|Документы|folder|0|1", ctx.run("list").stdout.splitlines())

        folder_default_id, _ = self.create_ok(ctx, "folder", docs.as_posix())
        self.assertEqual(self.read_desktop(ctx, folder_default_id)["Name"], "Docs Folder")

        file_id, _ = self.create_ok(ctx, "file", note.as_posix(), "Заметка")
        fields = self.read_desktop(ctx, file_id)
        self.assertEqual(fields["Exec"], f"/usr/bin/kos-open -- {sh_quote(note.as_posix())}")
        self.assertEqual(fields["Icon"], "file-text")
        self.assertEqual(fields["X-KOS-Kind"], "file")
        self.assertEqual(fields["Name"], "Заметка")
        self.assertIn(f"{file_id}|Заметка|file-text|0|1", ctx.run("list").stdout.splitlines())

    def test_create_rejects_bad_values_and_unavailable_apps(self) -> None:
        docs = self.tmp / "docs"
        docs.mkdir()
        cases = [
            (("create", "bogus", "x", "X"), 2, "Тип ярлыка"),
            (("create", "command", "  ", "X"), 2, "Не задано значение"),
            (("create", "command", "echo hi", "   "), 2, "Некорректное имя"),
            (("create", "folder", (self.tmp / "nope").as_posix(), "X"), 1, "Папка не найдена"),
            (("create", "file", (self.tmp / "nope.txt").as_posix(), "X"), 1, "Файл не найден"),
            (("create", "app", "bad!id", "X"), 2, "Недопустимый id"),
            (("create", "app", "nope", "X"), 1, "Приложение недоступно"),
        ]
        for args, code, message in cases:
            with self.subTest(args=args):
                res = self.ctx.run(*args)
                self.assertEqual(res.returncode, code, res.stdout + res.stderr)
                self.assertIn(message, res.stderr)
        self.assertFalse(self.user_dir.exists() and list(self.user_dir.glob("*.desktop")))
        self.assertFalse(self.ctx.conf.exists())

    def test_rename_and_delete_custom_shortcut(self) -> None:
        app_id, _ = self.create_ok(self.ctx, "command", "/usr/bin/kos-term -e top", "Старое имя")
        res = self.ctx.run("rename", f"app:{app_id}", "Новое имя")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Ярлык переименован: Новое имя", res.stdout)
        fields = self.read_desktop(self.ctx, app_id)
        self.assertEqual(fields["Name"], "Новое имя")
        self.assertEqual(fields["Name[ru]"], "Новое имя")
        self.assertEqual(fields["Name[en]"], "Новое имя")
        self.assertEqual(fields["Exec"], "/usr/bin/kos-term -e top")
        self.assertEqual(fields["X-KOS-Custom"], "true")
        self.assertEqual(self.ctx.run("name", f"app:{app_id}").stdout.strip(), "Новое имя")
        self.assertIn(f"{app_id}|Новое имя|term|0|1", self.ctx.run("list").stdout.splitlines())
        self.assertEqual(self.ctx.run("is-custom", f"app:{app_id}").stdout.strip(), "1")

        res = self.ctx.run("delete", f"app:{app_id}")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("Удалён ярлык: Новое имя", res.stdout)
        self.assertFalse((self.user_dir / f"{app_id}.desktop").exists())
        self.assertNotIn(f"app:{app_id}", self.ctx.conf_values()["desktop"])
        self.assertNotIn(f"app:{app_id}", self.ctx.conf_values()["taskbar"])
        self.assertEqual(self.ctx.run("is-custom", f"app:{app_id}").stdout.strip(), "0")
        self.assertNotIn(app_id, self.ctx.run("list").stdout)
        self.assertEqual(self.ctx.run("delete", f"app:{app_id}").returncode, 1)

        builtin = self.ctx.run("rename", "app:term", "Нельзя")
        self.assertEqual(builtin.returncode, 1)
        self.assertIn("только пользовательский", builtin.stderr)
        self.assertFalse((self.user_dir / "term.desktop").exists())
        builtin = self.ctx.run("delete", "app:term")
        self.assertEqual(builtin.returncode, 1)
        self.assertIn("только пользовательский", builtin.stderr)
        self.assertTrue((common.APPS_DIR / "term.desktop").is_file())

    def test_custom_shortcuts_dir_override(self) -> None:
        custom_dir = self.tmp / "my-shortcuts"
        env = dict(self.ctx.env)
        env["KOS_SHORTCUTS_DIR"] = custom_dir.as_posix()
        app_id, _ = self.create_ok(self.ctx, "command", "echo hi", "Привет", env=env)
        self.assertTrue((custom_dir / f"{app_id}.desktop").is_file())
        self.assertFalse((self.user_dir / f"{app_id}.desktop").exists())
        self.assertIn(f"{app_id}|Привет|term|0|1", self.ctx.run("list", env=env).stdout.splitlines())
        self.assertEqual(self.ctx.run("name", f"app:{app_id}", env=env).stdout.strip(), "Привет")
        self.assertEqual(self.ctx.run("is-custom", f"app:{app_id}", env=env).stdout.strip(), "1")
        res = self.ctx.run("delete", f"app:{app_id}", env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertFalse((custom_dir / f"{app_id}.desktop").exists())

    def run_wizard(self, ctx: ShortcutsEnv, args: list[str], stdin_text: str):
        import subprocess

        env = dict(ctx.env)
        env["KOS_SHORTCUTS_BIN"] = common.SHORTCUTS.relative_to(common.ROOT).as_posix()
        env["KOS_SHORTCUTS_NO_RENDER"] = "1"
        wizard = common.SHORTCUTS.parent / "kos-shortcut-wizard"
        return subprocess.run(
            [common.sh_executable(), wizard.relative_to(common.ROOT).as_posix(), *args],
            cwd=str(common.ROOT),
            env=env,
            input=stdin_text,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=60,
        )

    def test_wizard_creates_command_and_app_and_renames(self) -> None:
        fixture_tmp = self.tmp / "wizard-fixture"
        fixture_tmp.mkdir()
        apps = make_fixture_apps(fixture_tmp)
        ctx = ShortcutsEnv(fixture_tmp, apps_dir=apps)
        user_dir = ctx.run_dir / "shortcuts"

        res = self.run_wizard(ctx, [], "2\n/usr/bin/kos-term -e top\nМой top\n\n")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        self.assertIn("Создан ярлык: Мой top (app:", res.stdout)
        files = list(user_dir.glob("custom-*.desktop"))
        self.assertEqual(len(files), 1, res.stdout)
        app_id = files[0].stem
        fields = self.read_desktop(ctx, app_id, user_dir)
        self.assertEqual(fields["X-KOS-Kind"], "command")
        self.assertEqual(fields["Exec"], "/usr/bin/kos-term -e top")
        self.assertEqual(fields["Name"], "Мой top")
        self.assertIn(f"app:{app_id}", ctx.run("get", "desktop").stdout)

        res = self.run_wizard(ctx, [], "1\nalpha\nАльфа\n\n")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        self.assertIn("Создан ярлык: Альфа (app:", res.stdout)
        files = sorted(user_dir.glob("custom-*.desktop"))
        self.assertEqual(len(files), 2, res.stdout)
        app_shortcut_id = next(p.stem for p in files if p.stem != app_id)
        fields = self.read_desktop(ctx, app_shortcut_id, user_dir)
        self.assertEqual(fields["X-KOS-Kind"], "app")
        self.assertEqual(fields["Exec"], "/usr/bin/alpha")
        self.assertEqual(fields["Icon"], "term")
        self.assertEqual(fields["Name"], "Альфа")

        res = self.run_wizard(ctx, ["rename", f"app:{app_id}"], "Новое имя\n\n")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        self.assertIn("Ярлык переименован: Новое имя", res.stdout)
        self.assertEqual(self.read_desktop(ctx, app_id, user_dir)["Name"], "Новое имя")
        self.assertEqual(ctx.run("name", f"app:{app_id}").stdout.strip(), "Новое имя")


if __name__ == "__main__":
    unittest.main()
