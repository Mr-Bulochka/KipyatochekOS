# Task Plan: kOS warm desktop finalization

## Goal
Finish the warm-palette kOS graphical desktop so it matches the reference layout one-to-one, preserves a working environment, ships verified screenshots and accurate README, with all remaining execution delegated to subagents and skills. Latest user correction (2026-12-27): replace the current centerpiece ASCII cup with the exact "Cup of coffee" art (6 lines, 11 wide) from https://texteditor.com/gallery/food/.

## Next Step
Launch the Phase 8 docs agent to update README.md (palette wording, cup art + TextEditor.com CC BY 4.0 attribution, final verified screenshots gfx77/gfx78, legacy cold-era screenshot handling, structure fixes), then run an independent read-only final audit.

## Current Phase
Phase 8

## Phases

### Phase 1: Cup decision and consistency
- [x] Verify the current 28x17 `big_cup()` in `build/gen_cup.py` via `gen_cup.py` + `preview_art.py`; if `kOs` is not clearly readable, restore the proven readable 34x19 cup and matching `kos-dash`/preview parameters.
- [x] Synchronize cup width, vertical offset and bias across `build/gen_cup.py`, `rootfs-gfx/etc/kos/ascii/cup-big.txt`, `build/preview_art.py` and `rootfs-gfx/usr/bin/kos-dash`.
- Expected evidence: `build/out/cup-preview.png` inspected; generator output and `kos-dash` parameters agree; agent report names the chosen variant.
- **Status:** complete

### Phase 2: Build and in-VM verification
- [x] Rebuild the alpha image with `build/build-alpha.ps1`.
- [x] Capture the home desktop and the `Alt+Space` menu with `build/graphical-test.ps1`, inspect screenshots against the reference and confirm warm-only colors and working layout.
- Expected evidence: fresh `kOS-alpha-initramfs.cpio.gz`; fresh `gfxNN-*.png` files inspected; no cold blue/mint/orange artifacts; cup, sidebar, windows, dock and menu intact.
- **Status:** complete
- Note: gfx73/gfx74 verified cup/layout/menu/warm surfaces. Palette audit found exactly 477 cold pixels (0.047%) at x712–826, y375–389 — the shell prompt line in fetch, confirming the `shrc` defect. Final clean palette is verified again in Phase 4.

### Phase 3: Warm cleanup and generator hygiene
- [x] Fix the default-visible cold prompt colors in `rootfs/etc/kos/shrc:17-18`: `KOS_MINT` cold mint `169;203;186` → terracotta `217;139;95`, `KOS_MUTE` cold grey `139;146;152` → muted `166;146;126`; add a short comment. Smoke-check no other default-visible cold colors remain (audit documented legacy/preset exceptions).
- [x] Sync `build/gen_ui_assets.py` palette constants with the warm on-disk logo/xpm (`#eadccb`, `#2a1d13`, `#d98b5f`), regenerate/inspect `kos-logo.txt`, `kos-mark.xpm`, `kos-mark.png` so the generator reproduces warm assets; leave intentional palette behavior unchanged.
- [x] Sync Windows dev copies `kosb/start.html` and `kosb/extension/content.js` from the warm runtime copies under `rootfs-gfx/etc/kosb/` if their diff is only palette/UI state (verify hashes/content), or document why not.
- [x] Warm-consistency text: change `kos-fetch:89` hardcoded `Theme: kOS dark` to `kOS coffee` (no functional dependency) and fix stale line-height comment in `build/preview_art.py:7` if touched; do not alter layout or other text.
- Expected evidence: `shrc` prompt colors warm; generator rerun yields warm logo/xpm/png; dev copies diff is only warm-theme sync; agent report with exact files changed; no cold default-visible colors remain.
- **Status:** complete

