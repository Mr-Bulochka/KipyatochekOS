#!/usr/bin/env python3
# ==============================================================================
# kOS — снимок экрана QEMU через QMP (без GUI на хосте)
# ==============================================================================
# Запуск: python shot.py <qmp_port> <out.ppm>
# ==============================================================================

import json
import socket
import sys
import time


def recv(f):
    while True:
        line = f.readline()
        if not line:
            raise RuntimeError("qmp closed")
        try:
            obj = json.loads(line.decode("utf-8"))
        except ValueError:
            continue
        if "return" in obj or "error" in obj:
            return obj


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4444
    out = sys.argv[2] if len(sys.argv) > 2 else "shot.ppm"

    s = socket.create_connection(("127.0.0.1", port), timeout=15)
    f = s.makefile("rwb")
    recv(f)  # greeting
    f.write(b'{"execute":"qmp_capabilities"}\n')
    f.flush()
    recv(f)
    f.write(json.dumps({"execute": "screendump", "arguments": {"filename": out}}).encode() + b"\n")
    f.flush()
    r = recv(f)
    print(json.dumps(r))
    time.sleep(0.5)
    s.close()


if __name__ == "__main__":
    main()
