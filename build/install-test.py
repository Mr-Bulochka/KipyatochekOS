#!/usr/bin/env python3
# ==============================================================================
# kOS — проверка установки на диск в QEMU
# ==============================================================================
# Этапы:
#   install  — загрузить alpha с ISO, выполнить `kos install --disk /dev/vda --yes`
#   boot     — загрузить установленный диск (BIOS) и снять скриншот рабочего стола
#   console  — загрузить установленный диск в minimal и проверить /persist
#   uefi     — загрузить установленный диск через OVMF (UEFI) и снять скриншот
#   all      — все этапы по порядку
#
# Запуск:
#   python build/install-test.py --stage all
#   python build/install-test.py --stage install --memory 1536
# ==============================================================================

import argparse
import os
import shutil
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
QEMU = r"D:\Tools\qemu\qemu-system-x86_64.exe"
QEMU_IMG = r"D:\Tools\qemu\qemu-img.exe"
ISO = os.path.join(OUT, "kOS-alpha.iso")
DISK = os.path.join(OUT, "install-test.img")
DISK_OVERRIDE = None

MON_PORT = 4470
SER_PORT = 4471
VNC_DISPLAY = 25


def log(msg):
    print("[install-test] %s" % msg, flush=True)


def disk_path():
    return DISK_OVERRIDE or DISK


def ensure_disk():
    path = disk_path()
    # этап install всегда ставит систему на чистый диск
    if os.path.exists(path):
        os.remove(path)
    log("создаю диск %s (2 ГБ)" % path)
    subprocess.check_call([QEMU_IMG, "create", "-f", "raw", path, "2G"])


def connect_retry(port, proc, timeout=15):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if proc.poll() is not None:
            return None
        try:
            return socket.create_connection(("127.0.0.1", port), timeout=1)
        except OSError:
            time.sleep(0.1)
    return None


def hmp(mon, cmd):
    mon.sendall((cmd + "\n").encode())
    time.sleep(0.25)
    try:
        mon.recv(65536)
    except Exception:
        pass


def start_qemu(args, err_name):
    err_path = os.path.join(OUT, err_name)
    err = open(err_path, "wb")
    proc = subprocess.Popen([QEMU] + args, stdout=subprocess.DEVNULL, stderr=err)
    return proc, err, err_path


def stop_qemu(proc, err, mon=None):
    if mon is not None:
        try:
            hmp(mon, "quit")
        except Exception:
            pass
    time.sleep(0.5)
    if proc.poll() is None:
        proc.kill()
        proc.wait(timeout=5)
    err.close()


def read_serial(ser, buf):
    try:
        while True:
            data = ser.recv(65536)
            if not data:
                break
            buf.extend(data)
    except BlockingIOError:
        pass
    except OSError:
        pass


def wait_serial(ser, buf, needle, timeout):
    end = time.time() + timeout
    while time.time() < end:
        read_serial(ser, buf)
        if needle in buf:
            return True
        time.sleep(0.1)
    return False


def base_args(memory, disk=True, cdrom=False, serial=None, monitor=None, vnc=True):
    args = [
        "-m", str(memory), "-smp", "4", "-cpu", "max",
        "-device", "virtio-gpu-pci",
        "-device", "virtio-keyboard-pci",
        "-device", "virtio-tablet-pci",
        "-netdev", "user,id=n0", "-device", "virtio-net-pci,netdev=n0",
        "-vga", "none", "-display", "none",
        "-accel", "whpx",
    ]
    if vnc:
        args += ["-vnc", "127.0.0.1:%d" % VNC_DISPLAY]
    if disk:
        args += ["-drive", "file=%s,format=raw,if=virtio" % disk_path()]
    if cdrom:
        args += ["-cdrom", ISO, "-boot", "d"]
    else:
        args += ["-boot", "c"]
    if monitor:
        args += ["-monitor", "tcp:127.0.0.1:%d,server,nowait" % monitor]
    if serial:
        args += ["-serial", serial]
    return args


