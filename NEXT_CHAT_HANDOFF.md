# BOOSTOPIA — NEXT CHAT HANDOFF
Generated: 2026-12-19
Purpose: Current implementation handoff. This file is a snapshot; fetch the live branch before editing.

## 0. Current status at a glance

- Repository: https://github.com/foldedchaircmd/boostopia
- Working branch: `session2-provenance`
- Latest source implementation commit: `a7999b651207e6d367848b9344c8d241699511ae`
- Latest branch tip after handoff/config update: read the live branch head before editing.
- Main HEAD: `f810f9b5e784d7ef2541d8c951dfbaf08398ff34` (untouched)
- Cargo package version: 1.0.0.
- Latest UI milestone: Session 11.2 continuation — responsive shell foundation, Game Library multi-column shelf and bunny navigation accent.
- Latest verified CI run: see current workflow for source commit `a7999b651207e6d367848b9344c8d241699511ae` (pending at handoff update).
- Linux library test baseline: 184 expected (180 after responsive-shell tests, +3 shelf tests, +1 final-page navigation test).
- Native Windows visual QA: NOT YET DONE.

Boostopia is a native Rust/Win32/GDI Windows x64 gaming optimization utility. Keep it native, local-first and lightweight. A successful Linux-hosted Windows cross-build does not prove native rendering.

### Latest Windows artifact

Download:
https://github.com/foldedchaircmd/boostopia/actions/runs/50449493598/artifacts/17293662962

- Artifact ID: 17293662962
- ZIP SHA-256: 9bd30f7eee9e9bd8c81c5a485df2cc70638136245aa1b8867f814c4f93ffe67b
- boostopia.exe SHA-256: 00f4d6221ce9214db583e39be571ce40797b2f51939feecff88a75532e1961ee
- Size: 557,907 bytes
- Expires: 2027-01-02T05:34:48Z

Fetch the live `session2-provenance` HEAD before modifying anything. Read this file and `SESSION_HANDOFF.md`.

---

## Latest update — Game Library toolbar, shelf sizing, and final-page navigation

Implementation commits: `ccba8c163674e565c5e67e8619fcfe11a24fb015`, `98d6a96eea60b9341149e0110de9bf84daba85bd`, `a933c6d0534dc0ab034db392c3cb363371a07b96`, and `a7999b651207e6d367848b9344c8d241699511ae`.

- Full content width is no longer capped at 1080px.
- Added Compact / Standard / Wide / UltraWide breakpoints and reusable responsive column geometry.
- Older pages still use a centered compatibility canvas; do not claim every page has completed responsive reflow.
- Game Library uses the full responsive content width, sizes cover cards according to the actual game count, centers short rows, and displays up to 8 cards based on viewport class.
- Navigation semantic icons use a shared subtle bunny-ear motif.
- Tests: 184 expected after latest shelf/paging tests. Source commit `a933c6d` previously passed Windows cross-build; current latest source requires CI rerun.
- Native fullscreen, DPI, icon and layout review still requires the user to run the build and share screenshots.

Next steps:
1. Verify CI for `a7999b651207e6d367848b9344c8d241699511ae`.
2. Run the latest artifact natively; check 920x640, 1024x700, 1240x720, 1440x900, 1920x1080 and 2560x1440 where available.
3. Implement local Steam/Epic artwork discovery and WIC PNG/JPEG decoding after reviewing manifest/profile matching and GDI/COM lifetime behavior.
4. Migrate Overview, Live Session, Diagnostics and Black Box from the compatibility canvas to width-aware layouts.
5. Keep work on `session2-provenance`; `main` is not a target.

## 1. User intent, product direction and working arrangement

The user wants Boostopia to become a distinctive modern gaming launcher and optimization suite, not a basic FPS booster and not a generic Windows settings utility.

The user supplied two reference screenshots in the previous chat:
- Image A: HONE's Game Library interface. This is the primary visual direction.
- Image B: Boostopia after Session 10. This showed that the old shell still dominated the appearance.

The HONE reference's important principles:
- Narrow icon-only vertical rail.
- Compact top header.
- Left-hand optimization/profile panel.
- Right-hand game library with large recognizable cover-art cards.
- Horizontal shelves and deliberate spacing.
- Clean information hierarchy, dark gaming aesthetic and polished interaction states.

