#!/usr/bin/env python3
# ==============================================================================
# kOS — снимок экрана QEMU через HMP-монитор
# ==============================================================================
# Запуск: python mon.py <port> <out.ppm>
# ==============================================================================

import socket
import sys
import time


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4456
    out = sys.argv[2] if len(sys.argv) > 2 else "shot.ppm"

    s = socket.create_connection(("127.0.0.1", port), timeout=20)
    s.settimeout(1.0)
    # Дочитываем баннер монитора.
    try:
        while True:
            data = s.recv(4096)
            if not data:
                break
    except socket.timeout:
        pass

    s.sendall(("screendump " + out + "\n").encode())
    time.sleep(2.0)
    try:
        print(s.recv(4096).decode("utf-8", "replace"))
    except socket.timeout:
        pass
    s.close()


if __name__ == "__main__":
    main()
