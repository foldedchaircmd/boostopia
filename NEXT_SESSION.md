# Current Web UI integration handoff — 2026-12-21

## Branches and exact base

- Active branch: `dev/webui-integrated-foundation`.
- Active PR: #6, draft, base `stable-version`.
- Supplied Web UI source package commit: `fb96edb25ae9d67c6f381ea560614c5d2f4a685b` (Redline Phantom v7.4 + stable provenance).
- Stable recovery point: `stable-version` = `session2-provenance` at `734b0b574f6a27ca78919fb9cf50a53fd0e0e483`.
- Previous native-only PR #5 is closed as superseded. Its branch remains preserved for reference; do not merge it wholesale.
- `dev/evidence-foundation` remains a separate reference branch for selectively porting evidence features later.
- Never build new feature pages in the old native owner-drawn UI. `web/index.html` is the canonical application interface; Win32/WebView2 hosts it and supplies Windows services.

## Current implementation

- Added `src/core/web_protocol.rs`: versioned v1 request envelope, bounded/validated parameters, legacy message compatibility and parser tests.
- Added request routing in `src/webui.rs`: versioned WebView messages route through an allowlist in `handle_web_request`; request IDs receive native success/error responses.
- Added a JavaScript Promise API in `web/index.html`: `boostopiaNative.request(command, params)`, response correlation, timeouts and native event reception.
- Migrated game actions, existing demo/action controls, startup preference, hotkey changes and page buttons to versioned native commands.
- Persisted game-session preferences through native `OPTS`, with authoritative sync back to the page. They describe what should happen at the next boost session, not currently applied Windows state.
- Global Auto-Boost is exposed on the Redline Overview and is read/written through native `St.auto` state. Per-game High Performance, Above Normal priority, lower-background priority, Auto-Boost and crash-dump options are all exposed in Game Library.
- The old browser-local tweak-preview persistence was removed. Tweak preferences and reset-to-defaults now use native persisted options; the reset explicitly leaves Global Auto-Boost and per-game profile values alone.
- Added native result serialization and events for Journal, tweak ownership/state, Startup inventory, Windows events, Hardware system info and cleanup previews.
- Replaced placeholder Startup, Hardware, Journal and Crash Center content with native-backed views.
- Connected Tweaks to saved game preferences and the actual native tweak catalogue; apply/undo requests use existing journaled operations.
- Connected Maintenance to native Auto-Clean enablement, cleanup category selection/preview, explicit confirmation and the serialized cleanup worker.
- Connected Black Box / Live Session page status to live native process/session telemetry.
- Moved remove-game, undo-all, forget-conflicts and cleanup confirmations into Web UI prompts; worker/native validation remains authoritative.
- Added `docs/WEB_UI_NATIVE_INTEGRATION.md` and updated `BOOSTOPIA_MASTER_PLAN.md` to make Web UI integration mandatory for all future feature work.
- Added `tools/ci/check_web_ui.py` and a CI step to syntax-check inline JavaScript with Node. This is in addition to Rust unit tests and the Windows x64 build.

## Current validation state

- The last fully passing integrated application-source head was `aa5017302bbd67f933a75a7ffaf678ac05dda784` (CI run 50710717017: 206 Linux tests, Web UI syntax/route validation and Windows x64 release pipeline all passed).
- Later changes added Global Auto-Boost UI wiring, default alignment and documentation. The latest source/docs head is `0bbf0342091213f42ab2713f63ac96fc1fd768f0`; its matching CI is pending. Do not use the earlier artifact as proof that this latest head builds.
- Physical Windows runtime: **not yet tested**.
- Do not claim the WebView startup/visibility issue is resolved until the exact current package is exercised on Windows.

## Native Windows acceptance

