# kOS — сборка Doom (doomgeneric + SDL2) под x86_64-linux-musl через zig cc
# Запуск: powershell -ExecutionPolicy Bypass -File games\doom\build.ps1
# Результат: rootfs-gfx\usr\bin\doom
$ErrorActionPreference = "Stop"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent (Split-Path -Parent $here)
$cache = Join-Path $here '.cache'
$out = Join-Path $root 'rootfs-gfx\usr\bin\doom'

# --- zig ----------------------------------------------------------------------
$zig = $env:ZIG
if (-not $zig) {
    $cmd = Get-Command zig -ErrorAction SilentlyContinue
    if ($cmd) { $zig = $cmd.Source }
}
if (-not $zig) {
    $zigDir = Join-Path $env:USERPROFILE '.capy\work\zig'
    if (Test-Path $zigDir) {
        $found = Get-ChildItem $zigDir -Recurse -Filter 'zig.exe' -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($found) { $zig = $found.FullName }
    }
}
if (-not $zig) { throw "zig не найден: положи его в ~/.capy/work/zig или задай ZIG=..." }
Write-Host "[doom] zig: $zig"

# --- SDL2: библиотеки из apk-пакетов -----------------------------------------
function Extract-Apk([string]$pkg) {
    $dest = Join-Path $cache $pkg
    if (Test-Path (Join-Path $dest 'usr\lib')) { return }
    $apk = Get-ChildItem (Join-Path $root "build\pkgs") -Filter "$pkg-*.apk" -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $apk) { throw "нет build/pkgs/$pkg-*.apk — запусти python build\apkfetch.py" }
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    & tar.exe -xzf $apk.FullName -C $dest 2>$null
}

Extract-Apk 'sdl2'
Extract-Apk 'sdl2_mixer'

$sdl2Lib = Get-ChildItem (Join-Path $cache 'sdl2\usr\lib') -Filter 'libSDL2-2.0.so.0.*' |
    Select-Object -First 1 -ExpandProperty FullName
$mixerLib = Get-ChildItem (Join-Path $cache 'sdl2_mixer\usr\lib') -Filter 'libSDL2_mixer-2.0.so.0.*' |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $sdl2Lib -or -not $mixerLib) { throw "не нашёл библиотеки SDL2 в $cache" }

# --- исходники doomgeneric ----------------------------------------------------
$srcNames = @(
    'dummy.c','am_map.c','doomdef.c','doomstat.c','dstrings.c','d_event.c','d_items.c',
    'd_iwad.c','d_loop.c','d_main.c','d_mode.c','d_net.c','f_finale.c','f_wipe.c',
    'g_game.c','hu_lib.c','hu_stuff.c','info.c','i_cdmus.c','i_endoom.c','i_joystick.c',
    'i_scale.c','i_sound.c','i_system.c','i_timer.c','memio.c','m_argv.c','m_bbox.c',
    'm_cheat.c','m_config.c','m_controls.c','m_fixed.c','m_menu.c','m_misc.c',
    'm_random.c','p_ceilng.c','p_doors.c','p_enemy.c','p_floor.c','p_inter.c',
    'p_lights.c','p_map.c','p_maputl.c','p_mobj.c','p_plats.c','p_pspr.c','p_saveg.c',
    'p_setup.c','p_sight.c','p_spec.c','p_switch.c','p_telept.c','p_tick.c','p_user.c',
    'r_bsp.c','r_data.c','r_draw.c','r_main.c','r_plane.c','r_segs.c','r_sky.c',
    'r_things.c','sha1.c','sounds.c','statdump.c','st_lib.c','st_stuff.c','s_sound.c',
    'tables.c','v_video.c','wi_stuff.c','w_checksum.c','w_file.c','w_main.c','w_wad.c',
    'z_zone.c','w_file_stdc.c','i_input.c','i_video.c','doomgeneric.c',
    'doomgeneric_sdl.c','mus2mid.c','i_sdlmusic.c','i_sdlsound.c'
)
$srcs = $srcNames | ForEach-Object { Join-Path $here "doomgeneric\$_" }

Write-Host "[doom] компилирую doomgeneric (x86_64-linux-musl)..."
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out) | Out-Null
& $zig cc -target x86_64-linux-musl -DFEATURE_SOUND -O2 -s `
    -I (Join-Path $here 'sdl2\include\SDL2') -I (Join-Path $here 'doomgeneric') `
    @srcs $sdl2Lib $mixerLib -lm -o $out
if ($LASTEXITCODE -ne 0) { throw "zig cc failed" }

Write-Host "[doom] готово: $out ($((Get-Item $out).Length) байт)" -ForegroundColor Green
