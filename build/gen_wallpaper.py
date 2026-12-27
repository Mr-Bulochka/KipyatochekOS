#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор обоев (тёплый кофейный фон, топографические волны, солнце)
# ==============================================================================
# Референс: почти чёрный тёплый верх, тонкие контурные волны в нижней
# половине и бледное песочное солнце у горизонта. Без персонажей и ярких
# закатов: фон поддерживает окна, а не спорит с ними.
# ==============================================================================

import math
import os

from PIL import Image, ImageDraw, ImageFilter

W, H = 1920, 1080
SS = 2

BG_TOP = (13, 9, 6)         # #0d0906
BG_BOTTOM = (8, 5, 3)       # #080503
WAVE_FAR = (28, 19, 12)     # дальние контуры
WAVE_NEAR = (62, 42, 26)    # ближние контуры
WAVE_HI = (88, 62, 38)      # светлые гребни
SUN = (208, 168, 116)       # #d0a874
HALO = (58, 38, 20)

HERE = os.path.dirname(os.path.abspath(__file__))


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def draw():
    w, h = W * SS, H * SS
    img = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(img)

    # Вертикальный градиент.
    for y in range(h):
        c = lerp(BG_TOP, BG_BOTTOM, y / h)
        d.line([(0, y), (w, y)], fill=c)

    # Мягкое свечение у горизонта вокруг солнца: размытый диск, а не
    # концентрические кольца (иначе на экране виден резкий круг).
    sun_x, sun_y = int(w * 0.451), int(h * 0.708)
    sun_r = int(w * 0.0225)
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hd = ImageDraw.Draw(halo)
    halo_r = int(w * 0.13)
    hd.ellipse([sun_x - halo_r, sun_y - halo_r, sun_x + halo_r, sun_y + halo_r],
               fill=HALO + (70,))
    halo = halo.filter(ImageFilter.GaussianBlur(int(w * 0.022)))
    img = Image.alpha_composite(img.convert("RGBA"), halo).convert("RGB")

    # Солнце: чуть размытый край, чтобы не выглядело наклейкой. Рисуем его
    # до волн, а волны над верхней частью диска пропускаем — тогда солнце
    # остаётся чистым, а гребни пересекают только его низ, как на референсе.
    sun = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sun)
    sd.ellipse([sun_x - sun_r, sun_y - sun_r, sun_x + sun_r, sun_y + sun_r],
               fill=SUN + (255,))
    sun = sun.filter(ImageFilter.GaussianBlur(SS * 1.2))
    img = Image.alpha_composite(img.convert("RGBA"), sun).convert("RGB")

    d = ImageDraw.Draw(img)

    # Топографические волны. Каждая линия — сумма двух синусов плюс подъём
    # у солнца; шаг между линиями неравномерный, поэтому рисунок не выглядит
    # параллельной штриховкой.
    waves = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    wd = ImageDraw.Draw(waves)
    lines = 58
    for i in range(lines):
        t = i / (lines - 1)
        # Неравномерный шаг: у горизонта линии плотнее.
        base = h * (0.545 + 0.455 * (t ** 1.05) + 0.006 * math.sin(t * 19.0))
        amp1 = h * (0.010 + 0.038 * t)
        f1 = 1.05 + 0.55 * math.sin(i * 0.73)
        p1 = i * 0.62 + 1.6 * math.sin(i * 0.31)
        amp2 = h * (0.004 + 0.014 * t)
        f2 = 3.1 + 1.4 * math.sin(i * 0.41)
        p2 = i * 0.95 + 2.2 * math.cos(i * 0.23)

        # Холм у солнца: линии приподнимаются и огибают диск.
        hill_amp = h * (0.018 + 0.030 * t)

        color = lerp(WAVE_FAR, WAVE_NEAR, t)
        # Некоторые гребни светлее.
        if i % 9 == 3:
            color = lerp(color, WAVE_HI, 0.55)
        alpha = int(132 + 105 * t)
        width = SS if i % 5 else SS * 2
        step = max(2, SS)
        prev = None
        for x in range(0, w + step, step):
            xn = x / w
            y = (base
                 + amp1 * math.sin(2 * math.pi * f1 * xn + p1)
                 + amp2 * math.sin(2 * math.pi * f2 * xn + p2)
                 - hill_amp * math.exp(-(((xn - 0.443) / 0.15) ** 2)))
            # Не рисуем контуры поверх верхних двух третей солнца.
            dx, dy = x - sun_x, y - sun_y
            if dx * dx + dy * dy < (sun_r * 1.02) ** 2 and y < sun_y + sun_r * 0.30:
                prev = None
                continue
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

    return img.resize((W, H), Image.LANCZOS).convert("RGB")


def main():
    img = draw()

    outdir = os.path.normpath(os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos"))
    os.makedirs(outdir, exist_ok=True)

    for path in (os.path.join(outdir, "wallpaper.png"),
                 os.path.join(HERE, "out", "wallpaper.png")):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        img.save(path, "PNG", optimize=True)
        print("png:", path, "%.0f KB" % (os.path.getsize(path) / 1024))

    preview = img.resize((1280, 800), Image.LANCZOS)
    preview.save(os.path.join(HERE, "out", "wallpaper-preview.png"), "PNG")
    print("preview:", os.path.join(HERE, "out", "wallpaper-preview.png"))


if __name__ == "__main__":
    main()
