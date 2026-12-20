# Current development handoff — 2026-12-20

> This section is authoritative for the current evidence-foundation branch. Older V12.1 handoff notes below are historical and must not be treated as the current branch state.

## Branch protection layout

- `session2-provenance` remains untouched as the original baseline.
- `stable-version` is an exact branch clone of `session2-provenance`.
- `dev/evidence-foundation` is the isolated feature branch for V12.2 work.
- `ui/redline-v74-exact-webview-merge` remains a separate preserved UI-integration branch; do not merge or rewrite it as part of this stage.
- The GitHub integration available to this session can create branches but does not expose a safe rename/delete operation. Therefore the original `session2-provenance` ref is retained as an additional recovery point instead of being deleted.

## V12.2 source changes currently on this branch

- `src/core/reliability.rs`: unit-tested Kernel-Power Event 41 classification.
- `src/core/evidence.rs`: stable FNV-1a 128-bit run fingerprint and versioned JSON evidence serialization.
- `src/main.rs`: captures machine/game/profile context at session start; emits JSON next to a recorded session CSV and attaches context to marked incidents.
- `src/worker.rs`: writes incident JSON and preserves evidence bundle retention; Event 41 now leaves ambiguous values unclassified.
- `src/app.rs`: holds the active session evidence context.
- `docs/BOOSTOPIA_EVIDENCE_FORMAT.md`: documents schema `org.boostopia.session-evidence` version 1.
- `CHANGELOG.md` and `BOOSTOPIA_MASTER_PLAN.md`: record this stage and its validation gates.

## Current validation status

- Source edits are committed to `dev/evidence-foundation`.
- Linux tests: pending for this branch.
- Windows x64 cross-build/package: pending for this branch.
- Native Windows smoke test: pending.
- Do not call this stage complete until CI succeeds and the user verifies the packaged app.

## Required next checks

1. Run the branch CI: `cargo test --lib --locked --target x86_64-unknown-linux-gnu`, Windows target check, release build, PE inspection and package checksum tests.
2. Confirm the JSON serializer emits structurally valid JSON and all tests pass.
3. On Windows, record a game session with recording enabled and confirm the sessions folder contains matching CSV and JSON files.
4. Mark a lag event and confirm the incidents folder contains CSV, TXT and JSON sidecars; check that the exported JSON omits the full executable path.
5. Confirm session/incident rotation retains whole bundles (30 sessions, 60 incidents).
6. Test Event 41 fixture outputs: bugcheck code, non-zero power-button timestamp, zero/zero ambiguity, and absent data.
7. Ask for an independent review of the evidence schema/fingerprint design before beginning baseline comparison and experiment execution.

---

# Boostopia - next session (after V12.1.4.1 pipeline fixes)

**State: V12.1.2-V12.1.4.1 are UNCOMPILED, UNTESTED, UNBUILT. The CI pipeline exists but has NEVER RUN.** Native Windows runtime: UNVERIFIED.

## Do first: set up the private repo and run CI (`tools/CI_SETUP.md`), then bring back the first run's logs
Pass criteria (nothing is claimed until seen in a real run): Linux `cargo test --lib --target x86_64-unknown-linux-gnu` (expect 123), gnullvm `cargo check`, `tools/build-windows.sh`, PE imports listed, package + `SHA256SUMS.txt` produced. Expect to fix first-run issues: toolchain asset name/version, clang sysroot for the triple, new Windows-only code compile errors.
Already done in V12.1.4.1: `LLVM_MINGW_SHA256` pinned (verified), scripts run via `sh`, no token, PE32+ AMD64 gate + 14 packager tests. First CI step to watch: "Script checks" (needs git modes 100755: see `tools/CI_SETUP.md` step 2). Then: V12.1.5 provenance fix (see PULSE_AUDIT.md); native Windows acceptance + PDH 500 ms interval measurement; V12.2.

## Older checklist (superseded by CI)
Expected: `cargo test --lib` = 123 passed. Likely first compile fixes: `win::volume_guid_of_path`/`volume_guid_of_letter`, `Pdh` (Mutex<CollectState>, collect() -> bool), `main.rs` call sites. Report any failure verbatim; do not claim success otherwise.

## Native Windows acceptance (all UNVERIFIED)
Packaged EXE launches with only portable-folder files; 2-minute game session; schema-2 CSV (first ~1-2 s of PDH columns empty by design; `vol` equals the game's drive and stays empty for a directory-mounted volume); `typeperf` comparison for DPC/interrupt/write latency; confirm PDH LogicalDisk instance is `X:`; junction/symlink/SUBST/UNC cases; simulate PDH failure if possible; schema-1 (16-column) CSVs still load; no `pulse:` contradiction log lines.

## Open
Measure real PDH intervals (`last_interval_ms`) before treating 500 ms as validated. HardwareFacts gaps. No PULSE consumer. V12.2 not started.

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
