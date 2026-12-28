#!/usr/bin/env python3
# ==============================================================================
# kOS — создание тестового образа FAT32 для milestone 6 (диск /disk)
# ==============================================================================
# Делает FAT32-образ без внешних утилит и кладёт в корень несколько файлов,
# включая длинные имена (LFN) и подкаталог docs.
#
# Запуск: python mkdisk.py <image> [размер_МБ] [метка]
# ==============================================================================

import struct
import sys

SECTOR = 512
SPC = 1                 # 1 сектор = 512 байт в кластере (удобно для маленького образа)
RESERVED = 32
FATS = 2

ATTR_DIR = 0x10
ATTR_ARCHIVE = 0x20
ATTR_LFN = 0x0F

SHORT_OK = set(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789$%'-_@~`!(){}^#&")


def short_char(b):
    if 97 <= b <= 122:
        b -= 32
    if b in SHORT_OK:
        return b
    return None


def short_checksum(short):
    s = 0
    for b in short:
        s = (((s & 1) << 7) + (s >> 1) + b) & 0xFF
    return s


def try_short(name):
    """Пытается представить имя как 8.3. Возвращает (short11, nt_flags, needs_lfn)."""
    if not name or len(name) > 12 or not name.isascii():
        return None
    if "." in name:
        base, ext = name.rsplit(".", 1)
    else:
        base, ext = name, ""
    if not base or len(base) > 8 or len(ext) > 3 or "." in ext:
        return None
    b_out = bytearray(b" " * 8)
    e_out = bytearray(b" " * 3)
    bl = blu = el = elu = False
    for i, ch in enumerate(base.encode("ascii", "ignore")):
        if 97 <= ch <= 122:
            bl = True
        if 65 <= ch <= 90:
            blu = True
        c = short_char(ch)
        if c is None:
            return None
        b_out[i] = c
    for i, ch in enumerate(ext.encode("ascii", "ignore")):
        if 97 <= ch <= 122:
            el = True
        if 65 <= ch <= 90:
            elu = True
        c = short_char(ch)
        if c is None:
            return None
        e_out[i] = c
    flags = 0
    needs_lfn = False
    if bl and blu:
        needs_lfn = True
    elif bl:
        flags |= 0x08
    if el and elu:
        needs_lfn = True
    elif el:
        flags |= 0x10
    return bytes(b_out + e_out), flags, needs_lfn


def short_alias(name, used):
    """Генерирует короткое имя с хвостом ~N для длинного имени."""
    if "." in name:
        base, ext = name.rsplit(".", 1)
    else:
        base, ext = name, ""
    b = bytearray(b" " * 8)
    n = 0
    for ch in base.encode("ascii", "ignore"):
        if n >= 6:
            break
        c = short_char(ch)
        if c is not None:
            b[n] = c
            n += 1
    if n == 0:
        b[0:4] = b"FILE"
        n = 4
    e = bytearray(b" " * 3)
    m = 0
    for ch in ext.encode("ascii", "ignore"):
        if m >= 3:
            break
        c = short_char(ch)
        if c is not None:
            e[m] = c
            m += 1
    for i in range(1, 10000):
        tail = ("~%d" % i).encode("ascii")
        if n + len(tail) > 8:
            continue
        cand = bytearray(b" " * 11)
        cand[0:n] = b[0:n]
        cand[n:n + len(tail)] = tail
        cand[8:11] = e
        cand = bytes(cand)
        if cand not in used:
            return cand
    raise RuntimeError("no free short names")


def lfn_entries(name, short):
    units = [ord(c) for c in name]
    # UTF-16 surrogate pairs для символов вне BMP.
    u16 = []
    for cp in units:
        if cp < 0x10000:
            u16.append(cp)
        else:
            cp -= 0x10000
            u16.append(0xD800 + (cp >> 10))
            u16.append(0xDC00 + (cp & 0x3FF))
    count = (len(u16) + 12) // 13
    checksum = short_checksum(short)
    out = []
    for seq in range(count, 0, -1):
        e = bytearray(32)
        e[0] = seq | (0x40 if seq == count else 0)
        e[11] = ATTR_LFN
        e[12] = 0
        e[13] = checksum
        e[26] = 0
        e[27] = 0
        chars = []
        for j in range(13):
            idx = (seq - 1) * 13 + j
            if idx < len(u16):
                chars.append(u16[idx])
            elif idx == len(u16):
                chars.append(0x0000)
            else:
                chars.append(0xFFFF)
        for j in range(5):
            struct.pack_into("<H", e, 1 + j * 2, chars[j])
        for j in range(6):
            struct.pack_into("<H", e, 14 + j * 2, chars[5 + j])
        for j in range(2):
            struct.pack_into("<H", e, 28 + j * 2, chars[11 + j])
        out.append(bytes(e))
    return out


def make_entry(name, is_dir, first_cluster, size, used_short):
    """Возвращает список 32-байтных записей каталога (LFN + короткая)."""
    res = try_short(name)
    need_lfn = True
    nt_flags = 0
    if res is not None:
        short, nt_flags, mixed = res
        if not mixed and short not in used_short:
            need_lfn = False
        else:
            short = short_alias(name, used_short)
    else:
        short = short_alias(name, used_short)
    used_short.add(short)
    entries = []
    if need_lfn:
        entries.extend(lfn_entries(name, short))
    e = bytearray(32)
    e[0:11] = short
    e[11] = ATTR_DIR if is_dir else ATTR_ARCHIVE
    e[12] = nt_flags if not need_lfn else 0
    struct.pack_into("<H", e, 20, (first_cluster >> 16) & 0xFFFF)
    struct.pack_into("<H", e, 26, first_cluster & 0xFFFF)
    struct.pack_into("<I", e, 28, size)
    entries.append(bytes(e))
    return entries


def dot_entry(name11, cluster):
    e = bytearray(32)
    e[0:11] = name11
    e[11] = ATTR_DIR
    struct.pack_into("<H", e, 20, (cluster >> 16) & 0xFFFF)
    struct.pack_into("<H", e, 26, cluster & 0xFFFF)
    return bytes(e)


def make_fat32(path, size_mb=64, label="KOSDISK"):
    total = size_mb * 1024 * 1024 // SECTOR
    fat_sec = 1
    while True:
        clusters = (total - RESERVED - FATS * fat_sec) // SPC
        need = ((clusters + 2) * 4 + SECTOR - 1) // SECTOR
        if need <= fat_sec:
            break
        fat_sec = need
    clusters = (total - RESERVED - FATS * fat_sec) // SPC
    if clusters < 65525:
        raise SystemExit("слишком мало места для FAT32: %d кластеров" % clusters)
    data_start = RESERVED + FATS * fat_sec

    fat = [0] * (fat_sec * SECTOR // 4)
    fat[0] = 0x0FFFFFF8
    fat[1] = 0x0FFFFFFF
    next_free = 2

    def alloc_chain(data):
        nonlocal next_free
        if not data:
            return 0
        n = (len(data) + SPC * SECTOR - 1) // (SPC * SECTOR)
        first = next_free
        for i in range(n):
            c = next_free
            next_free += 1
            if c >= clusters + 2:
                raise RuntimeError("образ переполнен")
            fat[c] = (c + 1) if i + 1 < n else 0x0FFFFFFF
        return first

    def cluster_lba(c):
        return data_start + (c - 2) * SPC

    files = {
        "readme.txt": (
            "kOS FAT32 test disk\n"
            "===================\n"
            "This file lives on the ATA disk (FAT32), not in ramfs.\n"
            "Try: disks, mount, ls /disk, cat /disk/readme.txt, df.\n"
        ).encode("ascii"),
        "hello.txt": b"Hello from FAT32 disk!\n",
        "empty.txt": b"",
        "a-very-long-file-name-for-lfn-test.txt": b"Long file name (LFN) works!\n",
        "MixedCase-Long-Name.txt": b"Mixed case long name works too.\n",
    }
    docs_files = {
        "notes.txt": b"Notes from /disk/docs/notes.txt\nSecond line.\n",
    }

    # Кластер 2 — корневой каталог, кластер 3 — подкаталог docs.
    root_cluster = 2
    docs_cluster = 3
    next_free = 4
    fat[root_cluster] = 0x0FFFFFFF
    fat[docs_cluster] = 0x0FFFFFFF

    # Сначала размещаем данные файлов.
    file_clusters = {}
    for name, data in files.items():
        first = alloc_chain(data)
        file_clusters[name] = (first, len(data))
    docs_file_clusters = {}
    for name, data in docs_files.items():
        first = alloc_chain(data)
        docs_file_clusters[name] = (first, len(data))

    # Собираем записи каталогов.
    used_root = set()
    root_entries = []
    for name, data in files.items():
        first, size = file_clusters[name]
        root_entries.extend(make_entry(name, False, first, size, used_root))
    root_entries.extend(make_entry("docs", True, docs_cluster, 0, used_root))

    used_docs = set()
    docs_entries = [
        dot_entry(b".          ", docs_cluster),
        dot_entry(b"..         ", 0),
    ]
    for name, data in docs_files.items():
        first, size = docs_file_clusters[name]
        docs_entries.extend(make_entry(name, False, first, size, used_docs))

    if len(root_entries) > 16 * SPC:
        raise RuntimeError("корневой каталог не помещается в один кластер")
    if len(docs_entries) > 16 * SPC:
        raise RuntimeError("каталог docs не помещается в один кластер")

    # BPB.
    bs = bytearray(SECTOR)
    bs[0:3] = b"\xEB\x58\x90"
    bs[3:11] = b"MSWIN4.1"
    struct.pack_into("<H", bs, 11, SECTOR)
    bs[13] = SPC
    struct.pack_into("<H", bs, 14, RESERVED)
    bs[16] = FATS
    struct.pack_into("<H", bs, 17, 0)
    struct.pack_into("<H", bs, 19, 0)
    bs[21] = 0xF8
    struct.pack_into("<H", bs, 22, 0)
    struct.pack_into("<H", bs, 24, 63)
    struct.pack_into("<H", bs, 26, 255)
    struct.pack_into("<I", bs, 28, 0)
    struct.pack_into("<I", bs, 32, total)
    struct.pack_into("<I", bs, 36, fat_sec)
    struct.pack_into("<H", bs, 40, 0)
    struct.pack_into("<H", bs, 42, 0)
    struct.pack_into("<I", bs, 44, root_cluster)
    struct.pack_into("<H", bs, 48, 1)
    struct.pack_into("<H", bs, 50, 6)
    bs[64] = 0x80
    bs[66] = 0x29
    struct.pack_into("<I", bs, 67, 0x4B4F5336)
    bs[71:82] = label.upper().ljust(11)[:11].encode("ascii")
    bs[82:90] = b"FAT32   "
    bs[510:512] = b"\x55\xAA"

    # FSInfo.
    fsinfo = bytearray(SECTOR)
    struct.pack_into("<I", fsinfo, 0, 0x41615252)
    struct.pack_into("<I", fsinfo, 484, 0x61417272)
    struct.pack_into("<I", fsinfo, 488, clusters - (next_free - 2))
    struct.pack_into("<I", fsinfo, 492, next_free)
    struct.pack_into("<I", fsinfo, 508, 0xAA550000)

    fat_bytes = bytearray(fat_sec * SECTOR)
    for i, v in enumerate(fat):
        struct.pack_into("<I", fat_bytes, i * 4, v)

    def write_sector(f, lba, data):
        f.seek(lba * SECTOR)
        f.write(data)

    with open(path, "wb") as f:
        f.truncate(total * SECTOR)
        write_sector(f, 0, bs)
        write_sector(f, 1, fsinfo)
        write_sector(f, 6, bs)
        for i in range(FATS):
            write_sector(f, RESERVED + i * fat_sec, fat_bytes)

        def write_cluster(c, data):
            buf = bytearray(SPC * SECTOR)
            buf[0:len(data)] = data
            write_sector(f, cluster_lba(c), buf)

        for name, data in files.items():
            first, _ = file_clusters[name]
            if first:
                write_cluster(first, data)
        for name, data in docs_files.items():
            first, _ = docs_file_clusters[name]
            if first:
                write_cluster(first, data)

        root_buf = bytearray(SPC * SECTOR)
        for i, e in enumerate(root_entries):
            root_buf[i * 32:(i + 1) * 32] = e
        write_sector(f, cluster_lba(root_cluster), root_buf)

        docs_buf = bytearray(SPC * SECTOR)
        for i, e in enumerate(docs_entries):
            docs_buf[i * 32:(i + 1) * 32] = e
        write_sector(f, cluster_lba(docs_cluster), docs_buf)

    print(
        "disk: %s (%d MB, %d clusters, fat %d sectors, label %s)"
        % (path, size_mb, clusters, fat_sec, label.upper())
    )
    print("files: " + ", ".join(sorted(files.keys())))
    print("docs:  " + ", ".join(sorted(docs_files.keys())))


if __name__ == "__main__":
    image = sys.argv[1] if len(sys.argv) > 1 else "out/disk.img"
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 64
    label = sys.argv[3] if len(sys.argv) > 3 else "KOSDISK"
    make_fat32(image, size, label)
