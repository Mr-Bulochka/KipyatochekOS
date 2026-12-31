#!/usr/bin/env bash
# Юнит-тесты Rust-приложений (на хосте) и проверки сборочных скриптов.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
cd "$root"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

exe=""
win=""
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        exe=".exe"
        win=1
        ;;
esac

native_path() {
    if [ -n "$win" ] && command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s\n' "$1"
    fi
}

rustc_bin="${RUSTC:-}"
if [ -z "$rustc_bin" ]; then
    if [ -x "$HOME/.cargo/bin/rustc" ]; then
        rustc_bin="$HOME/.cargo/bin/rustc"
    else
        rustc_bin="rustc"
    fi
fi

for app in kos-fetch kos-snake kos-cal kos-menu kos-desktop kos-settings; do
    out="$(native_path "$tmp/$app-tests$exe")"
    "$rustc_bin" --edition 2021 --test "rust/$app/src/main.rs" -o "$out"
    "$out"
done

py="${PYTHON:-}"
if [ -z "$py" ]; then
    if command -v python3 >/dev/null 2>&1 && python3 -c 'import sys' >/dev/null 2>&1; then
        py=python3
    else
        py=python
    fi
fi
"$py" rust/test_build_scripts.py
