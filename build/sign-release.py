#!/usr/bin/env python3
"""GPG-sign and verify kOS release artifacts in build/out.

Signs SHA256SUMS and the optional beta artifacts with a detached,
ASCII-armored signature. The private key is read from the local GnuPG home
(build/out/gnupg-home) or GNUPGHOME; it is never printed.
"""

import argparse
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "build", "out")
KEYS = os.path.join(ROOT, "keys")
LOCAL_HOME = os.path.join(OUT, "gnupg-home")
SECRET_FILE = os.path.join(OUT, "kos-release-secret.asc")
PUBLIC_FILE = os.path.join(KEYS, "kos-release.asc")
FPR_FILE = os.path.join(OUT, "kos-release-fpr.txt")

REQUIRED_SIGN = ["SHA256SUMS"]
OPTIONAL_SIGN = [
    "kOS-beta.iso",
    "kOS-beta-initramfs.cpio.gz",
    "kOS-beta-vmlinuz",
    "kOS-beta.sha256",
    "kOS-newyear.iso",
    "kOS-newyear-initramfs.cpio.gz",
    "kOS-newyear-vmlinuz",
    "kOS-newyear.sha256",
]


def msys_path(path):
    path = os.path.abspath(path).replace("\\", "/")
    if len(path) > 1 and path[1] == ":":
        path = "/" + path[0].lower() + path[2:]
    return path


def gpg_env(home):
    env = dict(os.environ)
    env["GNUPGHOME"] = msys_path(home) if os.name == "nt" else home
    return env


def run_gpg(args, env, inp=None, capture=True):
    p = subprocess.run(
        ["gpg"] + args,
        input=inp,
        env=env,
        text=True,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.PIPE if capture else None,
    )
    return p


def key_present(env, key_id):
    p = run_gpg(["--batch", "--with-colons", "--list-secret-keys", key_id], env)
    return p.returncode == 0


def default_key_id():
    if os.path.exists(FPR_FILE):
        fpr = open(FPR_FILE, encoding="ascii").read().strip()
        if fpr:
            return fpr
    return "release@kos.local"


def ensure_home(home, key_id, need_secret):
    os.makedirs(home, exist_ok=True)
    if os.name != "nt":
        try:
            os.chmod(home, 0o700)
        except OSError:
            pass
    env = gpg_env(home)
    if need_secret and not key_present(env, key_id):
        if not os.path.exists(SECRET_FILE):
            sys.exit(
                "secret key for %s not found in %s and %s is missing; "
                "import the key locally first" % (key_id, home, SECRET_FILE)
            )
        p = run_gpg(["--batch", "--import", SECRET_FILE], env)
        if p.returncode != 0:
            sys.stderr.write(p.stderr or "")
            sys.exit("failed to import secret key into %s" % home)
    if not need_secret:
        p = run_gpg(["--batch", "--with-colons", "--list-keys", key_id], env)
        if p.returncode != 0:
            if os.path.exists(PUBLIC_FILE):
                run_gpg(["--batch", "--import", PUBLIC_FILE], env)
    return env


def sign_file(env, key_id, path, passphrase):
    sig = path + ".asc"
    args = [
        "--batch",
        "--yes",
        "--armor",
        "--detach-sign",
        "--local-user",
        key_id,
        "--output",
        sig,
    ]
    inp = None
    if passphrase is not None:
        args = [
            "--batch",
            "--yes",
            "--armor",
            "--detach-sign",
            "--local-user",
            key_id,
            "--pinentry-mode",
            "loopback",
            "--passphrase-fd",
            "0",
            "--output",
            sig,
        ]
        inp = passphrase
    p = run_gpg(args + [path], env, inp=inp)
    if p.returncode != 0:
        sys.stderr.write(p.stderr or "")
        sys.exit("failed to sign %s" % path)
    print("signed", os.path.relpath(path, ROOT), "->", os.path.relpath(sig, ROOT))
    return sig


def verify_file(env, path):
    sig = path + ".asc"
    if not os.path.exists(sig):
        print("MISSING", os.path.relpath(sig, ROOT))
        return False
    p = run_gpg(["--batch", "--verify", sig, path], env)
    ok = p.returncode == 0
    out = (p.stderr or "") + (p.stdout or "")
    for line in out.splitlines():
        if line.startswith("gpg:"):
            print(" ", line)
    print(("OK  " if ok else "FAIL"), os.path.relpath(path, ROOT))
    return ok


def main():
    ap = argparse.ArgumentParser(description="Sign and verify kOS release artifacts")
    ap.add_argument("--verify-only", action="store_true", help="only verify existing signatures")
    ap.add_argument("--gnupghome", default=None, help="GnuPG home (default: build/out/gnupg-home)")
    ap.add_argument("--key", default=None, help="signing key id or email")
    ap.add_argument("--full", action="store_true", help="sign all optional artifacts if present")
    args = ap.parse_args()

    home = args.gnupghome or os.environ.get("GNUPGHOME") or LOCAL_HOME
    key_id = args.key or default_key_id()
    need_secret = not args.verify_only
    env = ensure_home(home, key_id, need_secret)

    if not args.verify_only:
        passphrase = os.environ.get("KOS_GPG_PASSPHRASE")
        targets = []
        for name in REQUIRED_SIGN:
            p = os.path.join(OUT, name)
            if not os.path.exists(p):
                sys.exit("required file missing: %s" % p)
            targets.append(p)
        for name in OPTIONAL_SIGN:
            p = os.path.join(OUT, name)
            if os.path.exists(p):
                targets.append(p)
            elif args.full:
                print("WARNING: skipping missing", name)
        for path in targets:
            sign_file(env, key_id, path, passphrase)

    all_ok = True
    for name in REQUIRED_SIGN + OPTIONAL_SIGN:
        p = os.path.join(OUT, name)
        if not os.path.exists(p):
            continue
        if not verify_file(env, p):
            all_ok = False
    if not all_ok:
        sys.exit(1)
    print("all signatures verified")


if __name__ == "__main__":
    main()
