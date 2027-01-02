#!/usr/bin/env python3
# ==============================================================================
# kOS — сборка Alpine-слоя (Sway + Chromium + терминал)
# ==============================================================================
# Скачивает пакеты Alpine и раскладывает их в кеш. Пакеты потом пакуются прямо
# в initramfs (см. build-alpha.ps1) — получается настоящий Linux-десктоп.
#
# Запуск:
#   python apkfetch.py --plan       только посчитать размер
#   python apkfetch.py              скачать (кеш: build/pkgs)
# ==============================================================================

import gzip
import os
import re
import sys
import tarfile
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from io import BytesIO

ALPINE = "v3.24"
REPOS = ("main", "community")
ARCH = "x86_64"
MIRROR = "https://dl-cdn.alpinelinux.org/alpine/%s" % ALPINE

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.join(HERE, "cache")
PKGS = os.path.join(HERE, "pkgs")

# Корневые пакеты: то, что должно быть в системе.
ROOTS = [
    "musl", "busybox", "alpine-baselayout", "alpine-baselayout-data",
    "alpine-keys", "apk-tools", "ca-certificates", "tzdata",
    "sway", "swaybar", "swaynag", "wbg", "swaybg", "foot", "chromium", "mesa-dri-gallium",
    "swaylock", "swayidle",       # экран блокировки kOS (kos-screenlock) и автоблокировка
    "waybar",                      # верхняя панель в стиле omarchy
    "font-dejavu", "font-jetbrains-mono", "xkeyboard-config", "dbus", "dbus-daemon-launch-helper", "grim", "wl-clipboard",
    "font-cascadia-code-nerd",     # Cascadia Code + Nerd-иконки + кириллица
    "font-terminus",               # консольный шрифт с кириллицей (TUI, загрузка)
    "seatd", "libinput", "udev",   # udev = eudev, нужен libinput/wlroots
    "capitaine-cursors",           # нормальный курсор мыши (в Alpine нет темы по умолчанию)
    "mako", "libnotify",           # всплывающие уведомления (notify-send)

    # --- Базовые консольные утилиты (полноценные версии вместо applet-ов busybox) ---
    "coreutils", "findutils", "grep", "sed", "gawk",
    "tar", "gzip", "bzip2", "xz", "zstd", "zip", "unzip",
    "less", "nano", "vim", "diffutils", "patch", "bc",
    "which", "tree", "file", "jq", "ncurses", "dialog", "mc",

    # --- Процессы, отладка и мониторинг ---
    "procps-ng", "psmisc", "htop", "lsof", "strace", "sysstat",

    # --- Сеть ---
    "iproute2", "net-tools", "iputils", "bind-tools",
    "netcat-openbsd", "socat", "curl", "wget", "rsync", "openssh",
    "tcpdump", "traceroute", "whois", "ethtool", "bridge-utils", "wireless-tools",
    # NetworkManager + Wi-Fi: сам демон уже приходит через dracut-modules-network,
    # но без плагина networkmanager-wifi он не умеет управлять беспроводными
    # картами. wpa_supplicant — бэкенд Wi-Fi для NM, wireless-regdb — регионы.
    "networkmanager-wifi", "wpa_supplicant", "wireless-regdb",
    # Прошивки Wi-Fi для реальных карт (полный linux-firmware ~800 МБ, поэтому
    # берём только беспроводные семейства; amdgpu уже входит через mesa).
    "linux-firmware-intel", "linux-firmware-mediatek",
    "linux-firmware-ath10k", "linux-firmware-ath11k", "linux-firmware-ath12k",
    "linux-firmware-rtw88", "linux-firmware-rtw89", "linux-firmware-rtlwifi",
    "linux-firmware-brcm", "linux-firmware-mwlwifi", "linux-firmware-libertas",
    "linux-firmware-rtl_nic",

    # --- Диски, файловые системы и права ---
    # В Alpine v3.24 util-linux разбит на подпакеты, а util-linux — пустая мета.
    "e2fsprogs", "e2fsprogs-extra", "dosfstools", "parted", "smartmontools",
    "util-linux-misc", "util-linux-login", "hexdump",
    "shadow", "sudo", "hdparm", "squashfs-tools", "mtools",
    "syslinux", "lsblk",            # установщик kOS на диск (BIOS + UEFI)
    "exfatprogs", "f2fs-tools", "btrfs-progs", "xfsprogs",
    "cryptsetup", "mdadm", "lvm2", "iptables", "nftables",

    # --- Разработка и повседневные инструменты ---
    "git", "python3", "bash", "zsh", "tmux", "screen",
    "openssl", "sqlite", "pciutils", "usbutils",

    # --- White-hat / пентест (лёгкие пакеты, только легальный аудит) ---------
    # Сканеры и разведка сети.
    "nmap", "nmap-scripts", "nmap-ncat", "nmap-nping",
    "masscan", "arp-scan", "nbtscan",
    "mtr", "iperf3", "net-snmp-tools",
    # Анализ трафика (tcpdump уже в разделе «Сеть»).
    "ngrep", "tcpflow", "nethogs", "iftop",
    # TLS/веб и аудит Wi-Fi (только собственные точки доступа).
    "sslscan", "ffuf", "aircrack-ng",
    # Отладка и реверс-инжиниринг (strace уже в разделе «Процессы»).
    "ltrace", "binutils", "gdb",

    # --- игры и графика -------------------------------------------------------
    # SDL2: окна, ввод, 2D-рендер. В Alpine 3.24 sdl2_image/mixer/ttf тянут
    # sdl2-compat + sdl3 — это совместимый слой, libSDL2-2.0.so.0 остаётся.
    "sdl2", "sdl2_image", "sdl2_mixer", "sdl2_ttf",
    # Vulkan: loader + lavapipe (программный рендер в QEMU), virtio (Venus для
    # virtio-gpu-gl) и intel (для реальных видеокарт Intel).
    "vulkan-loader", "mesa-vulkan-swrast", "mesa-vulkan-virtio", "mesa-vulkan-intel",
    "vulkan-tools",                # vulkaninfo — проверка Vulkan в системе
    # Звук: ALSA (QEMU отдаёт intel-hda), утилиты amixer/aplay/speaker-test.
    "alsa-lib", "alsa-utils", "alsa-ucm-conf", "alsa-topology-conf",
    # Ввод: evdev/геймпады и тестовые утилиты.
    "libevdev", "evtest", "linuxconsoletools",
    # Классика для терминала (SDL-игра kos-snake лежит в rootfs-gfx/usr/bin).
    "nethack",
    "sdl2_net",                    # сетевые функции SDL2 (Doom)
    "glycin-loaders-all",          # загрузчики картинок для gdk-pixbuf (Waybar, swaybg)
    "mount",                       # util-linux mount: rbind/move для bwrap в initramfs
]