Do not copy HONE branding, logo, proprietary imagery or exact identity. Use its layout principles while preserving Boostopia branding and capabilities. The screenshots may not be available in the next chat as image attachments; the direction is described here. Ask for a new screenshot only when native visual QA needs one.

The user explicitly said Session 10 was not enough: it mostly redesigned the Game Library contents, leaving the old Boostopia UI shell. The goal is to revamp the entire application, not just recolor controls or insert a new game grid.

### Preferred collaboration model
- ChatGPT is the lead implementer: inspect, code, debug, commit, test, update handoff.
- Claude can be used as an independent architecture/code reviewer and design critic. Claude has access to the repo, but should not duplicate all implementation effort or replace tests.
- User is product owner and performs native Windows visual QA by running builds and sharing screenshots.

### Non-negotiable product principles
1. Reversible first: all system changes must be identity-checked, journaled and restored safely.
2. Measurement honesty: never fabricate FPS, sensor readings, player counts, last-played data or performance gains.
3. Evidence over placebo: do not claim an optimization improves FPS without suitable measurements and evidence.
4. Local-first privacy: current app is offline, with no account, telemetry upload or automatic online artwork lookup. Do not introduce networking without explicit approval.
5. Native and lightweight: preserve Rust/Win32/GDI. Do not introduce Electron, WebView or web frontend for convenience.
6. Preserve existing optimization behavior while redesigning UI.
7. Test each meaningful stage and clearly distinguish CI cross-build from native runtime QA.
8. Work only on session2-provenance. Never push to main or force-push unless the user explicitly changes this instruction.

---

## 2. Version, toolchain and CI facts

### Version labels
- Cargo.toml package version: 1.0.0.
- Latest changelog heading: V12.1.4.1 (dated 2026-12-18; build-pipeline/engine lineage).
- Session 11.1 is a work milestone, not a release version.
- Do not change Cargo version without a deliberate versioning decision.

### Pinned build toolchain (tools/toolchain.env)
- Rust 1.100.1.
- Target x86_64-pc-windows-gnullvm.
- LLVM-MinGW tag 20260616.
- Asset llvm-mingw-20260616-ucrt-ubuntu-22.04-x86_64.tar.xz.
- SHA-256 534b92e067b22a6b4441f48ae9240a3341b17825d04d577eab0cf85c44b4deda.
- EXPECTED_LIB_TESTS=178.

Do not update the Rust or linker pins casually. A pin change needs verification and a changelog explanation.

### Latest CI run #50444232491
https://github.com/foldedchaircmd/boostopia/actions/runs/50444232491

Tested HEAD: f2e29535f3ce8027b75c6cf57a6c06e0f8b7b999

Both jobs succeeded:
- Linux library tests: 178 passed, 0 failed, 0 ignored.
- Windows x86_64-pc-windows-gnullvm: cargo check, release build, PE import inspection, package checksum verification and artifact upload all passed.
- PE inspection verified the shipped executable/DLL files as PE32+ AMD64.
- Final job logs showed no compiler warnings.

This is a Linux-hosted Windows cross-build, not native Windows runtime testing.

### Standard commands
Library tests:
    cargo test --lib --locked --target x86_64-unknown-linux-gnu

Windows build script:
    sh tools/build-windows.sh

Canonical workflow:
    .github/workflows/windows-build.yml

Do not claim cargo fmt --check passes unless it has actually been run and passed. The workflow currently has no dedicated rustfmt gate; earlier handoff entries noted formatting differences at both base and implementation trees.

---

## 3. Completed work

### Session 10 — Game Library launcher foundation

Implemented before the full redesign:
- Existing Game Library page ID 1 changed to a two-column launcher layout.
- Left side exposed actual global Auto-Boost and existing boost settings.
- Right side displayed horizontally paged My Games cards.
- Cards had artwork areas, launcher/source labels and selection.
- Selected-game detail panel exposed existing per-game options.
- Added direct executable launch using the registered EXE and install directory as working directory.
- Added local BMP cover import, maximum 25 MB, stored in %LOCALAPPDATA%\Boostopia\artwork.
- Local artwork bitmap handles are cached; missing covers are cached too; handles are released on replacement/removal.
- Existing scanning, profile storage and optimization engine were intended to remain unchanged.

