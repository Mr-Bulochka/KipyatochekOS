#!/usr/bin/env python3
"""Generate THIRD_PARTY_NOTICES.md from the Alpine packages in build/pkgs/*.apk.

Reads .PKGINFO (pkgname, pkgver, license, origin, commit) from every .apk in
build/pkgs and writes a deterministic third-party notices file at the repo root.
"""
import glob
import os
import re
import sys
import tarfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PKGS = os.path.join(ROOT, "build", "pkgs")
OUT = os.path.join(ROOT, "THIRD_PARTY_NOTICES.md")

ALPINE_VERSION = "v3.24"
APORTS_COMMIT = "https://gitlab.alpinelinux.org/alpine/aports/-/commit/{commit}"
ALPINE_REPO = "https://dl-cdn.alpinelinux.org/alpine/" + ALPINE_VERSION
ALPINE_CDN = "https://dl-cdn.alpinelinux.org/alpine/" + ALPINE_VERSION


def read_pkginfo(path):
    info = {}
    with tarfile.open(path, "r:gz") as tar:
        for member in tar.getmembers():
            if not member.name.endswith(".PKGINFO"):
                continue
            data = tar.extractfile(member).read().decode("utf-8", "replace")
            for line in data.splitlines():
                if not line or line.startswith("#"):
                    continue
                m = re.match(r"^([a-zA-Z0-9_]+)\s*=\s*(.*)$", line)
                if m:
                    info.setdefault(m.group(1), m.group(2).strip())
            break
    return info


def package_paths():
    listing = os.path.join(ROOT, "build", "out", "apk-list.txt")
    if os.path.exists(listing):
        paths = []
        with open(listing, encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if line.startswith("apk:"):
                    paths.append(line[4:])
        if paths:
            return sorted(paths)
    return sorted(glob.glob(os.path.join(PKGS, "*.apk")))


def collect():
    pkgs = []
    for path in package_paths():
        info = read_pkginfo(path)
        if not info.get("pkgname"):
            continue
        pkgs.append({
            "pkgname": info.get("pkgname", ""),
            "pkgver": info.get("pkgver", ""),
            "license": info.get("license", "unknown"),
            "origin": info.get("origin", ""),
            "commit": info.get("commit", ""),
            "url": info.get("url", ""),
        })
    pkgs.sort(key=lambda p: (p["pkgname"], p["pkgver"]))
    return pkgs


def summarize(pkgs):
    counts = {}
    for p in pkgs:
        counts[p["license"]] = counts.get(p["license"], 0) + 1
    return sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))


def md_escape(text):
    return str(text).replace("|", "\\|")


