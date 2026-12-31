#!/usr/bin/env python3
# ==============================================================================
# kOS — сборка kos-installer-gui (Rust, musl, динамическая линковка с SDL2)
# ==============================================================================
# Как kos-settings-pixel и kos-desktop, линкуемся с системными
# libSDL2-2.0.so.0, libSDL2_ttf-2.0.so.0 и libSDL2_image-2.0.so.0 из образа kOS.
# Библиотеки для линковки достаём из уже скачанных пакетов Alpine (build/pkgs).
#
# Запуск: python rust/build-installer.py [output]
# ==============================================================================

import glob
import os
import re
import shutil
import subprocess
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PKGS = os.path.join(ROOT, "build", "pkgs")
LINK = os.path.join(ROOT, "build", "cache", "installer-link")
SRC = os.path.join(HERE, "kos-installer", "src", "main.rs")
BIN = os.path.join(ROOT, "build", "cache", "kos-installer-gui")
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
    ROOT, "rootfs-gfx", "usr", "bin", "kos-installer-gui"
)


def pkg_sort_key(path):
    """Естественная сортировка имён пакетов: 2.32.10 новее 2.32.9."""
    tokens = re.findall(r"\d+|\D+", os.path.basename(path))
    return tuple((0, int(t)) if t.isdigit() else (1, t) for t in tokens)


def find_pkg(pattern):
    hits = sorted(glob.glob(os.path.join(PKGS, pattern)), key=pkg_sort_key)
    if not hits:
        raise SystemExit(
            "не найден пакет %s в build/pkgs (сначала запусти build/apkfetch.py)" % pattern
        )
    return hits[-1]


def extract_file(apk, match, dest):
    """Достаёт из .apk обычный файл, имя которого подходит под match(name)."""
    with tarfile.open(apk, "r:gz") as tar:
        for ti in tar:
            name = ti.name.lstrip("./")
            if ti.isfile() and match(name):
                member = tar.extractfile(ti)
                if member is None:
                    return False
                with open(dest, "wb") as f:
                    shutil.copyfileobj(member, f)
                os.chmod(dest, 0o755)
                return True
    return False


def main():
    os.makedirs(LINK, exist_ok=True)

    musl_apk = find_pkg("musl-[0-9]*.apk")
    libc = os.path.join(LINK, "libc.so")
    if not extract_file(musl_apk, lambda n: n == "lib/ld-musl-x86_64.so.1", libc):
        raise SystemExit("в musl-пакете нет lib/ld-musl-x86_64.so.1")
    shutil.copyfile(libc, os.path.join(LINK, "libgcc_s.so"))

    sdl_apk = None
    for pattern in ("sdl2-compat-*.apk", "sdl2-*.apk"):
        hits = sorted(glob.glob(os.path.join(PKGS, pattern)), key=pkg_sort_key)
        if hits:
            sdl_apk = hits[-1]
            break
    if not sdl_apk:
        raise SystemExit("не найден пакет sdl2-compat/sdl2 в build/pkgs")
    sdl_so = os.path.join(LINK, "libSDL2-2.0.so")
    if not extract_file(
        sdl_apk,
        lambda n: n.startswith("usr/lib/libSDL2-2.0.so.0."),
        sdl_so,
    ):
        raise SystemExit("в %s нет libSDL2-2.0.so.0.*" % os.path.basename(sdl_apk))

    ttf_apk = find_pkg("sdl2_ttf-*.apk")
    ttf_so = os.path.join(LINK, "libSDL2_ttf-2.0.so")
    if not extract_file(
        ttf_apk,
        lambda n: n.startswith("usr/lib/libSDL2_ttf-2.0.so.0."),
        ttf_so,
    ):
        raise SystemExit("в %s нет libSDL2_ttf-2.0.so.0.*" % os.path.basename(ttf_apk))

    img_apk = find_pkg("sdl2_image-*.apk")
    img_so = os.path.join(LINK, "libSDL2_image-2.0.so")
    if not extract_file(
        img_apk,
        lambda n: n.startswith("usr/lib/libSDL2_image-2.0.so.0."),
        img_so,
    ):
        raise SystemExit("в %s нет libSDL2_image-2.0.so.0.*" % os.path.basename(img_apk))

    rustc = os.environ.get("RUSTC")
    if not rustc:
        cargo_bin = os.path.join(os.path.expanduser("~"), ".cargo", "bin", "rustc")
        rustc = cargo_bin + (".exe" if os.name == "nt" else "")
        if not os.path.exists(rustc):
            rustc = "rustc"
    sysroot = subprocess.check_output([rustc, "--print", "sysroot"], text=True).strip()
    self_contained = os.path.join(
        sysroot, "lib", "rustlib", "x86_64-unknown-linux-musl", "lib", "self-contained"
    )
    if not os.path.isdir(self_contained):
        raise SystemExit("не найден каталог self-contained: %s" % self_contained)

    os.makedirs(os.path.dirname(os.path.abspath(BIN)), exist_ok=True)
    cmd = [
        rustc,
        "--edition",
        "2021",
        "--target",
        "x86_64-unknown-linux-musl",
        "-C",
        "linker=rust-lld",
        "-C",
        "target-feature=-crt-static",
        "-L",
        "native=" + LINK,
        "-C",
        "link-arg=-lSDL2-2.0",
        "-C",
        "link-arg=-lSDL2_ttf-2.0",
        "-C",
        "link-arg=-lSDL2_image-2.0",
        "-C",
        "link-arg=" + os.path.join(self_contained, "Scrt1.o"),
        "-C",
        "link-arg=" + os.path.join(self_contained, "crti.o"),
        "-C",
        "link-arg=" + os.path.join(self_contained, "crtn.o"),
        "-C",
        "link-arg=" + os.path.join(self_contained, "libunwind.a"),
        "-C",
        "link-arg=--dynamic-linker=/lib/ld-musl-x86_64.so.1",
        "-C",
        "opt-level=s",
        "-C",
        "strip=symbols",
        "-C",
        "panic=abort",
        "-C",
        "codegen-units=1",
        SRC,
        "-o",
        BIN,
    ]
    subprocess.check_call(cmd)
    os.makedirs(os.path.dirname(os.path.abspath(OUT)), exist_ok=True)
    shutil.copy2(BIN, OUT)
    os.chmod(OUT, 0o755)
    print("built %s (%d bytes)" % (OUT, os.path.getsize(OUT)))


if __name__ == "__main__":
    main()
