# kOS — центр анонимности и приватности

Набор системных инструментов kOS для приватности и анонимности: не только
браузер, но и сеть, DNS, MAC/hostname, очистка следов, локальное хранилище
секретов и генератор паролей.

> **Главное честное предупреждение.** Анонимность не абсолютна. Провайдер,
> сайты, DNS, IPv6, WebRTC, cookies, отпечаток браузера, анализ трафика и
> особенности QEMU NAT могут раскрыть вас. Инструменты предназначены только
> для законного использования, собственных данных и систем, владельцем которых
> вы являетесь (или получили согласие). Tor, прокси и обход блокировок
> регулируются законодательством вашей страны — проверяйте его.

## Состав

| Файл | Назначение |
| --- | --- |
| `/usr/bin/kos-anon` | TUI/CLI «Центр анонимности»: статус, Tor/прокси, DNS, kill switch, MAC/hostname, проверка утечек, очистка следов |
| `/usr/bin/kos-vault` | Локальное зашифрованное хранилище секретов (`/persist/kos-vault.enc` или `~/.kos-vault`) |
| `/usr/bin/kos-wipe` | Безопасное удаление файлов, очистка свободного места, кэшей и логов |
| `/usr/bin/kos-passgen` | Генератор паролей и парольных фраз |
| `/etc/kos/anonymity/torrc` | Шаблон конфигурации Tor |
| `/etc/kos/anonymity/proxychains.conf` | Шаблон конфигурации proxychains-ng |
| `/etc/kos/anonymity/README.md` | Этот файл |

Состояние kos-anon хранится в `/persist/kos-anon` (если `/persist` доступен
для записи) или в `/run/kos/anonymity`: резервная копия `resolv.conf`,
сохранённый провайдер DNS, исходные MAC и hostname, pid-файл Tor. Каталог
создаётся с правами `700`, файлы состояния — `600`.

## Быстрый старт

```sh
kos-anon                      # интерактивное меню (TUI) в терминале
kos-anon status               # краткая сводка
kos-anon check                # проверка утечек
kos-anon help                 # полная справка по командам

kos-anon proxy on             # SOCKS5 127.0.0.1:9050 для приложений (Tor)
kos-anon dns doh cloudflare   # переключить resolv.conf на 1.1.1.1 / 1.0.0.1
kos-anon killswitch on        # запретить исходящий трафик, кроме Tor/прокси/DNS
kos-anon mac randomize eth0   # случайный MAC
kos-anon hostname randomize   # случайный hostname
kos-anon clean --browser      # очистить историю, /tmp, логи, кэш браузера

kos-passgen -l 24 -s -e       # пароль 24 символа со спецсимволами + энтропия
kos-passgen -p -w 8 -e        # парольная фраза из 8 слов (~64 бита)
kos-vault init                # создать зашифрованный контейнер
kos-vault add github          # добавить секрет (ввод скрыт)
kos-vault get github
kos-wipe secret.txt           # затереть и удалить файл
```

## kos-anon: команды

### Статус и проверки

- `kos-anon status` — Tor, прокси, DNS, IPv6, MAC, hostname, kill switch.
- `kos-anon check` — проверка утечек: Tor (если запущен), прокси, внешний IP,
  DNS (10.0.2.3, DoH, сравнение ответов), IPv6, MAC/hostname, kill switch.
  WebRTC из командной строки не проверяется — откройте тест WebRTC в браузере
  при включённом прокси/Tor (kOSb уже запускается с
  `--force-webrtc-ip-handling-policy=default_public_interface_only`).

### Tor

- `kos-anon tor status|start|stop|restart|check`.
- **Пакет `tor` не входит в образ по умолчанию** (см. раздел «Пакеты»).
  Без него `kos-anon tor status/start` честно сообщают «tor не установлен»,
  а не имитируют работу. Для приложений можно указать внешний SOCKS5-прокси:
  `kos-anon proxy on 127.0.0.1:1080`.
- Если `tor` установлен, `kos-anon tor start` запускает его с
  `/etc/kos/anonymity/torrc`, лог пишется в `/run/kos/tor.log`, pid — в
  `$STATE_DIR/tor.pid`. Если `/persist/tor` недоступен для записи,
  DataDirectory переносится в `$STATE_DIR/tor-data`. При наличии пользователя
  `tor` Tor запускается с `--User tor` (это позволяет kill switch разрешать
  трафик только этому пользователю).
