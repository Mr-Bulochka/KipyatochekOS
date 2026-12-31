#!/usr/bin/env python3
# ==============================================================================
# kOS — цветные пиксельные иконки 16x16 (как в «Косынке»).
# ==============================================================================
# Каждая иконка — сетка 16x16 из символов палитры ('.' — прозрачный).
# Скрипт пишет:
#   rootfs-gfx/usr/share/kos/icons/<имя>.xpm — иконки для Waybar и kos-desktop
#                                               (XPM умеет читать и gdk-pixbuf,
#                                               и наш SDL-разборщик);
#   build/out/pixel-icons.png                — превью для проверки (в git не идёт).
# ==============================================================================

import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "rootfs-gfx", "usr", "share", "kos", "icons")

# Общая палитра: тёплые цвета kOS + акценты, тёмный контур как у карт.
PALETTE = {
    "K": "#2a1d13",  # тёмный контур
    "k": "#1a110b",  # почти чёрный
    "W": "#fff6ea",  # белый
    "w": "#f1e8dd",  # светлый кремовый
    "c": "#eadccb",  # кремовый
    "C": "#c9b8a2",  # тень кремового
    "O": "#f0c79a",  # светлый оранжевый
    "o": "#e0a97a",  # оранжевый акцент
    "d": "#b8703f",  # тёмный оранжевый
    "D": "#8a5230",  # коричневый
    "b": "#5a3a20",  # тёмно-коричневый
    "G": "#cfe0a0",  # светло-зелёный
    "g": "#9bb36a",  # зелёный
    "h": "#5e7a3a",  # тёмно-зелёный
    "R": "#f08a70",  # светло-красный
    "r": "#d95f4a",  # красный
    "e": "#9a3a2c",  # тёмно-красный
    "B": "#a8d0ec",  # светло-голубой
    "u": "#7aa8c9",  # голубой
    "n": "#456b8c",  # тёмно-синий
    "Y": "#f5dc8a",  # светло-жёлтый
    "y": "#e8c36a",  # жёлтый
    "x": "#b8923f",  # тёмно-жёлтый
    "S": "#c9bcae",  # светло-серый
    "s": "#a6927e",  # серый
    "t": "#6b5a4a",  # тёмно-серый
    "v": "#e88a9a",  # розовый
    "p": "#9b6bb0",  # фиолетовый
}

