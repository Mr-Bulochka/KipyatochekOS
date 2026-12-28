#!/usr/bin/env bash
# Сборка kos-snake под kOS (Rust, musl + системные SDL2/SDL2_ttf).
# Результат по умолчанию кладётся в rootfs-gfx/usr/bin/kos-snake.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="${1:-$root/rootfs-gfx/usr/bin/kos-snake}"

python3 "$here/build-snake.py" "$out"
