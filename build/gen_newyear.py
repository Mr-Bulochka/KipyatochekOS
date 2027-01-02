#!/usr/bin/env python3
# kOS — генератор новогодних спрайтов (PNG + sixel) для праздничного режима.
# Запускается на хосте при сборке; в рантайме Python не нужен.
import os, math, random
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GFX = os.path.join(ROOT, 'rootfs-gfx')
FEST = os.path.join(GFX, 'usr', 'share', 'kos', 'festive')
SAL = os.path.join(FEST, 'salute')
WALLS = os.path.join(GFX, 'etc', 'kos', 'wallpapers')
FONT = os.path.join(GFX, 'usr', 'share', 'fonts', 'kos', 'kos-pixel.ttf')
os.makedirs(FEST, exist_ok=True)
os.makedirs(SAL, exist_ok=True)

P = {
    'k': (12, 8, 5), 'K': (26, 17, 11), 'd': (44, 28, 16), 'b': (90, 58, 32),
    'o': (224, 169, 122), 'O': (240, 199, 154), 'y': (255, 212, 90), 'Y': (255, 236, 160),
    'r': (217, 95, 74), 'R': (240, 138, 112), 'e': (154, 58, 44),
    'g': (79, 154, 82), 'G': (155, 179, 106), 'h': (31, 77, 43), 'H': (46, 107, 58),
    'w': (241, 232, 221), 'W': (255, 246, 234), 'c': (234, 220, 203),
    'B': (168, 208, 236), 'u': (122, 168, 201), 'n': (69, 107, 140),
    'p': (155, 107, 176), 'v': (232, 138, 154), 's': (166, 146, 126), 't': (107, 90, 74),
}

def font(sz):
    return ImageFont.truetype(FONT, sz)

def px(d, x, y, c, s=1):
    d.rectangle([x, y, x + s - 1, y + s - 1], fill=c)

def sprite(d, ox, oy, rows, scale=1, pal=None):
    pal = pal or P
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch == '.':
                continue
            px(d, ox + x * scale, oy + y * scale, pal[ch], scale)

def make_tree():
    w, h = 39, 39
    c = w // 2
    g = [['.' for _ in range(w)] for _ in range(h)]
    def put(x, y, ch):
        if 0 <= x < w and 0 <= y < h:
            g[y][x] = ch
    for y, half, col in [(0, 0, 'y'), (1, 1, 'y'), (2, 2, 'Y'), (3, 1, 'y'), (4, 0, 'y')]:
        for dx in range(-half, half + 1):
            put(c + dx, y, col)
    put(c, 2, 'W'); put(c - 1, 2, 'Y'); put(c + 1, 2, 'Y')
    tiers = [(5, 12, 1, 8), (13, 21, 5, 13), (22, 30, 8, 17), (31, 35, 12, 18)]
    for y0, y1, h0, h1 in tiers:
        n = y1 - y0
        for i in range(n + 1):
            y = y0 + i
            half = h0 + round((h1 - h0) * i / n)
            for x in range(c - half, c + half + 1):
                if x == c - half or x == c + half:
                    put(x, y, 'K')
                elif x == c - half + 1 or x == c + half - 1:
                    put(x, y, 'H')
                elif x == c - half + 2 or x == c + half - 2:
                    put(x, y, 'G' if (y % 3 == 0) else 'H')
                else:
                    put(x, y, 'h')
            if i == 0 or i == n:
                for dx in (half, half - 1):
                    put(c - dx, y, 'W'); put(c + dx, y, 'W')
    for y in (36, 37, 38):
        for dx in range(-2, 3):
            put(c + dx, y, 'K' if abs(dx) == 2 else ('b' if dx == 0 else 'd'))
    def ball(x, y, ch, size=2):
        for yy in range(size):
            for xx in range(size):
                put(x + xx, y + yy, ch)
    for (y, dx, ch) in [(10, 3, 'r'), (16, 6, 'y'), (19, 10, 'B'), (25, 8, 'v'),
                        (28, 13, 'r'), (32, 9, 'y'), (34, 14, 'B')]:
        ball(c - dx - 1, y, ch); ball(c + dx - 1, y, ch)
    for (y, ch) in [(15, 'y'), (24, 'y'), (30, 'r'), (33, 'y')]:
        ball(c - 1, y, ch)
    for (y, dxs) in [(12, (3, 5, 7)), (20, (4, 6, 8, 10)), (29, (5, 7, 9, 11, 13))]:
        for dx in dxs:
            put(c - dx, y, 'y'); put(c + dx, y, 'y')
    return [''.join(row) for row in g]

