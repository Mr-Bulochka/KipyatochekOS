#!/usr/bin/env python3
"""Run the kOS kernel in headless QEMU, type a list of shell commands via QMP,
save the serial log and a screenshot. Standard library only.

Example:
  python qmp_session.py --cmds "uptime|ticks|mem|ps" --shot out/screen.png
"""

import argparse
import json
import os
import socket
import subprocess
import sys
import time

PLAIN = {
    " ": "spc",
    "": "backspace",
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
SHIFTED = {
    "!": "1", "@": "2", "#": "3", "$": "4", "%": "5", "^": "6",
    "&": "7", "*": "8", "(": "9", ")": "0", "_": "minus", "+": "equal",
    "{": "bracket_left", "}": "bracket_right", ":": "semicolon",
    '"': "apostrophe", "~": "grave_accent", "|": "backslash",
    "<": "comma", ">": "dot", "?": "slash",
}


def key_for(ch):
    if ch in PLAIN:
        return PLAIN[ch]
    if ch in SHIFTED:
        return "shift-" + SHIFTED[ch]
    if "A" <= ch <= "Z":
        return "shift-" + ch.lower()
    return ch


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


def hmp(f, line):
    return cmd(f, {"execute": "human-monitor-command", "arguments": {"command-line": line}})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--qemu", default=r"D:\Tools\qemu\qemu-system-x86_64.exe")
    ap.add_argument("--kernel", default=r"target\i686-unknown-none\release\kos-kernel")
    ap.add_argument("--memory", type=int, default=512)
    ap.add_argument("--serial", default=r"out\serial.log")
    ap.add_argument("--shot", default=r"out\screen.png")
    ap.add_argument("--cmds", default="", help="commands separated by --sep (default |)")
    ap.add_argument("--sep", default="|", help="separator between commands in --cmds")
    ap.add_argument("--boot-wait", type=float, default=3.0)
    ap.add_argument("--wait", type=float, default=0.5)
    ap.add_argument("--port", type=int, default=45502)
    ap.add_argument("--no-shot", action="store_true")
    ap.add_argument("--no-net", action="store_true", help="do not attach the e1000 NIC")
    ap.add_argument("--vga", default="std", help="QEMU -vga option (default std)")
    ap.add_argument("--disk", default="", help="attach a raw FAT32 image as an IDE disk")
    ap.add_argument("--tb-size", type=int, default=64, help="QEMU TCG translation buffer, MiB (default 64)")
    args = ap.parse_args()

    os.makedirs(os.path.dirname(args.serial) or ".", exist_ok=True)
    if os.path.exists(args.serial):
        os.remove(args.serial)
    if not args.no_shot and os.path.exists(args.shot):
        os.remove(args.shot)

    qemu_args = [
        args.qemu, "-m", str(args.memory), "-kernel", args.kernel,
        "-accel", f"tcg,tb-size={args.tb_size}", "-vga", args.vga, "-display", "none", "-monitor", "none",
        "-serial", "file:" + args.serial,
        "-qmp", f"tcp:127.0.0.1:{args.port},server,nowait",
    ]
    if not args.no_net:
        qemu_args += ["-netdev", "user,id=n0", "-device", "e1000,netdev=n0"]
    else:
        qemu_args += ["-nic", "none"]
    if args.disk:
        qemu_args += ["-drive", f"file={args.disk},format=raw,if=ide"]
    proc = subprocess.Popen(qemu_args)
    try:
        time.sleep(args.boot_wait)
        if proc.poll() is not None:
            print("QEMU exited early", file=sys.stderr)
            return 1
        s = socket.create_connection(("127.0.0.1", args.port), timeout=15)
        f = s.makefile("rwb")
        recv(f)
        cmd(f, {"execute": "qmp_capabilities"})

        for command in [c for c in args.cmds.split(args.sep) if c != ""]:
            stripped = command.strip()
            if stripped == "@ctrl-c":
                hmp(f, "sendkey ctrl-c")
                time.sleep(max(args.wait, 0.3))
                continue
            if stripped.startswith("@mouse "):
                parts = stripped.split()
                try:
                    dx = int(parts[1]); dy = int(parts[2])
                except (IndexError, ValueError):
                    dx = 0; dy = 0
                r = cmd(f, {"execute": "input-send-event", "arguments": {"events": [
                    {"type": "rel", "data": {"axis": "x", "value": dx}},
                    {"type": "rel", "data": {"axis": "y", "value": dy}},
                ]}})
                if "error" in r:
                    print("mouse error:", r, file=sys.stderr)
                time.sleep(max(args.wait, 0.2))
                continue
            if stripped.startswith("@click"):
                parts = stripped.split()
                btn = parts[1] if len(parts) > 1 else "left"
                cmd(f, {"execute": "input-send-event", "arguments": {"events": [
                    {"type": "btn", "data": {"down": True, "button": btn}},
                ]}})
                time.sleep(0.08)
                cmd(f, {"execute": "input-send-event", "arguments": {"events": [
                    {"type": "btn", "data": {"down": False, "button": btn}},
                ]}})
                time.sleep(max(args.wait, 0.2))
                continue
            if stripped.startswith("@wait "):
                try:
                    time.sleep(float(stripped.split(None, 1)[1]))
                except ValueError:
                    pass
                continue
            if stripped.startswith("@key "):
                keyname = stripped.split(None, 1)[1].strip()
                hmp(f, "sendkey " + keyname)
                time.sleep(max(args.wait, 0.2))
                continue
            if command.startswith("@type "):
                text = command[len("@type "):]
                for ch in text:
                    if ch == " ":
                        hmp(f, "sendkey spc")
                    else:
                        hmp(f, "sendkey " + key_for(ch))
                    time.sleep(0.03)
                time.sleep(max(args.wait, 0.2))
                continue
            for ch in command:
                hmp(f, "sendkey " + key_for(ch))
                time.sleep(0.03)
            hmp(f, "sendkey ret")
            wait = args.wait
            if stripped.startswith("sleep"):
                wait = max(wait, 1.2)
            if stripped.startswith("ping"):
                wait = max(wait, 3.5)
            time.sleep(wait)

        time.sleep(0.4)
        try:
            if proc.poll() is None and not args.no_shot:
                r = cmd(f, {"execute": "screendump", "arguments": {"filename": args.shot, "format": "png"}})
                if "error" in r:
                    print("screendump failed:", r, file=sys.stderr)
            if proc.poll() is None:
                try:
                    cmd(f, {"execute": "quit"})
                except Exception:
                    pass
        except (ConnectionResetError, BrokenPipeError, OSError):
            pass
        s.close()
    finally:
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=3)

    print("serial:", args.serial)
    if not args.no_shot and os.path.exists(args.shot):
        print("screenshot:", args.shot)
    return 0


if __name__ == "__main__":
    sys.exit(main())
