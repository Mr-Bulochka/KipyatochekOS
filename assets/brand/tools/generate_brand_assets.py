#!/usr/bin/env python3
"""Generate the kOS brand pack from the pixel-art cup mark.

Source: the kipyatochekOS pixel sheet, tile 1 «Кружка >_» (180x180 px content,
15x15 logical pixels, 12 px per cell). The logical grid is embedded below, so
the pack can be rebuilt without the original sheet:

    python assets/brand/tools/generate_brand_assets.py

Outputs (relative to the repository root):
  assets/brand/png/        transparent logo (primary + dark for light backgrounds)
  assets/brand/marketing/  square tile with espresso background
  assets/brand/favicon/    favicon.ico, PNG favicons, apple-touch-icon, manifest icons
  assets/brand/svg/        vector versions of the mark
  assets/brand/social/     GitHub social preview and avatar
  assets/brand/master/     raw 15x15 master
  website/public/          the same icons and marks used by the site
"""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[3]
BRAND = ROOT / "assets" / "brand"
SITE_PUBLIC = ROOT / "website" / "public"
PIXEL_FONT = SITE_PUBLIC / "assets" / "fonts" / "kos-pixel.ttf"

# 15x15 logical grid of the cup mark. Legend:
#   .  transparent
#   C  cup body (cream)
#   P  steam and saucer (peach)
#   D  face and handle cut-outs (dark)
GRID = [
    "....P....P.....",
    "...P....P......",
    "....P....P.....",
    "...............",
    ".CCCCCCCCCCC...",
    ".CCCCCCCCCCCCCC",
    ".CDDCCCCCCCDDCC",
    ".CCDDCCCCCCDDDC",
    ".CCCDDCCCCCDDDC",
    ".CCDDCCCCCCDDCC",
    ".CDDCCDDDCCCCCC",
    ".CCCCCCCCCCC...",
    "..CCCCCCCCC....",
    "...............",
    "PPPPPPPPPPPPPP.",
]

CREAM = (242, 233, 218)   # #F2E9DA
PEACH = (230, 169, 119)   # #E6A977
INK = (28, 18, 12)        # #1C120C (dark cut-outs, sheet tile background)
ORANGE = (224, 123, 58)   # #E07B3A (accents of the dark-on-light variant)
TILE_BG = (26, 18, 12)    # #1A120C (tile background of the sheet)
SITE_BG = (10, 12, 15)    # #0A0C0F
SITE_GRID = (16, 19, 24)  # #101318
TEXT_STRONG = (251, 246, 232)  # #FBF6E8
ACCENT = (224, 164, 58)   # #E0A43A
ACCENT_BRIGHT = (244, 197, 108)  # #F4C56C
MUTED = (169, 162, 144)   # #A9A290
LINE = (58, 46, 32)       # #3A2E20

PRIMARY = {"C": CREAM, "P": PEACH, "D": INK}
DARK = {"C": INK, "P": ORANGE, "D": None}


def _grid_size() -> int:
    return len(GRID)


def render_logo(size: int, palette: dict[str, tuple[int, int, int] | None],
                cell: int | None = None, margin: int | None = None,
                background: tuple[int, int, int] | None = None) -> Image.Image:
    """Render the 15x15 mark to a square RGBA image.

    Sizes that are multiples of 16 (32, 64, 128, 256, 512, 1024) use integer
    cell sizes with a half-cell margin, so every pixel stays crisp and centred.
    Small sizes that are not multiples of 16 (16, 48) fall back to symmetric
    nearest-neighbour sampling.
    """
    n = _grid_size()
    bg = (0, 0, 0, 0) if background is None else (*background, 255)
    im = Image.new("RGBA", (size, size), bg)
    px = im.load()

    def paint(cx: int, cy: int, x0: int, y0: int, x1: int, y1: int) -> None:
        colour = palette.get(GRID[cy][cx])
        if colour is None:
            return
        rgba = (*colour, 255)
        for yy in range(y0, y1):
            for xx in range(x0, x1):
                px[xx, yy] = rgba

    if cell is None:
        if size % 16 == 0 and size >= 32:
            cell = size // 16
            margin = (size - cell * n) // 2
        else:
            for y in range(size):
                sy = min(n - 1, int((y + 0.5) * n / size))
                for x in range(size):
                    sx = min(n - 1, int((x + 0.5) * n / size))
                    colour = palette.get(GRID[sy][sx])
                    if colour is not None:
                        px[x, y] = (*colour, 255)
            return im
    if margin is None:
        margin = (size - cell * n) // 2
    for cy in range(n):
        for cx in range(n):
            x0 = margin + cx * cell
            y0 = margin + cy * cell
            paint(cx, cy, x0, y0, x0 + cell, y0 + cell)
    return im


