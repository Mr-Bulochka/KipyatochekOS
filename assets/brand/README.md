# Бренд kOS — Кружка `>_`

Главный маркетинговый знак KipyatochekOS — пиксельная кружка с паром и
подставкой (первый тайл листа «1. Кружка >_»). Знак собран из чистой сетки
**15×15 логических пикселей** (225 ячеек) и повторяет исходный лист:

| Класс | Пикселей | Цвет | Alpha |
| --- | --- | --- | --- |
| Корпус и ручка (`C`) | 92 | сливочный `#F2E9DA` | 255 |
| Пар и подставка (`P`) | 20 | персиковый `#E6A977` | 255 |
| Лицо `>_` (`F`) | 13 | тёмный `#1C120C` | 255 (непрозрачный) |
| Вырез ручки (`H`) | 10 | — | **0 (прозрачный)** |
| Внешний фон (`.`) | 90 | — | **0 (прозрачный)** |

Верхние пиксели пара сохранены — ничего не обрезано. В основном знаке
внешний фон прозрачный, вырез ручки — настоящая дырка (`alpha=0`), а `>_`
остаётся залитым тёмным `#1C120C`, как на оригинальном листе.

## Палитра

| Цвет | HEX | Где используется |
| --- | --- | --- |
| Сливочный | `#F2E9DA` | корпус кружки и ручка; лицо `>_` в тёмном варианте |
| Персиковый | `#E6A977` | пар и подставка |
| Эспрессо | `#1C120C` | лицо `>_` в основном знаке; корпус в тёмном варианте |
| Оранжевый | `#E07B3A` | пар и подставка в тёмном варианте (`logo-cup-dark-*`) |
| Фон плитки | `#1A120C` | маркетинговая плитка, `maskable-512.png`, аватар (в brandbook `panel_bg` — `#1C120A`, разница ≤2/255) |

## Что лежит в каталоге

```
assets/brand/
├── png/          прозрачные PNG: logo-cup-{1024,512,256,128,64,32,16}.png
│                 (сливочная кружка, тёмное >_, вырез ручки) и
│                 logo-cup-dark-{1024,...,16}.png (тёмный корпус #1C120C,
│                 оранжевые пар/подставка, светлое лицо >_ #F2E9DA, вырез ручки)
├── marketing/    квадратные плитки #1A120C с вырезом ручки:
│                 kos-cup-marketing-{1024,512,256,128,64,32}.png
├── favicon/      favicon.ico (16/32/48/64), favicon.svg, favicon-16x16.png,
│                 favicon-32x32.png, favicon-48x48.png, favicon-64x64.png,
│                 apple-touch-icon.png (180), icon-192.png, icon-512.png
│                 (все — прозрачный фон, без плитки), maskable-512.png
│                 (непрозрачная плитка #1A120C с вырезом ручки), site.webmanifest
├── svg/          logo-cup.svg, logo-cup-dark.svg, logo-cup-marketing.svg
├── social/       social-preview-1280x640.png (GitHub Social preview),
│                 og-cover-1200x630.png (Open Graph сайта),
│                 avatar-1024.png и avatar-460.png (аватар репозитория)
├── master/       logo-cup-15x15.png — исходная сетка 1 px = 1 логический пиксель
└── tools/        generate_brand_assets.py — генератор всего набора
```

## Фавикон

- `favicon.ico`, `favicon-{16,32,48,64}.png`, `favicon.svg`, `icon-192.png`,
  `icon-512.png`, `apple-touch-icon.png` — **без тёмной плитки**: прозрачный
  фон, вырез ручки `alpha=0`, `>_` залит тёмным `#1C120C`. На тёмной вкладке
  лицо и вырез сливаются с фоном, на светлой — `>_` читается, а вырез ручки
  показывает фон вкладки.
- `maskable-512.png` — единственная иконка на непрозрачной плитке `#1A120C`
  (требование maskable PWA), вырез ручки в ней тоже `alpha=0`.
- `favicon.svg` и `svg/logo-cup.svg` — `viewBox="-0.5 -0.5 16 16"` (поля
  пол-ячейки, как у PNG): размеры 16/32/48/64/128/256/512 рендерятся
  целочисленно и без сглаживания.

## Как использовать

- **Тёмный фон (сайт, терминал):** `png/logo-cup-256.png` или
  `svg/logo-cup.svg`.
- **Светлый фон (документы, печать):** `png/logo-cup-dark-256.png` или
  `svg/logo-cup-dark.svg` — тёмный корпус, светлое лицо `>_`, оранжевый пар.
- **Аватар, соцсети, обложки:** `marketing/kos-cup-marketing-1024.png` или
  `social/avatar-1024.png` (кружка целиком помещается в круглую обрезку).
- **Вкладка браузера:** `favicon/favicon.ico`, `favicon/favicon.svg` и PNG
  16/32/48/64; на сайте те же файлы лежат в `website/public/`.
- **Масштаб:** знак — пиксель-арт, поэтому в вёрстке используйте размеры,
  кратные 16 (32, 48, 64, 96, 128, 160, 192), и `image-rendering: pixelated`.

## Где что стоит на сайте

- **Шапка, футер и админка** — исправленный блочный знак kOS
  (`website/public/assets/kos-mark.png`, 209×63: три плитки 63×63 с сеткой
  7×7 по 9 px и прозрачными зазорами 10 px, у буквы K добавлена верхняя правая
  диагональная палочка; выводится 100×30 с `image-rendering: pixelated`, без
  растягивания; прежняя надпись 31×15 лежит рядом как
  `kos-mark-wordmark.png`).
- **Фавикон и иконки** — кружка без плитки: `favicon.svg`, `favicon.ico`,
  `favicon-{16x16,32x32,48x48,64x64}.png`, `apple-touch-icon.png`,
  `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`.
- **Секция «Бренд» на `/about`** — плитка 160 px, палитра и ссылки на файлы
  (`website/public/assets/brand/`).
- **Open Graph** — `website/public/assets/brand/kos-og-1200x630.png`.
- **README основного репозитория** — шапка через `<picture>`: на тёмной теме
  `logo-cup-256.png`, на светлой — `logo-cup-dark-256.png`.

## Пересборка

```bash
python assets/brand/tools/generate_brand_assets.py
```

Скрипт не требует исходного листа: сетка 15×15 встроена в него. Он заново
создаёт `assets/brand/**`, иконки и логотипы в `website/public/**`
(шрифт для обложек берётся из `website/public/assets/fonts/kos-pixel.ttf`;
блочный знак `website/public/assets/kos-mark.png` — копия
`rootfs-gfx/etc/kos/kos-mark.png` — скрипт не трогает).

## GitHub: Social preview и аватар

GitHub REST API не умеет менять social preview и аватар репозитория, поэтому
файлы подготовлены заранее:

- **Social preview** (Settings → General → Social preview → Edit →
  Upload an image): `assets/brand/social/social-preview-1280x640.png`.
- **Аватар репозитория / организации** (Settings → Change picture):
  `assets/brand/social/avatar-1024.png` (или `avatar-460.png`).

У сайта Open Graph-обложка уже подключена в `website/index.html`
(`/assets/brand/kos-og-1200x630.png`).
