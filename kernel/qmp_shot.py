#!/usr/bin/env python3
"""Tiny QMP helper for the kOS experimental kernel.

Usage:
  python qmp_shot.py <port> <out.png> [--keys "text"] [--wait 1.0]

Connects to QEMU's QMP socket, optionally types text via HMP sendkey,
takes a PNG screendump and quits QEMU.
"""

import argparse
import json
import socket
import sys
import time

QCODES = {
    " ": "spc",
    "\n": "ret",
    "-": "minus",
    "=": "equal",
    "[": "bracket_left",
    "]": "bracket_right",
    ";": "semicolon",
    "'": "apostrophe",
    "`": "grave_accent",
    "\\": "backslash",
    ",": "comma",
    ".": "dot",
    "/": "slash",
}


def recv(f):
    while True:
        line = f.readline()
        if not line:
            raise RuntimeError("QMP connection closed")
        try:
            obj = json.loads(line.decode("utf-8"))
        except ValueError:
            continue
        if "return" in obj or "error" in obj or "QMP" in obj:
            return obj


def cmd(f, payload):
    f.write((json.dumps(payload) + "\n").encode("utf-8"))
    f.flush()
    return recv(f)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("port", type=int)
    ap.add_argument("out")
    ap.add_argument("--keys", default="")
    ap.add_argument("--wait", type=float, default=1.0)
    args = ap.parse_args()

    s = socket.create_connection(("127.0.0.1", args.port), timeout=15)
    f = s.makefile("rwb")
    recv(f)
    cmd(f, {"execute": "qmp_capabilities"})

    for ch in args.keys:
        qcode = QCODES.get(ch, ch)
        r = cmd(f, {"execute": "human-monitor-command",
                    "arguments": {"command-line": "sendkey " + qcode}})
        if "error" in r:
            print("sendkey failed:", ch, r, file=sys.stderr)
        time.sleep(0.06)

    if args.keys:
        cmd(f, {"execute": "human-monitor-command",
                "arguments": {"command-line": "sendkey ret"}})

    time.sleep(args.wait)
    r = cmd(f, {"execute": "screendump",
                "arguments": {"filename": args.out, "format": "png"}})
    if "error" in r:
        print("screendump failed:", r, file=sys.stderr)
        sys.exit(1)
    time.sleep(0.3)
    try:
        cmd(f, {"execute": "quit"})
    except Exception:
        pass
    s.close()
    print("screenshot:", args.out)


if __name__ == "__main__":
    main()
