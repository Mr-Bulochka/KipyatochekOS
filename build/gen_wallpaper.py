#!/usr/bin/env python3
# ==============================================================================
# kOS — пиксельные обои «день/ночь» (небо, море, солнце и луна).
# ==============================================================================
# Рисуем на маленьком холсте 320x200 (один пиксель = 4 пикселя на 1280x800),
# затем увеличиваем в 4 раза без сглаживания — получается настоящий
# пиксель-арт: полосатое небо с дизерингом, пиксельное море с бликами,
# солнце с тенью и ореолом, луна с кратерами и звёзды.
#
# В образе нет Python, поэтому все 24 кадра (по часу) генерируются заранее
# на этапе сборки и кладутся в rootfs-gfx/etc/kos/wallpapers/.
#
# Запуск:
#   python gen_wallpaper.py                 все 24 кадра + wallpaper.png
#   python gen_wallpaper.py --hour 19       только один кадр (для проверки)
#   python gen_wallpaper.py --hour 19 --out build/out/test-19.png
#   python gen_wallpaper.py --config path   другой theme.conf
# ==============================================================================

import argparse
import math
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import kos_theme  # noqa: E402

W, H = 1280, 800
BLOCK = 4
LW, LH = W // BLOCK, H // BLOCK

HORIZON = int(LH * 0.69)  # линия горизонта (как в прежних обоях)
SUN_X = 0.451
MOON_X = 0.451
SUN_R = 8  # радиус в логических пикселях
MOON_R = 6

BAYER = (
    (0, 8, 2, 10),
    (12, 4, 14, 6),
    (3, 11, 1, 9),
    (15, 7, 13, 5),
)


def bayer(x, y):
    return (BAYER[y & 3][x & 3] + 0.5) / 16.0


def hash2(x, y, seed=0):
    """Детерминированный «шум» 0..1 без random — кадры всегда одинаковые."""
    v = (x * 374761393 + y * 668265263 + seed * 2246822519) & 0xFFFFFFFF
    v = (v ^ (v >> 13)) * 1274126177 & 0xFFFFFFFF
    v = v ^ (v >> 16)
    return (v & 0xFFFF) / 65535.0


def c(rgb):
    return (max(0, min(255, int(round(rgb[0])))),
            max(0, min(255, int(round(rgb[1])))),
            max(0, min(255, int(round(rgb[2])))))


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return (a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t)


