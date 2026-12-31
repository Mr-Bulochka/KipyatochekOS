#!/usr/bin/env python3
# ==============================================================================
# kOS — сборка загрузочного ISO (BIOS + UEFI)
# ==============================================================================
# Кладёт на ISO ядро, initramfs и syslinux/isolinux. Образ можно писать на
# флешку (dd / Rufus) или грузить в QEMU как CD-ROM.
#
# Запуск: python mkiso.py
# ==============================================================================

import glob
import os
import sys
import tarfile
import tempfile
import zipfile

try:
    import pycdlib
except ImportError:
    print("missing Python package: pycdlib (install: python -m pip install -r build/requirements.txt)")
    sys.exit(1)

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
CACHE = os.path.join(HERE, "cache")
PKGS = os.path.join(HERE, "pkgs")
SYSLINUX_ZIP = os.path.join(CACHE, "syslinux.zip")

KERNEL = os.environ.get("KOS_KERNEL", os.path.join(OUT, "vmlinuz"))
INITRD = os.environ.get("KOS_INITRD", os.path.join(OUT, "kOS-alpha-initramfs.cpio.gz"))
ISO = os.environ.get("KOS_ISO", os.path.join(OUT, "kOS-alpha.iso"))
VOL_ID = os.environ.get("KOS_VOL_ID", "KOS_ALPHA").upper()
VOL_ID = "".join(c if ("A" <= c <= "Z") or ("0" <= c <= "9") or c == "_" else "_" for c in VOL_ID)[:16] or "KOS_ALPHA"

# tty0 последним: /dev/console смотрит на экран, поэтому анимация загрузки
# видна и на реальном железе, и в QEMU без serial.
CMDLINE = "console=ttyS0 console=tty0 quiet kos.mode=alpha"

CFG_LINUX_C32 = """\
# kOS — загрузчик (isolinux/syslinux)
SERIAL 0 115200
NOHALT 1
DEFAULT kos
PROMPT 1
TIMEOUT 30

LABEL kos
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz %s

LABEL tui
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz console=ttyS0 console=tty0 quiet kos.mode=tui

LABEL minimal
    COM32 linux.c32
    APPEND /boot/vmlinuz initrd=/boot/initrd.gz console=ttyS0 quiet kos.mode=minimal
""" % CMDLINE

CFG_KERNEL = """\
# kOS — загрузчик (isolinux/syslinux)
SERIAL 0 115200
NOHALT 1
DEFAULT kos
PROMPT 1
TIMEOUT 30

LABEL kos
    KERNEL /boot/vmlinuz
    INITRD /boot/initrd.gz
    APPEND %s

LABEL tui
    KERNEL /boot/vmlinuz
    INITRD /boot/initrd.gz
    APPEND console=ttyS0 console=tty0 quiet kos.mode=tui

LABEL minimal
    KERNEL /boot/vmlinuz
    INITRD /boot/initrd.gz
    APPEND console=ttyS0 quiet kos.mode=minimal
""" % CMDLINE

CFG = CFG_KERNEL if os.environ.get("KOS_LINUX_C32") == "0" else CFG_LINUX_C32


def tmp_from_zip(zf, name):
    f = tempfile.NamedTemporaryFile(delete=False)
    f.write(zf.read(name))
    f.close()
    return f.name


def find_syslinux_apk():
    """Ищем пакет syslinux из Alpine (6.04) — он умеет большие initramfs."""
    for path in sorted(glob.glob(os.path.join(PKGS, "syslinux-*.apk"))):
        base = os.path.basename(path)
        if "-dev-" in base or "-doc-" in base:
            continue
        return path
    return None


def tmp_from_apk(apk, name):
    with tarfile.open(apk, "r:gz") as tar:
        for member in tar:
            if member.name.lstrip("./") == name:
                f = tempfile.NamedTemporaryFile(delete=False)
                f.write(tar.extractfile(member).read())
                f.close()
                return f.name
    raise KeyError(name)