TREE = make_tree()

def draw_tree(d, cx, cy, scale=3):
    rows = TREE
    ox = cx - len(rows[0]) * scale // 2
    oy = cy - len(rows) * scale // 2
    sprite(d, ox, oy, rows, scale)

def draw_gift(d, cx, bottom, scale=3, color='r', ribbon='y'):
    rows = ["KKKKKKKKK", "KccckcccK", "KccckcccK", "KKKKkKKKK",
            "KccckcccK", "KccckcccK", "KccckcccK", "KKKKKKKKK"]
    pal = dict(P)
    pal['k'] = P[ribbon]
    rows = [r.replace('c', color) for r in rows]
    ox = cx - 9 * scale // 2
    oy = bottom - 8 * scale
    sprite(d, ox, oy, rows, scale, pal)

def draw_garland(d, x0, x1, y, step=28, bulb=(3, 4)):
    cx = (x0 + x1) // 2
    n = int((x1 - x0) // 2 // step)
    xs = [cx + k * step for k in range(-n, n + 1)]
    cols = [P['y'], P['r'], P['G'], P['B']]
    for i in range(len(xs) - 1):
        xa, xb = xs[i], xs[i + 1]
        for x in range(xa, xb + 1):
            t = (x - xa) / max(1, xb - xa)
            sag = int(round(2 * math.sin(math.pi * t)))
            px(d, x, y + sag, P['d'], 1)
    for k, x in enumerate(xs):
        idx = abs(k - n)
        col = cols[idx % len(cols)]
        px(d, x - 1, y, P['t'], 2)
        bx, by = x - 1, y + 2
        for yy in range(bulb[1]):
            for xx in range(bulb[0]):
                px(d, bx + xx, by + yy, col)
        px(d, bx, by, (255, 255, 255))

def draw_burst(d, cx, cy, radius, color, rays=16, phase=0.0, fade=1.0):
    radius = int(radius)
    if radius <= 1:
        return
    for i in range(rays):
        ang = 2 * math.pi * i / rays
        r0 = int(radius * 0.28)
        for r in range(r0, radius + 1, 5):
            x = int(round(cx + math.cos(ang) * r))
            y = int(round(cy + math.sin(ang) * r))
            if fade < 0.35 and ((i + r // 5 + int(phase)) % 2):
                continue
            if r > radius * 0.86:
                c, sz = P['W'], 2
            elif r < radius * 0.5:
                c, sz = (P['y'] if color != P['y'] else P['Y']), 2
            else:
                c, sz = color, 2
            px(d, x, y, c, sz)
        x = int(round(cx + math.cos(ang) * (radius + 4)))
        y = int(round(cy + math.sin(ang) * (radius + 4)))
        if fade >= 0.5:
            px(d, x, y, P['W'], 1)
    for i in range(rays):
        ang = 2 * math.pi * (i + 0.5) / rays
        for rr in (radius * 0.46, radius * 0.66):
            if fade < 0.5 and rr > radius * 0.5:
                continue
            x = int(round(cx + math.cos(ang) * rr))
            y = int(round(cy + math.sin(ang) * rr))
            px(d, x, y, P['W'] if rr < radius * 0.5 else color, 1)
    px(d, cx - 1, cy - 1, P['W'], 3)

def overlay_snow(img, seed=7, count=26, skip=()):
    rnd = random.Random(seed)
    ov = Image.new('RGBA', img.size, (0, 0, 0, 0))
    od = ImageDraw.Draw(ov)
    W, H = img.size
    placed = tries = 0
    while placed < count and tries < count * 30:
        tries += 1
        x = rnd.randint(6, W - 8); y = rnd.randint(42, H - 8)
        if any(x0 <= x <= x1 and y0 <= y <= y1 for (x0, y0, x1, y1) in skip):
            continue
        sz = 2 if rnd.random() < 0.16 else 1
        col = rnd.choice([(255, 255, 255), (214, 236, 255), (240, 246, 255)])
        od.rectangle([x, y, x + sz - 1, y + sz - 1], fill=col + (rnd.randint(120, 195),))
        placed += 1
    return Image.alpha_composite(img.convert('RGBA'), ov)

def encode_sixel(img):
    """RGBA -> sixel (P2=1, прозрачный фон, палитра до 255 цветов)."""
    img = img.convert('RGBA')
    w, h = img.size
    pxmap = img.load()
    colors = {}
    for y in range(h):
        for x in range(w):
            r, g, b, a = pxmap[x, y]
            if a >= 128 and (r, g, b) not in colors:
                if len(colors) >= 255:
                    break
                colors[(r, g, b)] = len(colors) + 1
    out = ['\x1bP0;1;0q"1;1;%d;%d' % (w, h)]
    for (r, g, b), i in colors.items():
        out.append('#%d;2;%d;%d;%d' % (i, round(r * 100 / 255), round(g * 100 / 255), round(b * 100 / 255)))
    for y0 in range(0, h, 6):
        colbits = {}
        for dy in range(6):
            y = y0 + dy
            if y >= h:
                break
            bit = 1 << dy
            for x in range(w):
                r, g, b, a = pxmap[x, y]
                if a >= 128:
                    key = (r, g, b)
                    arr = colbits.get(key)
                    if arr is None:
                        arr = bytearray(w)
                        colbits[key] = arr
                    arr[x] |= bit
        band = []
        for key, arr in colbits.items():
            ci = colors[key]
            runs = []
            cur = None
            cnt = 0
            for bits in arr:
                ch = chr(63 + bits)
                if ch == cur:
                    cnt += 1
                else:
                    if cur is not None:
                        runs.append(('!%d%c' % (cnt, cur)) if cnt > 3 else cur * cnt)
                    cur = ch
                    cnt = 1
            if cur is not None:
                runs.append(('!%d%c' % (cnt, cur)) if cnt > 3 else cur * cnt)
            data = ''.join(runs)
            if data.strip('?'):
                band.append('#%d%s' % (ci, data))
        if band:
            out.append('$'.join(band))
        out.append('-')
    out.append('\x1b\\')
    return ''.join(out)

def save_png_sixel(img, png_path, six_path=None):
    # sixel-вариант больше не используется: спрайты рисует kos-newyear-art (SDL2).
    img.save(png_path)

# --- 1. kos-dash: ёлка на «OS» + подпись (как в концепте v4) ------------------
def make_dash():
    im = Image.new('RGBA', (360, 200), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    cx = 180
    d.text((cx, 100), 'KipyatochekOS', font=font(24), fill=P['w'], anchor='mm')
    d.text((cx, 126), '— маленький дистрибутив —', font=font(16), fill=P['s'], anchor='mm')
    d.text((cx, 158), 'С Новым годом.', font=font(24), fill=P['y'], anchor='mm')
    d.text((cx, 184), '— Кипяточек', font=font(16), fill=P['O'], anchor='mm')
    draw_tree(d, cx + 77, 73, scale=1)
    save_png_sixel(im, os.path.join(FEST, 'dash-newyear.png'), os.path.join(FEST, 'dash-newyear.six'))

# --- 2. kos-welcome: ёлка и два зеркальных подарка ---------------------------
def make_welcome():
    im = Image.new('RGBA', (320, 240), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    draw_tree(d, 160, 100, scale=4)
    draw_gift(d, 52, 206, scale=3, color='r', ribbon='y')
    draw_gift(d, 268, 206, scale=3, color='g', ribbon='y')
    for (x, y, ch) in [(292, 26, 'y'), (291, 27, 'y'), (292, 27, 'Y'), (293, 27, 'y'), (292, 28, 'y')]:
        px(d, x, y, P[ch])
    save_png_sixel(im, os.path.join(FEST, 'welcome-newyear.png'), os.path.join(FEST, 'welcome-newyear.six'))

# --- 3. гирлянда-тайл для Waybar (бесшовный, 6 лампочек) --------------------
def make_garland():
    w, h = 168, 8
    im = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # провод: 2 px провисания между лампочками, шаг 28
    for x in range(w):
        t = (x % 28) / 28.0
        sag = int(round(2 * math.sin(math.pi * t)))
        px(d, x, 1 + sag, P['d'], 1)
    cols = [P['y'], P['r'], P['G'], P['B'], P['G'], P['r']]
    for k in range(6):
        x = 14 + k * 28
        col = cols[k]
        px(d, x - 1, 2, P['t'], 2)
        bx, by = x - 1, 3
        for yy in range(4):
            for xx in range(3):
                px(d, bx + xx, by + yy, col)
        px(d, bx, by, (255, 255, 255))
    im.save(os.path.join(FEST, 'garland.png'))

# --- 4. обои с редким снегом (из штатных обоев) -----------------------------
def make_wallpapers():
    for src, dst, seed in [('wallpaper-12.png', 'kos-newyear-day.png', 11),
                           ('wallpaper-23.png', 'kos-newyear-night.png', 23)]:
        sp = os.path.join(WALLS, src)
        if not os.path.isfile(sp):
            continue
        base = Image.open(sp).convert('RGBA')
        if base.size != (1920, 1080):
            base = base.resize((1920, 1080))
        img = overlay_snow(base, seed=seed, count=34, skip=[(0, 0, 1920, 40)])
        img.convert('RGB').save(os.path.join(WALLS, dst))

# --- 5. экран блокировки 1920x1080 (спрайт для swaylock -i) -----------------
def make_lock():
    wp = os.path.join(WALLS, 'wallpaper-23.png')
    if not os.path.isfile(wp):
        wp = os.path.join(WALLS, 'kos-newyear-night.png')
    base = Image.open(wp).convert('RGBA').resize((1920, 1080))
    d = ImageDraw.Draw(base)
    d.rectangle([0, 0, 1920, 1080], fill=(6, 4, 3, 120))
    draw_garland(d, 14, 1906, 28, step=44)
    draw_tree(d, 1508, 689, scale=6)
    draw_gift(d, 1320, 823, scale=5, color='r', ribbon='y')
    draw_gift(d, 1695, 823, scale=5, color='g', ribbon='y')
    d.text((560, 438), 'С Новым годом.', font=font(44), fill=P['Y'], anchor='mm')
    d.text((560, 490), '1 января · kOS', font=font(28), fill=P['O'], anchor='mm')
    for (x, y, ch) in [(360, 320, 'y'), (359, 321, 'y'), (360, 321, 'Y'), (361, 321, 'y'), (360, 322, 'y')]:
        px(d, x, y, P[ch])
    base = overlay_snow(base, seed=23, count=26,
                        skip=[(0, 0, 1920, 44), (1180, 480, 1820, 900), (300, 360, 820, 540)])
    base.convert('RGB').save(os.path.join(GFX, 'etc', 'kos', 'kos-newyear-lock.png'))

# --- 6. салют: 12 PNG-кадров 740x550 + sixel --------------------------------
def make_salute():
    W, H = 740, 550
    # Спрайт-оверлей: фон прозрачный (alpha=0), окно салюта само заливает
    # фон цветом (16, 10, 7) в kos-newyear-art; на сайте/в брендбуке кадр
    # кладётся на любую подложку без тёмного прямоугольника.
    bursts = [
        (110, 155, 76, P['y'], 16, 0),
        (630, 155, 76, P['y'], 16, 0),
        (370, 100, 50, P['B'], 12, 3),
        (65, 290, 40, P['r'], 12, 6),
        (675, 290, 40, P['r'], 12, 6),
        (370, 255, 32, P['G'], 12, 8),
    ]
    N = 12
    for t in range(N):
        im = Image.new('RGBA', (W, H), (0, 0, 0, 0))
        d = ImageDraw.Draw(im)
        for i, c in enumerate([P['r'], P['y'], P['g']]):
            d.ellipse([12 + i * 16, 9, 20 + i * 16, 17], fill=c)
        d.text((74, 14), 'kOS — салют', font=font(16), fill=P['O'], anchor='lm')
        for (cx, cy, mr, col, rays, st) in bursts:
            age = (t - st) % N
            if age > 8:
                continue
            grow = min(1.0, (age + 1) / 4.0)
            fade = 1.0 if age <= 5 else max(0.0, 1.0 - (age - 5) / 4.0)
            draw_burst(d, cx, cy, mr * (0.25 + 0.75 * grow), col, rays=rays, phase=t, fade=fade)
        d.text((W // 2, 390), '00:00', font=font(64), fill=P['Y'], anchor='mm')
        d.text((W // 2, 444), 'С НОВЫМ ГОДОМ!', font=font(32), fill=P['W'], anchor='mm')
        d.text((W // 2, 484), '1 января 2027 · kOS 0.2.0', font=font(16), fill=P['O'], anchor='mm')
        d.text((W // 2, 524), 'Enter — повторить · q — закрыть', font=font(16), fill=P['s'], anchor='mm')
        png = os.path.join(SAL, 'salute-%02d.png' % t)
        six = os.path.join(SAL, 'salute-%02d.six' % t)
        save_png_sixel(im, png, six)

if __name__ == '__main__':
    make_dash()
    make_welcome()
    make_garland()
    make_wallpapers()
    make_lock()
    make_salute()
    print('newyear sprites: ok')
