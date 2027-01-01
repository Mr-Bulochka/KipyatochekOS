# Скриншоты kOS

14 реальных снимков (1280×800, QEMU), отобранных из `build/out` и
`website-assets/gallery` для документации. Описание каждого снимка — в
корневом `README.md`, раздел «Скриншоты».

| Файл | Источник | Что на снимке |
|---|---|---|
| `desktop-day.png` | `website-assets/gallery/desktop-day.png` (снят в 0.2.0-alpha) | Обычный рабочий стол днём: пиксельное солнце, `kos-dash`, `kos-fetch`, `kos-sys`, Waybar, 10 ярлыков |
| `desktop-night.png` | `build/out/qa7-desktop.png` (0.2.0-beta) | Обычный рабочий стол ночью: лунная палитра, пиксельная луна, ярлыки и виджеты |
| `desktop-newyear.png` | `build/out/qa6-desktop-home.png` (0.2.0-beta) | Новогодний режим: обои с ёлкой и «С Новым годом.», гирлянда, «Праздник» в сайдбаре, звёздочка в доке, ярлыки и виджеты |
| `files.png` | `build/out/qa1-files-created3.png` | `kos-files-gui`: `/persist`, созданная папка «Новая папка», сайдбар мест |
| `store.png` | `build/out/qa1-store-head.png` | `kos-store`: каталог пакетов Alpine по разделам, размеры, статус |
| `settings.png` | `build/out/qa1-settings-display.png` | `kos-settings`, раздел «Экран и доступность», пункт `[5] Язык интерфейса (ru/en)` |
| `security.png` | `build/out/qa1-sec-status.png` | `kos-security`: фаервол nft, sysctl, права каталогов, профиль kOSb, блокировка |
| `games.png` | `website-assets/gallery/snake.png` | kOS Snake |
| `installed-bios.png` | `build/out/installed-1.png` (0.2.0-beta) | Рабочий стол системы, установленной на диск (BIOS, QEMU) |
| `welcome.png` | `build/out/qa7-welcome.png` (0.2.0-beta) | `kos-welcome`: тема, время, праздничный режим, салют, магазин, обновления, бэкапы, безопасность, настройки, документация, язык, «больше не показывать» |
| `lock.png` | `build/out/qa3-lock.png` (0.2.0-beta) | Экран блокировки `kos-screenlock` (swaylock) |
| `salute.png` | `build/out/qa6-salute.png` (0.2.0-beta) | Окно «kOS — САЛЮТ» 740×550: 00:00, «С НОВЫМ ГОДОМ!», 1 января 2027 · kOS 0.2.0 |
| `terminal.png` | `build/out/qa6-on.png` (0.2.0-beta) | Терминал в новогоднем режиме: `kos-festive status` и `kos-festive on` |
| `apk-repo.png` | `build/out/qa7-apk2.png` (0.2.0-beta) | Английский интерфейс и `apk update`: локальный репозиторий `kOS 0.2.0-r0 x86_64 [/usr/share/kos/repo]`, 4 доступных пакета |

## Заметки

- Снимки сделаны до появления шапок окон с кнопками `kos-window`, сайдбара-
  лаунчера `kos-sidebar`, индикатора раскладки в часах, анимированных обоев
  `kos-wallpaperd` и обновлённого меню `kos-welcome` (язык, часовой пояс,
  доступность, блокировка). Новые снимки этих элементов — после QA и сборки
  ISO; файлы в галерее и `docs/screenshots/` пока прежние.
- `desktop-day.png` — единственный найденный дневной снимок рабочего стола
  (из 0.2.0-alpha); в 0.2.0-beta отдельного свежего дневного снимка в
  `build/out` нет.
- Отдельного свежего снимка окна `kos-installer-gui` в `build/out` нет:
  `installer-*.png` и `installed-*.png` показывают рабочий стол/терминал
  вокруг установки, а `installed-bios.png` — уже установленную систему.
- Дополнительные снимки новогоднего режима в `build/out`:
  `qa6-lock-festive.png` (экран блокировки с ёлкой),
  `qa6-welcome-festive.png` (приветствие со спрайтом ёлки),
  `qa5-desktop-festive.png` (чистый новогодний рабочий стол без ярлыков),
  `qa7-festive-on.png` (новогодний режим + окно приветствия).
- `website-assets/gallery/desktop-festive.png` фактически совпадает с
  `qa6-desktop-festive.png` (обычный вечерний рабочий стол, не новогодний) —
  в галерею не взят. `website-assets/gallery/terminal.png` — маленький
  снимок 640×480 (1349 байт) — не взят.
- `apk-repo.png` показывает `apk update`: для внешних зеркал Alpine без сети
  выводятся предупреждения, локальный репозиторий при этом читается
  (`4 distinct packages available`). Более поздний `qa7-apk3.png` (21:09)
  зафиксировал ошибки `unexpected end of file` при `apk add` до исправления
  `build/kos_repo.py` (пакеты пересобраны в 21:28); в галерею он не взят.
