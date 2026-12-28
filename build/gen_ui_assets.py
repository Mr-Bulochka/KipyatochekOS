#!/usr/bin/env python3
# Генерирует kos-icons (Nerd Font иконки), kOS-вордмарк и блочный знак.
import os

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

ICONS = {
    "TERM": 0xF120, "FOLDER": 0xF07B, "GLOBE": 0xF0AC, "PENCIL": 0xF044,
    "MUSIC": 0xF001, "CHART": 0xF201, "COG": 0xF013, "POWER": 0xF011,
    "CHIP": 0xF2DB, "DB": 0xF1C0, "CLOCK": 0xF017, "CAL": 0xF073,
    "LEFT": 0xF053, "RIGHT": 0xF054, "DESKTOP": 0xF108, "HDD": 0xF0A0,
    "TUX": 0xF17C, "BOX": 0xF187, "WINDOW": 0xF2D0, "HEART": 0xF004,
    "QUOTE": 0xF10D, "WIFI": 0xF1EB, "ARROW": 0xF061, "DOT": 0xF111,
    "LAYERS": 0xF24D, "MONITOR": 0xF108, "KEYBOARD": 0xF11C,
    "HOME": 0xF015, "COFFEE": 0xF0F4, "MOVE": 0xF047, "CLOSE": 0xF00D,
    "MENU": 0xF0C9, "ARROWS": 0xF0B2, "VOLUME": 0xF028,
}


def esc(cp):
    return "".join("\\%03o" % b for b in chr(cp).encode("utf-8"))


def write_icons():
    path = os.path.join(ROOT, "rootfs-gfx", "usr", "bin", "kos-icons")
    lines = [
        "#!/bin/sh",
        "# kOS - Nerd Font icons. ASCII file; glyphs are built with printf escapes.",
        "# Source it with: . /usr/bin/kos-icons",
        "",
    ]
    for name, cp in ICONS.items():
        lines.append("I_%s=$(printf '%s')" % (name, esc(cp)))
    with open(path, "w", encoding="ascii", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    os.chmod(path, 0o755)
    print("icons ->", path)


def _logo_row(cells):
    """Один ряд блочного логотипа: C — керамика, D — тёмная буква, O — акцент."""
    colors = {"C": (234, 220, 203), "D": (42, 29, 19), "O": (217, 139, 95)}
    out = []
    i = 0
    while i < len(cells):
        ch = cells[i]
        if ch == ".":
            out.append(" ")
            i += 1
            continue
        j = i
        while j < len(cells) and cells[j] == ch:
            j += 1
        r, g, b = colors[ch]
        out.append("\x1b[38;2;%d;%d;%dm%s" % (r, g, b, "\u2588" * (j - i)))
        i = j
    out.append("\x1b[0m")
    return "".join(out)


def write_logo():
    path = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "ascii", "kos-logo.txt")
    # Блочный kOS как на референсе: три керамические плитки с полями,
    # тёмные буквы, оранжевый низ у «O». Ширина — 23 видимых колонки,
    # высота — 7 строк.
    k = ["CDCCC", "CDCCC", "CDDCC", "CDCDC", "CDCCD"]
    o = ["CDDDC", "CDCDC", "CDCDC", "CDDDC", "COOOC"]
    s = ["CDDDC", "CDCCC", "CDDDC", "CCCDC", "CDDDC"]
    edge = "CCCCCCC"

    def tile(inner):
        return ["C" + row + "C" for row in inner]

    kt, ot, st = tile(k), tile(o), tile(s)
    logo = [_logo_row(edge + "." + edge + "." + edge)]
    logo += [_logo_row(kt[i] + "." + ot[i] + "." + st[i]) for i in range(5)]
    logo += [_logo_row(edge + "." + edge + "." + edge)]
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(logo) + "\n")
    print("logo ->", path)


