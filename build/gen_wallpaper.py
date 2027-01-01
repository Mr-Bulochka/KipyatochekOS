#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор обоев «день/ночь» (тёплый кофейный фон, волны, солнце/луна)
# ==============================================================================
# Референс: почти чёрный фон, тонкие контурные волны в нижней трети и
# светило в ясной части неба. Утром и днём солнце высоко (центр 0.34–0.40
# высоты), к вечеру медленно опускается к горизонту (до 0.65), но остаётся
# выше волн (они начинаются с 0.69). Вечером солнце в той же точке плавно
# превращается в луну, утром луна так же плавно превращается в солнце.
# Фон, волны и виньетка остаются плавными, а светило и его ореол
# рисуются на логической пиксельной сетке и увеличиваются NEAREST.
#
# Кроме 24 статичных кадров (для wbg-подложки и запасного варианта) здесь
# собираются ассеты для плавной анимации в рантайме (kos-wallpaperd):
#   anim/day.png, anim/night.png  чистый день и чистая ночь без светила:
#                                 любой фон = линейный crossfade этих двух по
#                                 night_amount(hour) — палитра обоев и темы
#                                 совпадает с kos-daynight без расхождений
#   anim/shimmer-00.png..15.png  полупрозрачные блики на гребнях волн (цикл 60 с)
#   anim/anim.json              кривые night/высоты/альф светила (шаг 5 минут)
#
# В образе нет Pillow, поэтому все кадры генерируются заранее на этапе
# сборки (на хосте Pillow есть), а рантайм-демон kos-wallpaperd только
# смешивает готовые PNG через libcairo (она уже в образе).
#
# Запуск:
#   python gen_wallpaper.py                 все 24 кадра + анимация + wallpaper.png
#   python gen_wallpaper.py --hour 19       только один кадр (для проверки)
#   python gen_wallpaper.py --hour 19 --out build/out/test-19.png
#   python gen_wallpaper.py --out-dir build/out/wallpaper-test   всё в тестовый каталог
#   python gen_wallpaper.py --config path   другой theme.conf
# ==============================================================================

import argparse
import json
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

