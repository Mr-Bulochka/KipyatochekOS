#!/bin/sh
# ==============================================================================
# kOS — сборка Doom (doomgeneric + SDL2) под x86_64-linux-musl через zig cc
# ==============================================================================
# Запуск из git bash или Linux:
#   sh games/doom/build.sh
#
# Что нужно:
#   - zig (в PATH, в переменной ZIG или в ~/.capy/work/zig/zig-*/zig[.exe]);
#   - apk-пакеты sdl2 и sdl2_mixer в build/pkgs (их качает build/apkfetch.py).
#     Если их нет, скрипт скачает пакеты с зеркала Alpine в games/doom/.cache.
#
# Результат: rootfs-gfx/usr/bin/doom (ELF x86_64, musl, динамически к SDL2).
# ==============================================================================
set -e

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
CACHE="$HERE/.cache"
OUT="$ROOT/rootfs-gfx/usr/bin/doom"

# zig — нативный бинарник: в Windows (git bash) ему нужны пути вида C:/...
winpath() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s' "$1"
    fi
}

# --- zig ----------------------------------------------------------------------
if [ -n "$ZIG" ]; then
    :
elif command -v zig >/dev/null 2>&1; then
    ZIG=$(command -v zig)
else
    for z in "$HOME"/.capy/work/zig/zig-*/zig.exe "$HOME"/.capy/work/zig/zig-*/zig; do
        [ -x "$z" ] && ZIG="$z" && break
    done
fi
[ -n "$ZIG" ] || { echo "zig не найден: положи его в ~/.capy/work/zig или задай ZIG=..." >&2; exit 1; }
echo "[doom] zig: $ZIG"

# --- SDL2: заголовки уже в sdl2/include, библиотеки берём из apk --------------
extract_apk() {
    pkg="$1"
    dest="$CACHE/$pkg"
    [ -d "$dest/usr/lib" ] && return 0
    apk=$(ls "$ROOT"/build/pkgs/"$pkg"-[0-9]*.apk 2>/dev/null | head -n 1)
    if [ -z "$apk" ]; then
        echo "[doom] нет build/pkgs/$pkg-*.apk — качаю с зеркала Alpine" >&2
        mkdir -p "$CACHE"
        apk="$CACHE/$pkg.apk"
        case "$pkg" in
            sdl2)       url="https://dl-cdn.alpinelinux.org/alpine/v3.24/community/x86_64/sdl2-2.32.10-r0.apk" ;;
            sdl2_mixer) url="https://dl-cdn.alpinelinux.org/alpine/v3.24/community/x86_64/sdl2_mixer-2.8.2-r0.apk" ;;
        esac
        curl -fsSL -o "$apk" "$url"
    fi
    mkdir -p "$dest"
    tar -xzf "$apk" -C "$dest" 2>/dev/null || true
}

extract_apk sdl2
extract_apk sdl2_mixer

SDL2_LIB=$(ls "$CACHE"/sdl2/usr/lib/libSDL2-2.0.so.0.* 2>/dev/null | head -n 1)
MIXER_LIB=$(ls "$CACHE"/sdl2_mixer/usr/lib/libSDL2_mixer-2.0.so.0.* 2>/dev/null | head -n 1)
[ -n "$SDL2_LIB" ] || { echo "не нашёл libSDL2-2.0.so.0 в $CACHE/sdl2" >&2; exit 1; }
[ -n "$MIXER_LIB" ] || { echo "не нашёл libSDL2_mixer-2.0.so.0 в $CACHE/sdl2_mixer" >&2; exit 1; }

# --- исходники doomgeneric ----------------------------------------------------
SRC_NAMES="dummy.c am_map.c doomdef.c doomstat.c dstrings.c d_event.c d_items.c
d_iwad.c d_loop.c d_main.c d_mode.c d_net.c f_finale.c f_wipe.c g_game.c hu_lib.c
hu_stuff.c info.c i_cdmus.c i_endoom.c i_joystick.c i_scale.c i_sound.c i_system.c
i_timer.c memio.c m_argv.c m_bbox.c m_cheat.c m_config.c m_controls.c m_fixed.c
m_menu.c m_misc.c m_random.c p_ceilng.c p_doors.c p_enemy.c p_floor.c p_inter.c
p_lights.c p_map.c p_maputl.c p_mobj.c p_plats.c p_pspr.c p_saveg.c p_setup.c
p_sight.c p_spec.c p_switch.c p_telept.c p_tick.c p_user.c r_bsp.c r_data.c
r_draw.c r_main.c r_plane.c r_segs.c r_sky.c r_things.c sha1.c sounds.c
statdump.c st_lib.c st_stuff.c s_sound.c tables.c v_video.c wi_stuff.c
w_checksum.c w_file.c w_main.c w_wad.c z_zone.c w_file_stdc.c i_input.c i_video.c
doomgeneric.c doomgeneric_sdl.c mus2mid.c i_sdlmusic.c i_sdlsound.c"

HERE_W=$(winpath "$HERE")
SRCS=""
for f in $SRC_NAMES; do
    SRCS="$SRCS $HERE_W/doomgeneric/$f"
done

echo "[doom] компилирую doomgeneric (x86_64-linux-musl)..."
mkdir -p "$(dirname "$OUT")"
# shellcheck disable=SC2086
"$(winpath "$ZIG")" cc -target x86_64-linux-musl -DFEATURE_SOUND -O2 -s \
    -I "$HERE_W/sdl2/include/SDL2" -I "$HERE_W/doomgeneric" \
    $SRCS "$(winpath "$SDL2_LIB")" "$(winpath "$MIXER_LIB")" -lm \
    -o "$(winpath "$OUT")"

echo "[doom] готово: $OUT ($(wc -c < "$OUT") байт)"