def write_mark():
    """Блочный знак kOS для верхней панели: три керамические плитки."""
    path = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "kos-mark.png")
    k = ["CDCCC", "CDCCC", "CDDCC", "CDCDC", "CDCCD"]
    o = ["CDDDC", "CDCDC", "CDCDC", "CDDDC", "COOOC"]
    s = ["CDDDC", "CDCCC", "CDDDC", "CCCDC", "CDDDC"]
    edge = "CCCCCCC"

    def tile(inner):
        return ["C" + row + "C" for row in inner]

    tiles = [tile(k), tile(o), tile(s)]
    colors = {"C": (234, 220, 203), "D": (42, 29, 19), "O": (217, 139, 95)}

    cell = 9
    gap = 10
    tw = 7 * cell
    th = 7 * cell
    img = Image.new("RGBA", (tw * 3 + gap * 2, th), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for ti, rows in enumerate(tiles):
        x0 = ti * (tw + gap)
        for y, row in enumerate(rows):
            for x, ch in enumerate(row):
                d.rectangle([x0 + x * cell, y * cell,
                             x0 + (x + 1) * cell - 1,
                             (y + 1) * cell - 1],
                            fill=colors[ch] + (255,))
    img.save(path, "PNG")
    preview = os.path.join(ROOT, "build", "out", "kos-mark.png")
    os.makedirs(os.path.dirname(preview), exist_ok=True)
    img.save(preview, "PNG")

    # XPM: единственный формат, который в этом образе гарантированно умеет
    # gdk-pixbuf (PNG-загрузчика нет). Waybar рисует именно XPM.
    w, h = img.size
    px = img.load()
    xpm = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "kos-mark.xpm")
    rows = []
    for y in range(h):
        line = []
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                line.append(" ")
            elif (r, g, b) == (217, 139, 95):
                line.append("o")
            elif (r, g, b) == (42, 29, 19):
                line.append("d")
            else:
                line.append("c")
        rows.append("".join(line))
    with open(xpm, "w", encoding="ascii", newline="\n") as f:
        f.write("/* XPM */\nstatic char * kos_mark[] = {\n")
        f.write('"%d %d 4 1",\n' % (w, h))
        f.write('"  c None",\n')
        f.write('"c c #eadccb",\n')
        f.write('"d c #2a1d13",\n')
        f.write('"o c #d98b5f",\n')
        for i, line in enumerate(rows):
            comma = "," if i < len(rows) - 1 else ""
            f.write('"%s"%s\n' % (line, comma))
        f.write("};\n")
    print("mark-xpm ->", xpm)


SOLITAIRE_ICON = [
    ".####.",
    "#.##.#",
    "#.##.#",
    ".####.",
]


def _halfblocks(rows):
    """Пиксельная картинка (высота кратна 2) -> строки из полублоков ▀▄█."""
    out = []
    for y in range(0, len(rows), 2):
        line = []
        for x in range(len(rows[0])):
            top = rows[y][x] == "#"
            bot = (y + 1 < len(rows)) and rows[y + 1][x] == "#"
            line.append("█" if top and bot else "▀" if top else "▄" if bot else " ")
        out.append("".join(line))
    return out


def write_solitaire_icon():
    """Пиксельная иконка «Косынки» для сайдбара и скрипт kos-side-solitaire."""
    lines = _halfblocks(SOLITAIRE_ICON)
    path = os.path.join(ROOT, "rootfs-gfx", "usr", "bin", "kos-side-solitaire")
    script = """#!/bin/sh
# kOS — ярлык «Косынка» в сайдбаре. Виден, только когда пасхалка включена.
# Иконка — пиксельная карта с бубновым ромбом; строки ниже генерирует
# build/gen_ui_assets.py. Цвет берётся из текущей темы.
state=$(cat /run/kos/solitaire 2>/dev/null || cat /persist/solitaire 2>/dev/null || echo off)
[ "$state" = "on" ] || exit 0
theme=$(cat /run/kos/theme 2>/dev/null || echo mint)
case "$theme" in
    dark)  color="#8ab4ff" ;;
    alert) color="#ff5555" ;;
    *)     color="#d98b5f" ;;
esac
printf '<span font_size="9216" foreground="%s">__ICON_TOP__</span> Косынка\\n<span font_size="9216" foreground="%s">__ICON_BOTTOM__</span>' \\
    "$color" "$color"
"""
    script = script.replace("__ICON_TOP__", lines[0]).replace("__ICON_BOTTOM__", lines[1])
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(script)
    os.chmod(path, 0o755)
    print("solitaire-icon ->", path)

    # Превью для проверки (в git не попадает).
    cell = 16
    w = len(SOLITAIRE_ICON[0]) * cell
    h = len(SOLITAIRE_ICON) * cell
    img = Image.new("RGBA", (w + 32, h + 32), (13, 9, 6, 255))
    d = ImageDraw.Draw(img)
    for y, row in enumerate(SOLITAIRE_ICON):
        for x, ch in enumerate(row):
            if ch == "#":
                d.rectangle(
                    [16 + x * cell, 16 + y * cell,
                     16 + (x + 1) * cell - 1, 16 + (y + 1) * cell - 1],
                    fill=(217, 139, 95, 255),
                )
    preview = os.path.join(ROOT, "build", "out", "solitaire-icon.png")
    os.makedirs(os.path.dirname(preview), exist_ok=True)
    img.save(preview, "PNG")


if __name__ == "__main__":
    write_icons()
    write_logo()
    write_mark()
    write_solitaire_icon()
