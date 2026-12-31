#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор обоев «день/ночь» (тёплый кофейный фон, волны, солнце/луна)
# ==============================================================================
# Референс: почти чёрный фон, тонкие контурные волны в нижней трети и
# светило в ясной части неба. Утром и днём солнце высоко (центр 0.34–0.40
# высоты), к вечеру опускается к горизонту (до 0.62), но остаётся выше волн
# (они начинаются с 0.69). Ночью вместо солнца — бледная луна.
# Фон, волны и виньетка остаются плавными, а солнце/луна и их ореол
# рисуются на логической пиксельной сетке и увеличиваются NEAREST.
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

from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import kos_theme  # noqa: E402

W, H = 1920, 1080
SS = 2

# Логическая пиксельная сетка для светила и ореола: один логический пиксель
# равен BLOCK пикселям итогового кадра 1920x1080 (320x180 логических).
BLOCK = 6
LW, LH = W // BLOCK, H // BLOCK

# Геометрия волн: начинаются ниже вечернего солнца, чтобы диск не заходил
# в полосу волн. Холм у солнца слегка приподнимает линии, но не задевает диск.
WAVE_TOP = 0.69
SUN_X = 0.451
MOON_X = 0.451
SUN_R = 7  # радиус в логических пикселях (~42 px при BLOCK=6)
MOON_R = 6  # радиус в логических пикселях (~36 px при BLOCK=6)
HILL_X = 0.443

# Bayer 4x4 для дизеринга ореола.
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


def clamp_rgb(rgb):
    return tuple(max(0, min(255, int(round(v)))) for v in rgb)


def luminary_layer(cx, cy, r, base, light, shade, glow_col, alpha, craters=False):
    """Пиксельное светило с ореолом на логической сетке LWxLH (RGBA)."""
    layer = Image.new("RGBA", (LW, LH), (0, 0, 0, 0))
    a = max(0.0, min(1.0, alpha))
    if a <= 0:
        return layer

    # Ореол: концентрические кольца r+2, r+5, r+8 с Bayer-дизерингом,
    # гаснущие к краю.
    halo_alpha = int(round(255 * 0.75 * a))
    if halo_alpha > 0:
        glow = clamp_rgb(glow_col) + (halo_alpha,)
        outer = r + 8
        for y in range(max(0, cy - outer - 1), min(LH, cy + outer + 2)):
            for x in range(max(0, cx - outer - 1), min(LW, cx + outer + 2)):
                d = math.hypot(x - cx, y - cy)
                if d <= r or d > outer:
                    continue
                if d <= r + 2:
                    dens = 0.55
                elif d <= r + 5:
                    dens = 0.32
                else:
                    dens = 0.16
                if bayer(x, y) < dens:
                    layer.putpixel((x, y), glow)

    # Диск: светлее сверху-слева, тень снизу-справа, тёмная кромка.
    disc_alpha = int(round(255 * a))
    for y in range(max(0, cy - r - 1), min(LH, cy + r + 2)):
        for x in range(max(0, cx - r - 1), min(LW, cx + r + 2)):
            d = math.hypot(x - cx, y - cy)
            if d > r + 0.35:
                continue
            lx = x - cx
            ly = y - cy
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
                    col = kos_theme.mix(col, shade, 0.7)
            layer.putpixel((x, y), clamp_rgb(col) + (disc_alpha,))
    return layer