# Анимация бликов на волнах: полукадр 960x179 (масштаб 2 к 1920x1080),
# только полоса волн. 16 фаз замыкаются в бесшовный цикл.
SHIMMER_FRAMES = 16
SHIMMER_SCALE = 2
SHIMMER_Y = (int(H * 0.67) // 2) * 2  # 722 — начало полосы волн (чётное)
SHIMMER_H = H - SHIMMER_Y
SHIMMER_W = W // SHIMMER_SCALE
SHIMMER_OH = (SHIMMER_H + SHIMMER_SCALE - 1) // SHIMMER_SCALE
SHIMMER_PERIOD = 60.0
CURVE_STEP_MIN = 5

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


def blend_luminaries(sun_layer, sun_a, moon_a, moon_layer):
    """Кроссфейд солнца и луны в одном слое: alpha = sun_a + moon_a <= 1."""
    layers = []
    if sun_layer is not None and sun_a > 0:
        layers.append((sun_layer, min(1.0, sun_a)))
    if moon_layer is not None and moon_a > 0:
        layers.append((moon_layer, min(1.0, moon_a)))
    if not layers:
        return None
    if len(layers) == 1:
        img, a = layers[0]
        if a >= 0.999:
            return img
        out = img.copy()
        out.putalpha(img.getchannel("A").point(lambda v: int(round(v * a))))
        return out
    (img1, a1), (img2, a2) = layers
    total = a1 + a2
    blended = Image.blend(img1, img2, a2 / total)
    if abs(total - 1.0) > 1e-6:
        blended.putalpha(blended.getchannel("A").point(lambda v: int(round(v * total))))
    return blended


def draw_background(hour, conf):
    """Фон, волны и виньетка (без светила) — 1920x1080 RGB."""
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
    return img.resize((W, H), Image.LANCZOS).convert("RGB")


def add_luminaries(bg, hour, conf):
    """Добавляет солнце/луну (плавный кроссфейд) к готовому фону."""
    pal = kos_theme.palette_at(hour, conf)
    img = bg.convert("RGBA")
    sun_a = kos_theme.sun_alpha(hour)
    moon_a = kos_theme.moon_alpha(hour)
    lum_y = kos_theme.luminary_y(hour)

    sun_layer = None
    moon_layer = None
    if sun_a > 0:
        sun_col = pal["sun"]
        sun_layer = luminary_layer(
            int(LW * SUN_X), int(LH * lum_y), SUN_R,
            base=sun_col,
            light=kos_theme.lighten(sun_col, 0.35),
            shade=kos_theme.mix(sun_col, pal["bg"], 0.35),
            glow_col=pal["sun_halo"],
            alpha=1.0,
        )
    if moon_a > 0:
        moon_col = pal["moon"]
        moon_layer = luminary_layer(
            int(LW * MOON_X), int(LH * lum_y), MOON_R,
            base=moon_col,
            light=kos_theme.lighten(moon_col, 0.4),
            shade=kos_theme.mix(moon_col, pal["bg"], 0.42),
            glow_col=pal["moon_halo"],
            alpha=1.0,
            craters=True,
        )
    layer = blend_luminaries(sun_layer, sun_a, moon_a, moon_layer)
    if layer is not None:
        img = Image.alpha_composite(img, layer.resize((W, H), Image.NEAREST))
    return img.convert("RGB")


def draw(hour, conf):
    """Полный кадр 1920x1080: фон + светило."""
    bg = draw_background(hour, conf)
    return add_luminaries(bg, hour, conf)


def draw_parts(hour, conf):
    """Возвращает (фон без светила, полный кадр) — фон переиспользуется."""
    bg = draw_background(hour, conf)
    return bg, add_luminaries(bg, hour, conf)


def save_png(img, path):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    img.save(path, "PNG", optimize=True)
    print("png:", path, "%.0f KB" % (os.path.getsize(path) / 1024))


def make_contact_sheet(frames, path):
    """Сетка 6x4 из 24 кадров — быстро посмотреть весь цикл суток."""
    tw, th = 320, 180
    sheet = Image.new("RGB", (tw * 6, th * 4), (0, 0, 0))
    for hour, img in frames:
        thumb = img.resize((tw, th), Image.LANCZOS)
        sheet.paste(thumb, ((hour % 6) * tw, (hour // 6) * th))
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    sheet.save(path, "PNG", optimize=True)
    print("contact:", path)


def make_shimmer(anim_dir):
    """Блики на гребнях волн: 16 фаз, бесшовный цикл по 60 секунд.

    Кадры — маска (белый цвет + альфа) на полукадре полосы волн; рантайм
    тонирует её цветом wave_hi и плавно кроссфейдит соседние фазы.
    """
    lines = 58
    samples = []
    for i in range(lines):
        t = i / (lines - 1)
        base = WAVE_TOP + (1.0 - WAVE_TOP) * (t ** 1.05) + 0.006 * math.sin(t * 19.0)
        amp1 = 0.010 + 0.038 * t
        f1 = 1.05 + 0.55 * math.sin(i * 0.73)
        p1 = i * 0.62 + 1.6 * math.sin(i * 0.31)
        amp2 = 0.004 + 0.014 * t
        f2 = 3.1 + 1.4 * math.sin(i * 0.41)
        p2 = i * 0.95 + 2.2 * math.cos(i * 0.23)
        hill_amp = 0.010 + 0.022 * t
        pts = []
        for x in range(SHIMMER_W):
            xn = x / float(SHIMMER_W)
            y_frac = (base
                      + amp1 * math.sin(2 * math.pi * f1 * xn + p1)
                      + amp2 * math.sin(2 * math.pi * f2 * xn + p2)
                      - hill_amp * math.exp(-(((xn - HILL_X) / 0.15) ** 2)))
            y_px = y_frac * H
            yb = int(round((y_px - SHIMMER_Y) / SHIMMER_SCALE))
            if 0 <= yb < SHIMMER_OH:
                pts.append((x, yb, xn))
        samples.append(pts)

    # Параметры «переливания» для каждой линии: направление, число волн
    # по ширине, фаза и вес (линии-акценты i%9==3 светятся сильнее).
    line_params = []
    for i in range(lines):
        dirn = 1.0 if math.cos(i * 0.37) >= 0 else -1.0
        cyc = dirn * (0.55 + 0.45 * math.sin(i * 0.57))
        ph = 2.4 * math.sin(i * 0.83) + 0.7 * math.cos(i * 1.31)
        wgt = 0.30 + 0.70 * max(0.0, math.sin(i * 1.91 + 0.7))
        if i % 9 == 3:
            wgt = 1.0
        line_params.append((cyc, ph, wgt))

    for k in range(SHIMMER_FRAMES):
        img = Image.new("RGBA", (SHIMMER_W, SHIMMER_OH), (0, 0, 0, 0))
        px = img.load()
        phase_k = k / float(SHIMMER_FRAMES)
        for i, pts in enumerate(samples):
            cyc, ph, wgt = line_params[i]
            for x, yb, xn in pts:
                s = math.sin(2 * math.pi * (cyc * xn + phase_k) + ph)
                if s <= 0.52:
                    continue
                g = (s - 0.52) / 0.48
                a = int(205 * (g ** 1.45) * wgt)
                if a < 5:
                    continue
                r0, g0, b0, a0 = px[x, yb]
                if a > a0:
                    px[x, yb] = (255, 255, 255, a)
                if yb + 1 < SHIMMER_OH:
                    r1, g1, b1, a1 = px[x, yb + 1]
                    a2 = a // 2
                    if a2 > a1:
                        px[x, yb + 1] = (255, 255, 255, a2)
        save_png(img, os.path.join(anim_dir, "shimmer-%02d.png" % k))


def write_anim_meta(anim_dir):
    """Кривые светила (шаг 5 минут) и раскладка для kos-wallpaperd."""
    n = 24 * 60 // CURVE_STEP_MIN
    curves = {"lum_y": [], "sun_a": [], "moon_a": [], "night": []}
    for i in range(n):
        h = i * CURVE_STEP_MIN / 60.0
        curves["lum_y"].append(round(kos_theme.luminary_y(h), 5))
        curves["sun_a"].append(round(kos_theme.sun_alpha(h), 5))
        curves["moon_a"].append(round(kos_theme.moon_alpha(h), 5))
        curves["night"].append(round(kos_theme.night_amount(h), 5))
    meta = {
        "version": 1,
        "width": W,
        "height": H,
        "block": BLOCK,
        "sun_x": SUN_X,
        "sun_r": SUN_R,
        "moon_r": MOON_R,
        "bg_day": "day.png",
        "bg_night": "night.png",
        "shimmer_y": SHIMMER_Y,
        "shimmer_h": SHIMMER_H,
        "shimmer_scale": SHIMMER_SCALE,
        "shimmer_frames": SHIMMER_FRAMES,
        "shimmer_period": SHIMMER_PERIOD,
        "curve_step": CURVE_STEP_MIN,
        "curves": curves,
    }
    path = os.path.join(anim_dir, "anim.json")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(meta, f, separators=(",", ":"))
        f.write("\n")
    print("anim:", path, "%.0f KB" % (os.path.getsize(path) / 1024))


def main():
    ap = argparse.ArgumentParser(description="kOS wallpaper generator (day/night)")
    ap.add_argument("--hour", type=int, default=None, help="один кадр 0..23")
    ap.add_argument("--all", action="store_true", help="все 24 кадра (по умолчанию)")
    ap.add_argument("--config", default=kos_theme.DEFAULT_CONF, help="путь к theme.conf")
    ap.add_argument("--out-dir", default=None, help="куда класть кадры (по умолчанию rootfs-gfx/etc/kos/wallpapers)")
    ap.add_argument("--out", default=None, help="файл для одиночного кадра (--hour)")
    args = ap.parse_args()

    conf = kos_theme.read_conf(args.config)
    custom_out = args.out_dir is not None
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

    # Все 24 кадра + день/ночь для анимации + блики волн + общий фон
    # wallpaper.png (день, 12:00) для запасного варианта и превью.
    anim_dir = os.path.join(outdir, "anim")
    os.makedirs(anim_dir, exist_ok=True)
    frames = []
    for hour in range(24):
        img = draw(hour, conf)
        frames.append((hour, img))
        save_png(img, os.path.join(outdir, "wallpaper-%02d.png" % hour))
    # Палитра фона линейна по night_amount: 12:00 — чистый день (n=0),
    # 00:00 — чистая ночь (n=1); рантайм смешивает их по кривой night.
    save_png(draw_background(12.0, conf), os.path.join(anim_dir, "day.png"))
    save_png(draw_background(0.0, conf), os.path.join(anim_dir, "night.png"))
    make_shimmer(anim_dir)
    write_anim_meta(anim_dir)

    day_img = frames[12][1]
    if custom_out:
        preview_dir = outdir
    else:
        preview_dir = build_out
        save_png(day_img, os.path.join(root_etc, "wallpaper.png"))
        save_png(day_img, os.path.join(build_out, "wallpaper.png"))

    preview = day_img.resize((1280, 800), Image.LANCZOS)
    os.makedirs(preview_dir, exist_ok=True)
    preview.save(os.path.join(preview_dir, "wallpaper-preview.png"), "PNG")
    print("preview:", os.path.join(preview_dir, "wallpaper-preview.png"))
    make_contact_sheet(frames, os.path.join(preview_dir, "wallpaper-contact.png"))


if __name__ == "__main__":
    main()