def build(pkgs):
    lines = []
    a = lines.append
    a("# Third-Party Notices")
    a("")
    a("kOS is built on top of Alpine Linux " + ALPINE_VERSION + " packages and includes")
    a("components under many different free and open-source licenses. This file is")
    a("generated automatically from the `.PKGINFO` metadata of every package in")
    a("`build/pkgs/*.apk` by `build/gen_third_party.py`; re-run that script whenever")
    a("the package set changes.")
    a("")
    a("## Summary")
    a("")
    a("- Packages in the image: **%d**" % len(pkgs))
    a("- License expressions: **%d**" % len(summarize(pkgs)))
    a("- kOS's own code: PolyForm Noncommercial 1.0.0 (see `LICENSE` and below)")
    a("- Canonical license texts: `licenses/`")
    a("- Written offer of source code for GPL/LGPL/AGPL components: `SOURCE_OFFER.md`")
    a("")
    a("### License expressions across packages")
    a("")
    a("| License expression | Packages |")
    a("| --- | ---: |")
    for lic, count in summarize(pkgs):
        a("| %s | %d |" % (md_escape(lic), count))
    a("")
    a("## Alpine Linux packages")
    a("")
    a("Package metadata comes from the Alpine `.apk` archives themselves. Sources for")
    a("each package are the Alpine `aports` tree at the recorded commit:")
    a("")
    a("- aports repository: <https://gitlab.alpinelinux.org/alpine/aports>")
    a("- aports commit for each row: <https://gitlab.alpinelinux.org/alpine/aports/-/commit/COMMIT>")
    a("- Alpine mirrors: <" + ALPINE_REPO + "/>")
    a("")
    a("| Package | Version | License | Origin | aports commit |")
    a("| --- | --- | --- | --- | --- |")
    for p in pkgs:
        commit = p["commit"] or "-"
        origin = p["origin"] or "-"
        a("| %s | %s | %s | %s | %s |" % (
            md_escape(p["pkgname"]), md_escape(p["pkgver"]),
            md_escape(p["license"]), md_escape(origin), md_escape(commit)))
    a("")
    a("## kOS own code - PolyForm Noncommercial 1.0.0")
    a("")
    a("The kOS project's own source code (kernel, shell, desktop, utilities, build")
    a("scripts and generated assets) is licensed under the PolyForm Noncommercial")
    a("License 1.0.0. The full text is in `LICENSE` at the repository root. This")
    a("license does not apply to third-party components bundled with kOS; those")
    a("remain under their own licenses.")
    a("")
    a("## Doom / doomgeneric - GNU GPL v2")
    a("")
    a("The kOS Doom port uses `doomgeneric` and id Software's Doom source release,")
    a("distributed under the GNU General Public License version 2. The doomgeneric")
    a("sources are included in this repository under `games/doom/doomgeneric/`,")
    a("with the license text in `games/doom/doomgeneric/LICENSE` and a copy in")
    a("`licenses/GPL-2.0.txt`. `doom1.wad` is the freely redistributable shareware")
    a("episode from id Software.")
    a("")
    a("## Fonts - SIL Open Font License 1.1")
    a("")
    a("Fonts bundled with kOS (for example JetBrains Mono and CaskaydiaCove Nerd")
    a("Font in `build/fonts/` and `rootfs-gfx/usr/share/fonts/`) are distributed")
    a("under the SIL Open Font License 1.1. The full text is in `licenses/OFL-1.1.txt`.")
    a("")
    a("## ASCII art cup - CC BY 4.0")
    a("")
    a("The ASCII coffee cup used by `kos-dash` and `kos-fetch`")
    a("(`rootfs-gfx/etc/kos/ascii/`) is by TextEditor.com")
    a("(<https://texteditor.com/gallery/food/#art-coffee>), licensed under Creative")
    a("Commons Attribution 4.0 International. See `licenses/CC-BY-4.0.txt`.")
    a("")
    a("## Rust standard library, SDL2, musl and Chromium")
    a("")
    a("- Rust applications in `rust/` are built with the Rust toolchain. The Rust")
    a("  standard library is dual-licensed MIT/Apache-2.0; texts are in")
    a("  `licenses/MIT.txt` and `licenses/Apache-2.0.txt`.")
    a("- SDL2 (if present in the image) is licensed under the zlib license; see")
    a("  `licenses/Zlib.txt`.")
    a("- musl libc and the Alpine package set are covered by their package licenses")
    a("  in the table above; musl is MIT-licensed (`licenses/MIT.txt`).")
    a("- Chromium is BSD-3-Clause and includes many third-party components; see")
    a("  `licenses/BSD-3-Clause.txt` and the Chromium source tree bundled in the")
    a("  Alpine `chromium` packages.")
    a("")
    a("## Source code offer")
    a("")
    a("For GPL, LGPL and AGPL components, see `SOURCE_OFFER.md` for the written")
    a("offer describing where to obtain the corresponding source code and how to")
    a("request it.")
    a("")
    return "\n".join(lines)


def main():
    pkgs = collect()
    if not pkgs:
        print("no packages found in", PKGS, file=sys.stderr)
        return 1
    text = build(pkgs)
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print("wrote %s (%d packages)" % (OUT, len(pkgs)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
