# Findings & Decisions

## Requirements
- Graphical desktop must match the reference one-to-one: dark backdrop, topographic waves, sun, cup with saucer and three steam streams, `kOs` inside the cup, `KipyatochekOS` signature and quote, fetch and sys windows, sidebar, top bar, dock and status card.
- Only warm colors: coffee background, cream text, terracotta/amber accents; no orange or cold mint/blue-green.
- Environment must remain functional (Sway, Waybar, foot, wbg, Chromium/kOSb and existing scripts).
- Work autonomously without stopping for questions; user is away.
- Latest directive: after this point use permanently only subagents and skills; lead acts as manager of agents.

## Research Findings
- Project is not a git repository; changes are not committed.
- Working directory: `D:\Projects\Projects\kOS`; platform Windows, PowerShell.
- Python: `C:\Users\Alex\AppData\Local\Programs\Python\Python312\python.exe`; add to `$env:Path`; set `$env:PYTHONIOENCODING='utf-8'`.
- Build: `powershell -NoProfile -ExecutionPolicy Bypass -File .\build\build-alpha.ps1` (~several minutes, image ~441 MB, output `build/out/kOS-alpha-initramfs.cpio.gz`).
- QEMU test: `& .\build\graphical-test.ps1 -ShotAt @(100,112) -Name gfxNN`; menu via `-Keys @('92:alt-spc')`; boot takes 55-85 s; earlier screenshots can be black.
- Sway accepts `seat - cursor set X Y` to warp pointer.
- Waybar `image`/gdk-pixbuf PNG should not be used (panel crashes); logo is text/Pango only; `wbg -s /etc/kos/wallpaper.png` is required.
- PowerShell console renders UTF-8 Russian as mojibake; files are valid UTF-8, inspect with read/Python.
- Reference at 1536x1024 scaled to 1280x800: saucer ~212 px, rim ~161 px, name at ~y 402, center ~x 357, steam from ~y 156, rim ~y 275, saucer ~y 377; cup spans x 296-567, y ~200-483 at full reference scale.
- Before the pause, gfx71 images were verified with the readable 34x19 cup: warm palette, tab-style headers, no sidebar hover artifact. gfx72-2 shows the warm opaque menu (`#120c08`).
- A 26x17 cup attempt made `kOs` cramped/unreadable in `build/out/cup-preview.png`; the 35x19 generator variant (34-column art) is the proven readable one.
- Phase 1 agent (ui-designer) tested the 28x17 cup: in 3x zoom and side-by-side comparison with the proven 34x19 crop from gfx71, `k`, `O`, `s` read unambiguously; preview bbox is 234 px wide centered at x=358 (reference ~226 px at x=359.6; old 34x19 was 289 px at x=376.5). Adopted 28x17 without art changes.
- Final cup config after Phase 1: `build/gen_cup.py` emits `cup-big.txt` 28x17 (header updated), `kos-dash` uses `top=5`, `BIAS=7`, `center_file ... 28`, `preview_art.py` uses `top=5` (5*LINE_H), `bias=7`, `y += 2*LINE_H`; `cup-mini.txt` unchanged 21x11. Image on disk (gfx71) still contains the earlier cup until Phase 2 rebuild.
- README was updated for warm palette and screenshots, but links menu screenshot to `gfx71-2.png` although menu was captured in `gfx72-2.png`.
- Audit agent (code-reviewer, read-only) found one real default-visible cold leftover: `rootfs/etc/kos/shrc:17-18` sets `KOS_MINT=169;203;186` (#a9cbba cold mint) and `KOS_MUTE=139;146;152` (#8b9298 cold grey). It is used for the shell prompt in graphical terminal and in the fetch window (`kos-fetch` keeps shell open with `ENV=/etc/kos/shrc`), and gfx71-2 pixels of the prompt are indeed (169,203,186). Fix to terracotta `217;139;95` (#d98b5f) and muted `166;146;126` (#a6927e). File is under `rootfs/etc/kos/shrc` (not `rootfs-gfx`); build-alpha overlays rootfs-gfx after rootfs so editing rootfs/etc/kos/shrc directly is safe.
- Audit secondary findings: `build/gen_ui_assets.py` still generates old palette (`#e2dccc/#34342a/#d97757`) while on-disk `rootfs-gfx/etc/kos/kos-mark.xpm` is already warm; `rootfs-gfx/etc/kos/ascii/kos-logo.txt` accent O is still old `#d97757`; `rootfs-gfx/etc/kos/kos-mark.png` is old palette and unused; Windows dev copies `kosb/start.html` and `kosb/extension/content.js` still old mint palette (runtime copies under `rootfs-gfx/etc/kosb/` are warm). `menu.ini` bg `#120c08` is warm and intentional-looking; `kos-status` is dead swaybar legacy with cold presets; TUI `mint` theme names are intentional TUI presets.
- Audit README status: line 5 still says "тёмно-зелёном мятном TUI-стиле"; line 23 says "тёмная вода"; screenshot section links gfx71-1 (home) and gfx71-2 (ALSO home, not menu) and old cold-era `gfx31-5.png` (kOSb) and `gfx32-2.png` (terminal) screenshots. Final README must point to final warm screenshots, fix palette wording, and either replace/mark legacy cold-era screenshots or remove them.
- `build/preview_art.py:7` comment says line-height 18 px while actual `LINE_H=15`; cosmetic. `kos-fetch:89` prints "Theme: kOS dark" hardcoded; optional wording.
- Because `shrc` lives inside the initramfs, the fix requires another alpha rebuild and fresh QEMU capture before final delivery.
- Phase 2 agent (general) rebuilt `build/out/kOS-alpha-initramfs.cpio.gz` (462,992,811 bytes, 2026-12-27 11:27:26) and captured `build/out/gfx73-1.png`/`gfx73-2.png` (home) and `gfx74-1.png`/`gfx74-2.png` (menu, byte-identical shots). Lead inspected gfx73-2 and gfx74-2: 28x17 cup readable and close to reference, layout/sidebar/fetch/sys/dock/card/menu intact, warm surfaces; the only visible cold element is the mint shell prompt `kOS@desktop ~]$` in fetch.
- Phase 2 quantitative audit: 477 cold pixels (0.0466% of 1280x800) in every screenshot, all clustered at x712–826, y375–389 = the shell prompt line; top colors `#a9cbba` x69, `#93b0a0` x25, `#72887c` x17, etc. Everything else (sidebar, top bar, dock, windows chrome, menu, card, wallpaper) has zero cold pixels. Menu geometry 320x370 at x159–478, y101–470, opaque `#120c08`, identical to gfx72.
- Phase 2 serial logs: 0 sway config/command errors; all placements accepted; `seat - cursor set 1160 650` succeeds; Alt+Space opens `kos-menu` via `kos-menu-toggle` cleanly. Benign noise: Xwayland missing, DRM modifiers unsupported, Waybar GDBus/portal warnings, QEMU interrupt-vector warning.
- Phase 2 build itself regenerated `rootfs-gfx/etc/kos/wallpaper.png`, `cup-big.txt`, `cup-mini.txt`; no source edits by the agent.
- **User correction (governs now):** replace the current centerpiece ASCII cup with the "Cup of coffee" entry from https://texteditor.com/gallery/food/ that is labeled 6 lines, 11 wide. User also pasted two example boiling-cup ASCII variants (11 chars wide, 6 lines with steam) but then directed to use the site's "Cup of coffee" 6 lines, 11 wide. Exact art retrieved: lines `    ( (`, `     ) )`, `  .______.`, `  |      |]`, `  \      /`, `   ` + backtick + `----'` (lengths 7,8,10,11,10,9); source https://texteditor.com/gallery/food/#art-coffee, id coffee, artist TextEditor.com, CC BY 4.0 (attribution required).
- Phase 6 final cup state: `build/gen_cup.py` `COFFEE_ART` emits `cup-big.txt` exact art (61 bytes with final LF; body SHA-256 2f56474a...43eb0b5) and `cup-mini.txt` same art shifted 5 spaces right (91 bytes, lengths 12,13,15,16,15,14; SHA-256 ba4816d2...7f02) for centered display in fetch's 21-col field. `kos-dash`: top=16, BIAS=7, `center_file ... 11`; `preview_art.py`: 16*LINE_H, bias=7. Name/quote vertical positions unchanged.
- Phase 7 final evidence: alpha initramfs 462,993,768 bytes at 2026-12-27 11:57:47 (archive entries verified against disk). Final screenshots: `build/out/gfx77-1.png` and `gfx77-2.png` (home; cup ink bbox 329,300–405,382, 77x83 px; name ink bbox 302,421–416,433 center x359, cup center x367 ≈1 cell right visually fine), `build/out/gfx78-1.png` and `gfx78-2.png` (menu; byte-identical, opaque #120c08 panel 320x380 at 160,100). Fetch mini cup bbox 774,122–851,200 centered at x812.5 vs 21-col field center ~814; fetch Theme kOS coffee; prompt warm terracotta/muted. Cold pixels (B>R+8 or G>R+8): 0 in every final frame. Serial logs clean (no Sway errors, placements accepted, cursor warp succeeds, Alt+Space opens kos-menu).
- README still needs Phase 8 update: line 5/23 palette wording, cup description + TextEditor.com CC BY 4.0 attribution, screenshot links to final warm gfx77-2 (home) / gfx78-2 (menu), remove or clearly mark legacy cold-era screenshots gfx31-5/gfx32-2, structure list fixes. `kos-fetch` now prints `Theme: kOS coffee` (README any "kOS dark" mention should be checked).

## Technical Decisions
| Decision | Rationale |
|----------|-----------|
| Warm palette mapping recorded in task plan. | Matches user constraint and existing verified gfx71/gfx72. |
| Keep readable cup over exact pixel scaling. | Reference size cup variants at 26-28 columns made `kOs` illegible; readability takes priority. |
| Planning state lives in `.planning/2026-12-27-warm-desktop-finalization/`. | planning-with-files skill; survives context resets and coordinates agents. |
| Subagents own edits, builds, captures and audits; lead owns plan and final report. | User directive to work only through agents and skills. |

## Issues Encountered
| Issue | Resolution |
|-------|------------|
| 26x17 cup lost letter clarity. | Fall back to proven 34x19 art if 28x17 fails review. |
| Untested 28x17 cup on disk not built into image. | Phase 1 agent validates in preview, then Phase 2 rebuilds. |
| README menu screenshot link is wrong. | Phase 3 agent fixes links to actual final screenshot names. |

## Resources
- `build/gen_cup.py`, `build/preview_art.py`, `build/out/cup-preview.png`
- `rootfs-gfx/etc/kos/ascii/cup-big.txt`, `rootfs-gfx/usr/bin/kos-dash`
- `build/build-alpha.ps1`, `build/graphical-test.ps1`
- `build/out/reference.jpg`, `build/out/gfx71-1.png`, `build/out/gfx71-2.png`, `build/out/gfx72-2.png`
- `build/gen_wallpaper.py`, `rootfs-gfx/etc/kos/waybar/`, `rootfs-gfx/etc/xdg/foot/`
- `rootfs-gfx/usr/bin/kos-fetch`, `kos-sys`, `kos-menu`, `kos-arrange-once`, `kos-status`
- `README.md`
