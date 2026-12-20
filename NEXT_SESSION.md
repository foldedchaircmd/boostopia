# Current development handoff — 2026-12-20

> This section is authoritative for the current evidence-foundation branch. Older V12.1 notes below are historical.

## Branch protection layout

- `session2-provenance` is preserved untouched as the original baseline.
- `stable-version` is an exact clone of `session2-provenance` at `734b0b574f6a27ca78919fb9cf50a53fd0e0e483`.
- `dev/evidence-foundation` is the isolated feature branch. Draft PR #5 targets `stable-version`.
- `ui/redline-v74-exact-webview-merge` remains separate and untouched.
- The available GitHub integration can create branches but does not expose a branch-rename/delete operation. The old `session2-provenance` name therefore remains as an extra recovery point; `stable-version` is the exact working stable clone.

## Current development head

- Branch: `dev/evidence-foundation`
- Last validated application-source head: `a8068d6f817684652f29921c2bf84f94a4b04c74`. Subsequent branch commits update the changelog, handoff and master-plan documentation only.
- PR: https://github.com/foldedchaircmd/boostopia/pull/5 (draft, not merged; base `stable-version`).
- CI run: https://github.com/foldedchaircmd/boostopia/actions/runs/50635600606 — **success** on the exact head above.
- Linux library tests: **206 passed**.
- Windows x64 target check, release build, PE inspection and package upload: **passed**.
- Workflow artifact ID: `17369932342`.
- Workflow artifact ZIP SHA-256: `fc7b04e9f6d172f6734f17c6207d2519cf0f85e7dc49fa2ebb24e3163b06ad54`.
- Inner portable package ZIP SHA-256: `ecaf20210ca25d8b2ed7bbf188f6c2bea5f65a7fba0f182c349947ec5944bbdd`.
- Native Windows runtime: **not yet tested**.

## Implemented in V12.2 source

- Event 41 classification is conservative: non-zero bugcheck, non-zero PowerButtonTimestamp evidence, zero/zero ambiguity and incomplete data are distinct.
- `src/core/evidence.rs`: local session evidence schema v2; FNV-1a-128 run grouping key; game basename/source, executable file size and modified-time hints, hardware and configured-profile context. JSON omits the full path and account names. Configured preference flags do not assert the corresponding Windows operation succeeded. Non-finite readings serialize as JSON null; the fingerprint is not a content hash.
- `schemas/session-evidence-v2.schema.json`: published JSON Schema 2020-12 contract; CI checks that the schema file is valid JSON.
- Evidence sidecars use atomic replacement. Read-only platform inventory and manual Event Log fallback have bounded process timeouts (15 s / 12 s). Session append, index append and retention failures are logged.
- Recorded sessions write CSV + JSON; marked incidents write CSV + TXT + JSON. Retention counts bundles, not sidecar files.
- `src/core/inventory.rs`: tested parser/status mapping for memory modules, Secure Boot/TPM/VBS/Memory Integrity, BIOS/system details and physical disk provider data.
- PC & Hardware page displays provider-reported facts. No guessed memory-channel count, generic anti-cheat verdict, serial, disk temperature or automatic security-setting change.
- Crash/freeze collection includes additional storage/controller/paging/NTFS event evidence with cautious interpretation.
- Docs: `docs/BOOSTOPIA_EVIDENCE_FORMAT.md` and `docs/READ_ONLY_PLATFORM_INVENTORY.md`.

## Required native Windows acceptance

1. Run the latest dev/evidence-foundation Windows package on Windows and verify normal startup, tray behavior and PC & Hardware scrolling/responsiveness.
2. Enable session recording, run a game for a few minutes, stop it, and confirm matching CSV + JSON sidecars are present in `%LOCALAPPDATA%\\Boostopia\\sessions`.
3. Inspect JSON: basename only, no full install path/account name; file size/mtime present where available; missing and non-finite metrics remain null; schema version is 2; the configured-profile object describes settings, not confirmed applied operations; fingerprint label is fnv1a-128-v1. Validate it against schemas/session-evidence-v2.schema.json.
4. Mark a lag event and confirm the incident folder contains CSV + TXT + JSON.
5. Confirm rotation retains up to 30 session bundles and 60 incident bundles.
6. Verify Event 41 wording against fixture cases; do not induce a real power loss as a test.
7. Check memory module clock/type/form-factor/rank, Secure Boot/TPM/VBS/HVCI, BIOS/system model and physical disk provider behavior. Test on another system/VM where providers are absent and ensure missing data stays unknown.
8. Confirm the 15-second inventory timeout and 12-second manual Event Log fallback do not freeze the UI, and no Windows setting is changed.

## Independent review requested

Before starting baseline comparison / experiment execution, ask Claude to review the exact PR #5 head read-only. Focus on JSON Schema v2 correctness versus actual emitted documents, fingerprint privacy/stability, configured-versus-applied profile semantics, CIM units/current TPM method result mapping, Event 41 and storage-event wording, subprocess timeout/output handling, atomic persistence, serialized-worker responsiveness, retention ordering and failure handling. Request file/line-specific findings and severity; do not let the review merge or push changes.

## Next implementation milestone

After native Windows acceptance and the independent review: V12.3 baseline comparison and evidence importer, then the F01 controlled experiment harness. Do not add automatic optimization selection or new system-mutating tweaks until the measurement pipeline is trustworthy.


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
