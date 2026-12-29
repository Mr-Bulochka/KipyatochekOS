#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор обоев «день/ночь» (тёплый кофейный фон, волны, солнце/луна)
# ==============================================================================
# Референс: почти чёрный фон, тонкие контурные волны в нижней трети и
# светило в ясной части неба. Утром и днём солнце высоко (центр 0.34–0.40
# высоты), к вечеру опускается к горизонту (до 0.62), но остаётся выше волн
# (они начинаются с 0.69). Ночью вместо солнца — бледная луна.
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

from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import kos_theme  # noqa: E402

W, H = 1920, 1080
SS = 2

# Геометрия волн: начинаются ниже вечернего солнца, чтобы диск не заходил
# в полосу волн. Холм у солнца слегка приподнимает линии, но не задевает диск.
WAVE_TOP = 0.69
SUN_X = 0.451
MOON_X = 0.451
SUN_R = 0.0225
MOON_R = 0.0200
HILL_X = 0.443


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

    sun_x, sun_y = int(w * SUN_X), int(h * (kos_theme.sun_y(hour) or 0.5))
    moon_x, moon_y = int(w * MOON_X), int(h * kos_theme.moon_y(hour))
    sun_a = kos_theme.sun_alpha(hour)
    moon_a = kos_theme.moon_alpha(hour)
    sun_r = int(w * SUN_R)
    moon_r = int(w * MOON_R)

    # Мягкое свечение вокруг светила: размытый диск, а не кольца.
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hd = ImageDraw.Draw(halo)
    if sun_a > 0:
        halo_r = int(w * 0.13)
        hd.ellipse([sun_x - halo_r, sun_y - halo_r, sun_x + halo_r, sun_y + halo_r],
                   fill=tuple(int(v) for v in pal["sun_halo"]) + (int(70 * sun_a),))
    if moon_a > 0:
        halo_r = int(w * 0.10)
        hd.ellipse([moon_x - halo_r, moon_y - halo_r, moon_x + halo_r, moon_y + halo_r],
                   fill=tuple(int(v) for v in pal["moon_halo"]) + (int(55 * moon_a),))
    halo = halo.filter(ImageFilter.GaussianBlur(int(w * 0.022)))
    img = Image.alpha_composite(img.convert("RGBA"), halo).convert("RGB")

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

    # Светила рисуем после волн, чтобы диск всегда был поверх гребней.
    if sun_a > 0:
        sun = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        sd = ImageDraw.Draw(sun)
        sd.ellipse([sun_x - sun_r, sun_y - sun_r, sun_x + sun_r, sun_y + sun_r],
                   fill=tuple(int(v) for v in pal["sun"]) + (int(255 * sun_a),))
        sun = sun.filter(ImageFilter.GaussianBlur(SS * 1.2))
        img = Image.alpha_composite(img, sun)

    if moon_a > 0:
        moon = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        md = ImageDraw.Draw(moon)
        md.ellipse([moon_x - moon_r, moon_y - moon_r, moon_x + moon_r, moon_y + moon_r],
                   fill=tuple(int(v) for v in pal["moon"]) + (int(255 * moon_a),))
        moon = moon.filter(ImageFilter.GaussianBlur(SS * 1.0))
        img = Image.alpha_composite(img, moon)

    # Виньетка по краям.
    vig = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    vd = ImageDraw.Draw(vig)
    edge = int(min(w, h) * 0.22)
    for i in range(edge):
        a = int(46 * (1 - i / edge))
        if a > 0:
            vd.rectangle([i, i, w - i, h - i], outline=(0, 0, 0, a), width=1)
    img = Image.alpha_composite(img, vig)

    return img.resize((W, H), Image.LANCZOS).convert("RGB")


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
