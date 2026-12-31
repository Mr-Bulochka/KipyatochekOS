#!/usr/bin/env python3
# ==============================================================================
# kOS — пиксельный шрифт для интерфейса (TTF из шрифта «Косынки»).
# ==============================================================================
# Берём готовые глифы 5x7 из games/solitaire/src/font.rs (латиница, кириллица,
# цифры, знаки) и собираем настоящий TrueType-шрифт «kOS Pixel». Один пиксель
# глифа — 100 единиц при размере шрифта 1000, поэтому в Waybar и других
# GTK/Pango-приложениях он выглядит чётко при font-size 10px (1 пиксель = 1px)
# и 20px (1 пиксель = 2px).
#
# Результат: rootfs-gfx/usr/share/fonts/kos/kos-pixel.ttf
# Превью:    build/out/kos-pixel-preview.png
# ==============================================================================

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "games", "solitaire", "src", "font.rs")
OUT = os.path.join(ROOT, "rootfs-gfx", "usr", "share", "fonts", "kos", "kos-pixel.ttf")

PX = 100  # единиц на пиксель глифа
UPEM = 1000

# Знаки, которых нет в шрифте «Косынки», но которые встречаются в именах
# файлов и путях (SDL_ttf не делает fallback и рисует .notdef).
EXTRA_GLYPHS = {
    "#": [
        "..#.#",
        "..#.#",
        "#####",
        "..#.#",
        "#####",
        "..#.#",
        "..#.#",
    ],
    "@": [
        ".###.",
        "#...#",
        "#.###",
        "#.#.#",
        "#.###",
        "#....",
        ".###.",
    ],
    "&": [
        ".##..",
        "#..#.",
        "#..#.",
        ".##..",
        "#.#.#",
        "#..#.",
        ".##.#",
    ],
}


def parse_font():
    text = open(SRC, encoding="utf-8").read()
    glyphs = {}
    pat = re.compile(r"make_glyph\('((?:\\.|[^'])+)',\s*\[(.*?)\]\)", re.S)
    for m in pat.finditer(text):
        ch_raw, rows_raw = m.group(1), m.group(2)
        ch = ch_raw.replace("\\'", "'").replace("\\\\", "\\")
        rows = re.findall(r'b"([.#]{5})"', rows_raw)
        if len(rows) != 7:
            raise SystemExit("глиф %r: %d строк" % (ch, len(rows)))
        glyphs[ch] = rows
    for ch, rows in EXTRA_GLYPHS.items():
        if len(rows) != 7 or any(len(row) != 5 for row in rows):
            raise SystemExit("глиф %r: неверный размер" % ch)
        glyphs.setdefault(ch, rows)
    return glyphs


def glyph_name(cp):
    return "uni%04X" % cp


def make_ttf(glyphs):
    from fontTools.fontBuilder import FontBuilder
    from fontTools.pens.ttGlyphPen import TTGlyphPen

    order = [".notdef", "space"]
    cmap = {32: "space"}
    glyf = {}
    metrics = {}

    # .notdef — пустой прямоугольник
    pen = TTGlyphPen(None)
    pen.moveTo((PX, 0))
    pen.lineTo((PX, 7 * PX))
    pen.lineTo((5 * PX, 7 * PX))
    pen.lineTo((5 * PX, 0))
    pen.closePath()
    glyf[".notdef"] = pen.glyph()
    metrics[".notdef"] = (6 * PX, PX)

    pen = TTGlyphPen(None)
    glyf["space"] = pen.glyph()
    metrics["space"] = (4 * PX, 0)

    def add_glyph(name, rows, advance):
        pen = TTGlyphPen(None)
        for r, row in enumerate(rows):
            for c, ch in enumerate(row):
                if ch != "#":
                    continue
                x0 = c * PX
                x1 = (c + 1) * PX
                y_bot = (6 - r) * PX
                y_top = y_bot + PX
                pen.moveTo((x0, y_bot))
                pen.lineTo((x0, y_top))
                pen.lineTo((x1, y_top))
                pen.lineTo((x1, y_bot))
                pen.closePath()
        glyf[name] = pen.glyph()
        metrics[name] = (advance, 0)

    added = {}
    for ch, rows in glyphs.items():
        cp = ord(ch)
        name = glyph_name(cp)
        if name not in added:
            add_glyph(name, rows, 6 * PX)
            order.append(name)
            added[name] = ch
        cmap[cp] = name

    # Строчные буквы ведут на те же глифы, что и заглавные (как в «Косынке»).
    for ch, rows in glyphs.items():
        cp = ord(ch)
        lower = None
        if "A" <= ch <= "Z":
            lower = ch.lower()
        elif "А" <= ch <= "Я":
            lower = chr(cp + 0x20)
        elif ch == "Ё":
            lower = "ё"
        if lower and ord(lower) not in cmap:
            cmap[ord(lower)] = glyph_name(cp)

    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyf)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=8 * PX, descent=-2 * PX)
    fb.setupNameTable({
        "familyName": "kOS Pixel",
        "styleName": "Regular",
        "uniqueFontIdentifier": "kOS Pixel 1.0",
        "fullName": "kOS Pixel Regular",
        "psName": "kOSPixel-Regular",
        "version": "Version 1.0",
    })
    fb.setupOS2(
        sTypoAscender=8 * PX,
        sTypoDescender=-2 * PX,
        sTypoLineGap=0,
        usWinAscent=8 * PX,
        usWinDescent=2 * PX,
        sxHeight=5 * PX,
        sCapHeight=7 * PX,
    )
    fb.setupPost()
    fb.updateHead(created=1704067200, modified=1704067200)
    fb.save(OUT)
    print("font ->", OUT, "(%d глифов)" % len(order))
    return glyphs


def preview(glyphs):
    from PIL import Image, ImageDraw

    out_dir = os.path.join(ROOT, "build", "out")
    os.makedirs(out_dir, exist_ok=True)
    try:
        from PIL import ImageFont
        font = ImageFont.truetype(OUT, 20)
    except Exception as e:  # noqa: BLE001
        print("preview: не удалось загрузить TTF:", e)
        return
    lines = [
        "KOS 0.1.0-ALPHA",
        "Терминал  Файлы  Браузер",
        "Настройки  Музыка  Игры",
        "ПН, 30 ДЕКАБРЯ 00:15",
        "ВСЁ ЕЩЁ КИПЯТОК.",
    ]
    img = Image.new("RGB", (640, 20 * len(lines) + 24), (13, 9, 6))
    d = ImageDraw.Draw(img)
    for i, line in enumerate(lines):
        d.text((12, 10 + i * 22), line, font=font, fill=(234, 220, 203))
    img.save(os.path.join(out_dir, "kos-pixel-preview.png"), "PNG")
    print("preview -> build/out/kos-pixel-preview.png")


if __name__ == "__main__":
    glyphs = parse_font()
    print("глифов в font.rs:", len(glyphs))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    make_ttf(glyphs)
    preview(glyphs)
