#!/usr/bin/env python3
# ==============================================================================
# kOS — запись загрузочной флешки kOS (BIOS + UEFI) из ISO
# ==============================================================================
# Распаковывает ISO на FAT32-флешку, ставит syslinux для BIOS (syslinux64.exe
# из build/cache/syslinux-win) и кладёт EFI-загрузчик syslinux.efi для UEFI.
# Флешка полностью форматируется (diskpart clean).
#
# Запуск (нужны права администратора):
#   python build/usb-install.py --iso build/out/kOS-beta.iso --disk 2 --letter F --yes
# Только подготовить staging (без записи на диск):
#   python build/usb-install.py --iso build/out/kOS-beta.iso --stage-only
# ==============================================================================

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SYSLINUX64 = ROOT / "build" / "cache" / "syslinux-win" / "syslinux64.exe"

ROOT_CFG = """# kOS — загрузчик для USB (BIOS syslinux)
DEFAULT kos
PROMPT 0
TIMEOUT 30

LABEL kos
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz console=ttyS0 console=tty0 quiet kos.mode=alpha

LABEL tui
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz console=ttyS0 console=tty0 quiet kos.mode=tui

LABEL minimal
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz console=ttyS0 quiet kos.mode=minimal
"""


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run(cmd, **kw)


def extract_iso(iso_path: Path, dest: Path):
    import pycdlib

    dest.mkdir(parents=True, exist_ok=True)
    # Большие файлы ядра/initramfs копируем из build/out (они уже лежат рядом
    # с ISO) — так запись флешки занимает секунды, а не минуты.
    big = {
        "vmlinuz": ROOT / "build" / "out" / "kOS-beta-vmlinuz",
        "initrd.gz": ROOT / "build" / "out" / "kOS-beta-initramfs.cpio.gz",
    }
    iso = pycdlib.PyCdlib()
    iso.open(str(iso_path))
    try:
        for dirname, _dirs, files in iso.walk(rr_path="/"):
            rel_dir = dirname.lstrip("/")
            target_dir = dest / rel_dir if rel_dir else dest
            target_dir.mkdir(parents=True, exist_ok=True)
            for name in files:
                src = (dirname.rstrip("/") + "/" + name) if dirname != "/" else "/" + name
                out_path = target_dir / name
                if name in big and big[name].is_file() and src.startswith("/boot/"):
                    shutil.copy2(big[name], out_path)
                    print("copy:", big[name].name, "->", out_path.relative_to(dest), flush=True)
                    continue
                with open(out_path, "wb") as fh:
                    iso.get_file_from_iso_fp(fh, rr_path=src)
                print("extract:", src, "->", out_path.relative_to(dest), flush=True)
    finally:
        iso.close()
    # Корневые модули syslinux для BIOS: syslinux.cfg, ldlinux.c32, linux.c32...
    iso_dir = dest / "boot" / "isolinux"
    for name in ("ldlinux.c32", "linux.c32", "libcom32.c32", "libutil.c32"):
        src = iso_dir / name
        if src.is_file():
            shutil.copy2(src, dest / name)
    (dest / "syslinux.cfg").write_text(ROOT_CFG, encoding="utf-8", newline="\n")
    efi_cfg = dest / "efi" / "boot" / "syslinux.cfg"
    if not efi_cfg.is_file():
        raise SystemExit("в ISO нет /efi/boot/syslinux.cfg — UEFI-загрузка не настроена")
    if not (dest / "boot" / "vmlinuz").is_file() or not (dest / "boot" / "initrd.gz").is_file():
        raise SystemExit("в ISO нет /boot/vmlinuz или /boot/initrd.gz")


