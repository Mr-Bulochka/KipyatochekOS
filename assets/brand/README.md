# Бренд kOS — Кружка `>_`

Главный маркетинговый знак KipyatochekOS — пиксельная кружка с паром и
подставкой (первый тайл листа «1. Кружка >_»). Знак собран из чистой сетки
**15×15 логических пикселей**: верхний пар (два столбика по 3 пикселя),
сливочный корпус с ручкой, вырезы `>_` и ручки и персиковая подставка.
Верхние пиксели пара сохранены — ничего не обрезано.

**Вырезы — настоящая прозрачность.** В основных PNG (`png/logo-cup-*.png`),
SVG (`svg/logo-cup.svg`) и мастере (`master/logo-cup-15x15.png`) пиксели
ручки и `>_` имеют `alpha=0` — как в каноне
`brandbook/assets/logo/png/kos-logo-main-*.png`. Файлы `logo-cup-{512,256,128,64,32,16}.png`
и мастер совпадают с каноном агента 141 пиксель-в-пиксель (0 расхождений).
Там, где знак стоит на фоне (плитки, фавикон, OG, аватар), вырезы просто
показывают этот фон.

## Палитра

| Цвет | HEX | Где используется |
| --- | --- | --- |
| Сливочный | `#F2E9DA` | корпус кружки и ручка |
| Персиковый | `#E6A977` | пар и подставка |
| Тёмный знак (для светлого фона) | `#1C120C` + `#E07B3A` | `logo-cup-dark-*`: тёмный корпус и оранжевые пар/подставка, вырезы прозрачные |
| Фон плитки | `#1A120C` | квадратная плитка, фавикон, apple-touch-icon, maskable, аватар (в brandbook `panel_bg` — `#1C120A`, разница ≤2/255) |

## Что лежит в каталоге

```
assets/brand/
├── png/          прозрачные PNG с прозрачными вырезами:
│                 logo-cup-{1024,512,256,128,64,32,16}.png — светлый знак для тёмного фона;
│                 logo-cup-dark-{1024,...,16}.png — тёмный знак для светлого фона
├── marketing/    квадратные плитки с фоном #1A120C (вырезы показывают плитку):
│                 kos-cup-marketing-{1024,512,256,128,64,32}.png
├── favicon/      favicon.ico (16/32/48/64), favicon.svg, favicon-16x16.png,
│                 favicon-32x32.png, favicon-48x48.png, favicon-64x64.png,
│                 apple-touch-icon.png (180), icon-192.png, icon-512.png,
│                 maskable-512.png, site.webmanifest
├── svg/          logo-cup.svg, logo-cup-dark.svg, logo-cup-marketing.svg
├── social/       social-preview-1280x640.png (GitHub Social preview),
│                 og-cover-1200x630.png (Open Graph сайта),
│                 avatar-1024.png и avatar-460.png (аватар репозитория)
├── master/       logo-cup-15x15.png — исходная сетка 1 px = 1 логический пиксель
└── tools/        generate_brand_assets.py — генератор всего набора
```

## Фавикон

- `favicon.ico`, `favicon-{16,32,48,64}.png`, `favicon.svg`, `icon-192.png`,
  `icon-512.png` — кружка на **тёмной скруглённой плитке `#1A120C`**:
  углы плитки прозрачные (пиксельное скругление: 1 ячейка на 16 px, 2 ячейки
  на 32 px и больше), вырезы ручки и `>_` показывают плитку. Так кружка
  читается и на светлой, и на тёмной полосе вкладки.
- `apple-touch-icon.png` (180×180) и `maskable-512.png` — непрозрачная
  плитка `#1A120C` во весь квадрат с запасом под маску (iOS и Android
  обрезают углы сами).

## Как использовать

- **Тёмный фон (сайт, терминал):** `png/logo-cup-256.png` или
  `svg/logo-cup.svg` — вырезы прозрачные и на тёмном фоне сливаются с ним.
- **Светлый фон (документы, печать):** `png/logo-cup-dark-256.png` или
  `svg/logo-cup-dark.svg` — тёмный корпус, оранжевый пар, вырезы прозрачные.
- **Аватар, соцсети, обложки:** `marketing/kos-cup-marketing-1024.png` или
  `social/avatar-1024.png` (кружка целиком помещается в круглую обрезку).
- **Вкладка браузера:** `favicon/favicon.ico`, `favicon/favicon.svg` и PNG
  16/32/48/64; на сайте те же файлы лежат в `website/public/`.
- **Масштаб:** знак — пиксель-арт, поэтому в вёрстке используйте размеры,
  кратные 16 (32, 48, 64, 96, 128, 160, 192), и `image-rendering: pixelated`.

## Где что стоит на сайте

- **Шапка, футер и админка** — оригинальная пиксельная надпись kOS
  (`website/public/assets/kos-mark.png`, 31×15; выводится ровно в 2× — 62×30 —
  с `image-rendering: pixelated`, без растягивания).
- **Фавикон и иконки** — кружка на тёмной скруглённой плитке: `favicon.svg`,
  `favicon.ico`, `favicon-{16x16,32x32,48x48,64x64}.png`, `apple-touch-icon.png`,
  `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`.
- **Секция «Бренд» на `/about`** — плитка 160 px, палитра и ссылки на файлы
  (`website/public/assets/brand/`).
- **Open Graph** — `website/public/assets/brand/kos-og-1200x630.png`.
- **README основного репозитория** — шапка с кружкой через `<picture>`:
  на тёмной теме `logo-cup-256.png`, на светлой — `logo-cup-dark-256.png`.

## Пересборка

```bash
python assets/brand/tools/generate_brand_assets.py
```

Скрипт не требует исходного листа: сетка 15×15 встроена в него. Он заново
создаёт `assets/brand/**`, иконки и логотипы в `website/public/**`
(шрифт для обложек берётся из `website/public/assets/fonts/kos-pixel.ttf`;
`website/public/assets/kos-mark.png` — оригинальная надпись kOS — скрипт не
трогает).

## GitHub: Social preview и аватар

GitHub REST API не умеет менять social preview и аватар репозитория, поэтому
файлы подготовлены заранее:

- **Social preview** (Settings → General → Social preview → Edit →
  Upload an image): `assets/brand/social/social-preview-1280x640.png`.
- **Аватар репозитория / организации** (Settings → Change picture):
  `assets/brand/social/avatar-1024.png` (или `avatar-460.png`).

У сайта Open Graph-обложка уже подключена в `website/index.html`
(`/assets/brand/kos-og-1200x630.png`).
