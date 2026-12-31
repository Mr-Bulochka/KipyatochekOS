#!/usr/bin/env python3
"""Write combined SHA256SUMS for beta and New Year edition artifacts."""
import hashlib
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "build", "out")
FILES = [
    "kOS-beta.iso",
    "kOS-beta-initramfs.cpio.gz",
    "kOS-beta-vmlinuz",
    "kOS-beta.sha256",
    "kOS-beta.version",
    "kOS-beta-build.txt",
    "kOS-newyear.iso",
    "kOS-newyear-initramfs.cpio.gz",
    "kOS-newyear-vmlinuz",
    "kOS-newyear.sha256",
    "kOS-newyear.version",
    "kOS-newyear-build.txt",
]


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    lines = []
    missing = []
    for name in FILES:
        path = os.path.join(OUT, name)
        if not os.path.isfile(path):
            missing.append(name)
            continue
        lines.append("%s  %s" % (digest(path), name))
    if missing:
        print("missing: %s" % ", ".join(missing), file=sys.stderr)
        return 1
    sums = os.path.join(OUT, "SHA256SUMS")
    with open(sums, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print("SHA256SUMS: %d files" % len(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
