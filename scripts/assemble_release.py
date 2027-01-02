#!/usr/bin/env python3
"""Собирает частично загруженные ассеты релиза в целые файлы и загружает их в черновик."""
import hashlib
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

REPO = os.environ.get("GITHUB_REPOSITORY", "Mr-Bulochka/KipyatochekOS")
RELEASE_ID = "504851801"
TOKEN = os.environ["GH_TOKEN"]

TARGETS = {
    "kOS-beta.iso": {
        "size": 728973312,
        "sha256": "b66f825de85f606e474af301eaac35882fa0bb815a3c6aad1a8ebce84ea0cf35",
    },
    "kOS-newyear.iso": {
        "size": 728973312,
        "sha256": "93c7f7ebababcf898502698b78d40507192f16e134d88edafdfb6170d5e1737b",
    },
    "kOS-beta-initramfs.cpio.gz": {
        "size": 713271555,
        "sha256": "0e480b9bc8ded30906ad0dfedb148e13a607bf6e7ea1cf3697c6ee317f4f2c8c",
    },
    "kOS-newyear-initramfs.cpio.gz": {
        "size": 713271578,
        "sha256": "9563f13e4d45bb548c9a04bc82275144d463afd70106c7007bd16faa384869f7",
    },
}

API = "https://api.github.com/repos/" + REPO
HEADERS = {
    "Authorization": "Bearer " + TOKEN,
    "Accept": "application/vnd.github+json",
    "User-Agent": "kos-assemble",
}


def api(method, url, data=None):
    body = json.dumps(data).encode() if data is not None else None
    h = dict(HEADERS)
    if body is not None:
        h["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=body, headers=h, method=method)
    with urllib.request.urlopen(req, timeout=120) as r:
        raw = r.read().decode()
        return json.loads(raw) if raw.strip() else None


def release():
    return api("GET", "%s/releases/%s" % (API, RELEASE_ID))


def release_assets():
    out = []
    page = 1
    while True:
        batch = api("GET", "%s/releases/%s/assets?per_page=100&page=%d" % (API, RELEASE_ID, page))
        if not batch:
            break
        out.extend(batch)
        page += 1
    return out


def curl(args, timeout=900):
    return subprocess.run(["curl", "-sS", "--fail", "--retry", "3", "--retry-delay", "2"] + args, timeout=timeout)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    for name, meta in TARGETS.items():
        assets = release_assets()
        final = next((a for a in assets if a["name"] == name), None)
        if final and final.get("state") == "uploaded" and final.get("size") == meta["size"]:
            print("already uploaded:", name, final["size"], flush=True)
            continue
        if final:
            print("deleting old asset:", name, final["id"], flush=True)
            api("DELETE", "%s/releases/assets/%s" % (API, final["id"]))
        parts = sorted(
            [a for a in assets if a["name"].startswith("part-" + name + ".")],
            key=lambda a: a["name"],
        )
        if not parts:
            print("no parts for", name, flush=True)
            continue
        print("assembling", name, "from", len(parts), "parts", flush=True)
        tmp = "/tmp/part.bin"
        out = "/tmp/" + name
        with open(out, "wb") as dst:
            for a in parts:
                hdr = subprocess.run([
                    "curl", "-sS", "-D", "-", "-o", os.devnull,
                    "-H", "Authorization: Bearer " + TOKEN,
                    "-H", "Accept: application/octet-stream",
                    "-H", "User-Agent: kos-assemble",
                    "%s/releases/assets/%s" % (API, a["id"]),
                ], capture_output=True, timeout=120)
                location = None
                for line in hdr.stdout.decode("utf-8", "replace").splitlines():
                    if line.lower().startswith("location:"):
                        location = line.split(":", 1)[1].strip()
                        break
                if not location:
                    raise SystemExit("no redirect location for %s: %s" % (a["name"], hdr.stdout[:300]))
                r = curl(["-L", "-o", tmp, location])
                if r.returncode != 0 or not os.path.exists(tmp) or os.path.getsize(tmp) != a["size"]:
                    raise SystemExit("download failed for %s (rc %s size %s expected %s)" % (
                        a["name"], r.returncode, os.path.getsize(tmp) if os.path.exists(tmp) else -1, a["size"]))
                with open(tmp, "rb") as src:
                    while True:
                        chunk = src.read(1024 * 1024)
                        if not chunk:
                            break
                        dst.write(chunk)
        size = os.path.getsize(out)
        digest = sha256(out)
        print("assembled", name, "size", size, "sha256", digest, flush=True)
        if size != meta["size"] or digest != meta["sha256"]:
            raise SystemExit("hash mismatch for %s: got %s/%s" % (name, size, digest))
        r = curl([
            "-X", "POST",
            "-H", "Authorization: Bearer " + TOKEN,
            "-H", "Accept: application/vnd.github+json",
            "-H", "Content-Type: application/octet-stream",
            "--data-binary", "@" + out,
            "https://uploads.github.com/repos/%s/releases/%s/assets?name=%s" % (REPO, RELEASE_ID, name),
        ], timeout=1200)
        if r.returncode != 0:
            raise SystemExit("upload failed for %s" % name)
        up = next((a for a in release_assets() if a["name"] == name), None)
        if not up or up.get("size") != meta["size"] or up.get("state") != "uploaded":
            raise SystemExit("uploaded asset not found or wrong size for %s" % name)
        print("uploaded", name, up["size"], up["id"], flush=True)
        os.remove(out)
        for a in parts:
            try:
                api("DELETE", "%s/releases/assets/%s" % (API, a["id"]))
                print("deleted part", a["name"], flush=True)
            except Exception as e:
                print("part delete skipped", a["name"], repr(e), flush=True)
    print("final assets:", flush=True)
    for a in sorted(release_assets(), key=lambda x: x["name"]):
        print(" ", a["name"], a["size"], a["state"], flush=True)


if __name__ == "__main__":
    main()