def render_tile(size: int, palette: dict[str, tuple[int, int, int] | None],
                background: tuple[int, int, int] = TILE_BG,
                cell: int | None = None, margin: int | None = None) -> Image.Image:
    """Square marketing tile: the mark centred on an opaque espresso square."""
    if cell is None:
        if size % 16 == 0:
            cell = size // 16
            margin = (size - cell * _grid_size()) // 2
        else:
            cell = size // _grid_size()
            margin = (size - cell * _grid_size()) // 2
    return render_logo(size, palette, cell=cell, margin=margin, background=background)


def grid_paths(palette: dict[str, tuple[int, int, int] | None]) -> dict[str, str]:
    """Merge horizontal runs of each colour into compact SVG paths."""
    runs: dict[str, list[str]] = {}
    for colour in {c for c in palette.values() if c is not None}:
        runs[colour] = []
    for cy, row in enumerate(GRID):
        cx = 0
        while cx < len(row):
            colour = palette.get(row[cx])
            if colour is None:
                cx += 1
                continue
            start = cx
            while cx < len(row) and palette.get(row[cx]) == colour:
                cx += 1
            runs[colour].append(f"M{start} {cy}h{cx - start}v1h-{cx - start}z")
    return {f"#{r:02X}{g:02X}{b:02X}": "".join(parts) for (r, g, b), parts in runs.items()}


def make_svg(palette: dict[str, tuple[int, int, int] | None], title: str,
             background: str | None = None, marketing: bool = False) -> str:
    paths = grid_paths(palette)
    if marketing:
        w, h = 1024, 1024
        cell, offset = 60, 62
        body = [f'  <rect width="{w}" height="{h}" fill="{background}"/>']
        body.append(f'  <g transform="translate({offset} {offset}) scale({cell})" shape-rendering="crispEdges">')
        for fill, d in paths.items():
            body.append(f'    <path fill="{fill}" d="{d}"/>')
        body.append("  </g>")
        view = f'0 0 {w} {h}'
    else:
        body = []
        if background:
            body.append(f'  <rect width="15" height="15" fill="{background}"/>')
        body.append('  <g shape-rendering="crispEdges">')
        for fill, d in paths.items():
            body.append(f'    <path fill="{fill}" d="{d}"/>')
        body.append("  </g>")
        view = "0 0 15 15"
    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" width="{1024 if marketing else 512}" height="{1024 if marketing else 512}" role="img" aria-label="{title}">',
        f"  <title>{title}</title>",
        *body,
        "</svg>",
        "",
    ]
    return "\n".join(lines)


def write_ico(path: Path, images: list[Image.Image]) -> None:
    """Write an ICO file with PNG-compressed entries (exact pixel-art frames)."""
    frames = []
    for im in images:
        rgba = im.convert("RGBA")
        raw = rgba.tobytes()
        stride = rgba.width * 4
        data = b"".join(b"\x00" + raw[y * stride:(y + 1) * stride] for y in range(rgba.height))

        def chunk(tag: bytes, payload: bytes) -> bytes:
            return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

        png = (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", rgba.width, rgba.height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(data, 9))
            + chunk(b"IEND", b"")
        )
        frames.append((rgba.width, rgba.height, png))

    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    directory = b""
    payload = b""
    for w, h, png in frames:
        directory += struct.pack(
            "<BBBBHHII",
            0 if w >= 256 else w,
            0 if h >= 256 else h,
            0, 0, 1, 32, len(png), offset,
        )
        payload += png
        offset += len(png)
    path.write_bytes(header + directory + payload)


