#!/usr/bin/env python3
# ==============================================================================
# kOS — движение и клик мыши в госте через QMP input-send-event
# ==============================================================================
# Нужен для тестов, где HMP sendkey не умеет абсолютный указатель
# (virtio-tablet). Координаты — в пикселях экрана гостя.
#
# Запуск:
#   python qmp_mouse.py <qmp_port> <x> <y> [left|right|none] [screen_w screen_h]
# ==============================================================================

import json
import socket
import sys
import time


def recv(f):
    while True:
        line = f.readline()
        if not line:
            raise RuntimeError("QMP closed")
        try:
            obj = json.loads(line.decode("utf-8"))
        except ValueError:
            continue
        if "return" in obj or "error" in obj or "QMP" in obj:
            return obj


def send(f, obj):
    f.write(json.dumps(obj).encode() + b"\n")
    f.flush()
    return recv(f)


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4466
    x = float(sys.argv[2]) if len(sys.argv) > 2 else 640.0
    y = float(sys.argv[3]) if len(sys.argv) > 3 else 400.0
    button = sys.argv[4] if len(sys.argv) > 4 else "none"
    sw = float(sys.argv[5]) if len(sys.argv) > 5 else 1280.0
    sh = float(sys.argv[6]) if len(sys.argv) > 6 else 800.0

    s = socket.create_connection(("127.0.0.1", port), timeout=15)
    f = s.makefile("rwb")
    recv(f)  # приветствие QMP
    send(f, {"execute": "qmp_capabilities"})

    # QEMU ждёт абсолютные координаты в диапазоне 0..32767.
    ax = int(max(0.0, min(32767.0, x / sw * 32767.0)))
    ay = int(max(0.0, min(32767.0, y / sh * 32767.0)))
    events = [
        {"type": "abs", "data": {"axis": "x", "value": ax}},
        {"type": "abs", "data": {"axis": "y", "value": ay}},
    ]
    r = send(f, {"execute": "input-send-event", "arguments": {"events": events}})
    print("move", x, y, json.dumps(r))

    if button in ("left", "right", "middle"):
        send(f, {"execute": "input-send-event", "arguments": {"events": [
            {"type": "btn", "data": {"down": True, "button": button}},
        ]}})
        time.sleep(0.12)
        r = send(f, {"execute": "input-send-event", "arguments": {"events": [
            {"type": "btn", "data": {"down": False, "button": button}},
        ]}})
        print("click", button, json.dumps(r))

    s.close()


if __name__ == "__main__":
    main()