- `kos-anon tor check` запрашивает `https://check.torproject.org/api/ip`
  через `--socks5-hostname 127.0.0.1:9050` и показывает `IsTor`.
- Tor требует работающей сети и времени на построение цепи; при блокировках
  используйте мосты в `torrc` (`UseBridges`, `Bridge obfs4 ...`).

### Прокси для приложений

- `kos-anon proxy on [ХОСТ:ПОРТ]` (по умолчанию `127.0.0.1:9050`, Tor;
  поддерживаются схемы `socks5h://`, `socks5://`, `http://`, `https://`).
  Создаёт:
  - `/etc/kos/anonymity/proxy.env` — `ALL_PROXY`, `HTTP_PROXY`, `HTTPS_PROXY`
    (в верхнем и нижнем регистре) с `socks5h://` (удалённое разрешение DNS,
    без DNS-утечки) и `NO_PROXY=localhost,127.0.0.1,::1`;
  - `/etc/kos/anonymity/proxychains.conf` — конфиг proxychains-ng; если
    proxychains установлен, обновляется и системный конфиг
    (`/etc/proxychains.conf` или `/etc/proxychains/proxychains.conf`) с
    резервной копией в `$STATE_DIR/proxychains.orig.*`;
  - `/etc/chromium/policies/managed/kos-anon-proxy.json` — политика Chromium
    `fixed_servers` с `socks5://ХОСТ:ПОРТ` (если есть права root; применяется
    после перезапуска браузера; `kos-anon proxy off` удаляет файл).
- Подключение переменных в текущей оболочке:
  `. /etc/kos/anonymity/proxy.env` или `eval "$(kos-anon proxy env)"`.
- `kos-anon proxy off` удаляет `proxy.env`, `proxychains.conf`, политику
  Chromium и восстанавливает системные конфиги proxychains. В уже открытой
  оболочке переменные нужно снять вручную:
  `unset ALL_PROXY all_proxy HTTP_PROXY http_proxy HTTPS_PROXY https_proxy`.
- Не все программы слушают переменные прокси. Для них используйте proxychains
  (если установлен) или флаги приложения, например для Chromium:
  `--proxy-server="socks5://127.0.0.1:9050"`. kOSb запускается через
  `kos-browser`; его DoH-настройки живут отдельно (`/etc/kosb/doh.conf`).

### DNS

- `kos-anon dns status` — текущие nameserver, провайдер, наличие локального
  DoH/DoT-демона, сохранённый для повторного применения провайдер.
- `kos-anon dns doh [cloudflare|quad9|google|adguard|IP...]` — сохраняет
  резервную копию `/etc/resolv.conf` в `$STATE_DIR/resolv.conf.orig` и пишет
  `nameserver` выбранного провайдера:
  - cloudflare — `1.1.1.1 1.0.0.1`, DoH `https://cloudflare-dns.com/dns-query`,
    DoT `one.one.one.one`;
  - quad9 — `9.9.9.9 149.112.112.112`, DoH `https://dns.quad9.net/dns-query`,
    DoT `dns.quad9.net`;
  - google — `8.8.8.8 8.8.4.4`, DoH `https://dns.google/dns-query`,
    DoT `dns.google`;
  - adguard — `94.140.14.14 94.140.15.15`,
    DoH `https://dns.adguard-dns.com/dns-query`, DoT `dns.adguard-dns.com`.
  Файл получает права `644`, чтобы резолвером могли пользоваться все
  программы. Сохранённый провайдер записывается в `$STATE_DIR/dns.provider`.
- `kos-anon dns apply` — повторно применить сохранённого провайдера
  (например, после перезагрузки, когда DHCP снова прописал 10.0.2.3).
- `kos-anon dns restore` — восстановить исходный `resolv.conf` из копии; если
  копии нет и обнаружена сеть QEMU (`10.0.2.0/24`), записывается `10.0.2.3`.
- `kos-anon dns leak` — проверка утечек DNS.

**Ограничения DNS (важно):**