### Phase 4: Prompt/theme verification rebuild (cup superseded by user correction)
- [x] Rebuild the alpha image after the `shrc`/asset/text fixes with `build/build-alpha.ps1`.
- [x] Capture warm home (`gfx75-*`) and menu (`gfx76-*`) screenshots in QEMU; inspect visually and verify the fetch prompt is warm terracotta/muted with zero cold pixels in default desktop, menu warm and stable, old 28x17 cup/layout intact.
- Expected evidence: fresh `kOS-alpha-initramfs.cpio.gz`; `gfx75-*`/`gfx76-*` screenshots inspected; prompt pixels warm; quantitative cold-pixel audit zero (or documented harmless offenders); serial logs clean.
- **Status:** complete
- Note: gfx75/gfx76 verified prompt/Theme fix: 0 cold pixels, prompt region now terracotta/muted, Theme `kOS coffee`, menu unchanged; serial clean. These captures use the superseded 28x17 cup; final deliverable screenshots are recaptured in Phase 7 with the user's "Cup of coffee" art. Build: 462,992,661 bytes, 2026-12-27 11:39:54.

### Phase 5: Retrieve target "Cup of coffee" ASCII (6 lines, 11 wide)
- [x] Delegate a read-only research subagent to fetch https://texteditor.com/gallery/food/, find the entry titled "Cup of coffee" with 6 lines, 11 wide, and extract the exact ASCII art preserving spaces, backslashes, backticks, dots/underscores and parentheses.
- Expected evidence: exact 6-line x 11-wide art with source URL/title; note any ambiguity if multiple Cup of coffee entries exist (user gave 6 lines, 11 wide as the discriminator).
- **Status:** complete
- Result: source `https://texteditor.com/gallery/food/#art-coffee` (id `coffee`), title "Cup of coffee", metadata 6 lines / 11 wide, artist TextEditor.com, CC BY 4.0. Exact art lines: `    ( (`, `     ) )`, `  .______.`, `  |      |]`, `  \      /`, `   ` + backtick + `----'` (lengths 7,8,10,11,10,9; SHA-256 no trailing newline `2f56474a5264a5071ca356a8ae8bad1f832d13c1248bf2175f2603fc443eb0b5`). Temp file `C:\Users\Alex\AppData\Local\Temp\opencode\cup-of-coffee-6x11.txt`. Lookalike "Coffee mug with steam" (dots on line 3) rejected.

### Phase 6: Replace center cup art and layout sync
- [x] Replace the current centerpiece cup with the exact Phase 5 "Cup of coffee" (6 lines, 11 wide) in the generator/art/source (`build/gen_cup.py`, `rootfs-gfx/etc/kos/ascii/cup-big.txt` and mini cup as appropriate, `kos-dash`, `build/preview_art.py`), adjusting width/top/BIAS so the cup, name and quote remain well positioned like the reference.
- [x] Render and inspect local preview; verify exact ASCII characters, line count 6 and width 11, generator reproducibility, warm palette untouched, and no stale references to the old cup dimensions.
- Expected evidence: preview image inspected; files agree; exact 6 lines/11 cols preserved; agent report.
- **Status:** complete
- Result: `gen_cup.py` now emits exact art via `COFFEE_ART` (big 6x11; mini same art shifted 5 cols for 21-col fetch field), `cup-big.txt` body byte-identical to source (lengths 7,8,10,11,10,9; SHA-256 2f56474a...), `cup-mini.txt` lengths 12,13,15,16,15,14; `kos-dash` top=16, BIAS=7, center_file width 11; `preview_art.py` y offset 16*LINE_H. Lead inspected `build/out/cup-preview.png`: small Cup of coffee centered at x~358 above name at y~421, mini cup centered in fetch; good. No stale cup references in touched files; palette unchanged.