def load_pixel_font(size: int) -> ImageFont.FreeTypeFont:
    if PIXEL_FONT.exists():
        return ImageFont.truetype(str(PIXEL_FONT), size)
    for fallback in (r"C:\Windows\Fonts\consolab.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"):
        if Path(fallback).exists():
            return ImageFont.truetype(fallback, size)
    return ImageFont.load_default()


def fit_font(draw: ImageDraw.ImageDraw, text: str, start: int, max_width: int) -> ImageFont.FreeTypeFont:
    size = start
    while size > 8:
        font = load_pixel_font(size)
        if draw.textlength(text, font=font) <= max_width:
            return font
        size -= 1
    return load_pixel_font(8)


def radial_glow(size: tuple[int, int], center: tuple[int, int], radius: float,
                inner: tuple[int, int, int], outer: tuple[int, int, int]) -> Image.Image:
    w, h = size
    im = Image.new("RGB", size, outer)
    px = im.load()
    cx, cy = center
    for y in range(h):
        for x in range(w):
            d = math.hypot(x - cx, y - cy)
            if d < radius:
                t = (1 - d / radius) ** 2
                px[x, y] = tuple(int(outer[i] + (inner[i] - outer[i]) * t) for i in range(3))
    return im


def render_cover(width: int, height: int, out: Path) -> None:
    scale = height / 640.0
    bg = radial_glow((width, height), (int(300 * scale), int(330 * scale)), 420 * scale,
                     (42, 29, 17), SITE_BG)
    draw = ImageDraw.Draw(bg)
    for x in range(0, width, 48):
        draw.line([(x, 0), (x, height)], fill=SITE_GRID, width=1)
    for y in range(0, height, 48):
        draw.line([(0, y), (width, y)], fill=SITE_GRID, width=1)

    cell = max(1, round(24 * scale))
    margin = max(1, round(20 * scale))
    logo_size = cell * _grid_size() + margin * 2
    logo = render_logo(logo_size, PRIMARY, cell=cell, margin=margin)
    bg.paste(logo, (int(100 * scale), int(120 * scale)), logo)

    x0 = int(570 * scale)
    max_w = width - x0 - int(64 * scale)

    eyebrow_font = fit_font(draw, "KOS 0.2.0-BETA · LINUX", int(26 * scale), max_w)
    draw.text((x0, int(132 * scale)), "KOS 0.2.0-BETA · LINUX", font=eyebrow_font, fill=ACCENT)

    title = "KipyatochekOS"
    title_font = fit_font(draw, title, int(78 * scale), max_w)
    draw.text((x0, int(176 * scale)), title, font=title_font, fill=TEXT_STRONG)

    tagline = "маленький дистрибутив для больших дел"
    tag_font = fit_font(draw, tagline, int(30 * scale), max_w)
    draw.text((x0, int(292 * scale)), tagline, font=tag_font, fill=PEACH)

    draw.rectangle([x0, int(352 * scale), x0 + int(64 * scale), int(356 * scale)], fill=ACCENT)

    chips = ["Alpine Linux", "Sway + Waybar + foot", "x86_64", "BIOS + UEFI", "525 apk", "Свои приложения"]
    chip_font = load_pixel_font(int(19 * scale))
    cx = x0
    cy = int(386 * scale)
    row_h = int(46 * scale)
    gap = int(12 * scale)
    for chip in chips:
        tw = int(draw.textlength(chip, font=chip_font))
        pad_x, pad_y = int(12 * scale), int(9 * scale)
        bw = tw + pad_x * 2
        if cx + bw > width - int(56 * scale):
            cx = x0
            cy += row_h
        draw.rectangle([cx, cy, cx + bw, cy + row_h - gap + int(8 * scale)], outline=LINE, width=max(1, int(2 * scale)))
        draw.text((cx + pad_x, cy + pad_y), chip, font=chip_font, fill=(232, 225, 207))
        cx += bw + gap

    foot_left = "github.com/Mr-Bulochka/KipyatochekOS"
    foot_right = "kipyatochekos.vercel.app"
    foot_size = int(18 * scale)
    foot_gap = int(24 * scale)
    while foot_size > 8:
        foot_font = load_pixel_font(foot_size)
        if draw.textlength(foot_left, font=foot_font) + foot_gap + draw.textlength(foot_right, font=foot_font) <= max_w:
            break
        foot_size -= 1
    foot_font = load_pixel_font(foot_size)
    draw.text((x0, height - int(84 * scale)), foot_left, font=foot_font, fill=MUTED)
    sw = draw.textlength(foot_right, font=foot_font)
    draw.text((width - int(64 * scale) - sw, height - int(84 * scale)), foot_right, font=foot_font, fill=ACCENT_BRIGHT)

    bg.save(out, optimize=True)