1. musl (libc в Alpine/kOS) не умеет DoH/DoT сам по себе. `kos-anon dns doh`
   переключает системный резолвер на **обычный DNS (порт 53)** к IP-адресам
   DoH/DoT-провайдера — это защищает от DNS вашего DHCP, но не шифрует
   запросы. Для реального шифрования нужен локальный DoH/DoT-демон
   (`dnscrypt-proxy`, `stubby`, `dnsproxy`, `cloudflared`) или DoH внутри
   приложения (в kOSb DoH уже настроен через `/etc/kosb/doh.conf`).
2. **QEMU slirp**: пользовательская сеть QEMU перехватывает DNS-запросы на
   порт 53 и пересылает их резолверу хоста, даже если в `resolv.conf` указан
   `1.1.1.1`. Поэтому в QEMU смена nameserver не гарантирует обход DNS хоста;
   `kos-anon check` честно предупреждает об этом. Реальный обход — DoH/DoT в
   приложении/демоне.
3. `resolv.conf` в live-системе живёт в RAM и сбрасывается при перезагрузке;
   DHCP в `rootfs/init` (`udhcpc -b -q`) может перезаписать файл при получении
   аренды. IP-адрес и маршруты при этом не ломаются — меняется только DNS.
   После перезагрузки выполните `kos-anon dns apply`.
4. Проверка `dns leak` сравнивает ответы системного резолвера и `1.1.1.1`
   (через `dig`/`nslookup`), проверяет наличие `10.0.2.3` и доступность DoH
   через `curl --resolve` (без системного DNS). Полноценный тест утечек DNS
   возможен только через внешний сервис/браузер.

### Kill switch

- `kos-anon killswitch on|off|status`.
- Использует `iptables` (IPv4 и, если доступен, `ip6tables`) или `nftables`.
  Без root или без работающих iptables/nftables — честный отказ, правила не
  применяются.
- Правила iptables (цепочка `KOS_ANON` в `OUTPUT`): разрешены loopback,
  установленные/связанные соединения, DHCP (UDP 67), DNS к текущим
  резолверам из `resolv.conf`, трафик пользователя `tor` (если он есть) или
  порты Tor `443/9001/9030` (если `tor` установлен, но отдельного
  пользователя нет), остальное — `DROP`.
- Если `tor` не установлен, блокируется весь исходящий трафик в интернет,
  кроме DNS и DHCP. Это ожидаемое поведение: сначала настройте прокси/Tor.
- Ограничения: DNS-запросы к резолверам разрешены (это потенциальная утечка;
  используйте `dns doh`/DoH-клиенты); при отсутствии пользователя `tor`
  исключение для портов 443/9001/9030 позволяет приложениям обойти фильтр по
  443; `nftables`-режим создаёт `table inet kos_anon` с `policy drop` и
  покрывает IPv4/IPv6. Правила живут в памяти до перезагрузки.
- `kos-anon killswitch off` снимает цепочку/таблицу. При проблемах с сетью
  перезагрузка также сбрасывает правила.

### MAC и hostname

- `kos-anon mac status [ИНТЕРФЕЙС]` — текущий MAC и сохранённый исходный
  (по умолчанию `eth0`, иначе первый не-loopback интерфейс).
- `kos-anon mac randomize [ИНТЕРФЕЙС]` — сохраняет исходный MAC в
  `$STATE_DIR/mac.state` (600), генерирует локально управляемый одноадресный
  MAC `02:xx:xx:xx:xx:xx`, опускает интерфейс, меняет адрес и поднимает его
  (`ip link set dev ... down/address/up`). В QEMU с e1000 это работает; для
  реального DHCP обновите аренду (`udhcpc -i eth0 -n -q`).
- `kos-anon mac restore [ИНТЕРФЕЙС]` — возвращает исходный MAC.
- `kos-anon hostname status|randomize|restore` — меняет hostname на
  `kos-XXXXXX`, пишет `/etc/hostname` (644), сохраняет исходный в
  `$STATE_DIR/hostname.orig` (600) и восстанавливает его.
- MAC/hostname в live-системе сбрасываются при перезагрузке (rootfs в RAM),
  но сохранённое состояние в `/persist/kos-anon` остаётся для `restore`.