class Pkg:
    def __init__(self, fields, repo):
        self.repo = repo
        self.name = fields.get("P", "")
        self.version = fields.get("V", "")
        self.size = int(fields.get("S", "0") or 0)
        self.installed = int(fields.get("I", "0") or 0)
        self.deps = fields.get("D", "").split()
        self.provides = fields.get("p", "").split()
        self.priority = int(fields.get("k", "0") or 0)

    @property
    def key(self):
        return "%s-%s" % (self.name, self.version)

    @property
    def url(self):
        return "%s/%s/%s/%s.apk" % (MIRROR, self.repo, ARCH, self.key)

    @property
    def path(self):
        return os.path.join(PKGS, self.key + ".apk")


def fetch(url, dest, size=None):
    if os.path.exists(dest) and os.path.getsize(dest) > 0:
        if size is None or os.path.getsize(dest) == size:
            return dest
    tmp = dest + ".part"
    last = None
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "kOS-build/1.0"})
            with urllib.request.urlopen(req, timeout=180) as r, open(tmp, "wb") as f:
                while True:
                    chunk = r.read(1 << 20)
                    if not chunk:
                        break
                    f.write(chunk)
            got = os.path.getsize(tmp)
            if size is not None and got != size:
                os.unlink(tmp)
                raise IOError("size mismatch for %s: expected %d, got %d" % (url, size, got))
            os.replace(tmp, dest)
            return dest
        except Exception as e:
            last = e
            time.sleep(2)
    raise last