1. Launch the exact latest package in a separate folder with all bundled DLLs and `web/index.html` present.
2. Confirm WebView UI appears without showing the old owner-drawn application surface first; inspect logs for navigation, JS-ready and controller-visibility status.
3. Navigate every Web UI route and verify it remains interactive after resize, maximize/restore, minimize, tray hide/show and display-DPI changes.
4. Verify Game Library scan/add/select/launch/remove/cover actions and per-game flags.
5. Verify Global Auto-Boost on Overview, Boost Now, Restore, Mark Lag and live session status with a listed game.
6. Verify game preferences persist across category changes and restart; confirm system changes occur only on a real boost session and restore through the Change Journal.
7. Load Startup, Crash Center and Hardware pages; confirm actual Windows provider results or explicit unavailable states.
8. Apply and undo one safe native tweak; confirm the Journal records it and external conflicts are not overwritten.
9. Run a cleanup preview, select categories, confirm deletion in the Web UI, and inspect the native result. Do not select opt-in categories unless intentionally testing them.
10. Confirm there are no preview-only buttons that claim a system action succeeded when the native service did not complete it.
11. Verify Global Auto-Boost on Overview survives restart and reflects the native setting.
12. Verify Game Library exposes and persists Auto-Boost, High Performance, Above Normal, lower-background priority and crash-dump flags for each game.
13. Reset Tweaks page options and confirm it resets native global/session preferences while preserving Global Auto-Boost and per-game settings.

## Next implementation slices

1. Finish the bridge/JS test gate and fix all CI failures on the latest head.
2. Inspect remaining legacy native message calls and move the last ones to the typed request API.
3. Add a native-backed snapshot for the complete active session, Journal before/after details and Auto-Clean thresholds/history.
4. Expose the full native Auto-Clean threshold/preset/exclusion/history model in the Redline Maintenance page.
5. Port the evidence schema, fingerprint and conservative Event 41 / platform inventory changes selectively from `dev/evidence-foundation`.
6. Display session/incident JSON evidence in Black Box and Crash Center.
7. Implement V12.3 baseline importer/comparison, then F01 controlled experiments in the Web UI.
8. Keep automatic optimization selection disabled until the evidence and experiment pipeline is validated.

## Claude review request

Ask Claude for a read-only review of the exact latest PR #6 head. Focus on protocol parsing/validation, bridge request-response lifecycle and UI-thread behavior, Windows action allowlisting, worker dispatch, idempotence, journal/rollback guarantees, JS state synchronization, loading/error/empty states and whether any controls still claim to work without a native implementation. Require file/line references and severity. Do not let the reviewer push or merge changes.

---

---- Previous handoff ----
# Boostopia — next session (after V12.1 Pulse Wiring)

Latest evidence: `cargo test --lib` 114 passed (V12.0 baseline 95); Windows-target check clean on `x86_64-pc-windows-gnu`. Not yet run: gnullvm check, release build, any Windows runtime.

## Do first (about 20 min on a Windows-capable machine)
1. `cargo test --lib` and `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm`, then the configured release build.
2. On real Windows: `typeperf "\Processor(_Total)\% DPC Time" "\Processor(_Total)\% Interrupt Time" "\LogicalDisk(C:)\Avg. Disk sec/Write" -sc 3`. Then play ~2 min and open the session CSV: schema-2 columns `dpc_pct,interrupt_pct,disk_write_ms,volume` should be filled; `volume` must equal the game's drive. Check `ProgramData\...\log` for `pulse:` contradiction lines (expected: none).
3. Verify old session CSVs (16 columns) still parse with `Sample::from_csv` (unit-tested only).

## Then V12.2 (baseline/estimation) — use `PulseContext::decision()` only, never `get()`, for anything that picks an action.
Known gaps carried over: no OS/CPU/GPU/power-plan facts in `HardwareFacts`; rotational/pagefile unknown; `Scope::Device` unused; no UI consumer for the Pulse history; ClockSkew on an `Aging` lists reading is possible when the window is hidden.

---- Previous handoff (V12.0 plan; items 1-3 done in V12.1) ----

## V12.1 plan (Pulse wiring, still no estimator)
1. On a machine with the Windows target: `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm` to confirm the new modules compile there (only the pure-Rust core was tested).
2. Fix the three defects at the end of `PULSE_AUDIT.md` (Option fields, remove `unwrap_or(0)`, store drive letter).
3. Build the Windows-side `PulseContext` collector from `win::Mem`, `Perf`, `Lists`, `Drive`; add the cheap missing PDH metrics (DPC/interrupt, write latency) only.
4. Then V12.2: baseline/estimation. Not before.

