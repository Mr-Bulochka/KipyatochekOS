#!/usr/bin/env python3
# ==============================================================================
# kOS — модель темы «день/ночь» для сборки (обои и статические CSS).
# ==============================================================================
# В образе нет Python, поэтому рантайм-демон kos-daynight повторяет те же
# формулы на shell. Этот файл — источник правды для генераторов на этапе
# сборки: build/gen_wallpaper.py и build/gen_theme_assets.py.
#
# Ключевые точки суток (переходы растянуты, чтобы смена была медленной):
#   04:30–07:00  рассвет (плавный переход ночь -> день, луна тает, солнце встаёт)
#   07:00–16:00  день (тёплая кофейная палитра, солнце высоко)
#   16:00–22:00  вечер (солнце медленно садится и превращается в луну,
#                палитра так же медленно уходит в холодную)
#   22:00–04:30  ночь (лунная палитра, луна в небе)
#
# Солнце и луна — одно светило на общей непрерывной кривой высоты:
# вечером солнце опускается к горизонту и в той же точке плавно
# «перетекает» в луну (альфы sun_alpha и moon_alpha в сумме дают 1),
# утром луна так же плавно превращается обратно в солнце.
# ==============================================================================

import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
DEFAULT_CONF = os.path.join(ROOT, "rootfs-gfx", "etc", "kos", "theme.conf")

# Значения по умолчанию совпадают с rootfs-gfx/etc/kos/theme.conf.
DEFAULTS = {
    "mode": "auto",
    "timezone": "Asia/Yekaterinburg",
    "day_bg": "#0d0906",
    "day_panel": "#1a110b",
    "day_border": "#3a2819",
    "day_accent": "#e0a97a",
    "day_text": "#eadccb",
    "day_muted": "#a6927e",
    "night_bg": "#0a1018",
    "night_panel": "#121c2a",
    "night_border": "#263a52",
    "night_accent": "#e8c9a8",
    "night_text": "#dbe7f5",
    "night_muted": "#8fa3bd",
    "sun_morning": "#e8b56a",
    "sun_evening": "#e07a45",
    "moon": "#dbe7f5",
}

COLOR_KEYS = (
    "day_bg", "day_panel", "day_border", "day_accent", "day_text", "day_muted",
    "night_bg", "night_panel", "night_border", "night_accent", "night_text",
    "night_muted", "sun_morning", "sun_evening", "moon",
)

# Границы плавных переходов (часы 0..24).
DAY_START = 7.0        # 07:00 — ночная палитра полностью ушла
EVENING_START = 16.0   # 16:00 — начинается медленный закат
NIGHT_START = 22.0     # 22:00 — ночная палитра полностью
DAWN_START = 4.5       # 04:30 — начинает светать
SUN_RISE_START = 5.0   # 05:00 — солнце показывается из-за горизонта
SUN_RISE_END = 6.5     # 06:30 — солнце полностью в небе
SUN_SET_START = 19.0   # 19:00 — солнце начинает таять в луну
SUN_SET_END = 21.0     # 21:00 — солнце полностью превратилось в луну

# Единая кривая высоты светила: утром/днём солнце высоко (0.34–0.40),
# к вечеру опускается к горизонту (0.57–0.65), ночью луна медленно
# дрейфует у горизонта и к утру возвращается к 0.62. Кривая периодична:
# 29:00 — это 05:00 следующего дня (то же значение 0.62).
LUMINARY_Y_KEYS = (
    (5.0, 0.62), (6.0, 0.44), (9.0, 0.36), (12.0, 0.34),
    (15.0, 0.37), (17.0, 0.45), (19.0, 0.57), (20.5, 0.64),
    (21.5, 0.65), (23.0, 0.59), (24.0, 0.56), (27.0, 0.54), (29.0, 0.62),
)


def luminary_y(hour):
    """Высота центра светила (солнца или луны) — доля высоты кадра."""
    h = hour % 24.0
    if h < 5.0:
        h += 24.0
    return interp_keys(LUMINARY_Y_KEYS, h)


def moon_y(hour):
    """Высота центра луны: та же непрерывная кривая, что и у солнца."""
    return luminary_y(hour)


def parse_hex(value, fallback=(0, 0, 0)):
    """'#rrggbb' или 'rrggbb' -> (r, g, b)."""
    s = str(value).strip().lstrip("#")
    if len(s) != 6:
        return fallback
    try:
        return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))
    except ValueError:
        return fallback


def to_hex(rgb):
    r, g, b = (max(0, min(255, int(round(c)))) for c in rgb)
    return "#%02x%02x%02x" % (r, g, b)


def mix(a, b, t):
    """Линейная интерполяция двух RGB-цветов, t в 0..1."""
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def scale(c, k):
    return tuple(v * k for v in c)


def lighten(c, k):
    return tuple(v + (255 - v) * k for v in c)


def smoothstep(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3.0 - 2.0 * t)


