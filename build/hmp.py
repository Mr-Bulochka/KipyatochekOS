#!/usr/bin/env python3
# ==============================================================================
# kOS — команда в HMP-монитор QEMU (sendkey, info, screendump, ...)
# ==============================================================================
# Запуск: python hmp.py <port> "sendkey meta_l-b"
# ==============================================================================

import socket
import sys
import time


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4455
    cmd = sys.argv[2] if len(sys.argv) > 2 else "info status"

    s = socket.create_connection(("127.0.0.1", port), timeout=10)
    s.settimeout(0.6)
    try:
        while s.recv(4096):
            pass
    except socket.timeout:
        pass

    s.sendall((cmd + "\n").encode())
    time.sleep(0.35)
    try:
        print(s.recv(8192).decode("utf-8", "replace").strip())
    except socket.timeout:
        pass
    s.close()


if __name__ == "__main__":
    main()