def add_file(iso, path, iso_path, rr_name, joliet_path):
    iso.add_file(path, iso_path=iso_path, rr_name=rr_name, joliet_path=joliet_path)


def add_text(iso, text, iso_path, rr_name, joliet_path, keep):
    # pycdlib читает файлы только на write(), поэтому временный файл живёт
    # до конца сборки (keep).
    f = tempfile.NamedTemporaryFile("w", delete=False, suffix=".cfg", newline="\n")
    f.write(text)
    f.close()
    keep.append(f.name)
    add_file(iso, f.name, iso_path, rr_name, joliet_path)


def main():
    for path in (KERNEL, INITRD):
        if not os.path.exists(path):
            print("missing:", path)
            sys.exit(1)

    syslinux_apk = None if os.environ.get("KOS_SYSLINUX_ZIP") == "1" else find_syslinux_apk()
    if not syslinux_apk and not os.path.exists(SYSLINUX_ZIP):
        print("missing: build/pkgs/syslinux-*.apk or build/cache/syslinux.zip")
        sys.exit(1)

    zf = None if syslinux_apk else zipfile.ZipFile(SYSLINUX_ZIP)

    iso = pycdlib.PyCdlib()
    iso.new(interchange_level=3, joliet=3, rock_ridge="1.09",
            vol_ident=VOL_ID, sys_ident="LINUX")

    # Каталоги (ISO-имена 8.3 + длинные имена через Rock Ridge/Joliet).
    iso.add_directory("/BOOT", rr_name="boot", joliet_path="/boot")
    iso.add_directory("/BOOT/ISOLINUX", rr_name="isolinux",
                      joliet_path="/boot/isolinux")
    iso.add_directory("/EFI", rr_name="efi", joliet_path="/efi")
    iso.add_directory("/EFI/BOOT", rr_name="boot", joliet_path="/efi/boot")

    # Ядро и initramfs.
    add_file(iso, KERNEL, "/BOOT/VMLINUZ;1", "vmlinuz", "/boot/vmlinuz")
    add_file(iso, INITRD, "/BOOT/INITRD.GZ;1", "initrd.gz", "/boot/initrd.gz")

    # BIOS-загрузчик. Приоритет — пакет syslinux из Alpine (6.04): он новее
    # и содержит linux.c32/libcom32.c32 для больших initramfs. Если пакета
    # нет, берём isolinux из syslinux.zip.
    if syslinux_apk:
        isolinux = tmp_from_apk(syslinux_apk, "usr/share/syslinux/isolinux.bin")
        ldlinux = tmp_from_apk(syslinux_apk, "usr/share/syslinux/ldlinux.c32")
        linux_bios = tmp_from_apk(syslinux_apk, "usr/share/syslinux/linux.c32")
        libcom32_bios = tmp_from_apk(syslinux_apk, "usr/share/syslinux/libcom32.c32")
        libutil_bios = tmp_from_apk(syslinux_apk, "usr/share/syslinux/libutil.c32")
    else:
        isolinux = tmp_from_zip(zf, "bios/core/isolinux.bin")
        ldlinux = tmp_from_zip(zf, "bios/com32/elflink/ldlinux/ldlinux.c32")
        linux_bios = tmp_from_zip(zf, "bios/com32/modules/linux.c32")
        libcom32_bios = tmp_from_zip(zf, "bios/com32/lib/libcom32.c32")
        libutil_bios = tmp_from_zip(zf, "bios/com32/libutil/libutil.c32")
    add_file(iso, isolinux, "/BOOT/ISOLINUX/ISOLINUX.BIN;1", "isolinux.bin",
             "/boot/isolinux/isolinux.bin")
    add_file(iso, ldlinux, "/BOOT/ISOLINUX/LDLINUX.C32;1", "ldlinux.c32",
             "/boot/isolinux/ldlinux.c32")
    add_file(iso, linux_bios, "/BOOT/ISOLINUX/LINUX.C32;1", "linux.c32",
             "/boot/isolinux/linux.c32")
    add_file(iso, libcom32_bios, "/BOOT/ISOLINUX/LIBCOM32.C32;1", "libcom32.c32",
             "/boot/isolinux/libcom32.c32")
    add_file(iso, libutil_bios, "/BOOT/ISOLINUX/LIBUTIL.C32;1", "libutil.c32",
             "/boot/isolinux/libutil.c32")
    keep = []
    add_text(iso, CFG, "/BOOT/ISOLINUX/ISOLINUX.CFG;1", "isolinux.cfg",
             "/boot/isolinux/isolinux.cfg", keep)

    # UEFI-загрузчик (syslinux.efi) — если он есть.
    efi = None
    e64 = None
    linux_efi = None
    libcom32_efi = None
    libutil_efi = None
    try:
        if syslinux_apk:
            efi = tmp_from_apk(syslinux_apk, "usr/share/syslinux/efi64/syslinux.efi")
            e64 = tmp_from_apk(syslinux_apk, "usr/share/syslinux/efi64/ldlinux.e64")
            linux_efi = tmp_from_apk(syslinux_apk, "usr/share/syslinux/efi64/linux.c32")
            libcom32_efi = tmp_from_apk(syslinux_apk, "usr/share/syslinux/efi64/libcom32.c32")
            libutil_efi = tmp_from_apk(syslinux_apk, "usr/share/syslinux/efi64/libutil.c32")
        else:
            efi = tmp_from_zip(zf, "efi64/efi/syslinux.efi")
            e64 = tmp_from_zip(zf, "efi64/com32/elflink/ldlinux/ldlinux.e64")
            linux_efi = tmp_from_zip(zf, "efi64/com32/modules/linux.c32")
            libcom32_efi = tmp_from_zip(zf, "efi64/com32/lib/libcom32.c32")
            libutil_efi = tmp_from_zip(zf, "efi64/com32/libutil/libutil.c32")
    except KeyError:
        print("UEFI syslinux не найден — ISO будет только BIOS")

    if efi:
        add_file(iso, efi, "/EFI/BOOT/BOOTX64.EFI;1", "bootx64.efi",
                 "/efi/boot/bootx64.efi")
        add_file(iso, e64, "/EFI/BOOT/LDLINUX.E64;1", "ldlinux.e64",
                 "/efi/boot/ldlinux.e64")
        add_file(iso, linux_efi, "/EFI/BOOT/LINUX.C32;1", "linux.c32",
                 "/efi/boot/linux.c32")
        add_file(iso, libcom32_efi, "/EFI/BOOT/LIBCOM32.C32;1", "libcom32.c32",
                 "/efi/boot/libcom32.c32")
        add_file(iso, libutil_efi, "/EFI/BOOT/LIBUTIL.C32;1", "libutil.c32",
                 "/efi/boot/libutil.c32")
        add_text(iso, CFG, "/EFI/BOOT/SYSLINUX.CFG;1", "syslinux.cfg",
                 "/efi/boot/syslinux.cfg", keep)

    # El Torito: BIOS.
    iso.add_eltorito("/BOOT/ISOLINUX/ISOLINUX.BIN;1",
                     bootcatfile="/BOOT.CAT;1", rr_bootcatname="boot.cat",
                     joliet_bootcatfile="/boot.cat",
                     media_name="noemul", boot_info_table=True)

    # El Torito: UEFI.
    if efi:
        iso.add_eltorito("/EFI/BOOT/BOOTX64.EFI;1",
                         bootcatfile="/EFI.CAT;1", rr_bootcatname="efi.cat",
                         joliet_bootcatfile="/efi.cat",
                         media_name="noemul", efi=True)

    if os.path.exists(ISO):
        os.unlink(ISO)
    iso.write(ISO)
    iso.close()

    for path in keep + [isolinux, ldlinux, linux_bios, libcom32_bios, libutil_bios,
                        efi, e64, linux_efi, libcom32_efi, libutil_efi]:
        if path and os.path.exists(path):
            os.unlink(path)

    print("iso: %s (%.0f MB)" % (ISO, os.path.getsize(ISO) / 1e6))


if __name__ == "__main__":
    main()