The user ran the Session 10 build and supplied a screenshot. It still looked like the old Boostopia app with a new game grid. This led to the full application shell redesign.

### Session 11.1 — Design system and application shell

Implementation commit:
ff5eba06c9ea09f31bd77d66431d8d20b0bfb4c0

Latest tested source/handoff checkpoint before this separate file: f2e29535f3ce8027b75c6cf57a6c06e0f8b7b999
Documentation-only commits have been made after the tested app source checkpoint; they do not change app source.

Files changed:
- src/core/theme.rs
- src/core/shell.rs
- src/app.rs
- src/ui.rs
- src/main.rs
- src/pages_a.rs
- SESSION_HANDOFF.md

#### Theme/design system — src/core/theme.rs
- Added Metrics tokens for spacing, radii, control heights and typography.
- Added alternate, raised and hover surface colors.
- Added subtle and focus border tokens.
- Updated the default dark palette toward neutral navy/slate, with controlled accent use.
- Existing Light, Dark, FollowSystem and accent choices remain.
- Theme generation remains a pure function with tests.

#### Shell geometry — src/core/shell.rs
- Fixed 68px icon rail; old wide/expanded sidebar presentation removed.
- Header reduced from 92px to 56px.
- Content top reduced from 104px to 72px.
- Legacy base content canvas rebased to x=84 and width=900, max content width 1080px.
- Stable page IDs and navigation order retained.
- Navigation uses 48px icon rows with compact group separators and aligned scroll geometry.

#### UI state — src/app.rs
- Legacy HEAD/SIDE/CX/CW/CT values now bind to shell geometry.
- Added a resolved theme cache to UI-thread state.
- New state defaults to icon-rail navigation.
- Old nav_compact/nav_collapsed settings remain readable for compatibility but do not expand/collapse the new shell presentation.

#### Native shell drawing — src/ui.rs
- Replaced two-letter nav labels with 11 native GDI vector glyphs.
- Added active indicator, hover state, group separators and hover labels/tooltips.
- Replaced old large header/banner with compact page title/subtitle/status.
- Boost Now remains available when idle.
- Mark Lag, Close Browsers and Restore remain available during active boost.
- Existing mascot/icon preference remains; otherwise a Boostopia monogram is shown.
- Theme colors resolve once per paint into St::resolved_theme, rather than recalculating for every sentinel lookup.
- Shared card/button primitives and font creation use design metrics.
- Windows titlebar follows active theme.
- Temporary vector icon pens are restored and deleted in the drawing call.
- Existing owner-drawn page dispatch, backbuffer rendering and hit-list architecture are retained.

#### Navigation and cleanup — src/main.rs / src/pages_a.rs
- Mousewheel scroll now uses fixed icon-rail geometry.
- Existing page shortcuts, fullscreen handling, tray actions and boost/restore controls remain.
- Removed the obsolete unused Game Library statistics helper and unused details-heading constant.
- No new dependencies were added.

Session 11.1 did NOT redesign all page content. Treat this as a shell foundation.

---

## 4. Architecture — read before changing code

Boostopia is a native Rust/Win32/GDI application. It is not a browser app.

### Main rendering model
- Single native window; no child-control UI framework.
- Owner-drawn GDI primitives and immediate-mode paint.
- WM_PAINT uses a compatible backbuffer.
- src/ui.rs::draw_all() draws shell and current page.
- Page functions draw into the same DC and return their ending y/content height.
- hit(x, y, width, height, Act) registers hit rectangles during paint.
- Hit list is rebuilt each paint; hit_at() resolves the latest overlapping hit.
- Page content is clipped and scrolled by shell.
- Coordinates are 96-DPI logical units; mouse coordinates are converted from physical client coordinates.
- Drawing geometry and hit-test geometry must come from identical rectangles.