ICONS = {
    # Терминал: окно с приглашением >_
    "term": [
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KOOOOOOOOOOOOK.",
        ".KObbbbbbbbbbOK.",
        ".KObkkkkkkkkbOK.",
        ".KObkGGkkkkkbOK.",
        ".KObkGGGkkkkbOK.",
        ".KObkkGGGkkkbOK.",
        ".KObkGGGkkkkbOK.",
        ".KObkGGkkGGGbOK.",
        ".KObkkkkkkkkbOK.",
        ".KObbbbbbbbbbOK.",
        ".KOOOOOOOOOOOOK.",
        ".KKKKKKKKKKKKKK.",
        "................",
        "................",
    ],
    # Файлы: папка с бумагами
    "files": [
        "................",
        "................",
        "..KKKK..........",
        ".KYYYYK.........",
        ".KYYYYKKKKKKKKK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOWWWWWWWWWOK.",
        ".KYOWcccccccWOK.",
        ".KYOWcccccccWOK.",
        ".KYOWWWWWWWWWOK.",
        ".KYOOOOOOOOOOOK.",
        ".KdOOOOOOOOOOOK.",
        ".KddddddddddddK.",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Папка (для ярлыков папок на рабочем столе)
    "folder": [
        "................",
        "................",
        "..KKKK..........",
        ".KYYYYK.........",
        ".KYYYYKKKKKKKKK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOOOOOOOOOOOK.",
        ".KYOOOOOOOOOOOK.",
        ".KdOOOOOOOOOOOK.",
        ".KddddddddddddK.",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Браузер: глобус
    "web": [
        "................",
        ".....KKKKKK.....",
        "...KKBBBBBBKK...",
        "..KBBBBBBBBBBK..",
        ".KBBBBBBBBBBBBK.",
        ".KBBBggBBBBBBBK.",
        ".KBBggggBBggBBK.",
        ".KBBgggBBBggBBK.",
        ".KBBBBBBBBBBBBK.",
        ".KBBgggBBBBBBBK.",
        ".KBBBgggBBBBBBK.",
        "..KBBBBBBBBBBK..",
        "...KKBBBBBBKK...",
        ".....KKKKKK.....",
        "................",
        "................",
    ],
    # Музыка: нота
    "music": [
        "................",
        "................",
        "...........KKK..",
        "..........KYYYK.",
        "..........KYYYK.",
        "..........KYYYK.",
        "..........KYYK..",
        "..........KYYK..",
        "..........KYYK..",
        "..........KYYK..",
        "..KKKK....KYYK..",
        ".KYYYYK...KYYK..",
        ".KYYYYK...KYYK..",
        ".KYYYYK...KYYK..",
        "..KKKKKKKKKYYK..",
        ".........KKKKK..",
    ],
    # Настройки: шестерёнка
    "settings": [
        "................",
        "......KKKK......",
        "...KKKssssKKK...",
        "..KssssssssssK..",
        ".KKssssKKssssKK.",
        ".KsssKKKKKKsssK.",
        "KKsssKKooKKsssKK",
        "KssssKKooKKssssK",
        "KssssKKooKKssssK",
        "KKsssKKooKKsssKK",
        ".KsssKKKKKKsssK.",
        ".KKssssKKssssKK.",
        "..KssssssssssK..",
        "...KKKssssKKK...",
        "......KKKK......",
        "................",
    ],
    # Выход: кнопка питания
    "power": [
        "................",
        ".....KKKKKK.....",
        "...KKrrrrrrKK...",
        "..KrrrrrrrrrrK..",
        "..KrrrrWrrrrrK..",
        ".KrrrrrWrrrrrrK.",
        ".KrrrrWWWrrrrrK.",
        ".KrrrWWrWWrrrrK.",
        ".KrrrWrrrWrrrrK.",
        ".KrrrWr.rWrrrrK.",
        ".KrrrrWrWrrrrrK.",
        "..KrrrrWrrrrrK..",
        "..KrrrrrrrrrrK..",
        "...KKrrrrrrKK...",
        ".....KKKKKK.....",
        "................",
    ],
    # Установка: дискета
    "install": [
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KuuuuuuuuuuuuK.",
        ".KuuuuuuuuuuuuK.",
        ".KuKKKKKKKKKKuK.",
        ".KuKSSSSSSSSKuK.",
        ".KuKSSSSSSSSKuK.",
        ".KuKKKKKKKKKKuK.",
        ".KuuuuuuuuuuuuK.",
        ".KuuuuuuuuuuuuK.",
        ".KuuuuuuuuuuuuK.",
        ".KuWWWWWWWWWWuK.",
        ".KuWccccccccWuK.",
        ".KuWWWWWWWWWWuK.",
        ".KKKKKKKKKKKKKK.",
        "................",
    ],
    # Монитор: столбчатая диаграмма
    "monitor": [
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KkkkkkkkkkkkkK.",
        ".KkkkkkkkkrrrkK.",
        ".KkkkkkkkkrRrkK.",
        ".KkkkkyykkrrrkK.",
        ".KkkkkyYkkrrrkK.",
        ".KkkkkyykkrrrkK.",
        ".KgggkyykkrrrkK.",
        ".KgGgkyykkrrrkK.",
        ".KgggkyykkrrrkK.",
        ".KgggkyykkrrrkK.",
        ".KgggkyykkrrrkK.",
        ".KKKKKKKKKKKKKK.",
        "................",
        "................",
    ],
    # Игры: геймпад
    "games": [
        "................",
        "................",
        "...KKKKKKKKKK...",
        "..KnnnnnnnnnnK..",
        ".KnnnnnnnnnnnnK.",
        ".KnnnKnnnnnrrnK.",
        ".KnnKKKnnnnrrnK.",
        ".KnnnKnnnnnGGnK.",
        ".KnnnnnnnnnnnnK.",
        ".KnnnnnnnnnnnnK.",
        "..KnnnKKKKnnnK..",
        "...KKKKKKKKKK...",
        "................",
        "................",
        "................",
        "................",
    ],
    # kOS Snake: змейка
    "snake": [
        "................",
        "................",
        "..KKKK..........",
        ".KggggK.........",
        ".KgGKgK.........",
        ".KggggK.........",
        "..KKKgK.........",
        "....KgKKK.......",
        "....KggggKK.....",
        "....KKKKgggK....",
        ".......KggggK...",
        ".......KgggGK...",
        ".......KggggK...",
        ".......KKKKKK...",
        "................",
        "................",
    ],
    # Косынка: карта с красным бубновым ромбом
    "solitaire": [
        "................",
        "...KKKKKKKKKK...",
        "..KWWWWWWWWWWK..",
        "..KWccccccccWK..",
        "..KWccrrrrccWK..",
        "..KWcrRRRRrcWK..",
        "..KWcrRrrRrcWK..",
        "..KWcrRrrRrcWK..",
        "..KWcrRRRRrcWK..",
        "..KWccrrrrccWK..",
        "..KWccccccccWK..",
        "..KWWWWWWWWWWK..",
        "...KKKKKKKKKK...",
        "................",
        "................",
        "................",
    ],
    # Doom: зелёный шлем Doomguy
    "doom": [
        "...KKKKKKKKKK...",
        ".KKggggggggggKK.",
        ".KggGGGGGGGGggK.",
        "KgGGGGGGGGGGGGgK",
        "KgGGggggggggGGgK",
        "KggggggggggggggK",
        "KggKKKKKKKKKKggK",
        "KgKwwwwKKwwwwKgK",
        "KgKwkkwKKwkkwKgK",
        "KgKwwwwKKwwwwKgK",
        "KggKKKKKKKKKKggK",
        "KgggwwKwKwKwwggK",
        ".KggggKKKKggggK.",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Корзина
    "trash": [
        "................",
        "....KKKKKKKK....",
        "...KssssssssK...",
        "...KKKKKKKKKK...",
        "..KSSSSSSSSSSK..",
        "..KSstSSstSSSK..",
        "..KSstSSstSSSK..",
        "..KSstSSstSSSK..",
        "..KSstSSstSSSK..",
        "..KSstSSstSSSK..",
        "..KSstSSstSSSK..",
        "...KStSSstSSK...",
        "...KKKKKKKKKK...",
        "................",
        "................",
        "................",
    ],
    # Дом
    "home": [
        "................",
        ".......KK.......",
        "......KrrK......",
        ".....KrrrrK.....",
        "....KrrrrrrK....",
        "...KrrrrrrrrK...",
        "..KrrrrrrrrrrK..",
        ".KrrrrrrrrrrrrK.",
        ".KKKKKKKKKKKKKK.",
        "..KccccccccccK..",
        "..KcBBcccKKccK..",
        "..KcBBcccKKccK..",
        "..KccccccKKccK..",
        "..KccccccKKccK..",
        "..KKKKKKKKKKKK..",
        "................",
    ],
    # Кружка >_ : логотип kOS
    "cup": [
        "................",
        "...OO....OO.....",
        "....OO..OO......",
        "...OO....OO.....",
        "................",
        "..KKKKKKKKKKK...",
        "..KwwwwwwwwwK...",
        "..KwKKwwwKKwK...",
        "..KwKwwwwKKwK...",
        "..KwKKwwwKKwK...",
        "..KwwwwwwwwwKKK.",
        "..KwwwwwwwwwK.KK",
        "...KwwwwwwwK.KK.",
        "....KKKKKKK..KK.",
        ".............K..",
        "................",
    ],
    # Текстовый документ
    "file-text": [
        "................",
        "...KKKKKKKK.....",
        "...KWWWWWWKK....",
        "...KWWWWWWKWK...",
        "...KWWWWWWKWWK..",
        "...KWccccccWWK..",
        "...KWKKKKKKWWK..",
        "...KWccccccWWK..",
        "...KWKKKKKKWWK..",
        "...KWccccccWWK..",
        "...KWKKKKKKWWK..",
        "...KWccccccWWK..",
        "...KWKKKKKKWWK..",
        "...KKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Картинка
    "file-image": [
        "................",
        "...KKKKKKKKKK...",
        "...KBBBBBBBBK...",
        "...KBBYYBBBBK...",
        "...KBYYYYBBBK...",
        "...KBBYYBBBBK...",
        "...KBBBBBBBBK...",
        "...KBggBBBBBK...",
        "...KBggggBBBK...",
        "...KBggggggBK...",
        "...KggggggggK...",
        "...KggggggggK...",
        "...KKKKKKKKKK...",
        "................",
        "................",
        "................",
    ],
    # Обычный файл
    "file": [
        "................",
        "...KKKKKKKK.....",
        "...KWWWWWWKK....",
        "...KWWWWWWKWK...",
        "...KWWWWWWKWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KWWWWWWWWWK..",
        "...KKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Приложение (окно)
    "app": [
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KOOOOOOOOOOOOK.",
        ".KOOOOOOOOOOOOK.",
        ".KKKKKKKKKKKKKK.",
        ".KwwwwwwwwwwwwK.",
        ".KwccccccccccwK.",
        ".KwccccccccccwK.",
        ".KwccccccccccwK.",
        ".KwccccccccccwK.",
        ".KwccccccccccwK.",
        ".KwccccccccccwK.",
        ".KwwwwwwwwwwwwK.",
        ".KKKKKKKKKKKKKK.",
        "................",
        "................",
    ],
    # Календарь
    "calendar": [
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KrrrrrrrrrrrrK.",
        ".KrrrrrrrrrrrrK.",
        ".KKKKKKKKKKKKKK.",
        ".KWWWWWWWWWWWWK.",
        ".KWccWccWccWccK.",
        ".KWccWccWccWccK.",
        ".KWWWWWWWWWWWWK.",
        ".KWccWccWccWccK.",
        ".KWccWccWccWccK.",
        ".KWWWWWWWWWWWWK.",
        ".KWccWccWccWccK.",
        ".KKKKKKKKKKKKKK.",
        "................",
        "................",
    ],
    # Магазин приложений: сумка с ручкой
    "store": [
        "................",
        ".....KKKKKK.....",
        "....KdKKKKdK....",
        "....Kd....dK....",
        "..KKKKKKKKKKKK..",
        ".KYOOOOOOOOOOYK.",
        ".KYOYYYYYYYYOYK.",
        ".KYOYYooooYYOYK.",
        ".KYOYYoKKoYYOYK.",
        ".KYOYYooooYYOYK.",
        ".KYOYYYYYYYYOYK.",
        ".KYOOOOOOOOOOYK.",
        ".KddddddddddddK.",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
    ],
    # Безопасность: щит
    "shield": [
        "................",
        "..KKKKKKKKKKKK..",
        "..KOOOOOOOOOOK..",
        "..KOwwwwwwwwOK..",
        "..KOwGGGGGGwOK..",
        "..KOwGGggGGwOK..",
        "..KOwGGggGGwOK..",
        "..KOwGGGGGGwOK..",
        "...KOwwwwwwOK...",
        "...KOwwwwwwOK...",
        "....KOwwwwOK....",
        ".....KOwwOK.....",
        "......KOOK......",
        ".......KK.......",
        "................",
        "................",
    ],
    # Анонимность: шляпа и очки
    "anon": [
        "................",
        ".....KKKKKK.....",
        "....KttttttK....",
        "...KttttttttK...",
        "..KttttttttttK..",
        ".KKKKKKKKKKKKKK.",
        "................",
        ".KKKKKKKKKKKKKK.",
        ".KwwwwK..KwwwwK.",
        ".KwKKwK..KwKKwK.",
        ".KwKKwK..KwKKwK.",
        ".KwwwwK..KwwwwK.",
        ".KKKKKK..KKKKKK.",
        "................",
        "................",
        "................",
    ],
    # Пентест: прицел
    "pentest": [
        "................",
        ".....KKKKKK.....",
        "...KKrrrrrrKK...",
        "..KrrrrrrrrrrK..",
        "..KrRRRRRRRRrK..",
        ".KrRRwwwwwwRRrK.",
        ".KrRRwKKKKwRRrK.",
        ".KrRRwKrrKwRRrK.",
        ".KrRRwKrrKwRRrK.",
        ".KrRRwKKKKwRRrK.",
        ".KrRRwwwwwwRRrK.",
        "..KrRRRRRRRRrK..",
        "..KrrrrrrrrrrK..",
        "...KKrrrrrrKK...",
        ".....KKKKKK.....",
        "................",
    ],
    # Обновления: круговые стрелки
    "update": [
        "................",
        "....KKKKKKKK....",
        "..KKggggggggKK..",
        ".KggKKKKKKKKggK.",
        ".KgK........KgK.",
        "KgK..........KgK",
        "KgK..........KgK",
        "KgK..........KgK",
        "KgK..........KgK",
        "KgK..........KgK",
        ".KgK........KgK.",
        ".KggKKKKKKKKggK.",
        "..KKggggggggKK..",
        "....KKKKKKKK....",
        "................",
        "................",
    ],
    # Калькулятор
    "calc": [
        "................",
        "..KKKKKKKKKKKK..",
        "..KbbbbbbbbbbK..",
        "..KbGGGGGGGGbK..",
        "..KbbbbbbbbbbK..",
        "..KKKKKKKKKKKK..",
        "..KbbbbbbbbbbK..",
        "..KbYYbYYbYYbK..",
        "..KbbbbbbbbbbK..",
        "..KbYYbYYbYYbK..",
        "..KbbbbbbbbbbK..",
        "..KbYYbYYbYYbK..",
        "..KbbbbbbbbbbK..",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
    ],
}

def check():
    for name, rows in ICONS.items():
        if len(rows) != 16:
            raise SystemExit("%s: %d строк вместо 16" % (name, len(rows)))
        for i, row in enumerate(rows):
            if len(row) != 16:
                raise SystemExit("%s: строка %d длины %d: %r" % (name, i, len(row), row))
            for ch in row:
                if ch != "." and ch not in PALETTE:
                    raise SystemExit("%s: неизвестный символ %r в строке %d" % (name, ch, i))


def scaled(rows, k):
    """Увеличить сетку в k раз (каждый пиксель — k x k)."""
    out = []
    for row in rows:
        big = "".join(ch * k for ch in row)
        out.extend([big] * k)
    return out


def nearest(rows, side):
    """Растянуть сетку 16x16 до side x side без сглаживания."""
    out = []
    for y in range(side):
        sy = y * len(rows) // side
        out.append("".join(rows[sy][x * len(rows[0]) // side] for x in range(side)))
    return out


def write_xpm():
    # 16x16 — для kos-desktop (SDL рисует с увеличением), 24x24 и 32x32 —
    # для Waybar (CSS background-image без масштабирования).
    sizes = (("", 1), ("24", 24), ("32", 2))
    count = 0
    for sub, k in sizes:
        out_dir = OUT_DIR if not sub else os.path.join(OUT_DIR, sub)
        os.makedirs(out_dir, exist_ok=True)
        for name, rows in sorted(ICONS.items()):
            if k == 1:
                big = rows
            elif k == 2:
                big = scaled(rows, 2)
            else:
                big = nearest(rows, k)
            side = len(big)
            used = sorted({ch for row in big for ch in row if ch != "."})
            lines = [
                "/* XPM */",
                "/* kOS — пиксельная иконка «%s» %dx%d. Генерируется build/gen_pixel_icons.py */" % (name, side, side),
                "static char *kos_icon_%s[] = {" % name.replace("-", "_"),
                '"%d %d %d 1",' % (side, side, len(used) + 1),
                '". c None",',
            ]
            for ch in used:
                lines.append('"%s c %s",' % (ch, PALETTE[ch]))
            for i, row in enumerate(big):
                comma = "," if i < len(big) - 1 else ""
                lines.append('"%s"%s' % (row, comma))
            lines.append("};")
            path = os.path.join(out_dir, name + ".xpm")
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write("\n".join(lines) + "\n")
            count += 1
    print("icons ->", OUT_DIR, "(%d файлов)" % count)


def write_png():
    """PNG-копии для SDL (kos-desktop): 16, 24, 32, 48 и 64 пикселя."""
    from PIL import Image

    sizes = (("", 1), ("24", 24), ("32", 2), ("48", 3), ("64", 4))
    count = 0
    for sub, k in sizes:
        out_dir = OUT_DIR if not sub else os.path.join(OUT_DIR, sub)
        os.makedirs(out_dir, exist_ok=True)
        for name, rows in sorted(ICONS.items()):
            if k in (1, 2, 3, 4):
                big = scaled(rows, k)
            else:
                big = nearest(rows, k)
            side = len(big)
            img = Image.new("RGBA", (side, side), (0, 0, 0, 0))
            px = img.load()
            for y, row in enumerate(big):
                for x, ch in enumerate(row):
                    if ch == ".":
                        continue
                    c = PALETTE[ch].lstrip("#")
                    px[x, y] = (int(c[0:2], 16), int(c[2:4], 16), int(c[4:6], 16), 255)
            img.save(os.path.join(out_dir, name + ".png"), "PNG", optimize=True)
            count += 1
    print("png icons ->", OUT_DIR, "(%d файлов)" % count)


def write_preview():
    from PIL import Image, ImageDraw

    out_dir = os.path.join(ROOT, "build", "out")
    os.makedirs(out_dir, exist_ok=True)
    names = sorted(ICONS)
    cell = 16
    scale = 6
    pad = 12
    cols = 8
    rows_n = (len(names) + cols - 1) // cols
    w = cols * (cell * scale + pad) + pad
    h = rows_n * (cell * scale + pad + 14) + pad
    img = Image.new("RGBA", (w, h), (26, 17, 11, 255))
    d = ImageDraw.Draw(img)
    for i, name in enumerate(names):
        cx = pad + (i % cols) * (cell * scale + pad)
        cy = pad + (i // cols) * (cell * scale + pad + 14)
        # подложка-«рабочий стол»: полоса неба и полоса панели чередуются
        bg = (58, 40, 25, 255) if (i // cols) % 2 == 0 else (13, 9, 6, 255)
        d.rectangle([cx - 4, cy - 4, cx + cell * scale + 3, cy + cell * scale + 3], fill=bg)
        for y, row in enumerate(ICONS[name]):
            for x, ch in enumerate(row):
                if ch == ".":
                    continue
                c = PALETTE[ch].lstrip("#")
                rgb = tuple(int(c[j:j + 2], 16) for j in (0, 2, 4))
                d.rectangle(
                    [cx + x * scale, cy + y * scale,
                     cx + (x + 1) * scale - 1, cy + (y + 1) * scale - 1],
                    fill=rgb + (255,),
                )
        d.text((cx, cy + cell * scale + 4), name, fill=(230, 220, 205, 255))
    img.save(os.path.join(out_dir, "pixel-icons.png"), "PNG")
    print("preview -> build/out/pixel-icons.png")


if __name__ == "__main__":
    check()
    write_xpm()
    write_png()
    write_preview()
