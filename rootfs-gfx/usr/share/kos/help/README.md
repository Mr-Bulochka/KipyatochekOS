# kOS — настройки, пользователи, доступность

Краткая справка по инструментам, расширяющим единый центр настроек kOS.

## kos-settings

TUI-центр настроек (`kos-settings`, `kos-settings --theme`). Разделы:

- **Тема и день/ночь** — режим, часовой пояс, предпросмотр фаз, цвета дня/ночи.
- **Экран и доступность** — крупный шрифт, высокий контраст, уменьшение
  анимаций, часовой пояс, честная информация о языке интерфейса.
- **Звук** — громкость через `kos-volume`, mute, выбор выхода (pactl/wpctl).
- **Сеть** — интерфейсы, IP, шлюз, DNS, Wi-Fi и Bluetooth (честный статус),
  перезапуск DHCP, запуск `kos-anon` и статус `kos-firewall`.
- **Пользователи** — список, добавление/удаление, пароли, блокировка,
  группы, управление `kos-lock`.
- **Приложения** — список установленных пакетов и размер, `kos-store`,
  установка через `apk add`.
- **Обновления** — версия/сборка, `kos-update` или `kos update`,
  история обновлений.
- **Безопасность** — сводка `kos-security`, фаервол, анонимность, блокировка.
- **Пресеты, система, нижняя полоса, установка на диск, секретный раздел**.

`kos-settings --status` печатает сводку без интерактива.

## kos-users

Управление пользователями (`kos-users --help`):

```
kos-users list
kos-users groups [ИМЯ]
kos-users add ИМЯ [--shell ОБОЛОЧКА] [--groups ГРУППА1,ГРУППА2]
kos-users del ИМЯ
kos-users passwd ИМЯ
kos-users lock ИМЯ
kos-users unlock ИМЯ
```

Использует `adduser`/`deluser`/`passwd` (busybox/shadow), если они есть,
иначе аккуратно правит `/etc/passwd`, `/etc/shadow`, `/etc/group`. `root`,
системные пользователи (UID < 1000) и текущий пользователь защищены.
Пароль экранной блокировки меняется через `kos-lock set-password`.

В live-режиме без `/persist` изменения в `/etc` не переживут перезагрузку.
При наличии `/persist` копии файлов сохраняются в `/persist/users/`
(восстановить: `kos-users restore`).

## kos-accessibility

Быстрые настройки доступности (`kos-accessibility --help`):

```
kos-accessibility status
kos-accessibility on | off
kos-accessibility large-font [on|off|toggle]
kos-accessibility high-contrast [on|off|toggle]
kos-accessibility reduce-motion [on|off|toggle]
kos-accessibility apply
kos-accessibility magnifier
kos-accessibility speak [ТЕКСТ]
```

Настройки хранятся в `/persist/kos-accessibility.conf` (без постоянного
диска — в `/run/kos/kos-accessibility.conf`), значения по умолчанию —
в `/etc/kos/accessibility.conf`. Всё по умолчанию выключено.

Крупный шрифт и высокий контраст применяются к конфигам foot в
`/run/kos/foot` (терминал, панели, меню) и переживают `kos-daynight --render`.
Уменьшение анимаций отключает переходы в CSS Waybar. Экранная лупа в
Sway-сборке недоступна (честное сообщение), озвучка работает только при
установленном `espeak`/`espeak-ng`.
