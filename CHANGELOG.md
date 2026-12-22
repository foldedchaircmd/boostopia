## 2026-12-22 — Milestone 0 partial: native Cleanup controls and truthful startup state
- Added category index/name/description, administrator/optional flags, selected state, byte size and eligible file count to the canonical Cleanup Preview data consumed by Redline.
- Maintenance now renders selectable categories and a selected-size estimate. Category selection uses a validated native action; Delete Selected invokes the existing serialized cleanup worker, keeps its native confirmation, refreshes the preview after completion, and adds an explicit warning when source inspection was partial. File deletion is permanent and is not an undo-journal operation.
- The quick drawer's Boost and Mark Lag actions no longer carry misleading preview aliases/notices; both route to the real native handlers. The exit-animation button is labelled as a power-down preview because it does not close the native application.
- The Windows-startup preference no longer updates/persists a local value optimistically. It disables while awaiting the native registry result, then adopts the authoritative value returned by the host; rejected or unavailable requests restore the control.
- **CI verified:** run [#50974791583](https://github.com/foldedchaircmd/boostopia/actions/runs/50974791583) passed for `835488523d5d8d89f67c9ae5363ebf249f041d4f`: required-file/script-syntax checks and 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed.
- **Artifact verified:** `Boostopia-83548852-portable-windows-x64.zip`, SHA-256 `54eb57246db9f1f506eba38f708fb77365d6a0ac53d90ec29c79ecdaccc704c1`; all five packaged-file entries passed the internal `SHA256SUMS.txt` manifest. Native Windows runtime remains unverified.
- **Still open:** full audit of remaining UI controls/pages, structured outcomes for other diagnostics, worker cancellation/timeouts, canonical state payload profiling and native Windows acceptance.

## 2026-12-22 — Milestone 0 partial: Startup/Cleanup Redline data integration
- Added native Startup Inventory items and Cleanup Preview category rows (counts, bytes, selected state) to the sequenced canonical state snapshot. The Redline Startup and Maintenance pages now render those native results, including loading, empty and partial-source states; the old Startup copy claiming the page could not access Windows sources was removed.
- Startup entry switches submit an index-based action through the validated native bridge. The existing serialized worker still performs the journaled `Cmd::Startup` operation and refreshes the inventory after the command; UI state is taken from the returned native snapshot, not an optimistic browser toggle.
- Clarified that the Maintenance Smart Auto-Clean switch is local preview only and does not enable the native Auto-Clean engine. Disk Cleanup is described as read-only preview. Standby List purge is labeled as an immediate action and now requires a confirmation warning about possible temporary stutter and the lack of guaranteed FPS gains.
- **CI verified:** run [#50969248457](https://github.com/foldedchaircmd/boostopia/actions/runs/50969248457) passed for `249c38884a82d785b62003d90c766db0b18258a7`: 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed.
- **Artifact verified:** `Boostopia-249c3888-portable-windows-x64.zip`, SHA-256 `9adeff26b182096b540c8388fa29a59e999d77c76ada7c6bde5566f6146ea98f`; all five packaged-file entries passed the internal `SHA256SUMS.txt` manifest. Native Windows runtime remains unverified.
- **Still open:** full UI control/action audit, source-level outcomes for remaining diagnostics, worker cancellation/timeouts, canonical snapshot payload profiling/deduplication, and native Windows acceptance.

## 2026-12-22 — Milestone 0 partial: startup and cleanup source availability
- Startup Inventory now distinguishes valid empty registry/folder sources from unavailable or inaccessible sources. Registry opening and enumeration errors, values beyond the 512-entry bound, Startup-folder read/entry failures, and StartupApproved state-read errors are retained as structured diagnostics.
- Cleanup Preview now reports unavailable cleanup roots, directory/entry/metadata read errors, category scans that reach the 200,000-entry bound, and Recycle Bin size-query failures. Missing optional paths remain valid empty sources rather than false access failures.
- The serialized worker returns typed startup/cleanup reports. Request lifecycle completion is failed when a report is incomplete; the canonical feature capability snapshot reports `ready`, `partial`, `loading`, or `not_loaded` with a reason and diagnostic detail. Redline retains the state/detail on the document root; the visual note treatment remains a follow-up.
- Added cleanup walker regression tests for bound truncation and optional missing roots.
- **CI verified:** run [#50967700646](https://github.com/foldedchaircmd/boostopia/actions/runs/50967700646) passed for `43b1b160cf7827d38e8d17df3cccbca00bd740af`: 207 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection, package and upload all passed.
- **Artifact verified:** `Boostopia-43b1b160-windows-x64-gnullvm.zip`, SHA-256 `71efcd7e41b5143e12bdc22f31488954fd952d77f6710bfeb715b710115e3f9c`; all five packaged-file entries passed the internal `SHA256SUMS.txt` manifest.
- **Still open:** visible diagnostic notes in Startup/Cleanup views, preview/demo/local-only control audit, structured outcomes for remaining diagnostics, worker cancellation/timeouts and native Windows runtime acceptance.

# Changelog

## 2026-12-21 — Milestone 0 partial: metric provenance and feature capability snapshots
- Redline's canonical metrics payload now includes per-metric availability, missing reason, source, unit, freshness, quality, observation time, age and max age for CPU, memory, commit, process/thread counts, memory-list, game-process, and PDH readings.
- System Pulse contexts are captured during idle monitoring as well as active game sessions. This keeps the latest system provenance available in the Overview even when no game is being boosted; process-scoped metrics remain NotApplicable outside a game session.
- Added explicit Pulse provenance tests for CPU sensor failure versus first-sample priming and for process/thread count values and their Win32 source.
- Added initial canonical feature capability/state/reason records for Game Library, game detection, boost, Black Box, privileged operations, startup, event logs, hardware inventory and cleanup preview. Redline retains these records and their states on the document root.
- **CI verified:** run [#50825663213](https://github.com/foldedchaircmd/boostopia/actions/runs/50825663213) passed for `a663a230969ec6285830a58f33b97fc5ece385e5`: 205 Linux tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and package upload all passed.
- **Artifact verified:** `Boostopia-a663a230-windows-x64-gnullvm.zip`, SHA-256 `458fa6cfc9c6dd84d77d1393d4a6c7b6e96f2ce30f3307004f205a7ae13abd3f`; all five payload files passed the internal `SHA256SUMS.txt` manifest. Native Windows runtime remains unverified.
- **Still open:** source-level availability for startup inventory and cleanup preview, structured outcomes for remaining diagnostics, worker cancellation/timeouts, preview/demo audit, and native Windows acceptance.

## 2026-12-21 — Milestone 0 partial: read-only scan and hardware availability outcomes
- Game Library discovery now records inaccessible Steam libraries, directory-entry failures, unreadable/malformed Steam manifests and unreadable Epic manifests. Redline receives an explicit success/partial-failure outcome alongside the unchanged Game Library result payload.
- A clean empty store scan is described as “no store-managed games found in available sources”, not as proof that no games are installed; custom or unsupported libraries may still exist.
- Hardware inventory now reports which primary fields were unavailable (OS, CPU, physical memory, GPU, display, power plan, commit or pagefile) and marks the request partial instead of returning an unqualified success when those fields are missing.
- **Still open:** source-level availability for startup inventory and cleanup preview, structured outcomes for other diagnostic jobs, cancellation/timeouts, per-feature capability/provenance, preview/demo audit and native Windows acceptance.
- **CI verified:** run [#50823249088](https://github.com/foldedchaircmd/boostopia/actions/runs/50823249088) passed for `227f91c8d67766c5c4390f4ebbc33cee66f6df1d`: 203 Linux tests passed; Windows check, release build, PE inspection and package upload all passed.
- **Artifact verified:** `Boostopia-227f91c8-windows-x64-gnullvm.zip`, SHA-256 `5d3583de7a6ffbcc785eeaec2589ed81059a6d3df800123003e95222208a01bc`; all five payload files passed the internal SHA-256 manifest.

## 2026-12-21 — Milestone 0 partial: request-level worker aggregation
- Added a per-request tracker for successfully queued jobs, in-flight work, result messages and failures. Dispatch remains open until the native action handler finishes enqueueing, preventing a fast first worker result from completing a multi-job action prematurely.
- Nested follow-up jobs inherit the originating request ID and increment the same pending count. Redline receives one running event and one terminal completed/failed event only after the pending count drains to zero.
- Worker results are summarized with de-duplicated, bounded messages. Queue-unavailable/rejected operations and jobs skipped after shutdown begins are reported as failures rather than left pending.
- **CI verified:** run [#50816085801](https://github.com/foldedchaircmd/boostopia/actions/runs/50816085801) passed for `fe7f19be58c6a30e8e29e6e7e8600f53208c0ce1`: 203 Linux tests passed; Windows check, optimized release build, PE inspection and package upload all passed.
- **Artifact verified:** `Boostopia-fe7f19b-windows-x64-gnullvm.zip`, SHA-256 `45afb3054c9b5e7b26172b5f305a1157143557e6b7edb174782ec84e6e1074f7`; all five payload hashes in the internal manifest passed. Native Windows runtime remains unverified for this package.
- **Still open:** structured outcomes for remaining diagnostic/read-only jobs, cancellation/timeouts, per-feature capability/provenance, preview/demo audit and native Windows acceptance.

## 2026-12-21 — Milestone 0 partial: explicit outcomes for selected worker operations
- Added structured worker success/failure results for Boost Start, Boost Stop restoration, Auto-Clean, Windows event-log inventory and report export. Restore conflicts/failures, unavailable service state, insufficient privilege, failed cleanup sub-operations and event-log source errors no longer look like unqualified success.
- Auto-Clean records whether its history row was saved; a failed history write is reported as partial completion. Report export now returns a failure instead of opening a path after a failed directory or file write.
- Redline receives the explicit outcome through the existing correlated request ID. Existing native state/result handling remains in place, and duplicate status notifications use the same message where appropriate.
- **Still open:** request-level aggregation for actions that enqueue multiple worker jobs, structured outcomes for remaining diagnostic/read-only jobs, cancellation/timeouts, and native Windows runtime acceptance.
- **CI verified:** run [#50814687113](https://github.com/foldedchaircmd/boostopia/actions/runs/50814687113) passed for `af164cb5fa5e7aaba84bc6c9f65bcdacf755cd2c`: 203 Linux tests passed; Windows check, optimized release build, PE inspection and package upload all passed.
- **Artifact verified:** `Boostopia-af164cb-windows-x64-gnullvm.zip`, SHA-256 `039ba50f3e02bdd75b8d7dae97aa018e585548121f9520334cd86459b9404675`; all five payload hashes in the internal manifest passed.

## 2026-12-21 — Milestone 0 partial: correlated worker request results
- Each Web UI request ID now travels with jobs placed on the existing serialized worker queue, including nested follow-up jobs. Worker progress and results return to Redline with the originating ID; legacy unwrapped actions and uncorrelated background work remain supported.
- Redline now distinguishes native acceptance, worker running, completed and failed outcomes, keeps a request pending until a terminal result, and avoids double-toasting a status already shown through the compatibility status channel.
- Batched journaled commands now emit a structured success/failure result based on every command's `Result`; other worker result types report completion without overstating partial operation success. Synchronous native actions report handler completion and retain their operation-specific status text.
- Jobs skipped after shutdown begins now return a failed lifecycle event instead of leaving a correlated request pending forever.
- **Still open:** richer structured outcomes for non-batch worker operations, cancellation/timeouts, per-feature capability/provenance, and native Windows runtime acceptance.

## 2026-12-21 — Milestone 0 partial: canonical native state snapshot and replay
- Added schema-v1 `receiveState` snapshots with monotonically increasing delivery sequence and native observation timestamp.
- The snapshot combines current status, live telemetry, compact Game Library selection/count, detected-game state, active boost-session state, startup preference and application metadata. Full Game Library payloads/covers remain on their existing channel to avoid retransmitting large images on every telemetry tick.
- Native state is replayed after the Web UI ready handshake. Redline retains the newest sequence, ignores out-of-order snapshots and reapplies state after SPA page rendering.
- The existing footer source line now distinguishes connecting, live and stale bridge state. Missing metric values remain unavailable through the existing metric receiver.
- **CI verified:** GitHub Actions run [#50810401367](https://github.com/foldedchaircmd/boostopia/actions/runs/50810401367) completed successfully on 2026-12-21 for commit `14950b84132021980f27b1ce2f727a9770bc1950`: 203 Linux library tests passed; Windows gnullvm check, optimized release build, PE32+ AMD64 inspection and portable package upload all passed.
- **Artifact verified:** `Boostopia-14950b84-windows-x64-gnullvm.zip`; internal package SHA-256 `1809d1fbc0886aa90e95302994f7a764ee7ffe0ae64df654db91ef3b2cc77a98`; every packaged-file entry in `SHA256SUMS.txt` verified.
- **Still open:** request-correlated worker completion outcomes, per-feature capability/availability and per-metric provenance, plus native Windows runtime acceptance.

## 2026-12-21 — Milestone 0 partial: WebView request acknowledgements
- Added a bounded request envelope (`__boostopia_request__:<request-id>:<action>`) with a pure-Rust parser and regression tests; legacy plain-string actions remain supported during migration.
- Native routing validates supported commands and game identifiers before returning an explicit accepted/rejected acknowledgement to the Web UI. The acknowledgement means **accepted for dispatch**, not operation success; existing native status and worker-result paths remain responsible for actual outcomes.
- Redline's existing bridge and Game Library controls now wait for native acknowledgement instead of displaying success-style messages immediately after posting a WebView2 message. Background initial-state requests do not generate acknowledgement toasts.
- Unsupported, malformed and stale game-action requests are visibly rejected rather than silently ignored.
- **CI verified:** GitHub Actions run [#50806461140](https://github.com/foldedchaircmd/boostopia/actions/runs/50806461140) completed successfully on 2026-12-21 for commit `933c9bf414fe70ef8a33d5f8ddf53bc0c0368193`: 203 Linux library tests passed; Windows `x86_64-pc-windows-gnullvm` check, optimized release build, PE32+ AMD64 import inspection, portable packaging and artifact upload all passed.
- **Artifact verified:** `Boostopia-933c9bf4-windows-x64-gnullvm.zip`; internal SHA-256 `90cc7da203098cb93a4c7bc10fc85d0971d65c9d3aa50319f96da4e4bf128a3f`; package SHA256SUMS verified.
- **Still unverified:** native Windows launch, actual WebView2 interaction and native visual QA. Final worker-result correlation and canonical state snapshots/navigation replay remain open Milestone 0 work.

## V12.1.4.1 - Build pipeline fixes (2026-12-18) - NO APP SOURCE CHANGES; PIPELINE STILL NOT RUN IN GITHUB ACTIONS
- **Invocation:** workflow and docs now run `sh tools/build-windows.sh` and `sh tools/ci/install-llvm-mingw.sh` (mode-independent). `tools/build-windows.sh` content unchanged; git mode must be 100755 (ZIP carries 0755; CI_SETUP.md gives `git update-index --chmod=+x`; a new CI step fails early if the three scripts are not 100755). `.gitattributes` forces LF for `*.sh`, `*.py`, `*.env`, `*.yml`.
- **No cross-repo credential:** removed `GH_TOKEN`/`GITHUB_TOKEN` from the workflow and installer. The public upstream release API is called unauthenticated (rate limits only degrade the optional digest cross-check to a warning).
- **Pinned digest:** `LLVM_MINGW_SHA256=534b92e067b22a6b4441f48ae9240a3341b17825d04d577eab0cf85c44b4deda` for `llvm-mingw-20260616-ucrt-ubuntu-22.04-x86_64.tar.xz`. Verified by (1) `sha256sum` of a direct download from the official release URL (82,188,288 bytes, `xz -t` OK) and (2) GitHub's recorded asset digest on the upstream release page; identical. Installer now **fails closed**: empty/malformed pin, hash mismatch or missing asset abort. Exercised locally (real download): good pin passes; empty, malformed, wrong pin and missing asset exit non-zero.
- **Packager:** `package_windows.py` verifies EXE and every bundled DLL are PE32+ AMD64 (pure-Python header parse), rejects wrong architecture/non-PE/EXE-DLL mix-ups before packaging, and records architectures in `IMPORTS.txt` and `BUILD_INFO.txt`. New `tools/ci/test_package_windows.py`: 14 tests, all pass locally. Real llvm-mingw DLLs: x86_64 accepted; i686, armv7, aarch64 rejected. ARM64EC reports AMD64 (known limitation).
- Syntax validated: `sh -n`/`dash -n` on both shell scripts and `toolchain.env`, `py_compile` on both Python files. No shellcheck available here.
- **Not done:** the GitHub workflow was NOT run; no Rust toolchain was installed; no cargo test/check/build; no EXE produced. Rust source, target, linker config, `Cargo.lock` and app features untouched. Native Windows runtime: UNVERIFIED.

## V12.1.4 - Build pipeline (2026-12-18) - NO SOURCE CHANGES TO THE APP; PIPELINE NOT YET RUN
- Added `.github/workflows/windows-build.yml` (workflow_dispatch + push to main + PR; read-only token; no secrets): job 1 `cargo test --lib --locked --target x86_64-unknown-linux-gnu`; job 2 `cargo check` + unchanged `tools/build-windows.sh` for `x86_64-pc-windows-gnullvm`, PE import inspection, packaging, `SHA256SUMS.txt`, artifact upload (package only, no source).
- Pins in `tools/toolchain.env`: Rust 1.100.1, llvm-mingw 20260616. `tools/ci/install-llvm-mingw.sh` verifies the archive SHA-256 (pinned hash, else GitHub's recorded release-asset digest with a warning; refuses unverified archives). The asset name is an unverified expectation; CI fails with the asset list if it is wrong.
- `tools/ci/package_windows.py`: ships all non-system imports found in the runtime, fails on unresolved ones, checks libunwind.dll equals the one used for linking, records exact versions. Logic tested locally with a fake objdump only.
- Docs fix: Linux tests need `--target x86_64-unknown-linux-gnu` (`.cargo/config.toml` defaults to Windows). New `tools/CI_SETUP.md`.
- Nothing has been compiled, tested or built. Native Windows runtime: UNVERIFIED.

## V12.1.3 - Final PULSE correctness gate (2026-12-18) - SOURCE FIXES ONLY, STILL NOT COMPILED, NO EXECUTABLE
- **PDH collection state:** `Pdh::collect()` now returns whether `PdhCollectQueryData` returned ERROR_SUCCESS and records it in the pure `core::collect::CollectState`. Only successful collections advance the valid interval. A failure resets the chain (priming required again: two consecutive successes, >= 500 ms apart, with no failure in between), so no old counter value can look fresh and a rate is never averaged across a failure gap. `value()`, `array()`, `dvalue()` and `drive_verified()` are all gated on it. Per-counter CStatus is still checked (`cstatus_usable`: VALID_DATA/NEW_DATA only) on both single and array reads.
- **PDH open:** all four pdh.dll entry points are resolved before `PdhOpenQueryW`, so a late failure cannot leak an opened query.
- **ClockSkew removed:** variant, `involves()` arm, detector and its dead tests deleted (Fresh readings with max_age <= 3000 ms on one session clock cannot differ by > 5000 ms). Threshold NOT lowered. Time validity remains per-reading (`Freshness`).
- **Volume GUID resolution and fail-closed behaviour: unchanged.**
- Tests: `core/collect.rs` +10 (success, failure, retry, priming, interval boundary, CStatus); ClockSkew tests -5. Static count: 123 lib `#[test]` (+2 in `exec.rs`, outside `cargo test --lib`). **None executed.**
- 500 ms interval remains provisional/unmeasured; `last_interval_ms()` exposes the actual interval for native measurement.
- **Toolchain blocker:** no cargo/rustc/rustup/clang/llvm-mingw/libunwind.dll present; `static.rust-lang.org` and `sh.rustup.rs` are unreachable from this sandbox (connection closed, no x-deny-reason header), so no official Rust toolchain could be installed. Nothing was substituted. No test run, no `cargo check`, no release build, no PE inspection, no package of binaries.
- Native Windows runtime: UNVERIFIED.


## V12.1.2 — Release validation & PULSE correctness (2026-12-18) — SOURCE FIXES ONLY, NOT COMPILED, NO EXECUTABLE
- **Clock skew:** `find_contradictions()` now compares only `Freshness::Fresh` readings (was: everything except `Stale`, so `Aging` readings could trigger a false `ClockSkew`). Regression tests: aging never participates, any gap; FutureDated/Untimed excluded. The old positive test `clock_skew_detected` relied on an Aging reading and was replaced. **Finding:** with `max_age_ms <= 3000` and Fresh-only inputs, two readings can differ by at most 3000 ms, so the >5 s `ClockSkew` check is now unreachable by construction (dead check, not a bug). Decide in V12.2: remove it, or compare against a threshold below `max_age_ms`.
- **Volume identity:** first-drive-letter extraction removed. New `win::game_volume_letter()` resolves the game file's real volume (`CreateFileW` + `GetFinalPathNameByHandleW(VOLUME_NAME_GUID)`, follows junctions/symlinks/mount points), maps each drive letter through `GetVolumeNameForVolumeMountPointW`, and the pure `pulse::prove_volume_letter()` accepts exactly one GUID match; zero/several/non-GUID => unknown. The PDH `LogicalDisk(*)` instance list must also contain `X:` (`Pdh::drive_verified()`); until then LogicalDisk metrics and the `vol` column stay empty.
- **PDH timing:** `Pdh` tracks collection times; `value()`/`array()` return None unless >= 2 collections exist and the last two were >= 500 ms apart (`PDH_MIN_INTERVAL_MS`). The priming collection in `open()` counts as #1. Applies to all PDH reads (incl. instantaneous queue length, conservatively). Idle auto-clean PDH is covered too.
- Tests: +4 net (118 lib tests expected; was 114). **None executed** - see blockers.
- **Not done / blockers:** no Rust toolchain, clang, mingw binutils or `libunwind.dll` in this environment, so no `cargo test`, no gnullvm check, no release build, no PE inspection, no EXE/DLL package. Source is a package, not a release.
- Native Windows runtime: UNVERIFIED.


## V12.1 — Pulse Wiring & Telemetry Correctness (source only; no new executable)
Fixed (data trust, no new optimisation actions):
- CPU, available memory and commit are `Option` from producer to storage: `Sample`, `autoclean::Sample`, UI state, session summary. A real 0 stays 0; a failed read stays missing.
- `GetSystemTimes` success is checked; CPU needs a baseline and a successful read, else it is unavailable (not 0 %). `mem_status()`/`perf_info()` failure now invalidates the previous value (it used to linger as if current).
- Auto-clean bug fixed: a missing available-RAM reading used to be 0 MB and satisfied the "low available RAM" trigger; missing data can no longer trigger. Back-off ignores an unmeasurable gain.
- Cleanup reports (standby purge, auto-clean record/CSV/balloon) print "unavailable" instead of a fake "0 -> 0 MB" delta; `AcRecord.gain_mb` is `Option`.
- Game volume identity is stored (`Sample.vol`, `St.gdrive`); non-`X:\` paths stay unknown (no silent `C:`, no `'?'`). Unknown volume => no LogicalDisk counters are opened.
- Pulse: `Scope::NotApplicable` / `Scope::UnknownVolume` replace pid-0 and `'?'` placeholders; `MetricId`↔`Unit` and ↔`Scope` are validated (`UnitMismatch`, `ScopeMismatch`; fail closed; pid 0 and Device scopes rejected).
- Pulse: `PulseContext::get` now returns the context-adjusted quality with the value and refuses conflicting same-id/same-scope sources; new strict `decision()` (Estimated or better) and explicit `decision_min()`.
- Clock-skew check now compares only fast per-sample readings and ignores stale ones (slow facts are not "skew"). Time base documented: one session-relative monotonic clock (not UTC).
Added:
- Windows collector: `pulse::from_live` (Sample + same-tick Mem/Perf + Lists) called every second in `sample_game()`; bounded in-memory history (30 contexts); contradictions logged (max 5 lines/session). Observation only.
- PDH counters: `Processor(_Total)\% DPC Time`, `% Interrupt Time`, `LogicalDisk(X:)\Avg. Disk sec/Write` (-> `DpcTimePct`, `InterruptTimePct`, `VolWriteLatencyMs`). A counter that fails to add stays Missing.
- Session/incident CSV schema 2 = schema 1 + `dpc_pct,interrupt_pct,disk_write_ms,volume` (appended, empty = unavailable). `Sample::from_csv` reads schema 1 (16 cols; legacy 0 in avail/commit -> unavailable) and schema 2. `sessions.csv` summary columns unchanged; unavailable values are empty.
Behaviour change to know: the memory-pressure finding now counts only samples where avail, commit and page-reads are all present (before, missing page-reads counted as "not pressured").
Verified (this session): `cargo test --lib` **114 passed / 0 failed** (95 baseline + 19 new) on Linux x86_64, rustc/cargo 1.91.1, full project incl. Cargo.lock v4 (no dependency removal needed). `cargo check --bin boostopia --target x86_64-pc-windows-gnu` **Finished, 0 errors** (rustc 1.100.1, mingw-w64 for build.rs/windres); 3 dead-code warnings in untouched code (`stat`, `THEMES`, `level`).
NOT done / NOT verified: the configured `x86_64-pc-windows-gnullvm` check, the Windows release build (no gnullvm std / `x86_64-w64-mingw32-clang` here), PE inspection, Wine smoke test, any native Windows runtime test. PDH counter names/units are from Microsoft's documented counter set and were NOT run on Windows: confirm with `typeperf` and a real session CSV. Shipped Boostopia.exe is still V11.4.

## V12.0 — Pulse Foundation (source only; no new executable)
- Added `core/metric.rs` and `core/pulse.rs` (22 unit tests: invalid, missing, stale, future-dated, contradictory, conflicting-source, clock-skew, legacy-zero-sentinel data).
- Added `PULSE_AUDIT.md`. Documented zero-fill defects in V11 sensors; not yet fixed.
- Verified: `cargo test --lib` 95 passed / 0 failed (73 existing + 22 new) on Linux, Rust 1.75, in a copy with the Windows-only dependency removed (Cargo.lock v4 needs newer cargo).
- NOT verified: Windows build (no Windows target installed in this sandbox) and runtime. The shipped Boostopia.exe is still V11.4.

# V11 foundation (2026-12-17)
- Added a pure design-token engine with Light, Dark and Follow System modes, six accent identities, semantic status colors, and CSS HEX parsing.
- Existing owner-drawn pages now inherit the selected V11 token palette instead of relying only on fixed palette indices.
- Added persistent appearance state for theme mode, accent, custom color, density and reduced motion.
- Replaced the flat sidebar labels with grouped PLAY / OBSERVE / LAB / SYSTEM / TRUST / PERSONALIZE navigation while preserving existing page indices and capabilities.
- Reworked the Style page into an Appearance surface with mode, accent, custom-accent status, density and reduced-motion controls.
- **Verified at the time:** 65 core tests passed and the core library checked for `aarch64-unknown-linux-gnu`.

# S1 lifecycle (reported; native verification outstanding)
- X button closes Boostopia after an orderly shutdown and restores temporary changes. The optional “Close button minimizes to tray” setting is off by default.
- Escape no longer hides the window. Tray “Quit Boostopia” uses the orderly shutdown path.
- Single-instance handling distinguishes created / already running / access denied / real failure; `--restarted` waits for the old instance.
- Admin-only restores that cannot run are kept in the journal and can be retried with UAC.

# Boostopia v1.0 — product features

Still a small native executable with no installer, telemetry, network calls, or temperature features. System changes are opt-in, journaled before mutation, and designed to be reversible.

## Existing product features

- Smart Auto-Clean is off by default and supports Gentle / Gamer presets, configurable triggers, anti-thrash cooldown, optional hard-fault gating, and in-game policies.
- Disk Cleanup previews sizes before deletion and asks for confirmation.
- Black Box records during a game session and captures a bounded pre/post window around a user-marked lag event.
- Frame-time lab imports PresentMon CSVs for A/B statistics.
- Crash & Freeze Center reads Windows event logs and presents next steps.
- Per-game profiles, game-library scans, startup management, system checks, reversible change journal, recovery, export, self-test, tray support, and a first-run guide remain in the app.
- Keyboard page shortcuts, page scrolling, adaptive sampling intervals, and single-instance operation remain supported.

## V11.2 — appearance completion (2026-12-17)

- Added a native modal HEX editor with validation and cancel-safe persistence.
- Custom accent values persist canonically. Follow System reads the user's Windows app-theme preference.
- Added an appearance preview and tested shared spacing behavior.
- **Verified at the time:** 66 core tests passed; `cargo check --lib --target aarch64-unknown-linux-gnu` succeeded.

## V11.3 — game-first Overview (2026-12-17)

- Improved the Overview with game and session status, real resource metrics, monitoring availability, recent findings, and context-aware next actions.
- Missing telemetry is labeled Unavailable rather than shown as zero.
- **Verified at the time:** 67 core tests passed; the core library check succeeded.

## V11.2 — Windows executable build (2026-12-18)

- Installed the configured `x86_64-pc-windows-gnullvm` target and built the Windows GUI executable without changing the target or removing features.
- PE inspection confirmed x86-64 Windows GUI format, resources, manifest, and release metadata.
- The package contains `libunwind.dll`; native runtime verification remained outstanding.

## V11.4 — responsive shell and navigation (2026-12-18)

- Added a pure responsive layout model with 96-DPI logical client geometry, a minimum 780×500 client area, an 860-pixel compact-navigation breakpoint, and a 1280-pixel maximum content width.
- Routed page drawing and hit-region geometry through the same responsive content transform. Resizing recalculates layout and scroll state.
- Replaced parallel navigation arrays with ordered `NavItem` records. Stable page IDs still dispatch to the original pages and actions.
- Added independent sidebar scrolling, six collapsible groups, compact navigation, and footer-reserved clipping. Drawing, row hit regions, and scroll limits share the same geometry.
- Added normal resizing, maximize/restore, minimum tracking size, `WM_SIZE`, `WM_GETMINMAXINFO`, and per-monitor `WM_DPICHANGED` handling with font/layout refresh.
- Added F11 borderless fullscreen and Escape restoration of the saved style, extended style, placement, and show state. F11 key repeat is ignored.
- Saved and restored window placement and repositions saved bounds when they exceed the current monitor work area.
- **Verified:** `cargo test --lib --target aarch64-unknown-linux-gnu` passed 73 tests; `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm` succeeded; the exact locked Windows release build succeeded.
- **Verified from the final executable:** PE32+ x86-64 Windows GUI subsystem, `.rsrc` and `.reloc` sections, and an import of `libunwind.dll`. The packaged DLL is also PE32+ x86-64.
- The link used an import library generated from the packaged `libunwind.dll` exports. The Rust target and source dependency architecture were not changed. Build output contains three pre-existing dead-code warnings and a Clang unused linker-argument warning.
- **Not verified:** native Windows launch, UI interaction, mixed-DPI runtime, fullscreen behavior, multi-monitor persistence, game detection, or system-operation runtime behavior. Wine was not available in the sandbox; no Windows runtime result is claimed.
- GameLink and its workspace were not started.