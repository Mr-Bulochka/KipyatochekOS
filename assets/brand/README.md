# Бренд kOS — Кружка `>_`

Главный маркетинговый знак KipyatochekOS — пиксельная кружка с паром и
подставкой (первый тайл листа «1. Кружка >_»). Знак собран из чистой сетки
**15×15 логических пикселей**: верхний пар (два столбика по 3 пикселя),
сливочный корпус с ручкой, тёмные вырезы `>_` и персиковая подставка.
Верхние пиксели пара сохранены — ничего не обрезано. Сетка и палитра
совпадают с каноном из `brandbook/assets/logo/README.md` (агент 141): там
вырезы `>_` и отверстия ручки в основных PNG прозрачные, а здесь в основном
знаке они залиты тёмным `#1C120C` — так `>_` читается и на светлой, и на
тёмной вкладке браузера.

## Палитра

| Цвет | HEX | Где используется |
| --- | --- | --- |
| Сливочный | `#F2E9DA` | корпус кружки и ручка |
| Персиковый | `#E6A977` | пар и подставка |
| Эспрессо (вырезы) | `#1C120C` | `>_` и отверстие ручки; на светлом фоне читается как контур |
| Фон плитки | `#1A120C` | квадратная маркетинговая плитка, аватар, apple-touch-icon |
| Тёмный знак (для светлого фона) | `#1C120C` + `#E07B3A` | `logo-cup-dark-*` — тёмный корпус и оранжевые пар/подставка |

## Что лежит в каталоге

```
assets/brand/
├── png/          прозрачные PNG: logo-cup-{1024,512,256,128,64,32,16}.png
│                 (светлый знак для тёмного фона) и logo-cup-dark-{...}.png
│                 (тёмный знак для светлого фона)
├── marketing/    квадратные плитки с фоном #1A120C:
│                 kos-cup-marketing-{1024,512,256,128,64,32}.png
├── favicon/      favicon.ico (16/32/48/64), favicon-16x16.png, favicon-32x32.png,
│                 favicon-48x48.png, favicon-64x64.png, apple-touch-icon.png (180),
│                 icon-192.png, icon-512.png, maskable-512.png, site.webmanifest
├── svg/          logo-cup.svg, logo-cup-dark.svg, logo-cup-marketing.svg
├── social/       social-preview-1280x640.png (GitHub Social preview),
│                 og-cover-1200x630.png (Open Graph сайта),
│                 avatar-1024.png и avatar-460.png (аватар репозитория)
├── master/       logo-cup-15x15.png — исходная сетка 1 px = 1 логический пиксель
└── tools/        generate_brand_assets.py — генератор всего набора
```

## Как использовать

- **Тёмный фон (сайт, терминал, README):** `png/logo-cup-256.png` или
  `svg/logo-cup.svg`. Вырезы `>_` тёмные и на тёмном фоне сливаются с ним,
  на светлом — остаются читаемыми.
- **Светлый фон (документы, печать):** `png/logo-cup-dark-256.png` или
  `svg/logo-cup-dark.svg` — тёмный корпус, оранжевый пар, вырезы прозрачные.
- **Аватар, соцсети, обложки:** `marketing/kos-cup-marketing-1024.png` или
  `social/avatar-1024.png` (кружка целиком помещается в круглую обрезку).
- **Вкладка браузера:** `favicon/favicon.ico`, `favicon.svg` и PNG 16/32/48/64;
  на сайте те же файлы лежат в `website/public/`.
- **Масштаб:** знак — пиксель-арт, поэтому в вёрстке используйте размеры,
  кратные 16 (32, 48, 64, 96, 128, 160, 192), и `image-rendering: pixelated`.

## Где знак уже стоит на сайте

- `favicon.svg`, `favicon.ico`, `favicon-16x16.png`, `favicon-32x32.png`,
  `favicon-48x48.png`, `favicon-64x64.png`, `apple-touch-icon.png`,
  `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`;
- шапка (48 px), футер (64 px), hero рядом с названием (96 px),
  цитата на главной (96 px), CTA-блок (64 px), страница 404 (192 px),
  секция «Бренд» на `/about` (плитка 160 px) и служебный вход админки (32 px);
- Open Graph обложка `website/public/assets/brand/kos-og-1200x630.png`;
- старый путь `/assets/kos-mark.png` оставлен как совместимый алиас
  квадратной кружки 64×64 (для закэшированных страниц).

## Пересборка

```bash
python assets/brand/tools/generate_brand_assets.py
```

Скрипт не требует исходного листа: сетка 15×15 встроена в него. Он заново
создаёт `assets/brand/**`, иконки и логотипы в `website/public/**`
(шрифт для обложек берётся из `website/public/assets/fonts/kos-pixel.ttf`).

## GitHub: Social preview и аватар

GitHub REST API не умеет менять social preview и аватар репозитория, поэтому
файлы подготовлены заранее:

- **Social preview** (Settings → General → Social preview → Edit →
  Upload an image): `assets/brand/social/social-preview-1280x640.png`.
- **Аватар репозитория / организации** (Settings → Change picture):
  `assets/brand/social/avatar-1024.png` (или `avatar-460.png`).

У сайта Open Graph-обложка уже подключена в `website/index.html`
(`/assets/brand/kos-og-1200x630.png`).