def draw(hour, conf):
    pal = kos_theme.palette_at(hour, conf)
    n = pal["night"]
    sun_a = kos_theme.sun_alpha(hour)
    moon_a = kos_theme.moon_alpha(hour)
    sun_col = pal["sun"]
    moon_col = pal["moon"]
    bg = pal["bg"]
    bg_deep = pal["bg_deep"]
    wave_hi = pal["wave_hi"]

    sun_y = kos_theme.sun_y(hour)
    moon_y = kos_theme.moon_y(hour)

    # --- небо: полосатый градиент с дизерингом ------------------------------
    sky_top = bg
    sky_horizon = mix(bg, sun_col, 0.05 + 0.20 * sun_a)
    if moon_a > 0 and sun_a <= 0:
        sky_horizon = mix(sky_horizon, moon_col, 0.08 * moon_a)
    SKY_BANDS = 12
    sky_bands = [c(mix(sky_top, sky_horizon, k / (SKY_BANDS - 1))) for k in range(SKY_BANDS)]

    px = [[None] * LW for _ in range(LH)]
    for y in range(HORIZON):
        t = (y / max(1, HORIZON - 1)) ** 1.6 * (SKY_BANDS - 1)
        i = int(t)
        frac = t - i
        for x in range(LW):
            k = i + (1 if frac > bayer(x, y) else 0)
            if k > SKY_BANDS - 1:
                k = SKY_BANDS - 1
            px[y][x] = sky_bands[k]

    # --- звёзды (только ночью) ------------------------------------------------
    if n > 0.25:
        for sy in range(4, int(HORIZON * 0.86)):
            for sx in range(LW):
                h = hash2(sx, sy, 7)
                if h > 0.9945:
                    bright = 0.35 + 0.65 * hash2(sx, sy, 13)
                    star = mix(bg, moon_col, bright * n)
                    px[sy][sx] = c(star)
                    # у самых ярких звёзд — крестик из соседних пикселей
                    if h > 0.998:
                        dim = mix(bg, moon_col, bright * n * 0.45)
                        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                            if 0 <= sx + dx < LW and 0 <= sy + dy < HORIZON:
                                px[sy + dy][sx + dx] = c(dim)

    # --- море: градиент + пиксельные блики ------------------------------------
    sea_top = mix(sky_horizon, pal["wave_near"], 0.42)
    sea_bottom = bg_deep
    SEA_BANDS = 10
    sea_bands = [c(mix(sea_top, sea_bottom, k / (SEA_BANDS - 1))) for k in range(SEA_BANDS)]
    sea_h = LH - HORIZON
    for y in range(HORIZON, LH):
        t = ((y - HORIZON) / max(1, sea_h - 1)) ** 1.15 * (SEA_BANDS - 1)
        i = int(t)
        frac = t - i
        for x in range(LW):
            k = i + (1 if frac > bayer(x, y) else 0)
            if k > SEA_BANDS - 1:
                k = SEA_BANDS - 1
            px[y][x] = sea_bands[k]

    # Линия горизонта — чуть светлее.
    horizon_col = c(mix(sea_top, sky_horizon, 0.45))
    for x in range(LW):
        px[HORIZON][x] = horizon_col

    # Волны-блики: короткие горизонтальные штрихи, гуще у горизонта.
    for y in range(HORIZON + 2, LH):
        depth = (y - HORIZON) / sea_h
        density = 0.10 * (1.0 - depth * 0.75)
        x = 0
        while x < LW:
            h = hash2(x, y, 3)
            if h < density:
                length = 2 + int(hash2(x, y, 5) * (7 - 4 * depth))
                bright = 0.35 + 0.5 * hash2(x, y, 9)
                col = c(mix(px[y][x], wave_hi, bright * (1.0 - depth * 0.5)))
                for dx in range(length):
                    if x + dx < LW:
                        px[y][x + dx] = col
                x += length + 3
            else:
                x += 1

    # --- светило --------------------------------------------------------------
    def put_disc(cx, cy, r, base, light, shade, glow_col, glow_strength, craters=False):
        # Ореол: кольца с дизерингом, гаснут к краю.
        for ring, (rr, dens) in enumerate(((r + 2, 0.55), (r + 5, 0.32), (r + 8, 0.16))):
            for y in range(max(0, cy - rr - 1), min(LH, cy + rr + 2)):
                for x in range(max(0, cx - rr - 1), min(LW, cx + rr + 2)):
                    d = math.hypot(x - cx, y - cy)
                    if r < d <= rr and bayer(x, y) < dens * glow_strength:
                        px[y][x] = c(mix(px[y][x], glow_col, 0.75))
        # Диск: светлее сверху-слева, тень снизу-справа.
        for y in range(max(0, cy - r - 1), min(LH, cy + r + 2)):
            for x in range(max(0, cx - r - 1), min(LW, cx + r + 2)):
                d = math.hypot(x - cx, y - cy)
                if d > r + 0.35:
                    continue
                lx = x - cx
                ly = y - cy
                # направление на свет (верх-лево)
                lit = (-lx * 0.55 - ly * 0.75) / max(1.0, r)
                if d > r - 0.9:
                    col = shade
                elif lit > 0.35:
                    col = light
                elif lit < -0.45:
                    col = shade
                else:
                    col = base
                if craters:
                    hc = hash2(x, y, 21)
                    if hc > 0.86 and d < r - 2.5:
                        col = mix(col, shade, 0.7)
                px[y][x] = c(col)

    if sun_a > 0 and sun_y is not None:
        sx = int(LW * SUN_X)
        sy = int(LH * sun_y)
        base = sun_col
        light = kos_theme.lighten(sun_col, 0.35)
        shade = mix(sun_col, bg, 0.35)
        put_disc(sx, sy, SUN_R, base, light, shade, mix(bg, sun_col, 0.55), sun_a)
        # Дорожка от солнца по воде.
        for y in range(HORIZON + 1, LH):
            t = (y - HORIZON) / sea_h
            if t > 0.85:
                break
            width = 2 + int(t * 11)
            if hash2(y, 1, 31) > 0.45 + t * 0.4:
                continue
            off = int((hash2(y, 2, 37) - 0.5) * 4)
            for x in range(sx - width // 2 + off, sx + width // 2 + off + 1):
                if 0 <= x < LW and (hash2(x, y, 41) > 0.25 + t * 0.35):
                    col = mix(px[y][x], sun_col, (0.55 - 0.4 * t) * sun_a)
                    px[y][x] = c(col)

    if moon_a > 0:
        mx = int(LW * MOON_X)
        my = int(LH * moon_y)
        base = moon_col
        light = kos_theme.lighten(moon_col, 0.4)
        shade = mix(moon_col, bg, 0.42)
        put_disc(mx, my, MOON_R, base, light, shade, mix(bg, moon_col, 0.5), moon_a, craters=True)
        # Лунная дорожка.
        for y in range(HORIZON + 1, HORIZON + int(sea_h * 0.5)):
            t = (y - HORIZON) / sea_h
            if hash2(y, 5, 53) > 0.5 - t * 0.3:
                continue
            width = 1 + int(t * 5)
            off = int((hash2(y, 6, 59) - 0.5) * 3)
            for x in range(mx - width // 2 + off, mx + width // 2 + off + 1):
                if 0 <= x < LW and hash2(x, y, 61) > 0.3:
                    px[y][x] = c(mix(px[y][x], moon_col, (0.45 - 0.3 * t) * moon_a))

    # --- собираем картинку и растягиваем без сглаживания ----------------------
    small = Image.new("RGB", (LW, LH))
    flat = [px[y][x] for y in range(LH) for x in range(LW)]
    small.putdata(flat)
    return small.resize((W, H), Image.NEAREST)


def save_png(img, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.save(path, "PNG", optimize=True)
    print("png:", path, "%.0f KB" % (os.path.getsize(path) / 1024))


def make_contact_sheet(frames, path):
    """Сетка 6x4 из 24 кадров — быстро посмотреть весь цикл суток."""
    tw, th = 320, 200
    sheet = Image.new("RGB", (tw * 6, th * 4), (0, 0, 0))
    for hour, img in frames:
        thumb = img.resize((tw, th), Image.NEAREST)
        sheet.paste(thumb, ((hour % 6) * tw, (hour // 6) * th))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    sheet.save(path, "PNG", optimize=True)
    print("contact:", path)


def main():
    ap = argparse.ArgumentParser(description="kOS wallpaper generator (day/night)")
    ap.add_argument("--hour", type=int, default=None, help="один кадр 0..23")
    ap.add_argument("--all", action="store_true", help="все 24 кадра (по умолчанию)")
    ap.add_argument("--config", default=kos_theme.DEFAULT_CONF, help="путь к theme.conf")
    ap.add_argument("--out-dir", default=None, help="куда класть кадры (по умолчанию rootfs-gfx/etc/kos/wallpapers)")
    ap.add_argument("--out", default=None, help="файл для одиночного кадра (--hour)")
    args = ap.parse_args()

    conf = kos_theme.read_conf(args.config)
    outdir = args.out_dir or os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos", "wallpapers")
    outdir = os.path.normpath(outdir)
    root_etc = os.path.normpath(os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos"))
    build_out = os.path.join(HERE, "out")

    if args.hour is not None:
        hour = args.hour % 24
        img = draw(hour, conf)
        target = args.out or os.path.join(outdir, "wallpaper-%02d.png" % hour)
        save_png(img, target)
        return

    frames = []
    for hour in range(24):
        img = draw(hour, conf)
        frames.append((hour, img))
        save_png(img, os.path.join(outdir, "wallpaper-%02d.png" % hour))

    day_img = frames[12][1]
    save_png(day_img, os.path.join(root_etc, "wallpaper.png"))
    save_png(day_img, os.path.join(build_out, "wallpaper.png"))

    os.makedirs(build_out, exist_ok=True)
    day_img.save(os.path.join(build_out, "wallpaper-preview.png"), "PNG")
    print("preview:", os.path.join(build_out, "wallpaper-preview.png"))
    make_contact_sheet(frames, os.path.join(build_out, "wallpaper-contact.png"))


if __name__ == "__main__":
    main()
