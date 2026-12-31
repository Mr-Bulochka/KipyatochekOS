"""Функциональные и статические проверки новых утилит kOS."""

from __future__ import annotations

import os
import re
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

import common

ROOTFS_BIN = common.ROOT / "rootfs-gfx" / "usr" / "bin"

NEW_SCRIPTS = [
    "kos-2048",
    "kos-anon",
    "kos-brightness",
    "kos-calc",
    "kos-clip",
    "kos-color",
    "kos-decrypt",
    "kos-encrypt",
    "kos-firewall",
    "kos-fonts",
    "kos-forensics",
    "kos-hash",
    "kos-hexdump",
    "kos-lab",
    "kos-lock",
    "kos-mines",
    "kos-netcheck",
    "kos-notes",
    "kos-passaudit",
    "kos-passgen",
    "kos-pentest",
    "kos-recon",
    "kos-screenshot",
    "kos-security",
    "kos-strings",
    "kos-sudoku",
    "kos-timer",
    "kos-todo",
    "kos-vault",
    "kos-volume",
    "kos-wipe",
]

TOOL_MARKER_RE = re.compile(
    r"(?i)\b(?:chatgpt|openai|anthropic|claude|copilot|deepseek|gemini|windsurf|"
    r"devin|qwen|llama|mistral|llm|co-authored-by|generated\s+by)\b|"
    + chr(0x1F916)
)
TODO_RE = re.compile(r"\b(?:TODO|FIXME)\b")


def script_path(name: str) -> Path:
    return ROOTFS_BIN / name


def tool_env(**overrides: object) -> dict[str, str]:
    env = common.clean_env()
    if os.name == "nt":
        env["PATH"] = "/usr/bin" + os.pathsep + env.get("PATH", "")
    for key, value in overrides.items():
        env[key] = str(value)
    return env


def run_tool(
    name: str,
    args: list[str],
    *,
    env: dict[str, str] | None = None,
    input_text: str | None = None,
    timeout: int = 60,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [common.sh_executable(), str(script_path(name)), *[str(arg) for arg in args]],
        cwd=str(common.ROOT),
        env=env if env is not None else tool_env(),
        input=input_text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )


class TestNewScriptsStatic(unittest.TestCase):
    def test_scripts_exist_and_are_executable(self) -> None:
        missing = [name for name in NEW_SCRIPTS if not script_path(name).is_file()]
        self.assertEqual([], missing, "Нет новых скриптов: " + ", ".join(missing))

        if os.name == "nt":
            return

        not_executable = [
            name
            for name in NEW_SCRIPTS
            if not (script_path(name).stat().st_mode & stat.S_IXUSR)
        ]
        self.assertEqual(
            [],
            not_executable,
            "Скрипты без права на исполнение: " + ", ".join(not_executable),
        )

    def test_scripts_have_shebang_and_no_crlf(self) -> None:
        issues: list[str] = []
        for name in NEW_SCRIPTS:
            data = script_path(name).read_bytes()
            if not data.startswith(b"#!"):
                issues.append(f"{name}: нет shebang")
            if b"\r" in data:
                issues.append(f"{name}: найден CR/CRLF")
        self.assertEqual([], issues, "\n".join(issues))

    def test_scripts_pass_sh_syntax(self) -> None:
        failures: list[str] = []
        for name in NEW_SCRIPTS:
            res = common.run_sh(
                ["-n", f"rootfs-gfx/usr/bin/{name}"], env=tool_env(), timeout=30
            )
            if res.returncode != 0:
                detail = (res.stderr or res.stdout).strip()
                failures.append(f"{name}: rc={res.returncode} {detail}")
        self.assertEqual([], failures, "sh -n нашёл ошибки:\n" + "\n".join(failures))

    def test_help_works(self) -> None:
        failures: list[str] = []
        for name in NEW_SCRIPTS:
            res = run_tool(name, ["--help"], timeout=30)
            if res.returncode != 0 or not res.stdout.strip():
                failures.append(
                    f"{name}: rc={res.returncode}, stdout={len(res.stdout)} байт, "
                    f"stderr={res.stderr.strip()[:120]!r}"
                )
        self.assertEqual([], failures, "Справка не работает:\n" + "\n".join(failures))