def load_index(repo):
    dest = os.path.join(CACHE, "APKINDEX-%s-%s.tar.gz" % (ALPINE, repo))
    fetch("%s/%s/%s/APKINDEX.tar.gz" % (MIRROR, repo, ARCH), dest)
    with tarfile.open(dest, "r:gz") as tar:
        member = [m for m in tar.getmembers() if m.name == "APKINDEX"][0]
        text = tar.extractfile(member).read().decode("utf-8", "replace")

    pkgs = []
    for block in text.split("\n\n"):
        fields = {}
        for line in block.splitlines():
            if len(line) > 2 and line[1] == ":":
                fields[line[0]] = line[2:].strip()
        if fields.get("P"):
            pkgs.append(Pkg(fields, repo))
    return pkgs


def ver_key(v):
    parts = re.split(r"([0-9]+)", v)
    return [(0, int(p)) if p.isdigit() else (1, p) for p in parts]


def best(candidates):
    # Больше версия, потом выше priority, потом меньше размер.
    return sorted(candidates, key=lambda p: (ver_key(p.version), p.priority, -p.size))[-1]


def strip_constraint(dep):
    return re.split(r"[=<>~]", dep, 1)[0]


def resolve():
    all_pkgs = []
    for repo in REPOS:
        all_pkgs.extend(load_index(repo))

    by_name = {}
    by_provide = {}
    for p in all_pkgs:
        by_name.setdefault(p.name, []).append(p)
        for prov in p.provides:
            by_provide.setdefault(strip_constraint(prov), []).append(p)

    chosen = {}
    unresolved = set()

    def pick(dep):
        key = strip_constraint(dep)
        if key.startswith("!"):
            return None
        if key in by_name:
            return best(by_name[key])
        if key in by_provide:
            # Если провайдер явно запрошен в ROOTS (например, sdl2, а не
            # sdl2-compat), выбираем именно его.
            preferred = [p for p in by_provide[key] if p.name in ROOTS]
            if preferred:
                return best(preferred)
            return best(by_provide[key])
        return None

    def visit(dep, chain):
        # "!пакет" — это конфликт, а не отсутствующая зависимость.
        if dep.startswith("!"):
            return
        pkg = pick(dep)
        if pkg is None:
            unresolved.add(dep)
            return
        if pkg.name in chosen:
            cur = chosen[pkg.name]
            if ver_key(pkg.version) > ver_key(cur.version):
                chosen[pkg.name] = pkg
            return
        chosen[pkg.name] = pkg
        for d in pkg.deps:
            visit(d, chain + [pkg.name])

    for root in ROOTS:
        visit(root, [])

    return list(chosen.values()), unresolved


def order_deps(pkgs):
    """Зависимости раньше зависимых: так распаковка предсказуема."""
    by_name = {p.name: p for p in pkgs}
    out = []
    seen = set()

    def walk(p):
        if p.name in seen:
            return
        seen.add(p.name)
        for d in p.deps:
            key = strip_constraint(d)
            if key in by_name:
                walk(by_name[key])
        out.append(p)

    for p in sorted(pkgs, key=lambda x: x.name):
        walk(p)
    return out


def main():
    os.makedirs(PKGS, exist_ok=True)
    os.makedirs(CACHE, exist_ok=True)

    pkgs, unresolved = resolve()
    pkgs = order_deps(pkgs)

    total = sum(p.size for p in pkgs)
    print("packages: %d, download: %.1f MB, installed: %.0f MB"
          % (len(pkgs), total / 1e6, sum(p.installed for p in pkgs) / 1e6))
    if unresolved:
        print("unresolved (%d): %s" % (len(unresolved), " ".join(sorted(unresolved))[:400]))

    if "--plan" in sys.argv:
        for p in pkgs:
            print("  %-40s %6.1f MB" % (p.key, p.size / 1e6))
        return

    def get(p):
        fetch(p.url, p.path, p.size)
        return p.path

    with ThreadPoolExecutor(max_workers=8) as pool:
        paths = list(pool.map(get, pkgs))

    listfile = os.path.join(HERE, "out", "apk-list.txt")
    os.makedirs(os.path.dirname(listfile), exist_ok=True)
    with open(listfile, "w", encoding="utf-8") as f:
        for p in pkgs:
            f.write("apk:%s\n" % p.path)
    with open(os.path.join(HERE, "out", "apk-manifest.txt"), "w", encoding="utf-8") as f:
        for p in pkgs:
            f.write("%s (%s)\n" % (p.key, p.repo))
    print("downloaded: %d, list: %s" % (len(paths), listfile))


if __name__ == "__main__":
    main()