- Смена MAC не делает вас невидимым: в QEMU NAT трафик всё равно выходит
  через хост, а сайты видят IP, cookies и отпечаток браузера.

### Очистка следов

- `kos-anon clean [--browser] [--free] [--all] [--yes] [--max-mb N] [--seconds N]`
  - по умолчанию (после подтверждения) очищает историю shell, `/tmp`,
    `/run/kos/*.log`;
  - `--browser` — дополнительно кэши Chromium/kOSb (только после отдельного
    подтверждения; профиль, закладки, cookies и пароли не трогаются);
  - `--free` — затирает свободное место через `kos-wipe --free` (по
    умолчанию `/persist`, лимит 64 МиБ и 15 секунд, не более 80% свободного
    места);
  - `--yes` — без интерактивных подтверждений (для скриптов).
- Без `kos-wipe` kos-anon выполнит обычную очистку истории/`/tmp`/логов без
  затирания и честно предупредит об этом.

## kos-wipe

```sh
kos-wipe secret.txt                 # случайные блоки + нули, затем удаление
kos-wipe -p 3 file1 file2           # 3 прохода (последний — нули)
kos-wipe --free [КАТАЛОГ]           # затереть свободное место (по подтверждению)
kos-wipe --free --max-mb 32 --seconds 10 --yes
kos-wipe --caches                   # история shell, /tmp, /run/kos/*.log
kos-wipe --caches --browser         # + кэши Chromium/kOSb (с подтверждением)
```

- Файл перезаписывается случайными блоками (`/dev/urandom`) и последним
  проходом нулями (`/dev/zero`) с `conv=notrunc`, затем обнуляется и
  удаляется. Символические ссылки только удаляются (цель не затрагивается),
  каталоги не затираются.
- Если перезапись не удалась (например, ФС только для чтения), файл **не
  удаляется** и выводится ошибка.
- `--free` пишет случайные мегабайты во временный файл на выбранном разделе
  (по умолчанию `/persist`, если он доступен для записи), ограничивая объём
  `--max-mb` (по умолчанию 64) и время `--seconds` (по умолчанию 15), а также
  80% свободного места. Это защищает диск QEMU от заполнения. Для tmpfs/ramfs
  выводится предупреждение, что затирается ОЗУ, а не физический носитель.
- `--caches` очищает `~/.ash_history`, `~/.sh_history`, `~/.bash_history`,
  `~/.zsh_history`, `~/.zhistory`, `~/.lesshst`, `~/.wget-hsts`,
  `~/.python_history`, содержимое `/tmp` и `/run/kos/*.log`. В kOS `/tmp` —
  это tmpfs (см. `rootfs/init`), поэтому его очистка не стирает диск.
- `--browser` удаляет только каталоги кэша: `~/.config/kosb/Default/Cache`,
  `Code Cache`, `GPUCache`, `Service Worker/CacheStorage`, `~/.cache/chromium`,
  `~/.config/chromium/Default/{Cache,Code Cache,GPUCache}`. Профиль kOSb
  (`/root/.config/kosb`) целиком не удаляется.
- **Ограничение**: на SSD, CoW-ФС (btrfs), журналируемых ФС (ext4 с журналом),
  vfat и в виртуальных дисках QEMU перезапись не гарантирует физического
  уничтожения старых блоков. Для секретов используйте шифрование (`kos-vault`).

## kos-vault

```sh
kos-vault init                      # создать контейнер (пароль дважды)
kos-vault add github                # значение скрыто с терминала или из stdin
printf 'секрет\n' | KOS_VAULT_PASSWORD='...' kos-vault add test
kos-vault get github
kos-vault list
kos-vault remove github
kos-vault change-pass
kos-vault status
kos-vault --vault /path/file.enc list
```

- Путь по умолчанию: `/persist/kos-vault.enc`, если `/persist` доступен для
  записи, иначе `~/.kos-vault` (переопределяется `--vault FILE` или
  `KOS_VAULT_FILE`). Права контейнера — `600`, каталог состояния — `700`.
- Шифрование: `openssl enc -aes-256-cbc -pbkdf2 -iter 120000 -md sha256 -salt`
  (случайная соль, PBKDF2-HMAC-SHA256). Внутри — заголовок `KOSVAULT1` и
  строки `имя:base64(значение)`. Неверный пароль определяется по ошибке
  расшифровки и проверке заголовка.