### Main files
- src/main.rs — Win32 window procedure, dispatch, message loop, startup/shutdown and process orchestration.
- src/app.rs — UI-thread state St, Act enum and app constants.
- src/ui.rs — color/theme resolver, GDI primitives, typography, shell, paint, DPI/layout refresh.
- src/pages_a.rs — Overview/Home, Game Library, Black Box.
- src/pages_b.rs — Maintenance, Tweaks, Startup & Apps.
- src/pages_c.rs — Diagnostics, PC & Hardware, Change Journal/Safety, Settings, Appearance and Welcome.
- src/win.rs — OS-specific Windows helpers.
- src/worker.rs — background work/events/results.
- src/exec.rs — app-side views/actions for tweaks and journal.
- src/lib.rs and src/core/* — pure domain models, parsers, business logic and unit tests.

Core modules include autoclean, collect, diag, gamegrid, kv, metric, parse, profiles, pulse, reasons, restore, shell and theme.

### Legacy coordinate-system problem
The prior audit identified about 272 page-coordinate references anchored to CX/CW:
- pages_a.rs: about 56
- pages_b.rs: about 100
- pages_c.rs: about 116

Before Session 11.1, the base canvas was x=180/width=716. Stage 11.1 rebased it to x=84/width=900, reducing some stretching, but did NOT make all pages truly responsive.

The next major engineering task is width-aware page layouts and reusable panels/columns, not endlessly rescaling a fixed canvas. Always keep hit targets and visible rectangles aligned. Preserve clipping and scrolling.

### GDI/resource rules
- Do not create permanent GDI objects every paint.
- Restore previous selected pens/brushes/fonts before deleting temporary objects.
- Never delete stock GDI objects.
- Decode/load cover artwork once and cache it.
- Release owned HBITMAP/HICON/COM resources exactly once on replacement, removal and shutdown.
- Profile repaint cost and GDI object counts before trying to optimize rendering.

### Existing keyboard/input behavior
- 1–9 switch page IDs 0–8.
- 0 opens Settings (page 9).
- F11 toggles fullscreen; Escape exits fullscreen.
- Page Up/Page Down scroll.
- Ctrl+Alt+B marks a lag moment unless the hotkey option is disabled.
- No full Tab/focus-ring keyboard navigation was added in Session 11.1.

---

## 5. Existing features — preserve them

Use README.md and source as the authority for actual feature behavior.

### Game Library and process detection
- Local registered game library and per-game profiles.
- Local Steam manifest scanning.
- Local Epic Games manifest scanning.
- GOG discovery from Windows registry.
- Manual exact EXE addition.
- Pick Running flow.
- Launcher/source tags: Steam, Epic, GOG, manual, running.
- Per-game Auto-Boost and tuning options.
- Direct launch of the registered executable; store-managed games may still need the original launcher.
- Legacy name-only profiles should be re-added with the exact executable path.

### Boost / restoration
- Global Auto-Boost.
- Optional foreground-only detection.
- High-performance power plan during game, restored if user did not change it.
- Above Normal process priority experiment; never High or Realtime.
- Lower browser/launcher background priority.
- Pause Windows Search only with Privileged mode; restore only if it had been running before.
- Offer to close browsers politely; never force-close automatically.
- Optional crash dump configuration with admin prompt.
- Manual Boost Now and Restore Normal.

### Restore / trust
- Restore Hold tied to process identity (PID plus process creation time), persisted across restarts.
- Explicit Boost Now clears a matching hold only after new boost succeeds.
- Change Journal records each change before applying it.
- Undo checks whether the current value still matches the value Boostopia wrote before restoring it.
- Keep backups, restoration identity checks and safeguards.

### Live Session / Black Box / Pulse
- Samples approximately once per second.
- CPU, memory, commit, disk, GPU where Windows exposes counters.
- Optional local session CSV recording; last 30 sessions kept.
- Ctrl+Alt+B lag marker.
- Black Box incident/session views.
- Pulse explains freshness/provenance and why a reading is n/a.
- Never turn missing readings into fake zero values.
- Insufficient sensor data must not generate fabricated findings.

### Auto-Clean / Maintenance
- Smart Auto-Clean is off by default.
- Gentle and Gamer modes use sustained pressure conditions and cooldowns.
- Standby purge requires Privileged mode.
- Extra operations (working-set trim, temp files, recycle bin, DNS cache) are optional.
- Missing readings are not quiet/zero.
- Exclusions and Run Now exist.
- Preserve prompts and selection logic.

### Other pages
- Overview.
- Live Session.
- Diagnostics and crash evidence.
- Black Box.
- Tweaks and apply/undo recommendations.
- Maintenance.
- PC & Hardware.
- Startup & Apps.
- Change Journal.
- Settings and Appearance.
- Project Zomboid -Xmx helper. It backs up and journals the change, edits only the -Xmx token and applies a safe RAM-based ceiling.

---

## 6. Session 11 roadmap

Work stage-by-stage. Each stage should have a focused set of commits, tests, build, handoff update and native QA.

### 11.1 — COMPLETE, visual QA pending
Design system and app shell, as described above.

### 11.2 — NEXT: Full Game Library content redesign
This is the next implementation milestone.

Target layout:
- Approximately 30% left optimization/profile panel and 70% right game library content.
- Left panel text must wrap; no clipped/truncated option names/descriptions.
- Use real existing global Auto-Boost, detection and optimization options only.
- Organize controls visually; avoid a wall of switches.
- Large recognizable cover cards.
- Game name and source/launcher badges.
- Proper selected/hover states.
- Horizontal shelf paging responsive to available width.
- Selected game opens a real, polished detail experience with artwork, executable info, launcher info, Launch, existing per-game flags, Choose Cover and Open Folder.
- Add Game, Scan Libraries, Pick Running, direct launch and Project Zomboid controls must remain usable.
- Correct empty state, scroll, clipping and hit-test alignment.

Do NOT invent popular game feeds, player counts, last-played data or fake optimization presets. Any Lite/Power preset must correspond to a real, tested configuration; otherwise omit it.

Favorites or Recently Added may need persistent game-profile schema changes. Do not add a new persisted field without checking compatibility and getting explicit user approval.

### 11.3 — Artwork subsystem
Current cover import supports BMP only, max 25 MB, stored under:
%LOCALAPPDATA%\Boostopia\artwork

Planned:
- Add PNG/JPEG decoding through Windows Imaging Component (WIC), likely via windows-sys 0.52 features Win32_Graphics_Imaging and Win32_System_Com.
- Inspect COM initialization, factory/decoder lifetime, pixel format conversion, image limits and failures.
- Executable-icon fallback via SHGetFileInfoW / ExtractIconExW is worth investigating; Win32_UI_Shell is already enabled.
- Decode once, cache and release handles correctly.
- Keep artwork offline/local.
- No automatic online covers.
- Update PE import audit if imported APIs change.
- Avoid heavy dependencies unless footprint/maintenance is justified.

### 11.4 — Overview / monitoring and diagnostic pages
Redesign width-aware layouts and shared components for:
- Overview/Home.
- Live Session.
- Diagnostics.
- Black Box.

Use real telemetry and the existing findings. Show evidence, severity and missing-data reasons honestly. Do not imply unmeasured hardware/FPS facts.

### 11.5 — Remaining pages
Redesign:
- Tweaks.
- Maintenance.
- PC & Hardware.
- Startup & Apps.
- Change Journal.
- Settings.
- Appearance.
- Welcome/onboarding.

Then perform full responsive/DPI/hit-test/optimization regression QA and update README/changelog/handoff.

---

## 7. Additional feature backlog — ideas only, not implemented promises

### Game Library
- Search, sorting and filtering.
- Favorites (needs backward-compatible profile field/schema sign-off).
- Recently Added (only if reliable timestamps exist or are added with approval).
- More shelf grouping.
- Better local artwork manager.
- Executable icon fallback.
- Per-game tuning templates if they map to real existing options.
- Store-specific launch integration only after carefully assessing local protocol and failure modes.

### Accessibility and interaction
- Keyboard Tab navigation and visible focus rings.
- Arrow-key navigation in shelves.
- More deliberate hover/pressed/disabled states.
- Tooltips that do not clip outside client bounds.
- Respect reduced-motion preference.
- High-contrast and readable light/dark variants.
- Consider native accessibility APIs before claiming screen-reader support for the owner-drawn interface.

### Optimization quality and diagnostics
- Reliable before/after comparison workflow with actual telemetry.
- Explain each option's purpose, risk, reversibility and admin requirements.
- Clear separation between safe defaults and experimental tweaks.
- Compare frame times only where reliable frame-time sources exist; do not estimate FPS from CPU/RAM.
- Hardware-aware recommendations only from verified hardware facts, with uncertainty disclosed.
- One-variable-at-a-time A/B tests for power-plan/priority options.
- More transparent Auto-Clean evidence: trigger readings, sustain timer, cooldown and action log.
- Third-party tuning conflict detection only when supported by evidence.
- Exportable reports based on actual recorded sessions.

### Engineering/performance
- Measure UI paint duration and GDI object counts.
- Add cache limits/eviction if library sizes warrant it.
- Reduce paint allocations only when profiling shows the cost.
- Cache text metrics/ellipsizing as useful.
- Add layout geometry tests across target widths.
- Consider native screenshot regression tests if Windows VM/runner access becomes practical.
- Continue dependency and PE-import audits.

Do not call backlog items implemented until actual code and tests support them.

---

## 8. Known limitations and risk register

1. Session 11.1 has no native Windows visual acceptance yet.
2. Pages A/B/C still use many fixed coordinates. A wider base canvas is not a complete responsive refactor.
3. Game Library content still needs Session 11.2; Session 10 is not the final design.
4. Artwork remains BMP-only. PNG/JPEG WIC support is not implemented.
5. No executable icon fallback yet.
6. No Tab/focus-ring keyboard navigation. Numeric shortcuts and scroll keys exist.
7. Navigation hover labels appear immediately; they are not delayed native tooltip windows. Check clipping and placement.
8. Old nav state is still persisted/read for compatibility, but shell display is now fixed icon rail.
9. Favorites and recently-added metadata are not persisted. Do not invent schema changes.
10. Direct EXE launch is not full Steam/Epic/GOG protocol integration.
11. README.md has stale planned-feature wording: it still describes cover art/redesigned card library as planned/not available although Session 10 has BMP covers and a horizontal shelf. Fix documentation during an appropriate later stage.
12. cargo fmt has not been established as passing. Do not claim it.
13. Linux-hosted CI does not prove native Windows runtime.
14. Cargo.toml windows-sys is version 0.52 and does not yet include the proposed WIC/COM features.

---

## 9. Test matrix and acceptance rules

For each stage:
- Run cargo test --lib --locked --target x86_64-unknown-linux-gnu.
- Expected test baseline is 178; explain any test-count change.
- Run Windows cargo check and release package via CI.
- Validate all shipped binaries/DLLs are PE32+ AMD64.
- Verify SHA256SUMS.txt.
- Inspect build warnings and fix newly introduced warnings.
- Review imports/dependency footprint if adding Windows APIs or crates.
- Do not overwrite unrelated changes or stale file versions.

### Native visual QA — user must perform
Test window sizes:
- 920 × 640.
- 1024 × 700.
- 1240 × 720 (current default logical dimensions).
- 1280 × 800.
- 1440 × 900.

DPI:
- 100%.
- 115%.
- 130%.

Themes:
- Light.
- Dark.
- Follow System.
- All existing accents and custom accent.

Inspect:
- All rail glyphs, active marker, hover labels, scroll, hit areas.
- Header size, page title/subtitle and live session actions.
- Light/dark and theme-aware titlebar.
- Every page at new shell dimensions.
- Game cards, artwork, selection and detail view.
- Boost, Restore, Mark Lag, browser close request, scanner, manual EXE add, launch, Change Journal Undo, Auto-Clean.
- Restore Hold and identity validation.
- No overlap, truncation or clipped controls.
- No GDI leaks after repeated repaint/navigation/artwork replace/remove.
- Layout at each DPI and window size.
- Comparison against HONE reference.

A CI cross-build cannot satisfy native visual QA.

---

## 10. Rules for the next ChatGPT conversation

1. Fetch remote session2-provenance HEAD at the start. This handoff may become stale.
2. Read NEXT_CHAT_HANDOFF.md and SESSION_HANDOFF.md.
3. Check whether the user, Claude or another local clone has made newer commits. Do not overwrite them.
4. Inspect exact current source before modifying.
5. Keep changes on session2-provenance. Main remains untouched.
6. Make logical commits, checking current blob SHA and branch HEAD before edits.
7. Run tests/build after each meaningful stage.
8. Update SESSION_HANDOFF.md with exact commit, test results, artifact URL/hashes, limitations and next stage.
9. Do not claim native visual acceptance until actual Windows screenshots are reviewed.
10. Keep the user informed with concrete findings.

### Claude review instructions
Claude should review the exact latest commit, not a stale branch. Ask for concrete file/line-level findings around:
- Rust/unsafe code correctness.
- GDI object ownership and lifetime.
- COM/WIC lifetime if artwork work begins.
- Geometry/render/hit-test alignment.
- Responsive behavior and DPI.
- Existing optimization/restore regressions.

Claude is a reviewer, not a substitute for tests. Do not allow Claude to push to main.

---

## 11. Immediate next action

Do not blindly start changing more files.

1. Fetch remote HEAD of session2-provenance and confirm it.
2. Read NEXT_CHAT_HANDOFF.md and SESSION_HANDOFF.md.
3. Ask whether the user has run the artifact from CI run #50444232491.
4. If yes, inspect the actual native screenshot and record feedback.
5. If not, help the user launch the latest artifact and collect the screenshot.
6. Then implement Session 11.2: a fully rebuilt Game Library content composition with the 30/70 layout, non-truncated controls, proper cover-art shelf and game details.

Latest artifact:
https://github.com/foldedchaircmd/boostopia/actions/runs/50444232491/artifacts/17291533677

Latest CI run:
https://github.com/foldedchaircmd/boostopia/actions/runs/50444232491

Development branch:
https://github.com/foldedchaircmd/boostopia/tree/session2-provenance

Main must remain unchanged.

## Next (after 11.3 partial, base a933c6d + handoff commit)
1. Run the Windows build workflow first; fix any compile error in src/pages_a.rs (shelf_for wiring, toolbar).
2. Artwork: Steam appid -> local librarycache images; then WIC decode (PNG/JPEG) with decode-once cache. Offline only.
3. Compact-window (920x700) optimization panel spacing/scroll; verify the Game Library title clipping natively.
4. Icon family refinement, Reisen placement cleanup, then Overview redesign.


## Session 11.3 — shelf sizing and navigation completion
- Claude commits: `98d6a96eea60b9341149e0110de9bf84daba85bd` (compact toolbar/no duplicate page title), `a933c6d0534dc0ab034db392c3cb363371a07b96` (count-based 165–250px centered cards and slot-based paging), `6b3e26c17fbacb6e9883bf46866497428daa645f` (handoff; accidentally tracked local Cargo target cache).
- Cleanup commit `aba2f474f4e4a22cbf530ca88e46c404464b350b` removed all 551 target-cache entries (~113.6 MB) and added a root `.gitignore` entry for `/target/`. Main remains unchanged.
- ChatGPT follow-up source commit: `a7999b651207e6d367848b9344c8d241699511ae`; final partial shelf pages are centered using actual remaining item count, and navigation advances between non-overlapping page boundaries. Added one test for 9/12-game partial-page behavior, stale offsets and empty libraries.
- Expected test baseline is now 184. Latest Windows artifact from pre-follow-up shelf source is not proof for this final change; wait for the new workflow.
- Not done: Steam/Epic artwork discovery, PNG/JPEG WIC, icon refinement beyond current bunny accent, compact-panel fixes and Overview redesign.

## Next after 11.4 partial
1. Wire `steamart::resolve` into ui.rs artwork loading (resolve once off the paint path, store path, key cache by `cache_key`, free HBITMAPs on key change).
2. Add WIC decode (CoInitializeEx, IWICImagingFactory, convert to 32bpp BGRA DIBSection, AlphaBlend) so JPEG/PNG load. Steam root: reuse the launcher scanner's registry detection plus libraryfolders.vdf.
3. Run Windows CI; then sidebar brand mark and icon refinement.
