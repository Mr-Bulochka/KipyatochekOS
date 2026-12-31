#!/usr/bin/env bash
# Сборка kos-snake под kOS (Rust, musl + системные SDL2/SDL2_ttf).
# Результат по умолчанию кладётся в rootfs-gfx/usr/bin/kos-snake.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="${1:-$root/rootfs-gfx/usr/bin/kos-snake}"
script="$here/build-snake.py"

# В Git Bash (MSYS) Python может не понять POSIX-путь вида /d/...
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        if command -v cygpath >/dev/null 2>&1; then
            out="$(cygpath -w "$out")"
            script="$(cygpath -w "$script")"
        fi
        ;;
esac

py="${PYTHON:-}"
if [ -z "$py" ]; then
    if command -v python3 >/dev/null 2>&1 && python3 -c 'import sys' >/dev/null 2>&1; then
        py=python3
    else
        py=python
    fi
fi
"$py" "$script" "$out"
