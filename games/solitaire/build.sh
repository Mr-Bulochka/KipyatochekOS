#!/usr/bin/env bash
# ==============================================================================
# kOS «Косынка» — сборка бинарника под x86_64-unknown-linux-musl
# ==============================================================================
# Результат: rootfs-gfx/usr/bin/kos-solitaire (динамически линкуется с musl
# и libSDL2-2.0.so.0 из пакета sdl2).
# ==============================================================================
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="${1:-$root/rootfs-gfx/usr/bin/kos-solitaire}"

# Windows-питон не понимает пути Git Bash (/c/...), поэтому при необходимости
# переводим путь скрипта в Windows-вид.
win_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -w "$1"
    else
        printf '%s' "$1"
    fi
}

# Пакеты Alpine (sdl2, musl) должны быть в build/pkgs.
if ! ls "$root"/build/pkgs/sdl2-*.apk >/dev/null 2>&1 || ! ls "$root"/build/pkgs/musl-*.apk >/dev/null 2>&1; then
    echo "[kOS] downloading Alpine packages (sdl2)..."
    python "$(win_path "$root/build/apkfetch.py")"
fi

python "$(win_path "$here/link_libs.py")"

rustc="${RUSTC:-$HOME/.cargo/bin/rustc}"
[ -x "$rustc" ] || rustc="rustc"

link_dir="$(win_path "$root/build/cache/sdl2-link")"
src_win="$(win_path "$here/src/main.rs")"
out_win="$(win_path "$out")"

"$rustc" --edition 2021 \
    --target x86_64-unknown-linux-musl \
    -C target-feature=-crt-static \
    -C link-self-contained=yes \
    -C linker=rust-lld \
    -C link-arg=--dynamic-linker=/lib/ld-musl-x86_64.so.1 \
    -C opt-level=s \
    -C strip=symbols \
    -C panic=abort \
    -C codegen-units=1 \
    -L "native=$link_dir" \
    "$src_win" -o "$out_win"

echo "built $out ($(wc -c < "$out") bytes)"