def stage_install(memory):
    ensure_disk()
    log("этап install: загружаю ISO с целевым диском (память %d МБ)" % memory)
    serial_log = os.path.join(OUT, "install-serial.log")
    args = base_args(memory, disk=True, cdrom=True,
                     serial="tcp:127.0.0.1:%d,server=on,wait=on" % SER_PORT,
                     monitor=MON_PORT)
    proc, err, err_path = start_qemu(args, "install-qemu.err")
    ser = mon = None
    buf = bytearray()
    try:
        ser = connect_retry(SER_PORT, proc)
        mon = connect_retry(MON_PORT, proc)
        if ser is None or mon is None:
            err.flush()
            raise RuntimeError("QEMU не запустился: %s" % open(err_path).read()[:500])
        ser.setblocking(False)
        mon.settimeout(0.5)
        try:
            while mon.recv(4096):
                pass
        except Exception:
            pass

        if not wait_serial(ser, buf, b"boot:", 20):
            raise RuntimeError("не дождался загрузчика isolinux")
        ser.sendall(b"minimal\r")
        # isolinux читает initramfs с ISO через BIOS медленно (~4 МБ/с),
        # поэтому 520 МБ грузятся около двух минут.
        if not wait_serial(ser, buf, b"user@kos", 240):
            raise RuntimeError("не дождался консоли minimal")
        log("консоль minimal готова, запускаю kos install")
        ser.sendall(b"kos install --disk /dev/vda --yes\r")
        ok = wait_serial(ser, buf, "Готово".encode("utf-8"), 180)
        if not ok:
            err_text = buf.decode("utf-8", "replace")
            raise RuntimeError("установка не завершилась:\n" + err_text[-2000:])
        log("установка завершена")
    finally:
        with open(serial_log, "wb") as f:
            f.write(buf)
        stop_qemu(proc, err, mon)
    log("лог установки: %s" % serial_log)


def stage_boot(memory, name="installed"):
    log("этап boot: загружаю установленный диск (BIOS, память %d МБ)" % memory)
    serial_log = os.path.join(OUT, "%s-serial.log" % name)
    args = base_args(memory, disk=True, cdrom=False,
                     serial="file:%s" % serial_log, monitor=MON_PORT)
    proc, err, err_path = start_qemu(args, "%s-qemu.err" % name)
    mon = None
    try:
        mon = connect_retry(MON_PORT, proc)
        if mon is None:
            err.flush()
            raise RuntimeError("QEMU не запустился: %s" % open(err_path).read()[:500])
        mon.settimeout(0.5)
        try:
            while mon.recv(4096):
                pass
        except Exception:
            pass
        log("жду загрузку рабочего стола (75 с)...")
        time.sleep(75)
        ppm = os.path.join(OUT, "%s-1.ppm" % name)
        hmp(mon, "screendump " + ppm)
        time.sleep(1.5)
        if os.path.exists(ppm):
            from PIL import Image
            png = os.path.join(OUT, "%s-1.png" % name)
            Image.open(ppm).save(png)
            os.unlink(ppm)
            log("скриншот: %s" % png)
        else:
            raise RuntimeError("screendump не создал файл")
    finally:
        stop_qemu(proc, err, mon)
    log("serial-лог: %s" % serial_log)