### Phase 7: Final rebuild, recapture and verification with new cup
- [x] Rebuild the alpha image with `build/build-alpha.ps1` (new cup + prompt/theme fixes) and verify the built archive contains the exact new cup art.
- [x] Capture final home (`gfx77-*`) and menu (`gfx78-*`) in QEMU; inspect and verify the exact 6x11 Cup of coffee art, warm prompt/Theme `kOS coffee`, zero cold pixels, intact layout/menu, clean serial logs.
- Expected evidence: fresh initramfs; final gfx77/gfx78 screenshots inspected; quantitative audit; serial summary.
- **Status:** complete
- Result: alpha image rebuilt 462,993,768 bytes at 2026-12-27 11:57:47 (exit 0); archive entries for cup-big/cup-mini/shrc/kos-dash/kos-fetch match disk (cup hashes unchanged after build). Final shots `build/out/gfx77-1.png`/`gfx77-2.png` (home) and `gfx78-1.png`/`gfx78-2.png` (menu, byte-identical) inspected by lead and agent: small 6-line Cup of coffee centered above KipyatochekOS/quote (cup ink bbox 329,300–405,382; name bbox 302,421–416,433), fetch mini cup same art centered at ~x812.5 (bbox 774,122–851,200), Theme `kOS coffee`, terracotta prompt, 0 cold pixels in full 1280x800 frames, menu warm opaque 320x380, serial logs clean. Diff gfx75→gfx77 explains only cup/fetch art + clock/PIDs.

### Phase 8: README and final audit
- [ ] Delegate README update to a docs agent: fix palette wording (line 5, line 23), full palette description, structure lists where clearly wrong, cup description with TextEditor.com CC BY 4.0 attribution, and replace screenshot section with accurate links/captions to final verified warm captures (`build/out/gfx77-2.png` home, `build/out/gfx78-2.png` menu); remove or explicitly label legacy cold-era screenshots (`gfx31-5.png`, `gfx32-2.png`) so README does not present cold UI as current.
- [ ] Independently verify README links exist and captions match actual image content; run final palette/consistency grep and confirm plan/status files are current.
- Expected evidence: docs agent report; every README screenshot path exists; legacy screenshots not presented as current; final audit clean or documented.
- **Status:** in_progress

### Phase 9: Delivery
- [ ] Summarize final state, evidence, files changed and any remaining caveats for the user.
- Expected evidence: concise final report in Russian with screenshot paths and checks performed.
- **Status:** pending

## Decisions Made
| Decision | Rationale |
|----------|-----------|
| Warm coffee palette only: bg `#0d0906`, panels `#080503`, borders `#3a2819`, terracotta `#d98b5f`, bright `#efb185`, dock/power `#e0a97a`, cream `#eadccb`/`#f6ecdf`, muted `#a6927e`. | User requires reference layout in a warm palette; no orange or cold mint/blue-green. |
| Window headers drawn manually in foot as a dark row plus lighter tab `kOS@desktop: ~ ×`. | Matches reference; resetting attributes inside the tab would clear its background. |
| Cursor warped to `W-120, H-150` in `kos-arrange-once`. | Prevents false sidebar hover highlight on startup. |
| All remaining substantive work delegated to subagents; lead coordinates using planning-with-files. | User directive: permanently use only agents and skills; lead manages agents. |
| Latest correction (2026-12-27): center cup must be the exact "Cup of coffee" 6 lines, 11 wide from texteditor.com/gallery/food/; supersedes the adopted 28x17 cup. | Latest user instruction governs; provided 6x11 size discriminates the target entry. |
| Use the same "Cup of coffee" art for the fetch mini cup centered in the 21-col cup field, and attribute TextEditor.com (CC BY 4.0) in generator comment + README. | Avoids a larger, different cup in fetch than the hero cup; satisfies site attribution. |

## Errors Encountered
| Error | Resolution |
|-------|------------|
| 26x17 cup made `kOs` letters cramped/unreadable in local preview. | Restored 34x19 cup for gfx71; now evaluating 28x17 before deciding. |
| 28x17 cup has not yet been regenerated/inspected (text said 26x17 when last run). | Phase 1 agent runs `gen_cup.py` and inspects fresh `cup-preview.png`. |
| README linked menu screenshot as `gfx71-2.png`, while menu was captured as `gfx72-2.png`. | Phase 3 agent reconciles links with final screenshots. |
