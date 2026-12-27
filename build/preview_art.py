#!/usr/bin/env python3
# ==============================================================================
# kOS — локальное превью ASCII-чашек и раскладки без сборки образа
# ==============================================================================
# Рисует cup-big.txt (Cup of coffee, 6x11) и cup-mini.txt (тот же арт со
# сдвигом на 5 колонок) шрифтом CaskaydiaCove NF на фоне обоев так, как это
# сделает foot: line-height 15 px, pad 14x10. Нужен для быстрой проверки
# силуэта и вертикальных отступов.
# ==============================================================================

import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "out", "CaskaydiaCoveNerdFont-Regular.ttf")
BIG = os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos", "ascii", "cup-big.txt")
MINI = os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos", "ascii", "cup-mini.txt")
WALL = os.path.join(HERE, "out", "wallpaper-preview.png")
OUT = os.path.join(HERE, "out", "cup-preview.png")

W, H = 1280, 800
PAD_X, PAD_Y = 14, 10
LINE_H = 15
BG = (13, 9, 6)
CREAM = (246, 236, 223)
MUTED = (166, 146, 126)
MINT = (217, 139, 95)

font = ImageFont.truetype(FONT, 15)
char_w = font.getlength("M")

if os.path.exists(WALL):
    img = Image.open(WALL).convert("RGB").resize((W, H), Image.LANCZOS)
else:
    img = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(img)


def load(path):
    with open(path, encoding="utf-8") as f:
        return f.read().rstrip("\n").split("\n")


def draw_block(lines, x, y, color=CREAM):
    for line in lines:
        tw = font.getlength(line)
        d.text((x, y), line, font=font, fill=color)
        y += LINE_H
    return y


# --- центральная чашка --------------------------------------------------------
box_x, box_y, box_w = 160, 48, 525
cols = int((box_w - 2 * PAD_X) // char_w)
art = load(BIG)
art_w = max(len(s) for s in art)

bias = 7
y = box_y + PAD_Y + 16 * LINE_H
for line in art:
    pad = max(0, (cols - art_w) // 2 - bias)
    d.text((box_x + PAD_X + pad * char_w, y), line, font=font, fill=CREAM)
    y += LINE_H

# Два пустых ряда, затем имя и подпись.
y += 2 * LINE_H
name = "KipyatochekOS"
pad = max(0, (cols - len(name)) // 2 - bias)
d.text((box_x + PAD_X + pad * char_w, y), name, font=font, fill=CREAM)
y += LINE_H
for text in ("- маленький дистрибутив", "для больших дел -"):
    pad = max(0, (cols - len(text)) // 2 - bias)
    d.text((box_x + PAD_X + pad * char_w, y), text, font=font, fill=MUTED)
    y += LINE_H
caption = "— Кипяточек"
pad = max(0, (cols - len(caption)) // 2 - bias)
d.text((box_x + PAD_X + pad * char_w, y), caption, font=font, fill=MINT)
y += LINE_H

# --- мини-чашка в fetch (21-колоночное поле, 5+11+5) --------------------------
fx, fy = 695, 72
d.rectangle([fx, fy, fx + 555, fy + 315], outline=(58, 40, 25))
d.text((fx + PAD_X, fy + PAD_Y), ">_  kOS@desktop: ~", font=font, fill=CREAM)
mini = load(MINI)
mini_y = fy + PAD_Y + 2 * LINE_H
for line in mini:
    d.text((fx + PAD_X, mini_y), line, font=font, fill=MINT)
    mini_y += LINE_H

img.save(OUT)
print("preview:", OUT, "char_w=%.2f big=%dx%d mini=%dx%d cols=%d" % (
    char_w, art_w, len(art), max(len(s) for s in mini), len(mini), cols))