- Пароль не передаётся аргументом командной строки и не логируется; при вводе
  с терминала эхо отключается (`stty -echo`). Для скриптов предусмотрены
  `KOS_VAULT_PASSWORD` и `KOS_VAULT_NEW_PASSWORD`, но они менее безопасны
  (видны процессам того же пользователя/root). Значение, переданное
  аргументом `add ИМЯ ЗНАЧЕНИЕ`, видно в `ps` — выводится предупреждение.
- Записи шифруются целиком, включая имена. `list` требует пароль.
- Изменения атомарны: временный файл в каталоге контейнера, `chmod 600`,
  `mv`. Временный файл с открытым текстом создаётся в каталоге `700` и
  затирается нулями перед удалением.
- **Забытый пароль восстановить невозможно.** Резервную копию контейнера
  храните отдельно от пароля. Контейнер не защищает от вредоносного ПО и
  root-доступа на уже разблокированной системе.

## kos-passgen

```sh
kos-passgen                       # 20 символов: буквы + цифры
kos-passgen -l 32 -s -e           # 32 символа + спецсимволы + энтропия
kos-passgen -n 5 -l 16            # 5 паролей
kos-passgen --no-ambiguous -l 24  # без 0 O o 1 l I
kos-passgen -p -w 8 -e            # фраза из 8 слов (256 слов = 8 бит/слово)
kos-passgen -p -w 10 --number -d '_'
```

- Случайность: `/dev/urandom` через `od` (fallback `openssl rand`), выбор
  символов — rejection sampling без смещения.
- Пароль всегда содержит строчную, заглавную букву и цифру; с `-s` — ещё и
  спецсимвол. Длина 4..256, количество 1..100.
- Парольная фраза: встроенный список из 256 русских слов (8 бит на слово),
  3..16 слов, разделитель `-d`, опционально случайное число `0000..9999`.
- Оценка энтропии (`-e`) выводится в stderr; при энтропии < 60 бит выводится
  предупреждение. Для важных аккаунтов рекомендуется ≥ 80 бит.
- Пароли никуда не сохраняются и не логируются; вывод — только в stdout.

## Проверка утечек: что реально проверяется

- **Tor**: `check.torproject.org/api/ip` через SOCKS5 (если Tor установлен и
  запущен). Без Tor — честное «не установлен».
- **Внешний IP**: `api.ipify.org` / `ifconfig.me/ip` через `curl`. В QEMU NAT
  это IP хоста/провайдера — он не скрыт; локальный адрес гостя обычно
  `10.0.2.15`. Если Tor запущен, прямой запрос не выполняется, чтобы не
  светить реальный IP.
- **DNS**: резолверы из `resolv.conf`, признак `10.0.2.3`, доступность DoH
  (`curl --resolve` к DoH-эндпоинту), сравнение ответов системного резолвера
  и `1.1.1.1` (`dig`/`nslookup`).
- **IPv6**: глобальные адреса через `ip -6 addr` или `/proc/net/if_inet6`.
- **WebRTC**: из CLI не проверяется; тестируйте в браузере при включённом
  прокси/Tor.
- **MAC/hostname/kill switch**: текущее состояние и сохранённые значения.

Для офлайн-проверки (без сети) можно задать `KOS_ANON_OFFLINE=1` — сетевые
запросы будут пропущены с честной пометкой.

## Ограничения QEMU и live-системы

- Сеть QEMU user-mode (slirp): шлюз `10.0.2.2`, DNS `10.0.2.3`, адрес гостя
  обычно `10.0.2.15`, сеть `10.0.2.0/24`. Внешний IP — IP хоста.
- DNS на порт 53 в slirp пересылается резолверу хоста, даже если указан
  `1.1.1.1`. Это ограничение QEMU, а не kos-anon; для реального шифрования
  используйте DoH/DoT в приложении/демоне.
- Корневая ФС — initramfs в RAM: изменения `/etc/resolv.conf`, `/etc/hostname`,
  MAC и iptables/nftables сбрасываются при перезагрузке. `/persist` (vfat)
  сохраняется; kos-anon хранит там резервные копии и сохранённые настройки.