---- Previous handoff (V11.4) ----
# Boostopia V11.4 — responsive shell build handoff

## Workspace and release artifact

Project source: `/home/ubuntu/boostopia-v11-reference/boostopia-v11.2-windows-build/boostopia-v11`  
Windows executable: `target/x86_64-pc-windows-gnullvm/release/boostopia.exe`  
Windows target: `x86_64-pc-windows-gnullvm`  
Runtime dependency: the matching x86-64 `libunwind.dll` included in the V11.4 package.  
Release archive: `/home/ubuntu/boostopia-v11-reference/boostopia-v11.2-windows-build/Boostopia-V11.4-Windows.zip`.

The executable was cross-built from the current V11.4 source. It is not the older `Boostopia.exe` that was present at the workspace root before the rebuild. `SHA256SUMS.txt` inside the archive lists every payload file except the manifest itself. The adjacent `Boostopia-V11.4-Windows.zip.sha256` records the complete archive digest.

## Implemented

- Responsive client layout in 96-DPI logical units; standard window resizing and maximize/restore.
- `WM_SIZE`, `WM_GETMINMAXINFO`, and `WM_DPICHANGED` handling. DPI changes recreate fonts and recalculate shell geometry and hit regions.
- F11 borderless fullscreen with Escape restoration of the previous window style, extended style, normal rectangle, and show state. F11 autorepeat is ignored.
- Window placement save/restore, including size, position, and maximized state.
- Ordered `NavItem` records with stable mappings to the original page IDs.
- Sidebar scrolling independent of page scrolling, collapsible navigation groups, responsive compact mode, shared drawing/hit geometry, and footer-reserved clipping.
- Existing game detection, pages, appearance settings, journal/recovery, tray behavior, and worker architecture remain in the source. GameLink was not started.
- `tools/build-windows.sh` creates an import library from the package's own `libunwind.dll` export table and invokes the configured target build. It does not switch the Rust target.

## Verification performed on 2026-12-18

- **PASS:** `rustfmt --edition 2021 --check src/core/shell.rs`.
- **PASS:** `cargo test --lib --target aarch64-unknown-linux-gnu` — 73 passed, 0 failed.
- **PASS:** `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm`.
- **PASS:** `./tools/build-windows.sh` — locked optimized Windows executable built successfully from the current source; the linker import definition used 35 exports from the matching packaged DLL.
- **PASS:** PE inspection — executable is PE32+ x86-64, Windows GUI subsystem, with `.rsrc` and `.reloc`; imports `libunwind.dll`. The DLL is PE32+ x86-64.
- **PASS:** the extracted ZIP payload matches the in-package SHA-256 manifest; the outer ZIP digest is recorded beside the archive.
- **WARNINGS:** three pre-existing unused Rust items (`stat`, `THEMES`, `level`) and Clang's unused `--unwindlib=none` linker argument. The build succeeded.

## Runtime verification boundary

This was a Linux sandbox cross-build. Wine is unavailable here. No native Windows launch, visual interaction, or system-operation runtime test was performed. Do not describe this as a runtime-verified Windows application.

On actual Windows, test normal resize, maximize/restore, minimize/restore, and close/reopen placement. Test F11/Escape from normal and maximized states, including multi-monitor use. Move across 100%, 125%, and 150% DPI displays. Test sidebar collapse, compact mode, independent scrolling, footer clearance, and all page shortcuts. Then regression-test game detection, session capture, journal and recovery, appearance settings, startup/system pages, tray actions, and orderly worker shutdown.

## Files to consult

- `BOOSTOPIA_MASTER_PLAN.md` — product direction, release gates, and priorities.
- `CHANGELOG.md` — V11.4 implementation and evidence.
- `src/core/shell.rs` — responsive geometry, navigation order/IDs, and pure tests.
- `src/main.rs`, `src/app.rs`, and `src/ui.rs` — Win32 message handling, state, rendering, and hit regions.
- `HANDOFF.md` — longer product history and earlier audit notes.
