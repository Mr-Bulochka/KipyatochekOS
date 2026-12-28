#!/usr/bin/env python3
# ==============================================================================
# kOS «Косынка» — подготовка библиотек для линковки
# ==============================================================================
# Раскладывает в build/cache/sdl2-link:
#   libSDL2-2.0.so — из пакета sdl2 (Alpine community);
#   libc.so        — динамический линкер musl (из пакета musl);
#   libgcc_s.so    — libunwind.a из sysroot Rust (rustc просит -lgcc_s).
# ==============================================================================

import glob
import os
import shutil
import subprocess
import sys
import tarfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PKGS = os.path.join(ROOT, "build", "pkgs")
OUT = os.path.join(ROOT, "build", "cache", "sdl2-link")


def find_pkg(prefix):
    hits = sorted(glob.glob(os.path.join(PKGS, prefix + "-*.apk")))
    if not hits:
        print("missing %s package; run: python build/apkfetch.py" % prefix, file=sys.stderr)
        sys.exit(1)
    return hits[-1]


def extract_member(apk, member, dest):
    with tarfile.open(apk, "r:gz") as tar:
        for ti in tar:
            if ti.name.lstrip("./") == member:
                f = tar.extractfile(ti)
                if f is None:
                    raise RuntimeError("cannot extract " + member)
                with open(dest, "wb") as out:
                    shutil.copyfileobj(f, out)
                return
    raise RuntimeError("member not found: %s in %s" % (member, apk))


def find_rustc():
    home = os.path.expanduser("~")
    for cand in (
        os.path.join(home, ".cargo", "bin", "rustc.exe"),
        os.path.join(home, ".cargo", "bin", "rustc"),
    ):
        if os.path.exists(cand):
            return cand
    return "rustc"


def main():
    os.makedirs(OUT, exist_ok=True)
    sdl = find_pkg("sdl2")
    musl = find_pkg("musl")

    # libSDL2-2.0.so.0.3200.10 -> libSDL2-2.0.so (имя, которое ищет линкер).
    with tarfile.open(sdl, "r:gz") as tar:
        members = [
            m
            for m in tar.getmembers()
            if m.name.startswith("usr/lib/libSDL2-2.0.so.0.") and m.isfile()
        ]
        if not members:
            raise RuntimeError("libSDL2-2.0.so.0.* not found in " + sdl)
        member = sorted(members, key=lambda m: m.name)[-1]
        with tar.extractfile(member) as f, open(
            os.path.join(OUT, "libSDL2-2.0.so"), "wb"
        ) as out:
            shutil.copyfileobj(f, out)

    # Динамический линкер musl одновременно является libc.so.
    extract_member(musl, "lib/ld-musl-x86_64.so.1", os.path.join(OUT, "libc.so"))

    # rustc для musl по умолчанию просит -lgcc_s; в sysroot есть libunwind.a.
    rustc = find_rustc()
    sysroot = subprocess.check_output([rustc, "--print", "sysroot"], text=True).strip()
    unwind = os.path.join(
        sysroot,
        "lib",
        "rustlib",
        "x86_64-unknown-linux-musl",
        "lib",
        "self-contained",
        "libunwind.a",
    )
    if not os.path.exists(unwind):
        raise RuntimeError("libunwind.a not found: " + unwind)
    shutil.copyfile(unwind, os.path.join(OUT, "libgcc_s.so"))

    print("link dir ready:", OUT)


if __name__ == "__main__":
    main()