- `/tmp` — tmpfs; очистка `/tmp` не затирает физический диск.
- MAC-рандомизация работает на e1000/virtio (через `ip link`), но не меняет
  тот факт, что трафик выходит через NAT хоста.
- Анонимность не абсолютна: анализ трафика, размеры пакетов, время, cookies,
  отпечаток браузера и вход в аккаунты раскрывают пользователя.

## Права и безопасность

- Скрипты используют `umask 077`; чувствительные файлы (`kos-vault`,
  `$STATE_DIR/*`) — `600`; каталог состояния — `700`.
- Пароли не логируются, не передаются в аргументах (кроме явного
  предупреждённого случая `kos-vault add ИМЯ ЗНАЧЕНИЕ`), не попадают в
  историю shell.
- В коде нет реальных секретов, ключей и паролей.
- Скрипты написаны на `busybox sh` (POSIX sh), без падений при отсутствии
  утилит: каждая команда проверяет наличие инструментов и честно сообщает о
  недоступности.
- Запуск mutating-команд (`mac`, `hostname`, `killswitch`, `dns`, `tor start`)
  требует root; без него выводится понятная ошибка.

## Пакеты: что есть и чего не хватает

В образе (согласно `build/apkfetch.py`, `ROOTS`) уже есть: `busybox`,
`openssl`, `curl`, `wget`, `iptables`, `nftables`, `iproute2`, `net-tools`,
`bind-tools` (`dig`/`nslookup`), `netcat-openbsd`, `socat`, `coreutils`,
`util-linux`, `procps-ng`, `base64`, `awk`, `sed`, `grep`, `findutils`,
`python3`, `bash`, `dialog` и др.

**Не входят в образ** (поэтому соответствующие функции работают в честном
режиме «недоступно», пока пакеты не добавлены в `build/apkfetch.py`):

| Пакет | Что даёт |
| --- | --- |
| `tor` | реальный запуск Tor (`kos-anon tor start/stop/check`), SOCKS5 127.0.0.1:9050 |
| `proxychains-ng` | прозрачное проксирование произвольных программ через proxychains |
| `dnscrypt-proxy` (или `stubby`, `dnsproxy`, `cloudflared`) | системный DoH/DoT-резолвер на 127.0.0.1 (сейчас `kos-anon` только пишет IP провайдера в `resolv.conf` и сообщает об отсутствии демона) |
| `gnupg` (опционально) | альтернатива openssl для kos-vault; `kos-vault` использует openssl, который уже есть |
| `torsocks` (опционально) | обёртка для приложений через Tor |

Без `tor` режим Tor недоступен, но `proxy on` с внешним SOCKS5-прокси,
`proxychains.conf`, `proxy.env`, политика Chromium и kill switch работают.
Без `dnscrypt-proxy`/`stubby` системный DNS остаётся обычным DNS:53 (см.
ограничения выше); DoH в kOSb настраивается отдельно через `/etc/kosb/doh.conf`.
`openssl`, `curl`, `iptables`/`nftables`, `iproute2` уже присутствуют, поэтому
`kos-vault`, `kos-passgen`, `kos-wipe`, `kos-anon` не требуют новых пакетов
для базовых функций.

## Проверка вручную

```sh
sh -n /usr/bin/kos-anon && sh -n /usr/bin/kos-vault && \
sh -n /usr/bin/kos-wipe && sh -n /usr/bin/kos-passgen

kos-anon status
kos-anon help
kos-passgen -l 24 -s -e
kos-passgen -p -w 8 -e
kos-vault --vault /tmp/test-vault init
kos-vault --vault /tmp/test-vault add demo
kos-vault --vault /tmp/test-vault list
kos-vault --vault /tmp/test-vault get demo
kos-vault --vault /tmp/test-vault remove demo
kos-wipe /tmp/test-file
kos-wipe --free --max-mb 8 --seconds 5
```

## Законность и ответственность

Инструменты созданы для защиты собственных данных и приватности. Не
используйте их для несанкционированного доступа, слежки, обхода закона или
причинения вреда. Ответственность за использование лежит на пользователе.
Анонимность не абсолютна — не полагайтесь на неё как на единственную защиту.
