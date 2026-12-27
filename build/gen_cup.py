#!/usr/bin/env python3
# ==============================================================================
# kOS — генератор ASCII-чашек (центр стола и мини-чашка для fetch)
# ==============================================================================
# Арт: «Cup of coffee» — 6 строк, 11 колонок: чашка с ручкой справа.
# Источник: https://texteditor.com/gallery/food/#art-coffee
# Лицензия: CC BY 4.0, TextEditor.com.
# Большая чашка: 6x11. Мини-чашка: тот же арт, сдвинутый на 5 колонок
# вправо в 16-колоночной сетке; kos-fetch печатает её в поле шириной
# 21 колонка (%-21s): 5 + 11 + 5 = арт визуально по центру поля.
# ==============================================================================

import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT_DIR = os.path.normpath(os.path.join(HERE, "..", "rootfs-gfx", "etc", "kos", "ascii"))

# Точный арт «Cup of coffee» с TextEditor.com (пробелы и обратный слэш значимы).
COFFEE_ART = (
    "    ( (",
    "     ) )",
    "  .______.",
    "  |      |]",
    "  \\      /",
    "   `----'",
)

MINI_SHIFT = 5


def big_cup():
    w = max(len(line) for line in COFFEE_ART)
    return [list(line.ljust(w)) for line in COFFEE_ART]


def mini_cup():
    w = max(len(line) for line in COFFEE_ART) + MINI_SHIFT
    grid = [[" "] * w for _ in range(len(COFFEE_ART))]
    for y, line in enumerate(COFFEE_ART):
        for x, ch in enumerate(line):
            if ch != " ":
                grid[y][x + MINI_SHIFT] = ch
    return grid


def write(name, grid):
    # Не обрезаем хвостовые пробелы: все строки блока должны быть одной
    # ширины, чтобы чашку можно было центрировать целиком, а не построчно.
    lines = ["".join(row) for row in grid]
    while lines and not lines[0]:
        lines.pop(0)
    while lines and not lines[-1]:
        lines.pop()

    os.makedirs(OUT_DIR, exist_ok=True)
    out = os.path.join(OUT_DIR, name)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")

    print(name + ":", out)
    for i, line in enumerate(lines, 1):
        print("%2d|%s" % (i, line))
    print("size: %dx%d" % (max(len(s) for s in lines), len(lines)))


def main():
    write("cup-big.txt", big_cup())
    write("cup-mini.txt", mini_cup())


if __name__ == "__main__":
    main()
