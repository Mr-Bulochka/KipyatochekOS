#!/usr/bin/env python3
# ==============================================================================
# kOS — статические ассеты темы (Waybar по умолчанию, дневная палитра).
# ==============================================================================
# Шаблоны Waybar лежат в rootfs-gfx/etc/kos/templates/waybar/ с токенами
# @BG@, @ACCENT@ и т.д. Этот скрипт подставляет дневную палитру из theme.conf
# и кладёт готовые файлы в rootfs-gfx/etc/kos/waybar/ — это запасной вариант,
# если демон kos-daynight ещё не отрендерил /run/kos/waybar/.
# ==============================================================================

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import kos_theme  # noqa: E402

ROOT = os.path.dirname(HERE)
TEMPLATES = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "templates", "waybar")
OUT = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "waybar")
I18N = os.path.join(ROOT, "rootfs-gfx", "usr", "share", "kos", "i18n", "waybar.tsv")


def load_translations():
    result = {}
    if not os.path.isfile(I18N):
        return result
    with open(I18N, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) >= 2:
                result[parts[0]] = parts[1]
    return result


def render(text, pal):
    text = text.replace("@FESTIVE_GARLAND@", "")
    for key, value in load_translations().items():
        text = text.replace("@T_%s@" % key.upper(), value)
    tokens = {
        "@BG@": pal["bg"],
        "@BG_DEEP@": pal["bg_deep"],
        "@PANEL@": pal["panel"],
        "@PANEL_ALT@": pal["panel_alt"],
        "@BORDER@": pal["border"],
        "@BORDER_HI@": pal["border_hi"],
        "@ACCENT@": pal["accent"],
        "@ACCENT2@": pal["accent2"],
        "@TEXT@": pal["text"],
        "@TEXT_BRIGHT@": pal["text_bright"],
        "@MUTED@": pal["muted"],
        "@DIM@": pal["dim"],
        "@URGENT@": pal["urgent"],
    }
    for key, value in tokens.items():
        text = text.replace(key, value)
    return text


def main():
    conf = kos_theme.read_conf()
    # 12:00 — чисто дневная палитра (night=0).
    pal = kos_theme.palette_hex(12.0, conf)
    os.makedirs(OUT, exist_ok=True)
    for name in sorted(os.listdir(TEMPLATES)):
        src = os.path.join(TEMPLATES, name)
        if not os.path.isfile(src):
            continue
        with open(src, encoding="utf-8") as f:
            text = f.read()
        dst = os.path.join(OUT, name)
        with open(dst, "w", encoding="utf-8", newline="\n") as f:
            f.write(render(text, pal))
        print("waybar:", dst)


if __name__ == "__main__":
    main()