def read_conf(path=None):
    """Читает key=value из theme.conf; значения по умолчанию — DEFAULTS."""
    conf = dict(DEFAULTS)
    path = path or DEFAULT_CONF
    if not os.path.exists(path):
        return conf
    with open(path, encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key = key.strip()
            value = value.strip()
            if key in conf:
                conf[key] = value
    return conf


def night_amount(hour):
    """Доля ночной палитры 0..1 для часа 0..24 (медленные переходы)."""
    h = hour % 24.0
    if DAY_START <= h < EVENING_START:
        return 0.0
    if EVENING_START <= h < NIGHT_START:
        return smoothstep((h - EVENING_START) / (NIGHT_START - EVENING_START))
    if h >= NIGHT_START or h < DAWN_START:
        return 1.0
    return 1.0 - smoothstep((h - DAWN_START) / (DAY_START - DAWN_START))


def phase_for(hour):
    h = hour % 24.0
    if DAY_START <= h < 12.0:
        return "morning"
    if 12.0 <= h < EVENING_START:
        return "day"
    if EVENING_START <= h < NIGHT_START:
        return "evening"
    return "night"


def interp_keys(keys, hour):
    if hour <= keys[0][0]:
        return keys[0][1]
    if hour >= keys[-1][0]:
        return keys[-1][1]
    for (h0, v0), (h1, v1) in zip(keys, keys[1:]):
        if h0 <= hour <= h1:
            t = (hour - h0) / (h1 - h0)
            return v0 + (v1 - v0) * smoothstep(t)
    return keys[-1][1]


def sun_y(hour):
    """Высота центра солнца (доля высоты) или None, если солнце не видно."""
    if sun_alpha(hour) <= 0.0:
        return None
    return luminary_y(hour)


def sun_alpha(hour):
    """Видимость солнца 0..1: плавно встаёт утром, вечером тает в луну."""
    h = hour % 24.0
    if h < SUN_RISE_START or h >= SUN_SET_END:
        return 0.0
    if h < SUN_RISE_END:
        return smoothstep((h - SUN_RISE_START) / (SUN_RISE_END - SUN_RISE_START))
    if h <= SUN_SET_START:
        return 1.0
    return 1.0 - smoothstep((h - SUN_SET_START) / (SUN_SET_END - SUN_SET_START))


def moon_alpha(hour):
    """Видимость луны 0..1; в сумерках sun_alpha + moon_alpha == 1."""
    h = hour % 24.0
    if SUN_RISE_END <= h < SUN_SET_START:
        return 0.0
    if h >= SUN_SET_START:
        if h < SUN_SET_END:
            return smoothstep((h - SUN_SET_START) / (SUN_SET_END - SUN_SET_START))
        return 1.0
    if h < SUN_RISE_START:
        return 1.0
    return 1.0 - smoothstep((h - SUN_RISE_START) / (SUN_RISE_END - SUN_RISE_START))


def sun_color(hour, conf):
    """Утром янтарное солнце, к вечеру — оранжево-терракотовый закат."""
    morning = parse_hex(conf["sun_morning"], (232, 181, 106))
    evening = parse_hex(conf["sun_evening"], (224, 122, 69))
    h = hour % 24.0
    keys = ((5.0, evening), (7.0, morning), (16.0, morning), (21.0, evening))
    if h <= keys[0][0] or h >= keys[-1][0]:
        return evening
    for (h0, c0), (h1, c1) in zip(keys, keys[1:]):
        if h0 <= h <= h1:
            return mix(c0, c1, smoothstep((h - h0) / (h1 - h0)))
    return morning


def palette_at(hour, conf=None):
    """Все цвета темы для заданного часа (0..24)."""
    conf = conf or read_conf()
    n = night_amount(hour)

    day = {k: parse_hex(conf["day_" + k]) for k in ("bg", "panel", "border", "accent", "text", "muted")}
    night = {k: parse_hex(conf["night_" + k]) for k in ("bg", "panel", "border", "accent", "text", "muted")}

    bg = mix(day["bg"], night["bg"], n)
    panel = mix(day["panel"], night["panel"], n)
    border = mix(day["border"], night["border"], n)
    accent = mix(day["accent"], night["accent"], n)
    text = mix(day["text"], night["text"], n)
    muted = mix(day["muted"], night["muted"], n)

    # Волны: днём тёплые коричневые, ночью — голубые. Считаем от границ и
    # текста, чтобы палитра оставалась согласованной при смене цветов.
    day_wave_far = mix(day["bg"], day["border"], 0.45)
    day_wave_near = day["border"]
    day_wave_hi = mix(day["border"], day["accent"], 0.25)
    night_wave_far = mix(night["bg"], night["border"], 0.45)
    night_wave_near = night["border"]
    night_wave_hi = mix(night["border"], night["text"], 0.25)

    sun = sun_color(hour, conf)
    moon = parse_hex(conf["moon"], (219, 231, 245))

    return {
        "night": n,
        "bg": bg,
        "bg_deep": scale(bg, 0.62),
        "panel": panel,
        "panel_alt": mix(bg, panel, 0.5),
        "border": border,
        "border_hi": mix(border, accent, 0.18),
        "accent": accent,
        "accent2": lighten(accent, 0.22),
        "text": text,
        "text_bright": lighten(text, 0.35),
        "muted": muted,
        "dim": mix(bg, muted, 0.55),
        "urgent": mix(accent, (201, 90, 74), 0.55),
        "wave_far": mix(day_wave_far, night_wave_far, n),
        "wave_near": mix(day_wave_near, night_wave_near, n),
        "wave_hi": mix(day_wave_hi, night_wave_hi, n),
        "sun": sun,
        "sun_halo": mix(bg, sun, 0.24),
        "moon": moon,
        "moon_halo": mix(bg, moon, 0.18),
    }


def palette_hex(hour, conf=None):
    """То же, но цвета в #rrggbb — удобно для CSS-шаблонов."""
    pal = palette_at(hour, conf)
    return {k: (to_hex(v) if isinstance(v, tuple) else v) for k, v in pal.items()}
