#!/usr/bin/env python3
# ==============================================================================
# kOS — печать строки в гостя через HMP sendkey (для отладки без пересборки)
# ==============================================================================
# Запуск: python typekeys.py <port> "swaymsg -t get_tree >/dev/ttyS0"
# ==============================================================================

import socket
import sys
import time

SPECIAL = {
    " ": "spc", "-": "minus", "=": "equal", "/": "slash", ".": "dot",
    ",": "comma", ";": "semicolon", "'": "apostrophe", "[": "bracket_left",
    "]": "bracket_right", "\\": "backslash", "`": "grave_accent",
    ">": "shift-dot", "<": "shift-comma", "|": "shift-backslash",
    "_": "shift-minus", ":": "shift-semicolon", '"': "shift-apostrophe",
    "?": "shift-slash", "!": "shift-1", "@": "shift-2", "#": "shift-3",
    "$": "shift-4", "%": "shift-5", "^": "shift-6", "&": "shift-7",
    "*": "shift-8", "(": "shift-9", ")": "shift-0",
}


def key_for(ch):
    if ch.isalpha():
        return ch.lower() if ch.islower() else "shift-" + ch.lower()
    if ch.isdigit():
        return ch
    return SPECIAL.get(ch, ch)


def send(port, cmd):
    s = socket.create_connection(("127.0.0.1", port), timeout=10)
    s.settimeout(0.5)
    try:
        while s.recv(4096):
            pass
    except socket.timeout:
        pass
    s.sendall((cmd + "\n").encode())
    time.sleep(0.05)
    try:
        s.recv(4096)
    except socket.timeout:
        pass
    s.close()


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4455
    text = sys.argv[2] if len(sys.argv) > 2 else ""
    for ch in text:
        send(port, "sendkey " + key_for(ch))
        time.sleep(0.06)
    send(port, "sendkey ret")
    print("typed:", text)


if __name__ == "__main__":
    main()