def stage_console(memory):
    log("этап console: загружаю установленный диск в minimal (память %d МБ)" % memory)
    serial_log = os.path.join(OUT, "installed-console-serial.log")
    args = base_args(memory, disk=True, cdrom=False,
                     serial="tcp:127.0.0.1:%d,server=on,wait=on" % SER_PORT,
                     monitor=MON_PORT)
    proc, err, err_path = start_qemu(args, "console-qemu.err")
    ser = mon = None
    buf = bytearray()
    try:
        ser = connect_retry(SER_PORT, proc)
        mon = connect_retry(MON_PORT, proc)
        if ser is None or mon is None:
            err.flush()
            raise RuntimeError("QEMU не запустился: %s" % open(err_path).read()[:500])
        ser.setblocking(False)
        mon.settimeout(0.5)
        try:
            while mon.recv(4096):
                pass
        except Exception:
            pass
        if not wait_serial(ser, buf, b"boot:", 20):
            raise RuntimeError("не дождался загрузчика syslinux")
        ser.sendall(b"minimal\r")
        if not wait_serial(ser, buf, b"user@kos", 60):
            raise RuntimeError("не дождался консоли minimal")
        ser.sendall(b"kos info; echo ---; kos persist; echo ---; cat /persist/boot.count; echo ---; kos selftest\r")
        time.sleep(8)
        read_serial(ser, buf)
        text = buf.decode("utf-8", "replace")
        if "постоянный (/persist)" not in text:
            raise RuntimeError("консоль не увидела /persist:\n" + text[-2000:])
        log("консоль и /persist работают")
    finally:
        with open(serial_log, "wb") as f:
            f.write(buf)
        stop_qemu(proc, err, mon)
    log("лог консоли: %s" % serial_log)


def stage_uefi(memory):
    fw = r"D:\Tools\qemu\share\edk2-x86_64-code.fd"
    vars_src = r"D:\Tools\qemu\share\edk2-i386-vars.fd"
    if not (os.path.exists(fw) and os.path.exists(vars_src)):
        log("OVMF не найден, UEFI-этап пропущен")
        return
    vars_dst = os.path.join(OUT, "efivars-install.fd")
    shutil.copyfile(vars_src, vars_dst)
    log("этап uefi: загружаю установленный диск через OVMF (память %d МБ)" % memory)
    serial_log = os.path.join(OUT, "installed-uefi-serial.log")
    args = base_args(memory, disk=True, cdrom=False,
                     serial="file:%s" % serial_log, monitor=MON_PORT)
    args += [
        "-drive", "if=pflash,format=raw,readonly=on,file=%s" % fw,
        "-drive", "if=pflash,format=raw,file=%s" % vars_dst,
    ]
    proc, err, err_path = start_qemu(args, "uefi-qemu.err")
    mon = None
    try:
        mon = connect_retry(MON_PORT, proc)
        if mon is None:
            err.flush()
            raise RuntimeError("QEMU не запустился: %s" % open(err_path).read()[:500])
        mon.settimeout(0.5)
        try:
            while mon.recv(4096):
                pass
        except Exception:
            pass
        log("жду загрузку UEFI (90 с)...")
        time.sleep(90)
        ppm = os.path.join(OUT, "installed-uefi-1.ppm")
        hmp(mon, "screendump " + ppm)
        time.sleep(1.5)
        if os.path.exists(ppm):
            from PIL import Image
            png = os.path.join(OUT, "installed-uefi-1.png")
            Image.open(ppm).save(png)
            os.unlink(ppm)
            log("скриншот: %s" % png)
        else:
            raise RuntimeError("screendump не создал файл")
    finally:
        stop_qemu(proc, err, mon)
    log("serial-лог: %s" % serial_log)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stage", default="all",
                    choices=["install", "boot", "console", "uefi", "all"])
    ap.add_argument("--memory", type=int, default=8192)
    ap.add_argument("--install-memory", type=int, default=8192)
    ap.add_argument("--disk", default="")
    ap.add_argument("--iso", default="")
    args = ap.parse_args()
    global DISK_OVERRIDE, ISO
    if args.disk:
        DISK_OVERRIDE = os.path.abspath(args.disk)
    if args.iso:
        ISO = os.path.abspath(args.iso)

    if not os.path.exists(QEMU):
        raise SystemExit("QEMU не найден: %s" % QEMU)
    if not os.path.exists(ISO):
        raise SystemExit("ISO не найден: %s (соберите: python build/mkiso.py)" % ISO)

    stages = ["install", "boot", "console", "uefi"] if args.stage == "all" else [args.stage]
    for stage in stages:
        if stage == "install":
            stage_install(args.install_memory)
        elif stage == "boot":
            stage_boot(args.memory)
        elif stage == "console":
            stage_console(args.install_memory)
        elif stage == "uefi":
            stage_uefi(args.memory)


if __name__ == "__main__":
    main()