def draw(hour, conf):
    pal = kos_theme.palette_at(hour, conf)
    w, h = W * SS, H * SS
    img = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(img)

    bg_top = pal["bg"]
    bg_bottom = pal["bg_deep"]

    # Вертикальный градиент.
    for y in range(h):
        c = kos_theme.mix(bg_top, bg_bottom, y / h)
        d.line([(0, y), (w, y)], fill=tuple(int(v) for v in c))

    # Топографические волны. Каждая линия — сумма двух синусов плюс подъём
    # у солнца; шаг между линиями неравномерный.
    waves = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    wd = ImageDraw.Draw(waves)
    lines = 58
    wave_far = tuple(int(v) for v in pal["wave_far"])
    wave_near = tuple(int(v) for v in pal["wave_near"])
    wave_hi = tuple(int(v) for v in pal["wave_hi"])
    for i in range(lines):
        t = i / (lines - 1)
        base = h * (WAVE_TOP + (1.0 - WAVE_TOP) * (t ** 1.05) + 0.006 * math.sin(t * 19.0))
        amp1 = h * (0.010 + 0.038 * t)
        f1 = 1.05 + 0.55 * math.sin(i * 0.73)
        p1 = i * 0.62 + 1.6 * math.sin(i * 0.31)
        amp2 = h * (0.004 + 0.014 * t)
        f2 = 3.1 + 1.4 * math.sin(i * 0.41)
        p2 = i * 0.95 + 2.2 * math.cos(i * 0.23)

        # Холм у солнца: линии приподнимаются, но остаются ниже диска.
        hill_amp = h * (0.010 + 0.022 * t)

        color = kos_theme.mix(wave_far, wave_near, t)
        if i % 9 == 3:
            color = kos_theme.mix(color, wave_hi, 0.55)
        color = tuple(int(v) for v in color)
        alpha = int(132 + 105 * t)
        width = SS if i % 5 else SS * 2
        step = max(2, SS)
        prev = None
        for x in range(0, w + step, step):
            xn = x / w
            y = (base
                 + amp1 * math.sin(2 * math.pi * f1 * xn + p1)
                 + amp2 * math.sin(2 * math.pi * f2 * xn + p2)
                 - hill_amp * math.exp(-(((xn - HILL_X) / 0.15) ** 2)))
            if prev:
                wd.line([prev, (x, y)], fill=color + (alpha,), width=width)
            prev = (x, y)
    img = Image.alpha_composite(img.convert("RGBA"), waves)

    # Виньетка по краям.
    vig = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    vd = ImageDraw.Draw(vig)
    edge = int(min(w, h) * 0.22)
    for i in range(edge):
        a = int(46 * (1 - i / edge))
        if a > 0:
            vd.rectangle([i, i, w - i, h - i], outline=(0, 0, 0, a), width=1)
    img = Image.alpha_composite(img, vig)

    # Плавный фон, волны и виньетка уменьшаются как прежде; светило и его
    # ореол рисуем поверх на логической сетке и растягиваем NEAREST.
    img = img.resize((W, H), Image.LANCZOS).convert("RGBA")

    sun_a = kos_theme.sun_alpha(hour)
    moon_a = kos_theme.moon_alpha(hour)
    sun_y = kos_theme.sun_y(hour)

    if sun_a > 0 and sun_y is not None:
        sun_col = pal["sun"]
        layer = luminary_layer(
            int(LW * SUN_X), int(LH * sun_y), SUN_R,
            base=sun_col,
            light=kos_theme.lighten(sun_col, 0.35),
            shade=kos_theme.mix(sun_col, pal["bg"], 0.35),
            glow_col=pal["sun_halo"],
            alpha=sun_a,
        )
        img = Image.alpha_composite(img, layer.resize((W, H), Image.NEAREST))

    if moon_a > 0:
        moon_col = pal["moon"]
        layer = luminary_layer(
            int(LW * MOON_X), int(LH * kos_theme.moon_y(hour)), MOON_R,
            base=moon_col,
            light=kos_theme.lighten(moon_col, 0.4),
            shade=kos_theme.mix(moon_col, pal["bg"], 0.42),
            glow_col=pal["moon_halo"],
            alpha=moon_a,
            craters=True,
        )
        img = Image.alpha_composite(img, layer.resize((W, H), Image.NEAREST))

    return img.convert("RGB")


def save_png(img, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.save(path, "PNG", optimize=True)
    print("png:", path, "%.0f KB" % (os.path.getsize(path) / 1024))


def make_contact_sheet(frames, path):
    """Сетка 6x4 из 24 кадров — быстро посмотреть весь цикл суток."""
    tw, th = 320, 180
    sheet = Image.new("RGB", (tw * 6, th * 4), (0, 0, 0))
    for hour, img in frames:
        thumb = img.resize((tw, th), Image.LANCZOS)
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

    # Все 24 кадра + общий фон wallpaper.png (день, 12:00) для запасного
    # варианта и превью.
    frames = []
    for hour in range(24):
        img = draw(hour, conf)
        frames.append((hour, img))
        save_png(img, os.path.join(outdir, "wallpaper-%02d.png" % hour))

    day_img = frames[12][1]
    save_png(day_img, os.path.join(root_etc, "wallpaper.png"))
    save_png(day_img, os.path.join(build_out, "wallpaper.png"))

    preview = day_img.resize((1280, 800), Image.LANCZOS)
    os.makedirs(build_out, exist_ok=True)
    preview.save(os.path.join(build_out, "wallpaper-preview.png"), "PNG")
    print("preview:", os.path.join(build_out, "wallpaper-preview.png"))
    make_contact_sheet(frames, os.path.join(build_out, "wallpaper-contact.png"))


if __name__ == "__main__":
    main()
