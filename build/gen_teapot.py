#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор ASCII-чайника (вращение 3D)
# ==============================================================================
# Рисует проволочный чайник (тело, крышка, носик, ручка) и вращает его.
# Кадры сохраняются в rootfs/etc/kos/boot-anim/teapot*.txt
# Запуск: python gen_teapot.py
# ==============================================================================

import math
import os

W, H = 46, 20
RAMP = " .:-=+*#%@"


def add_body(pts):
    # Тело — эллипсоид
    for i in range(0, 25):
        u = math.pi * i / 24
        for j in range(0, 49):
            v = 2 * math.pi * j / 48
            pts.append((0.9 * math.sin(u) * math.cos(v),
                        0.75 * math.cos(u),
                        0.9 * math.sin(u) * math.sin(v)))
    for j in range(0, 25):
        v = 2 * math.pi * j / 24
        for i in range(0, 49):
            u = math.pi * i / 48
            pts.append((0.9 * math.sin(u) * math.cos(v),
                        0.75 * math.cos(u),
                        0.9 * math.sin(u) * math.sin(v)))


def add_lid(pts):
    for i in range(0, 13):
        u = math.pi * i / 24
        for j in range(0, 25):
            v = 2 * math.pi * j / 24
            r = 0.38 * math.sin(u)
            pts.append((r * math.cos(v), 0.75 + 0.25 * math.cos(u), r * math.sin(v)))
    # Кнопка сверху
    for i in range(0, 13):
        u = math.pi * i / 12
        for j in range(0, 17):
            v = 2 * math.pi * j / 16
            r = 0.12 * math.sin(u)
            pts.append((r * math.cos(v), 1.02 + 0.12 * math.cos(u), r * math.sin(v)))


def add_spout(pts):
    for i in range(0, 21):
        t = i / 20
        x = 0.75 + 0.6 * t
        y = 0.15 + 0.55 * t
        r = 0.16 * (1 - t) + 0.05 * t
        for j in range(0, 13):
            a = 2 * math.pi * j / 12
            pts.append((x, y + r * math.sin(a), r * math.cos(a)))


def add_handle(pts):
    cx, cy = -0.95, 0.15
    R, tube = 0.38, 0.06
    for i in range(0, 25):
        a = -2.2 + 4.4 * i / 24
        px = cx - R * math.cos(a)
        py = cy + R * math.sin(a)
        for j in range(0, 9):
            b = 2 * math.pi * j / 8
            pts.append((px + tube * math.cos(b), py + tube * math.sin(b), 0.0))


def render(points, angle):
    ca, sa = math.cos(angle), math.sin(angle)
    proj = []
    for (x, y, z) in points:
        xr = x * ca - z * sa
        zr = x * sa + z * ca
        proj.append((xr, y, zr))

    xs = [p[0] for p in proj]
    ys = [p[1] for p in proj]
    zs = [p[2] for p in proj]
    minx, maxx = min(xs), max(xs)
    miny, maxy = min(ys), max(ys)
    minz, maxz = min(zs), max(zs)

    s = min((W - 4) / (maxx - minx + 1e-6), (H - 2) / (maxy - miny + 1e-6))
    ox = (W - (maxx - minx) * s) / 2
    oy = (H - (maxy - miny) * s) / 2

    grid = [[" "] * W for _ in range(H)]
    zbuf = [[-1e9] * W for _ in range(H)]

    for (x, y, z) in proj:
        gx = int((x - minx) * s + ox)
        gy = int(H - 1 - ((y - miny) * s + oy))
        if 0 <= gx < W and 0 <= gy < H and z > zbuf[gy][gx]:
            zbuf[gy][gx] = z
            idx = int((z - minz) / (maxz - minz + 1e-6) * (len(RAMP) - 1))
            grid[gy][gx] = RAMP[idx]

    return "\n".join("".join(row).rstrip() for row in grid)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    outdir = os.path.join(here, "..", "rootfs", "etc", "kos", "boot-anim")
    os.makedirs(outdir, exist_ok=True)

    for frame in range(8):
        pts = []
        add_body(pts)
        add_lid(pts)
        add_spout(pts)
        add_handle(pts)
        text = render(pts, frame * 2 * math.pi / 8)
        with open(os.path.join(outdir, "teapot%d.txt" % (frame + 1)), "w", encoding="utf-8") as f:
            f.write(text + "\n")

    print("teapot frames: 8 ->", outdir)


if __name__ == "__main__":
    main()
