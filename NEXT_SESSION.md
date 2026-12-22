# Boostopia — next session (Milestone 0: reconnect the Redline Web UI)

**Current branch:** `dev/redline-integrated-foundation`  
**Current application source commit:** `835488523d5d8d89f67c9ae5363ebf249f041d4f`  
**Product UI:** the supplied Redline Phantom v7.4 WebView in `web/index.html` is authoritative. Do not replace it with native GDI or build a parallel UI.

## Verified CI evidence
GitHub Actions run [#50974791583](https://github.com/foldedchaircmd/boostopia/actions/runs/50974791583) completed successfully on 22 Dec 2026 for application source commit `835488523d5d8d89f67c9ae5363ebf249f041d4f`: required-file/script-syntax checks and 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed. The package's outer SHA-256 and all five internal payload hashes were verified.
GitHub Actions run [#50969248457](https://github.com/foldedchaircmd/boostopia/actions/runs/50969248457) completed successfully on 22 Dec 2026 for application source commit `249c38884a82d785b62003d90c766db0b18258a7`: 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed. The generated package's five-file `SHA256SUMS.txt` manifest was downloaded and fully verified.
GitHub Actions run [#50967700646](https://github.com/foldedchaircmd/boostopia/actions/runs/50967700646) completed successfully on 22 Dec 2026 for application source commit `43b1b160cf7827d38e8d17df3cccbca00bd740af`: 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed.
GitHub Actions run [#50825663213](https://github.com/foldedchaircmd/boostopia/actions/runs/50825663213) completed successfully on 21 Dec 2026 for application source commit `a663a230969ec6285830a58f33b97fc5ece385e5`: 205 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection, package and upload all passed.
GitHub Actions run [#50823249088](https://github.com/foldedchaircmd/boostopia/actions/runs/50823249088) completed successfully for application source commit `227f91c8d67766c5c4390f4ebbc33cee66f6df1d`: 203 Linux tests passed; the Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and package upload all passed.
GitHub Actions run [#50816085801](https://github.com/foldedchaircmd/boostopia/actions/runs/50816085801) completed successfully on 21 Dec 2026 for application source commit `fe7f19be58c6a30e8e29e6e7e8600f53208c0ce1`: 203 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection, package and upload all passed.
GitHub Actions run [#50814687113](https://github.com/foldedchaircmd/boostopia/actions/runs/50814687113) completed successfully on 21 Dec 2026 for application source commit `af164cb5fa5e7aaba84bc6c9f65bcdacf755cd2c`: 203 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection, package and upload all passed.
GitHub Actions run [#78](https://github.com/foldedchaircmd/boostopia/actions/runs/50452568050) completed with conclusion **success** on `session2-provenance`, commit `0232c127367cd70a9bb5668b6dd5fd5a2d7d3a4b`, on 19 Dec 2026. The research brief records 190 Linux library tests and a Windows cross-build/package. This is baseline evidence for that commit only; rerun CI for every new development commit.

## Gate 0 status
The CI pipeline has passed on the referenced session branch. Gate 0 is **not closed**: native Windows package launch/acceptance, the PDH interval measurement, and native visual QA remain unverified. Cross-compilation is not runtime acceptance.

## Current Milestone 0 work
- [x] Restore the correct Redline/WebView development foundation from source commit `fb96edb25ae9d67c6f381ea560614c5d2f4a685b`.
- [x] Commit `docs/WEBVIEW_INTEGRATION_CONTRACT.md` and make Web UI integration mandatory for every feature.
- [x] Add a request-ID envelope and native accepted/rejected acknowledgements while retaining legacy string-action compatibility.
- [x] Run Linux library tests: **203 passed, 0 failed** (GitHub Actions run #50806461140).
- [x] Run the locked Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package; all passed in run #50806461140.
- [x] Verify the package SHA256SUMS manifest; all packaged-file hashes passed.
- [x] Verify canonical-state snapshot build: [GitHub Actions run #50810401367](https://github.com/foldedchaircmd/boostopia/actions/runs/50810401367) — 203 tests passed; Windows check/build/package all passed.
- [ ] Smoke-test packaged application on native Windows: launch, bridge acknowledgement/rejection, Game Library actions, status results, telemetry and game detection. **Still unverified.**
- [x] Carry request IDs through the serialized worker queue and back to Redline; show accepted/running/completed/failed lifecycle events. Batched journaled commands report explicit success/failure; other result types report completion without assuming full success.
- [x] Add explicit outcomes for Boost Start/Stop, Auto-Clean, event-log queries and report export; surface partial failures and report/history write errors.
- [x] Aggregate top-level and nested worker jobs per request; wait for dispatch to finish and the pending count to drain before terminal completion. Queue rejection and shutdown skips report failure.
- [x] Add explicit partial outcomes for store-library scanning and hardware inventory, including inaccessible source counts and unavailable primary fields.
- [x] Add source-level availability for startup inventory and cleanup preview: registry open/enumeration errors, Startup-folder access and item errors, cleanup-root/read errors, bounded scan truncation and Recycle Bin query failure now flow through structured reports into canonical capability states `ready` / `partial` / `not_loaded`. Diagnostic detail is retained on the canonical capability snapshot and Redline document root.
- [x] Render Startup Inventory items and Cleanup Preview category/size/file results in their existing Redline pages from canonical native state; partial-source diagnostics are visible. Startup item switches dispatch to the existing worker/journal command and refresh from returned native inventory.
- [x] Connect cleanup-category selection and Delete Selected to validated native actions. The native delete path retains the existing confirmation, serialized worker execution, post-clean refresh and warning when the preview was partial. File deletion is permanent and is not an undo-journal operation.
- [x] Make the Windows-startup preference switch authoritative: it no longer changes or persists its local state before the native registry operation reports the resulting value. Remove misleading preview suffixes from actual Boost/Mark Lag actions and label the power-down sequence as a preview.
- [ ] Extend source-level capability reasons to remaining controls/diagnostics and add worker cancellation/timeouts.
- [x] Add per-metric source, observation time, age, freshness, quality and missing-reason provenance to the canonical metrics snapshot; include initial feature capability/state/reason records in canonical state.
- [x] Define schema-v1 timestamped/sequence-numbered canonical state snapshots and replay after Web UI initialization; retain latest state across SPA navigation and reapply after page rendering.
- [ ] Finish auditing all `data-demo`, `data-tweak`, `data-pref`, `data-switch` and `data-game-action` controls. Startup registration and startup-entry switches now wait for native state; cleanup selection/deletion and Boost/Mark Lag route to native handlers. Remaining pages/actions still need a complete end-to-end audit.
- [ ] Review the size/cadence cost of serializing Startup Inventory and Cleanup Preview arrays within each canonical snapshot; move larger details to change-deduplicated native channels if profiling shows material WebView overhead.

## Verified Windows build artifact
- Workflow run: https://github.com/foldedchaircmd/boostopia/actions/runs/50974791583
- Application source commit: `835488523d5d8d89f67c9ae5363ebf249f041d4f`
- Package: `Boostopia-83548852-portable-windows-x64.zip`
- SHA-256: `54eb57246db9f1f506eba38f708fb77365d6a0ac53d90ec29c79ecdaccc704c1`
- Internal `SHA256SUMS.txt` manifest: all five payload files verified.
- `BUILD_INFO.txt` confirms PE32+ AMD64 for the executable and bundled WebView2 loader. It explicitly states the package was cross-built on GitHub-hosted Linux; native Windows runtime remains unverified.

## Next implementation slice
Continue Milestone 0 with the remaining control audit across Benchmarks, Game Library, Crash Center, settings and all local preview controls. Extend capability reasons to other diagnostics, add bounded worker cancellation/timeouts, and measure canonical-state payload/cadence overhead now that Startup/Cleanup details are present. Native Windows smoke testing remains a required gate: launch the packaged build, verify WebView2 bridge actions, startup registration and entry toggles, cleanup scan/category selection/deletion, request lifecycle and failure feedback, and restoration behavior. Preserve existing game IDs, page IDs, worker serialization, process identity checks, journal-before-mutation and restore behavior.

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
