#!/usr/bin/env python3
# ==============================================================================
# kOS — создание диска для сохранения настроек (FAT32)
# ==============================================================================
# Делает простой FAT32-образ без внешних утилит. Диск монтируется в /persist,
# пресеты и настройки живут на нём и переживают перезагрузку.
#
# Запуск: python mkfat.py <image> [размер_МБ] [метка]
# ==============================================================================

import struct
import sys


def make_fat32(path, size_mb=512, label="KOSDATA"):
    sector = 512
    spc = 8                      # 8 секторов = 4 КБ в кластере
    reserved = 32
    fats = 2
    total = size_mb * 1024 * 1024 // sector

    # Подбираем размер FAT так, чтобы кластеров хватило для FAT32 (>= 65525).
    fat_sec = 1
    while True:
        clusters = (total - reserved - fats * fat_sec) // spc
        need = ((clusters + 2) * 4 + sector - 1) // sector
        if need <= fat_sec:
            break
        fat_sec = need

    clusters = (total - reserved - fats * fat_sec) // spc
    if clusters < 65525:
        raise SystemExit("слишком мало места для FAT32: %d кластеров" % clusters)

    bs = bytearray(sector)
    bs[0:3] = b"\xEB\x58\x90"
    bs[3:11] = b"MSWIN4.1"
    struct.pack_into("<H", bs, 11, sector)          # bytes/sector
    bs[13] = spc                                    # sectors/cluster
    struct.pack_into("<H", bs, 14, reserved)        # reserved sectors
    bs[16] = fats
    struct.pack_into("<H", bs, 17, 0)               # root entries (FAT32 = 0)
    struct.pack_into("<H", bs, 19, 0)               # total16
    bs[21] = 0xF8                                   # media
    struct.pack_into("<H", bs, 22, 0)               # fat size 16
    struct.pack_into("<H", bs, 24, 63)              # sectors/track
    struct.pack_into("<H", bs, 26, 255)             # heads
    struct.pack_into("<I", bs, 28, 0)               # hidden
    struct.pack_into("<I", bs, 32, total)           # total32
    struct.pack_into("<I", bs, 36, fat_sec)         # fat size 32
    struct.pack_into("<H", bs, 40, 0)               # flags
    struct.pack_into("<H", bs, 42, 0)               # version
    struct.pack_into("<I", bs, 44, 2)               # root cluster
    struct.pack_into("<H", bs, 48, 1)               # FSInfo sector
    struct.pack_into("<H", bs, 50, 6)               # backup boot
    bs[64] = 0x80                                   # drive
    bs[66] = 0x29                                   # boot signature
    struct.pack_into("<I", bs, 67, 0x4B4F5321)      # volume id
    bs[71:82] = label.upper().ljust(11)[:11].encode("ascii")
    bs[82:90] = b"FAT32   "
    bs[510:512] = b"\x55\xAA"

    # FSInfo
    fsinfo = bytearray(sector)
    struct.pack_into("<I", fsinfo, 0, 0x41615252)
    struct.pack_into("<I", fsinfo, 484, 0x61417272)
    struct.pack_into("<I", fsinfo, 488, 0xFFFFFFFF)
    struct.pack_into("<I", fsinfo, 492, 0xFFFFFFFF)
    struct.pack_into("<I", fsinfo, 508, 0xAA550000)

    # FAT: первые два элемента служебные, остальные свободны.
    fat = bytearray(fat_sec * sector)
    struct.pack_into("<I", fat, 0, 0x0FFFFFF8)
    struct.pack_into("<I", fat, 4, 0x0FFFFFFF)
    # Кластер 2 — корневой каталог, он должен быть помечен как конец цепочки.
    struct.pack_into("<I", fat, 8, 0x0FFFFFFF)

    # Разреженный файл: не пишем полгигабайта нулей.
    with open(path, "wb") as f:
        f.seek(total * sector - 1)
        f.write(b"\x00")
        f.seek(0)
        f.write(bs)
        f.seek(6 * sector)
        f.write(bs)
        f.seek(1 * sector)
        f.write(fsinfo)
        for i in range(fats):
            f.seek((reserved + i * fat_sec) * sector)
            f.write(fat)

    print("disk: %s (%d MB, %d clusters, fat %d sectors)" % (path, size_mb, clusters, fat_sec))


if __name__ == "__main__":
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 512
    label = sys.argv[3] if len(sys.argv) > 3 else "KOSDATA"
    make_fat32(sys.argv[1], size, label)