def render_avatar(size: int, out: Path) -> None:
    """Square avatar with an espresso background; the cup fits GitHub's circle crop."""
    cell = max(1, size * 40 // 1024)
    art = cell * _grid_size()
    margin = (size - art) // 2
    im = render_logo(size, PRIMARY, cell=cell, margin=margin, background=TILE_BG)
    im.save(out, optimize=True)


def main() -> None:
    for folder in ("png", "marketing", "favicon", "svg", "social", "master"):
        (BRAND / folder).mkdir(parents=True, exist_ok=True)
    for folder in ("assets/brand",):
        (SITE_PUBLIC / folder).mkdir(parents=True, exist_ok=True)

    # --- master -----------------------------------------------------------
    master = Image.new("RGBA", (_grid_size(), _grid_size()), (0, 0, 0, 0))
    mp = master.load()
    for cy, row in enumerate(GRID):
        for cx, ch in enumerate(row):
            colour = PRIMARY.get(ch)
            if colour is not None:
                mp[cx, cy] = (*colour, 255)
    master.save(BRAND / "master" / "logo-cup-15x15.png")

    # --- transparent logos (primary for dark backgrounds, dark for light) --
    logo_sizes = [1024, 512, 256, 128, 64, 32, 16]
    for size in logo_sizes:
        render_logo(size, PRIMARY).save(BRAND / "png" / f"logo-cup-{size}.png", optimize=True)
        render_logo(size, DARK).save(BRAND / "png" / f"logo-cup-dark-{size}.png", optimize=True)

    # --- marketing tiles ---------------------------------------------------
    for size in [1024, 512, 256, 128, 64, 32]:
        render_tile(size, PRIMARY).save(BRAND / "marketing" / f"kos-cup-marketing-{size}.png", optimize=True)

    # --- favicons ----------------------------------------------------------
    fav16 = render_logo(16, PRIMARY)
    fav32 = render_logo(32, PRIMARY)
    fav48 = render_logo(48, PRIMARY)
    fav64 = render_logo(64, PRIMARY)
    favicon_pngs = {
        "favicon-16x16.png": fav16,
        "favicon-32x32.png": fav32,
        "favicon-48x48.png": fav48,
        "favicon-64x64.png": fav64,
    }
    for name, im in favicon_pngs.items():
        im.save(BRAND / "favicon" / name, optimize=True)
        im.save(SITE_PUBLIC / name, optimize=True)
    write_ico(BRAND / "favicon" / "favicon.ico", [fav16, fav32, fav48, fav64])
    write_ico(SITE_PUBLIC / "favicon.ico", [fav16, fav32, fav48, fav64])

    apple = render_tile(180, PRIMARY, cell=12, margin=0)
    apple.save(BRAND / "favicon" / "apple-touch-icon.png", optimize=True)
    apple.save(SITE_PUBLIC / "apple-touch-icon.png", optimize=True)

    icon192 = render_tile(192, PRIMARY, cell=12, margin=6)
    icon512 = render_tile(512, PRIMARY, cell=32, margin=16)
    maskable = render_tile(512, PRIMARY, cell=20, margin=106)
    icon192.save(BRAND / "favicon" / "icon-192.png", optimize=True)
    icon512.save(BRAND / "favicon" / "icon-512.png", optimize=True)
    maskable.save(BRAND / "favicon" / "maskable-512.png", optimize=True)
    icon192.save(SITE_PUBLIC / "icon-192.png", optimize=True)
    icon512.save(SITE_PUBLIC / "icon-512.png", optimize=True)
    maskable.save(SITE_PUBLIC / "maskable-512.png", optimize=True)

    manifest = """{
  "name": "KipyatochekOS",
  "short_name": "kOS",
  "description": "Маленький дистрибутив для больших дел",
  "lang": "ru",
  "start_url": "/",
  "display": "standalone",
  "background_color": "#07080a",
  "theme_color": "#07080a",
  "icons": [
    { "src": "/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
    { "src": "/maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
    { "src": "/favicon.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "any" }
  ]
}
"""
    (BRAND / "favicon" / "site.webmanifest").write_text(manifest, encoding="utf-8")
    (SITE_PUBLIC / "site.webmanifest").write_text(manifest, encoding="utf-8")

    # --- SVG ---------------------------------------------------------------
    svg_primary = make_svg(PRIMARY, "kOS — Кружка >_")
    svg_dark = make_svg(DARK, "kOS — Кружка >_ (тёмный знак)")
    svg_marketing = make_svg(PRIMARY, "kOS — Кружка >_", background="#1A120C", marketing=True)
    (BRAND / "svg" / "logo-cup.svg").write_text(svg_primary, encoding="utf-8")
    (BRAND / "svg" / "logo-cup-dark.svg").write_text(svg_dark, encoding="utf-8")
    (BRAND / "svg" / "logo-cup-marketing.svg").write_text(svg_marketing, encoding="utf-8")
    (SITE_PUBLIC / "favicon.svg").write_text(svg_primary, encoding="utf-8")
    (SITE_PUBLIC / "assets" / "brand" / "kos-cup.svg").write_text(svg_primary, encoding="utf-8")

    # --- social ------------------------------------------------------------
    render_cover(1280, 640, BRAND / "social" / "social-preview-1280x640.png")
    render_cover(1200, 630, BRAND / "social" / "og-cover-1200x630.png")
    render_cover(1200, 630, SITE_PUBLIC / "assets" / "brand" / "kos-og-1200x630.png")
    render_avatar(1024, BRAND / "social" / "avatar-1024.png")
    render_avatar(460, BRAND / "social" / "avatar-460.png")

    # --- website assets ----------------------------------------------------
    for size in [32, 64, 96, 128, 256, 512]:
        render_logo(size, PRIMARY).save(SITE_PUBLIC / "assets" / "brand" / f"kos-cup-{size}.png", optimize=True)
    # Backward-compatible alias: the old stretched wordmark path now serves the square cup.
    render_logo(64, PRIMARY).save(SITE_PUBLIC / "assets" / "kos-mark.png", optimize=True)
    render_logo(256, DARK).save(SITE_PUBLIC / "assets" / "brand" / "kos-cup-dark-256.png", optimize=True)
    for size in [128, 512, 1024]:
        render_tile(size, PRIMARY).save(SITE_PUBLIC / "assets" / "brand" / f"kos-cup-marketing-{size}.png", optimize=True)

    print("Brand assets generated:")
    for folder in ("png", "marketing", "favicon", "svg", "social", "master"):
        files = sorted((BRAND / folder).glob("*"))
        print(f"  assets/brand/{folder}/: {len(files)} files")
    site_files = sorted((SITE_PUBLIC / "assets" / "brand").glob("*"))
    print(f"  website/public/assets/brand/: {len(site_files)} files")


if __name__ == "__main__":
    main()
