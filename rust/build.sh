#!/usr/bin/env bash
# Сборка статического kos-fetch под kOS (x86_64-unknown-linux-musl).
# Результат по умолчанию кладётся в rootfs-gfx/usr/bin/kos-fetch.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
src="$here/kos-fetch/src/main.rs"
out="${1:-$root/rootfs-gfx/usr/bin/kos-fetch}"

rustc="${RUSTC:-$HOME/.cargo/bin/rustc}"
[ -x "$rustc" ] || rustc="rustc"

"$rustc" --edition 2021 \
    --target x86_64-unknown-linux-musl \
    -C linker=rust-lld \
    -C link-self-contained=yes \
    -C opt-level=s \
    -C strip=symbols \
    -C panic=abort \
    -C codegen-units=1 \
    "$src" -o "$out"

echo "built $out ($(wc -c < "$out") bytes)"
