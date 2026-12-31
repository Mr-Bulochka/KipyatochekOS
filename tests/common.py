"""Общие помощники для лёгких автотестов kOS (без QEMU и сборки образа)."""

from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHORTCUTS = ROOT / "rootfs-gfx" / "usr" / "bin" / "kos-shortcuts"
APPS_DIR = ROOT / "rootfs-gfx" / "usr" / "share" / "kos" / "apps"
ICONS_DIR = ROOT / "rootfs-gfx" / "usr" / "share" / "kos" / "icons"
TEMPLATES_DIR = ROOT / "rootfs-gfx" / "etc" / "kos" / "templates" / "waybar"
WAYBAR_RUNTIME_DIR = ROOT / "rootfs-gfx" / "etc" / "kos" / "waybar"

DEFAULT_TASKBAR = "app:term,app:files,app:web,app:settings"
DEFAULT_DESKTOP = DEFAULT_TASKBAR

BINARY_PREFIXES = (
    b"\x7fELF",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"GIF87a",
    b"GIF89a",
    b"%PDF-",
    b"PK\x03\x04",
    b"\x1f\x8b",
    b"RIFF",
    b"\x00\x00\x01\x00",
)


def repo_files() -> list[str]:
    """Отслеживаемые и новые неигнорируемые файлы репозитория (posix-пути)."""
    out = run_git(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).stdout
    return sorted(p.decode("utf-8", "replace") for p in out.split(b"\0") if p)


def run_git(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    git = shutil.which("git")
    if not git:
        raise RuntimeError("git не найден в PATH")
    return subprocess.run([git, *args], cwd=str(ROOT), capture_output=True, check=check)


def is_binary_file(path: Path) -> bool:
    try:
        head = path.read_bytes()[:8192]
    except OSError:
        return True
    if any(head.startswith(prefix) for prefix in BINARY_PREFIXES):
        return True
    return b"\x00" in head


def sh_executable() -> str:
    for name in ("sh", "bash"):
        found = shutil.which(name)
        if found:
            return found
    raise RuntimeError("sh не найден в PATH")


def clean_env(**overrides: str | None) -> dict[str, str]:
    """Окружение без унаследованных KOS_* переменных плюс переопределения."""
    env = {key: value for key, value in os.environ.items() if not key.upper().startswith("KOS_")}
    for key, value in overrides.items():
        if value is None:
            env.pop(key, None)
        else:
            env[key] = str(value)
    return env


def run_sh(
    args: list[str],
    *,
    env: dict[str, str] | None = None,
    cwd: Path | str = ROOT,
    timeout: int = 60,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sh_executable(), *[str(arg) for arg in args]],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )


def shortcuts_script() -> str:
    return SHORTCUTS.relative_to(ROOT).as_posix()


def run_shortcuts(
    args: list[str],
    env: dict[str, str],
    *,
    cwd: Path | str = ROOT,
    timeout: int = 60,
) -> subprocess.CompletedProcess[str]:
    return run_sh([shortcuts_script(), *args], env=env, cwd=cwd, timeout=timeout)
