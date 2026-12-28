#!/usr/bin/env python3
# ==============================================================================
# kOS — клик мышью в гостя через QMP (input-send-event, абсолютные координаты)
# ==============================================================================
# Запуск: python click.py <qmp_port> <x> <y> [ширина] [высота]
# Координаты — в пикселях экрана гостя (по умолчанию 1280x800).
# ==============================================================================

import json
import socket
import sys
import time

ABS_MAX = 0x7FFF


def read_line(f):
    line = f.readline()
    if not line:
        raise RuntimeError("qmp closed")
    return json.loads(line.decode("utf-8"))


def send(f, obj):
    f.write(json.dumps(obj).encode() + b"\n")
    f.flush()
    while True:
        reply = read_line(f)
        if "return" in reply or "error" in reply:
            return reply


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4444
    x = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    y = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    w = int(sys.argv[4]) if len(sys.argv) > 4 else 1280
    h = int(sys.argv[5]) if len(sys.argv) > 5 else 800

    ax = int(round(x * ABS_MAX / w))
    ay = int(round(y * ABS_MAX / h))

    s = socket.create_connection(("127.0.0.1", port), timeout=15)
    s.settimeout(20)
    f = s.makefile("rwb")
    read_line(f)  # приветствие QMP
    send(f, {"execute": "qmp_capabilities"})

    # Сначала двигаем курсор, потом нажимаем и отпускаем левую кнопку.
    send(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "abs", "data": {"axis": "x", "value": ax}},
        {"type": "abs", "data": {"axis": "y", "value": ay}},
    ]}})
    time.sleep(0.15)
    send(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "btn", "data": {"down": True, "button": "left"}},
    ]}})
    time.sleep(0.12)
    send(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "btn", "data": {"down": False, "button": "left"}},
    ]}})
    print("click at %d,%d" % (x, y))
    s.close()


if __name__ == "__main__":
    main()
