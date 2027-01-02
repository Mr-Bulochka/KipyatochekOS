#!/usr/bin/env python3
# ==============================================================================
# kOS — сборка initramfs (newc cpio + gzip)
# ==============================================================================
# Собирает загрузочный архив из нескольких источников:
#   dir:<каталог>       — обычное дерево файлов (kOS rootfs)
#   apk:<файл.apk>      — пакет Alpine (tar.gz), распаковывается прямо в архив
#   link:<путь>=<цель>  — симлинк (например, link:bin/sh=/bin/busybox)
#
# Поздние источники перекрывают ранние. Так kOS-файлы кладутся поверх Alpine,
# а пакеты Alpine — поверх базового busybox-дерева.
#
# Файлы не держатся в памяти целиком: содержимое apk-файлов временно пишется
# на диск и потом потоково упаковывается в gzip. Иначе alpha-образ (>1 ГБ)
# не помещается в память вместе с Python-объектами.
#
# Запуск: python mkcpio.py out.cpio.gz dir:rootfs [apk:foo.apk ...]
# ==============================================================================

import gzip
import os
import shutil
import sys
import tarfile
import tempfile

# Типы записей newc
S_IFREG = 0o100000
S_IFDIR = 0o040000
S_IFLNK = 0o120000

CHUNK = 1 << 20


class Entry:
    """Один элемент будущего архива."""

    def __init__(self, name, mode, kind, data=b"", link="", src="", size=0):
        self.name = name.strip("/") or "."
        self.mode = mode
        self.kind = kind      # "file" | "dir" | "link"
        self.data = data      # небольшие данные (симлинки и т.п.)
        self.link = link
        self.src = src        # путь к файлу на диске для потоковой записи
        self.size = size if src else len(data)


def write_entry(out, entry, ino, nlink=1):
    """Одна запись в формате newc cpio."""
    name_bytes = entry.name.encode("utf-8") + b"\x00"

    if entry.kind == "dir":
        mode = S_IFDIR | (entry.mode & 0o7777)
        size = 0
    elif entry.kind == "link":
        mode = S_IFLNK | 0o777
        entry.data = entry.link.encode("utf-8")
        size = len(entry.data)
    else:
        mode = S_IFREG | (entry.mode & 0o7777)
        size = entry.size

    fields = [
        ino, mode, 0, 0, nlink, 0, size,
        0, 0, 0, 0, len(name_bytes), 0,
    ]
    out.write(b"070701" + b"".join(b"%08X" % f for f in fields))
    out.write(name_bytes)
    # Выравнивание считается от начала записи: 110-байтный заголовок + имя.
    out.write(b"\x00" * ((-(110 + len(name_bytes))) % 4))

    if entry.kind == "file" and entry.src:
        remaining = size
        with open(entry.src, "rb") as f:
            while remaining > 0:
                chunk = f.read(min(CHUNK, remaining))
                if not chunk:
                    raise IOError("файл короче ожидаемого: %s" % entry.src)
                out.write(chunk)
                remaining -= len(chunk)
    elif size:
        out.write(entry.data)
    out.write(b"\x00" * ((-size) % 4))


def is_executable(name):
    if name == "init":
        return True
    if name.startswith(("bin/", "sbin/", "usr/bin/", "usr/sbin/")):
        return True
    return name.endswith(".sh")


def load_dir(root, into):
    """Читает обычный каталог с диска."""
    for dirpath, _dirnames, filenames in os.walk(root):
        rel = os.path.relpath(dirpath, root)
        name = "." if rel == "." else rel.replace("\\", "/")
        into[name] = Entry(name, 0o755, "dir")

        for filename in filenames:
            full = os.path.join(dirpath, filename)
            relf = os.path.relpath(full, root).replace("\\", "/")
            if os.path.islink(full):
                into[relf] = Entry(relf, 0o777, "link", link=os.readlink(full).replace("\\", "/"))
                continue
            mode = 0o755 if is_executable(relf) else 0o644
            into[relf] = Entry(relf, mode, "file", src=full, size=os.path.getsize(full))