class TestCalc(unittest.TestCase):
    def test_expression_results(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            env = tool_env(
                KOS_RUN_DIR=Path(td) / "run",
                KOS_CALC_HISTORY=Path(td) / "calc.history",
            )
            cases = {
                "2+2": "4",
                "2 + 2 * 2": "6",
                "(1 + 2) * 3": "9",
                "200 * 15%": "30",
                "2^10": "1024",
            }
            for expr, expected in cases.items():
                with self.subTest(expr=expr):
                    res = run_tool("kos-calc", [expr], env=env)
                    self.assertEqual(res.returncode, 0, res.stderr)
                    self.assertEqual(res.stdout.strip(), expected)

    def test_expression_errors(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            env = tool_env(
                KOS_RUN_DIR=Path(td) / "run",
                KOS_CALC_HISTORY=Path(td) / "calc.history",
            )
            for expr in ("2+", "2/0", "abc", "1..2"):
                with self.subTest(expr=expr):
                    res = run_tool("kos-calc", [expr], env=env)
                    self.assertNotEqual(res.returncode, 0)
                    self.assertTrue((res.stderr or res.stdout).strip())


class TestNotes(unittest.TestCase):
    def test_notes_crud_with_override_dir(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            notes_dir = Path(td) / "notes"
            env = tool_env(KOS_NOTES_DIR=notes_dir, KOS_RUN_DIR=Path(td) / "run")

            new_res = run_tool(
                "kos-notes",
                ["new", "Shopping"],
                env=env,
                input_text="milk\nbread\n",
            )
            self.assertEqual(new_res.returncode, 0, new_res.stderr)
            note_id = new_res.stdout.strip().splitlines()[-1].strip()
            self.assertTrue(note_id)
            self.assertTrue((notes_dir / f"{note_id}.txt").is_file())

            list_res = run_tool("kos-notes", ["list"], env=env)
            self.assertEqual(list_res.returncode, 0, list_res.stderr)
            self.assertIn("Shopping", list_res.stdout)
            self.assertIn(note_id, list_res.stdout)

            show_res = run_tool("kos-notes", ["show", note_id], env=env)
            self.assertEqual(show_res.returncode, 0, show_res.stderr)
            self.assertIn("milk", show_res.stdout)
            self.assertIn("bread", show_res.stdout)

            search_res = run_tool("kos-notes", ["search", "milk"], env=env)
            self.assertEqual(search_res.returncode, 0, search_res.stderr)
            self.assertIn("Shopping", search_res.stdout)

            rm_res = run_tool("kos-notes", ["rm", "-f", note_id], env=env)
            self.assertEqual(rm_res.returncode, 0, rm_res.stderr)
            self.assertFalse((notes_dir / f"{note_id}.txt").exists())

            missing = run_tool("kos-notes", ["show", note_id], env=env)
            self.assertNotEqual(missing.returncode, 0)


class TestTodo(unittest.TestCase):
    def test_todo_add_done_filters_with_override_file(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            todo_file = Path(td) / "todo.txt"
            env = tool_env(KOS_TODO_FILE=todo_file, KOS_RUN_DIR=Path(td) / "run")

            first = run_tool("kos-todo", ["add", "Buy bread"], env=env)
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertIn("Buy bread", first.stdout)

            second = run_tool("kos-todo", ["add", "-p", "high", "Report"], env=env)
            self.assertEqual(second.returncode, 0, second.stderr)
            self.assertIn("Report", second.stdout)
            self.assertTrue(todo_file.is_file())

            listed = run_tool("kos-todo", ["list"], env=env)
            self.assertEqual(listed.returncode, 0, listed.stderr)
            self.assertIn("Buy bread", listed.stdout)
            self.assertIn("Report", listed.stdout)

            pending = run_tool(
                "kos-todo", ["list", "--pending", "-p", "high"], env=env
            )
            self.assertEqual(pending.returncode, 0, pending.stderr)
            self.assertIn("Report", pending.stdout)
            self.assertNotIn("Buy bread", pending.stdout)

            done = run_tool("kos-todo", ["done", "1"], env=env)
            self.assertEqual(done.returncode, 0, done.stderr)

            only_done = run_tool("kos-todo", ["list", "--done"], env=env)
            self.assertEqual(only_done.returncode, 0, only_done.stderr)
            self.assertIn("Buy bread", only_done.stdout)
            self.assertNotIn("Report", only_done.stdout)

            missing = run_tool("kos-todo", ["done", "999"], env=env)
            self.assertNotEqual(missing.returncode, 0)


class TestCryptoAndTextTools(unittest.TestCase):
    def test_hash_known_digests_and_compare(self) -> None:
        sha_foo = "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae"
        md5_foo = "acbd18db4cc2f85cedef654fccc4a4d8"
        with tempfile.TemporaryDirectory() as td:
            data_file = Path(td) / "foo.txt"
            data_file.write_bytes(b"foo")
            env = tool_env(KOS_RUN_DIR=Path(td) / "run")

            res = run_tool("kos-hash", ["-s", "foo"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(res.stdout.startswith(sha_foo))

            res = run_tool("kos-hash", ["-a", "md5", str(data_file)], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(res.stdout.startswith(md5_foo))

            good = run_tool("kos-hash", ["-c", sha_foo, "-s", "foo"], env=env)
            self.assertEqual(good.returncode, 0, good.stderr)
            self.assertIn("OK", good.stdout)

            bad = run_tool("kos-hash", ["-c", "0" * 64, "-s", "foo"], env=env)
            self.assertNotEqual(bad.returncode, 0)

    def test_strings_extracts_printable_text(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            data_file = Path(td) / "sample.bin"
            data_file.write_bytes(b"hello world\x00\x01\x02hidden text\n")
            env = tool_env(KOS_RUN_DIR=Path(td) / "run")

            res = run_tool("kos-strings", ["-n", "4", str(data_file)], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertIn("hello world", res.stdout)
            self.assertIn("hidden text", res.stdout)

    def test_hexdump_shows_offsets_and_ascii(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            data_file = Path(td) / "sample.bin"
            data_file.write_bytes(b"ABC\x00\xff")
            env = tool_env(KOS_RUN_DIR=Path(td) / "run")

            res = run_tool("kos-hexdump", [str(data_file)], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertIn("00000000", res.stdout)
            self.assertIn("41 42 43", res.stdout)
            self.assertIn("|ABC", res.stdout)

            flat = run_tool(
                "kos-hexdump", ["-p", "-l", "1", str(data_file)], env=env
            )
            self.assertEqual(flat.returncode, 0, flat.stderr)
            self.assertIn("00000000", flat.stdout)
            self.assertIn("41", flat.stdout)
            self.assertNotIn("|", flat.stdout)

    def test_encrypt_decrypt_roundtrip(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            plain = root / "secret.txt"
            enc = root / "secret.enc"
            out = root / "restored.txt"
            plain.write_bytes(b"secret data\n")
            env = tool_env(
                KOS_PASS="testpass", KOS_RUN_DIR=root / "run"
            )

            res = run_tool(
                "kos-encrypt", ["-o", str(enc), str(plain)], env=env
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(enc.is_file())
            self.assertNotEqual(enc.read_bytes(), plain.read_bytes())

            res = run_tool(
                "kos-decrypt", ["-o", str(out), str(enc)], env=env
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(out.read_bytes(), plain.read_bytes())

            bad_out = root / "bad.txt"
            bad_env = tool_env(
                KOS_PASS="wrong-password", KOS_RUN_DIR=root / "run"
            )
            bad = run_tool(
                "kos-decrypt", ["-o", str(bad_out), str(enc)], env=bad_env
            )
            self.assertNotEqual(bad.returncode, 0)
            self.assertFalse(bad_out.exists())

    def test_passgen_lengths_symbols_phrases_and_errors(self) -> None:
        env = tool_env()
        res = run_tool("kos-passgen", [], env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        lines = res.stdout.strip().splitlines()
        self.assertEqual(len(lines), 1)
        self.assertEqual(len(lines[0]), 20)
        self.assertTrue(lines[0].isalnum())

        res = run_tool("kos-passgen", ["-l", "32", "-s"], env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        password = res.stdout.strip()
        self.assertEqual(len(password), 32)
        self.assertTrue(any(not ch.isalnum() for ch in password))

        res = run_tool("kos-passgen", ["-n", "5", "-l", "16"], env=env)
        self.assertEqual(res.returncode, 0, res.stderr)
        lines = [line for line in res.stdout.splitlines() if line.strip()]
        self.assertEqual(len(lines), 5)
        self.assertTrue(all(len(line) == 16 for line in lines))

        res = run_tool(
            "kos-passgen", ["-p", "-w", "5", "-d", "."], env=env
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        phrase = res.stdout.strip()
        self.assertEqual(len(phrase.split(".")), 5)

        bad = run_tool("kos-passgen", ["-l", "2"], env=env)
        self.assertNotEqual(bad.returncode, 0)

    def test_color_conversions_and_errors(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            env = tool_env(
                KOS_THEME_ENV=Path(td) / "theme.env",
                KOS_RUN_DIR=Path(td) / "run",
            )
            res = run_tool("kos-color", ["hex2rgb", "#e0a97a"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(res.stdout.strip(), "224 169 122")

            res = run_tool(
                "kos-color", ["rgb2hex", "224", "169", "122"], env=env
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(res.stdout.strip(), "#e0a97a")

            res = run_tool(
                "kos-color", ["hsl2rgb", "27", "65%", "70%"], env=env
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(res.stdout.strip(), "228 174 129")

            bad = run_tool("kos-color", ["hex2rgb", "zzz"], env=env)
            self.assertNotEqual(bad.returncode, 0)

    def test_vault_init_add_get_list_remove(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            vault_file = root / "vault.enc"
            env = tool_env(
                KOS_VAULT_FILE=vault_file,
                KOS_VAULT_PASSWORD="testpass",
                KOS_RUN_DIR=root / "run",
            )

            res = run_tool("kos-vault", ["init"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(vault_file.is_file())

            res = run_tool(
                "kos-vault", ["add", "test"], env=env, input_text="sekret\n"
            )
            self.assertEqual(res.returncode, 0, res.stderr)

            res = run_tool("kos-vault", ["get", "test"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(res.stdout.strip(), "sekret")

            res = run_tool("kos-vault", ["list"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertIn("test", res.stdout)

            res = run_tool("kos-vault", ["remove", "test"], env=env)
            self.assertEqual(res.returncode, 0, res.stderr)

            res = run_tool("kos-vault", ["get", "test"], env=env)
            self.assertNotEqual(res.returncode, 0)

            bad_env = tool_env(
                KOS_VAULT_FILE=vault_file,
                KOS_VAULT_PASSWORD="wrong-password",
                KOS_RUN_DIR=root / "run",
            )
            bad = run_tool("kos-vault", ["list"], env=bad_env)
            self.assertNotEqual(bad.returncode, 0)


class TestGames(unittest.TestCase):
    def test_games_selftest(self) -> None:
        for name in ("kos-mines", "kos-2048", "kos-sudoku"):
            with self.subTest(script=name):
                res = run_tool(name, ["--selftest"], env=tool_env(), timeout=90)
                self.assertEqual(res.returncode, 0, res.stderr or res.stdout)
                self.assertIn("провалено: 0", res.stdout)


class TestSecuritySuite(unittest.TestCase):
    def test_anon_status_and_help(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            resolv = root / "resolv.conf"
            resolv.write_text("nameserver 1.1.1.1\n", encoding="utf-8")
            hostname = root / "hostname"
            hostname.write_text("kos\n", encoding="utf-8")
            env = tool_env(
                KOS_ANON_CONF=common.ROOT / "rootfs-gfx" / "etc" / "kos" / "anonymity",
                KOS_ANON_STATE=root / "anon-state",
                KOS_ANON_RESOLV=resolv,
                KOS_ANON_HOSTNAME_FILE=hostname,
                KOS_ANON_OFFLINE="1",
                KOS_RUN_DIR=root / "run",
            )
            res = run_tool("kos-anon", ["status"], env=env, timeout=60)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertTrue(res.stdout.strip())

            help_res = run_tool("kos-anon", ["help"], env=env, timeout=30)
            self.assertEqual(help_res.returncode, 0, help_res.stderr)
            self.assertIn("status", help_res.stdout)

    def test_security_firewall_lock_status_and_help(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            proc_sys = root / "proc-sys"
            proc_sys.mkdir()
            proc_mounts = root / "proc-mounts"
            proc_mounts.write_text("", encoding="utf-8")
            persist = root / "persist"
            persist.mkdir()
            run_dir = root / "run"
            run_dir.mkdir()
            home = root / "home"
            home.mkdir()
            env = tool_env(
                KOS_SECURITY_CONF=common.ROOT / "rootfs-gfx" / "etc" / "kos" / "security.conf",
                KOS_SYSCTL_CONF=common.ROOT / "rootfs-gfx" / "etc" / "sysctl.d" / "99-kos.conf",
                KOS_PROC_SYS=proc_sys,
                KOS_PROC_MOUNTS=proc_mounts,
                KOS_PERSIST_DIR=persist,
                KOS_RUN_DIR=run_dir,
                KOS_ROOT_HOME=home,
                KOS_ETC_KOS=common.ROOT / "rootfs-gfx" / "etc" / "kos",
                KOS_FIREWALL_CONF=common.ROOT / "rootfs-gfx" / "etc" / "kos" / "firewall.conf",
                KOS_FIREWALL_PERSIST=persist / "kos-firewall.conf",
                KOS_FIREWALL_LOG=run_dir / "firewall.log",
                KOS_FIREWALL_BACKEND="none",
                KOS_LOCK_STATE=run_dir / "locked",
                KOS_LOCK_CONF=persist / "kos-lock.conf",
            )

            for name, args in (
                ("kos-security", ["--help"]),
                ("kos-security", ["status"]),
                ("kos-firewall", ["--help"]),
                ("kos-firewall", ["status"]),
                ("kos-lock", ["--help"]),
                ("kos-lock", ["status"]),
            ):
                with self.subTest(script=name, args=args):
                    res = run_tool(name, args, env=env, timeout=60)
                    self.assertEqual(res.returncode, 0, res.stderr)
                    self.assertTrue((res.stdout or "").strip() or res.stderr.strip())

    def test_pentest_tools_help(self) -> None:
        for name in ("kos-pentest", "kos-recon", "kos-lab"):
            if not script_path(name).is_file():
                continue
            with self.subTest(script=name):
                res = run_tool(name, ["--help"], env=tool_env(), timeout=30)
                self.assertEqual(res.returncode, 0, res.stderr)
                self.assertTrue(res.stdout.strip())


class TestNewScriptsHygiene(unittest.TestCase):
    def test_no_tool_markers(self) -> None:
        issues: list[str] = []
        for name in NEW_SCRIPTS:
            text = script_path(name).read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(text.splitlines(), 1):
                if TOOL_MARKER_RE.search(line):
                    issues.append(f"{name}:{lineno}: {line.strip()[:120]}")
        self.assertEqual([], issues, "Служебные подписи:\n" + "\n".join(issues))

    def test_no_todo_placeholders(self) -> None:
        allowed = {"kos-lab": "учебные TODO внутри HTML-стенда"}
        issues: list[str] = []
        for name in NEW_SCRIPTS:
            if name in allowed:
                continue
            text = script_path(name).read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(text.splitlines(), 1):
                if TODO_RE.search(line):
                    issues.append(f"{name}:{lineno}: {line.strip()[:120]}")
        self.assertEqual([], issues, "Незавершённые заглушки:\n" + "\n".join(issues))


if __name__ == "__main__":
    unittest.main()