def disk_info(disk: int):
    ps = (
        "$d = Get-Disk -Number %d -ErrorAction Stop; "
        "$v = $d | Get-Partition | Get-Volume | Select-Object -First 1; "
        "Write-Output ($d.FriendlyName + '|' + $d.BusType + '|' + $d.Size + '|' + $d.IsSystem + '|' + $d.IsBoot + '|' + $d.PartitionStyle)"
    ) % disk
    r = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True)
    if r.returncode != 0 or not r.stdout.strip():
        raise SystemExit("не удалось получить информацию о диске %d: %s" % (disk, r.stderr.strip()))
    parts = r.stdout.strip().splitlines()[-1].split("|")
    return {
        "name": parts[0],
        "bus": parts[1],
        "size": int(parts[2]),
        "system": parts[3].lower() == "true",
        "boot": parts[4].lower() == "true",
        "style": parts[5],
    }


def format_disk(disk: int, letter: str, label: str):
    script = (
        "select disk %d\n"
        "clean\n"
        "convert mbr\n"
        "create partition primary size=8192\n"
        "select partition 1\n"
        "format fs=fat32 quick label=%s\n"
        "active\n"
        "assign letter=%s\n"
        "exit\n"
    ) % (disk, label, letter)
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, newline="\n") as fh:
        fh.write(script)
        path = fh.name
    try:
        r = run(["diskpart", "/s", path])
        if r.returncode != 0:
            raise SystemExit("diskpart завершился с ошибкой %d" % r.returncode)
    finally:
        os.unlink(path)


def copy_tree(src: Path, dst: Path):
    total = 0
    for dirpath, _dirs, files in os.walk(src):
        rel = os.path.relpath(dirpath, src)
        target = dst if rel == "." else dst / rel
        target.mkdir(parents=True, exist_ok=True)
        for name in files:
            s = Path(dirpath) / name
            d = target / name
            shutil.copy2(s, d)
            total += s.stat().st_size
    print("copied %.1f MB" % (total / 1e6), flush=True)


def install_syslinux(letter: str):
    if not SYSLINUX64.is_file():
        raise SystemExit("нет %s (распакуйте syslinux64.exe из syslinux.zip)" % SYSLINUX64)
    r = run([str(SYSLINUX64), "-ma", "-i", letter + ":"])
    if r.returncode != 0:
        raise SystemExit("syslinux64.exe завершился с ошибкой %d" % r.returncode)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--iso", default=str(ROOT / "build" / "out" / "kOS-beta.iso"))
    ap.add_argument("--disk", type=int)
    ap.add_argument("--letter", default="F")
    ap.add_argument("--label", default="KOSBETA")
    ap.add_argument("--stage-only", action="store_true")
    ap.add_argument("--stage-dir", default=str(ROOT / "build" / "out" / "usb-staging"))
    ap.add_argument("--yes", action="store_true")
    args = ap.parse_args()

    iso = Path(args.iso)
    if not iso.is_file():
        raise SystemExit("нет ISO: %s" % iso)
    if args.stage_only:
        stage = Path(args.stage_dir)
        if stage.exists():
            shutil.rmtree(stage)
        extract_iso(iso, stage)
        print("staging готов:", stage)
        return

    if args.disk is None:
        raise SystemExit("укажите --disk N (номер диска из Get-Disk) или --stage-only")
    info = disk_info(args.disk)
    print("диск %d: %s" % (args.disk, info), flush=True)
    if info["bus"].lower() != "usb":
        raise SystemExit("диск %d не USB (%s) — отказываюсь форматировать" % (args.disk, info["bus"]))
    if info["system"] or info["boot"]:
        raise SystemExit("диск %d системный/загрузочный — отказываюсь" % args.disk)
    if info["size"] < 2 * 1024 ** 3:
        raise SystemExit("диск слишком мал: %d байт" % info["size"])
    if not args.yes:
        raise SystemExit("нужно подтверждение --yes (флешка будет полностью отформатирована)")

    stage = Path(args.stage_dir)
    if stage.exists():
        shutil.rmtree(stage)
    extract_iso(iso, stage)
    format_disk(args.disk, args.letter, args.label)
    target = Path(args.letter + ":\\")
    if not target.exists():
        raise SystemExit("после форматирования не появился диск %s:" % args.letter)
    copy_tree(stage, target)
    install_syslinux(args.letter)
    print("готово: флешка %s: (%s) с kOS" % (args.letter, info["name"]))


if __name__ == "__main__":
    main()
