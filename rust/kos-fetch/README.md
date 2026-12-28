# kos-fetch (Rust)

Порт `rootfs-gfx/usr/bin/kos-fetch` с shell на Rust. Печатает в окне `foot`
(`app_id=kos-fetch`) заголовок, ASCII-чашку из `/etc/kos/ascii/cup-mini.txt`
и пары «подпись — значение»: OS, Kernel, Uptime, Packages, Shell, Resolution,
DE, WM, Theme, Icons, Font. В конце, как и прежний скрипт, делает
`exec /bin/sh` с `KOS_KEEP=1`, поэтому окно остаётся интерактивным.
Цвета и строка `Theme:` читаются из `/run/kos/theme.env` при старте;
при смене темы `kos-daynight` перезапускает окно fetch, чтобы оно
показало новую фазу.

Внешних крейтов нет — только стандартная библиотека Rust, поэтому сборка не
зависит от сети.

## Сборка

Нужен Rust с целью `x86_64-unknown-linux-musl` (`rustup target add
x86_64-unknown-linux-musl`).

Linux / Git Bash:

```sh
rust/build.sh
```

Windows PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File build/build-rust.ps1
```

Оба скрипта вызывают:

```sh
rustc --edition 2021 \
    --target x86_64-unknown-linux-musl \
    -C linker=rust-lld \
    -C link-self-contained=yes \
    -C opt-level=s \
    -C strip=symbols \
    -C panic=abort \
    -C codegen-units=1 \
    rust/kos-fetch/src/main.rs -o rootfs-gfx/usr/bin/kos-fetch
```

Получается статический (`static-pie`) ELF без зависимостей от libc в kOS.
После пересборки образ собирается как обычно: `build/build-alpha.ps1`.