def load_apk(path, into, tmpdir, counter):
    """Читает .apk (tar.gz) и добавляет файлы в архив."""
    with tarfile.open(path, "r:gz") as tar:
        for ti in tar:
            name = ti.name.replace("\\", "/")
            while name.startswith("./"):
                name = name[2:]
            name = name.strip("/")
            # Служебные файлы пакета (.PKGINFO, .INSTALL, .post-install и т.п.)
            # не нужны в корне системы.
            if not name or name.startswith("."):
                continue

            if ti.isdir():
                if name not in into:
                    into[name] = Entry(name, ti.mode & 0o7777, "dir")
                continue

            if ti.issym():
                into[name] = Entry(name, 0o777, "link", link=ti.linkname)
                continue

            if ti.islnk():
                # Жёсткая ссылка: если цель уже прочитана — переиспользуем её
                # файл, иначе оставляем симлинк (для alpha этого достаточно).
                target = into.get(ti.linkname.strip("./"))
                if target is not None and target.kind == "file":
                    if target.src:
                        into[name] = Entry(name, ti.mode & 0o7777, "file",
                                           src=target.src, size=target.size)
                    else:
                        into[name] = Entry(name, ti.mode & 0o7777, "file",
                                           data=target.data)
                else:
                    into[name] = Entry(name, 0o777, "link", link="/" + ti.linkname.lstrip("./"))
                continue

            if ti.isfile():
                fh = tar.extractfile(ti)
                if fh is None:
                    into[name] = Entry(name, ti.mode & 0o7777, "file")
                    continue
                counter[0] += 1
                tmp = os.path.join(tmpdir, "f%d" % counter[0])
                with open(tmp, "wb") as out:
                    shutil.copyfileobj(fh, out, CHUNK)
                into[name] = Entry(name, ti.mode & 0o7777, "file",
                                   src=tmp, size=ti.size)


def main():
    if len(sys.argv) < 3:
        print("usage: mkcpio.py <output.cpio.gz> dir:<path> [apk:<file.apk> ...]")
        sys.exit(1)

    output = sys.argv[1]
    entries = {}

    specs = []
    for spec in sys.argv[2:]:
        # @файл — список источников построчно (иначе не влезает в лимит Windows).
        if spec.startswith("@"):
            with open(spec[1:], encoding="utf-8") as f:
                specs.extend(line.strip() for line in f if line.strip())
        else:
            specs.append(spec)

    with tempfile.TemporaryDirectory(prefix="kos-cpio-") as tmpdir:
        counter = [0]
        for spec in specs:
            kind, _, path = spec.partition(":")
            if kind == "dir":
                load_dir(path, entries)
            elif kind == "apk":
                load_apk(path, entries, tmpdir, counter)
            elif kind == "link":
                # link:bin/sh=/bin/busybox — поздний источник перекрывает apk-пакет
                # (в Alpine /bin/sh может оказаться ссылкой на yash).
                name, sep, target = path.partition("=")
                if not sep or not name or not target:
                    print("bad link spec: %s" % spec)
                    sys.exit(1)
                name = name.strip("/")
                entries[name] = Entry(name, 0o777, "link", link=target)
            else:
                print("unknown source: %s" % spec)
                sys.exit(1)

        # Каталоги обязаны идти раньше содержимого.
        ordered = sorted(entries.values(), key=lambda e: (0 if e.kind == "dir" else 1, e.name))

        # Пишем cpio сразу в gzip, не собирая весь образ в BytesIO: несжатый
        # alpha-образ больше гигабайта, и копия в памяти легко упирается в лимит.
        ino = 1
        with open(output, "wb") as f:
            with gzip.GzipFile(filename="", mode="wb", fileobj=f, mtime=0, compresslevel=6) as gz:
                for entry in ordered:
                    # setuid/setgid срезаем: в alpha не нужны и опасны.
                    # Исключение — dbus-daemon-launch-helper: без setuid root
                    # системный D-Bus не активирует wpa_supplicant и сервисы NM.
                    # В apk он root:messagebus 4750, а mkcpio пишет uid/gid 0:0,
                    # поэтому добавляем o+rx, чтобы его мог запустить messagebus.
                    if entry.name == "usr/libexec/dbus-daemon-launch-helper":
                        entry.mode = (entry.mode | 0o4000 | 0o005) & 0o4777
                    else:
                        entry.mode &= ~0o6000
                    write_entry(gz, entry, ino=ino)
                    ino += 1
                write_entry(gz, Entry("TRAILER!!!", 0, "file"), ino=ino)

    print("initramfs: %s (%d MB)" % (output, os.path.getsize(output) // (1024 * 1024)))


if __name__ == "__main__":
    main()
