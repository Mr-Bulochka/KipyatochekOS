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
        # 7x7 cells per tile: ceramic border top/bottom + letters with 1-cell
        # left/right margins (same grid as kos-logo.txt and kos-mark.svg).
        return [edge] + ["C" + row + "C" for row in inner] + [edge]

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
# build/gen_ui_assets.py. Цвет берётся из /run/kos/theme.env.
state=$(cat /run/kos/solitaire 2>/dev/null || cat /persist/solitaire 2>/dev/null || echo off)
[ "$state" = "on" ] || exit 0
. /usr/bin/kos-theme-env
if [ "${KOS_NIGHT:-0}" -ge 500 ]; then
    color=${KOS_TEXT:-#dbe7f5}
else
    color=${KOS_ACCENT:-#e0a97a}
fi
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

# --- Doomguy: пиксельная иконка для пасхалки Doom ---------------------------
# Сетка 12x12. Символы: . прозрачный, # контур, a/A/s — акцент (основа/блик/
# тень), c/C — кремовый (основа/тень), e — зрачок, W — белок и зубы.
DOOMGUY = [
    "...######...",
    ".##AAAAAA##.",
    ".#AAAaaAAA#.",
    "#AAAaaaaaaA#",
    "#AAaaaaaaaa#",
    "#ssssssssss#",
    "#s########s#",
    "#sc##cc##cs#",
    "#scWeccWecs#",
    "#sccCCCCccs#",
    "#sc#W#W#Wcs#",
    "#sCCCCaCCCs#",
]

# Символы сетки Doomguy -> роли цветов. В скрипте они заменяются на
# значения из /run/kos/theme.env, поэтому иконка следует теме.
DOOM_ROLES = {
    "#": "OUTLINE",
    "a": "ACCENT",
    "A": "ACCENT2",
    "s": "SHADOW",
    "c": "TEXT",
    "C": "MUTED",
    "e": "EYE",
    "W": "WHITE",
}


def _rgb(hex_color):
    s = hex_color.lstrip("#")
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def _doom_icon_markup(colors):
    """Pango-разметка иконки Doomguy из полублоков (▀▄█) для Waybar.

    colors: символ сетки -> цвет (hex) или токен @РОЛЬ@.
    Каждая ячейка текста — два пикселя по вертикали: верхний цвет задаёт
    foreground, нижний — background. Прозрачные пиксели остаются прозрачными.
    Размер шрифта не меняем: тогда ячейки почти квадратные и пиксели ровные.
    """
    rows = []
    for y in range(0, len(DOOMGUY), 2):
        top = DOOMGUY[y]
        bottom = DOOMGUY[y + 1] if y + 1 < len(DOOMGUY) else "." * len(top)
        parts = []
        for x in range(len(top)):
            t = colors.get(top[x])
            b = colors.get(bottom[x])
            if t is None and b is None:
                parts.append(" ")
            elif t is not None and b is not None:
                if t == b:
                    parts.append("<span foreground='%s'>█</span>" % t)
                else:
                    parts.append("<span foreground='%s' background='%s'>▀</span>"
                                 % (t, b))
            elif t is not None:
                parts.append("<span foreground='%s'>▀</span>" % t)
            else:
                parts.append("<span foreground='%s'>▄</span>" % b)
        rows.append("".join(parts))
    # Строки соединяем последовательностью \n (два символа): её понимает и
    # JSON (kos-doom-side вставляет разметку в строку), и Pango после разбора.
    return "\\n".join(rows)


def write_doomguy():
    """Иконка Doomguy: PNG-превью и скрипт kos-doom-icon для сайдбара."""
    preview_dir = os.path.join(ROOT, "build", "out")
    os.makedirs(preview_dir, exist_ok=True)
    # Превью дневной и ночной палитр (в git не попадают).
    previews = {
        "day": {
            "#": "#1a110b", "a": "#e0a97a", "A": "#e7bc97", "s": "#583f2a",
            "c": "#eadccb", "C": "#a6927e", "e": "#080503", "W": "#f1e8dd",
        },
        "night": {
            "#": "#121c2a", "a": "#8fa3bd", "A": "#dbe7f5", "s": "#495461",
            "c": "#f0f6fc", "C": "#8fa3bd", "e": "#060a0f", "W": "#f0f6fc",
        },
    }
    for name, colors in previews.items():
        img = Image.new("RGBA", (len(DOOMGUY[0]), len(DOOMGUY)), (0, 0, 0, 0))
        px = img.load()
        for y, row in enumerate(DOOMGUY):
            for x, ch in enumerate(row):
                if ch == ".":
                    continue
                px[x, y] = _rgb(colors[ch]) + (255,)
        img = img.resize((img.width * 16, img.height * 16), Image.NEAREST)
        img.save(os.path.join(preview_dir, "doomguy-%s.png" % name), "PNG")

    # Скрипт для Waybar: печатает Pango-разметку иконки в цветах текущей темы.
    # Сайдбар рисует её полублоками — без картинок и gdk-pixbuf.
    template = _doom_icon_markup(
        {sym: "@%s@" % role for sym, role in DOOM_ROLES.items()}
    )
    script = os.path.join(ROOT, "rootfs-gfx", "usr", "bin", "kos-doom-icon")
    lines = [
        "#!/bin/sh",
        "# kOS — пиксельная иконка Doomguy для сайдбара.",
        "# Файл генерируется build/gen_ui_assets.py; цвета берутся из /run/kos/theme.env.",
        ". /usr/bin/kos-theme-env",
        "",
        "# Ночью иконка холодная (лунная палитра), днём — тёплая кофейная.",
        'if [ "${KOS_NIGHT:-0}" -ge 500 ]; then',
        '    OUTLINE=${KOS_PANEL:-#121c2a}',
        '    ACCENT=${KOS_MUTED:-#8fa3bd}',
        '    ACCENT2=${KOS_TEXT:-#dbe7f5}',
        '    SHADOW=${KOS_BORDER_HI:-#495461}',
        '    TEXT=${KOS_TEXT_BRIGHT:-#f0f6fc}',
        '    MUTED=${KOS_MUTED:-#8fa3bd}',
        '    EYE=${KOS_BG_DEEP:-#060a0f}',
        '    WHITE=${KOS_TEXT_BRIGHT:-#f0f6fc}',
        "else",
        '    OUTLINE=${KOS_PANEL:-#1a110b}',
        '    ACCENT=${KOS_ACCENT:-#e0a97a}',
        '    ACCENT2=${KOS_ACCENT2:-#e7bc97}',
        '    SHADOW=${KOS_BORDER_HI:-#583f2a}',
        '    TEXT=${KOS_TEXT:-#eadccb}',
        '    MUTED=${KOS_MUTED:-#a6927e}',
        '    EYE=${KOS_BG_DEEP:-#080503}',
        '    WHITE=${KOS_TEXT_BRIGHT:-#f1e8dd}',
        "fi",
        "",
        "sed \\",
        '    -e "s|@OUTLINE@|$OUTLINE|g" \\',
        '    -e "s|@ACCENT@|$ACCENT|g" \\',
        '    -e "s|@ACCENT2@|$ACCENT2|g" \\',
        '    -e "s|@SHADOW@|$SHADOW|g" \\',
        '    -e "s|@TEXT@|$TEXT|g" \\',
        '    -e "s|@MUTED@|$MUTED|g" \\',
        '    -e "s|@EYE@|$EYE|g" \\',
        '    -e "s|@WHITE@|$WHITE|g" \\',
        "    <<'EOF'",
        template,
        "EOF",
    ]
    with open(script, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    os.chmod(script, 0o755)
    print("doom-icon ->", script)


if __name__ == "__main__":
    write_icons()
    write_logo()
    write_mark()
    write_solitaire_icon()
    write_doomguy()
