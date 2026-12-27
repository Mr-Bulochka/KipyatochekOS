#!/usr/bin/env python3
# ==============================================================================
# kOS — сборка загрузочного ISO (BIOS + UEFI)
# ==============================================================================
# Кладёт на ISO ядро, initramfs и syslinux/isolinux. Образ можно писать на
# флешку (dd / Rufus) или грузить в QEMU как CD-ROM.
#
# Запуск: python mkiso.py
# ==============================================================================

import os
import sys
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
SYSLINUX_ZIP = os.path.join(CACHE, "syslinux.zip")

KERNEL = os.path.join(OUT, "vmlinuz")
INITRD = os.path.join(OUT, "kOS-alpha-initramfs.cpio.gz")
ISO = os.path.join(OUT, "kOS-alpha.iso")

# tty0 последним: /dev/console смотрит на экран, поэтому анимация загрузки
# видна и на реальном железе, и в QEMU без serial.
CMDLINE = "console=ttyS0 console=tty0 quiet kos.mode=alpha"

CFG = """\
# kOS — загрузчик (isolinux/syslinux)
DEFAULT kos
PROMPT 0
TIMEOUT 10

LABEL kos
    KERNEL /boot/vmlinuz
    INITRD /boot/initrd.gz
    APPEND %s
""" % CMDLINE


def tmp_from_zip(zf, name):
    f = tempfile.NamedTemporaryFile(delete=False)
    f.write(zf.read(name))
    f.close()
    return f.name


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
    for path in (KERNEL, INITRD, SYSLINUX_ZIP):
        if not os.path.exists(path):
            print("missing:", path)
            sys.exit(1)

    zf = zipfile.ZipFile(SYSLINUX_ZIP)

    iso = pycdlib.PyCdlib()
    iso.new(interchange_level=3, joliet=3, rock_ridge="1.09",
            vol_ident="KOS_ALPHA", sys_ident="LINUX")

    # Каталоги (ISO-имена 8.3 + длинные имена через Rock Ridge/Joliet).
    iso.add_directory("/BOOT", rr_name="boot", joliet_path="/boot")
    iso.add_directory("/BOOT/ISOLINUX", rr_name="isolinux",
                      joliet_path="/boot/isolinux")
    iso.add_directory("/EFI", rr_name="efi", joliet_path="/efi")
    iso.add_directory("/EFI/BOOT", rr_name="boot", joliet_path="/efi/boot")

    # Ядро и initramfs.
    add_file(iso, KERNEL, "/BOOT/VMLINUZ;1", "vmlinuz", "/boot/vmlinuz")
    add_file(iso, INITRD, "/BOOT/INITRD.GZ;1", "initrd.gz", "/boot/initrd.gz")

    # BIOS-загрузчик.
    isolinux = tmp_from_zip(zf, "bios/core/isolinux.bin")
    ldlinux = tmp_from_zip(zf, "bios/com32/elflink/ldlinux/ldlinux.c32")
    add_file(iso, isolinux, "/BOOT/ISOLINUX/ISOLINUX.BIN;1", "isolinux.bin",
             "/boot/isolinux/isolinux.bin")
    add_file(iso, ldlinux, "/BOOT/ISOLINUX/LDLINUX.C32;1", "ldlinux.c32",
             "/boot/isolinux/ldlinux.c32")
    keep = []
    add_text(iso, CFG, "/BOOT/ISOLINUX/ISOLINUX.CFG;1", "isolinux.cfg",
             "/boot/isolinux/isolinux.cfg", keep)

    # UEFI-загрузчик (syslinux.efi) — если в архиве есть.
    efi = None
    e64 = None
    try:
        efi = tmp_from_zip(zf, "efi64/efi/syslinux.efi")
        e64 = tmp_from_zip(zf, "efi64/com32/elflink/ldlinux/ldlinux.e64")
    except KeyError:
        print("UEFI syslinux не найден — ISO будет только BIOS")

    if efi:
        add_file(iso, efi, "/EFI/BOOT/BOOTX64.EFI;1", "bootx64.efi",
                 "/efi/boot/bootx64.efi")
        add_file(iso, e64, "/EFI/BOOT/LDLINUX.E64;1", "ldlinux.e64",
                 "/efi/boot/ldlinux.e64")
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

    for path in keep + [isolinux, ldlinux, efi, e64]:
        if path and os.path.exists(path):
            os.unlink(path)

    print("iso: %s (%.0f MB)" % (ISO, os.path.getsize(ISO) / 1e6))


if __name__ == "__main__":
    main()
