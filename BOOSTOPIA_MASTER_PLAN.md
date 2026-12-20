# Boostopia master plan

**Current release line:** V11.4 responsive shell and navigation rebuild  
**Product:** a small native Windows gaming diagnostics and reversible-tuning tool

## Product direction

Boostopia should help a player understand what happened during a game session and test safe, reversible changes. It should favor measured evidence over universal FPS promises or “free RAM” claims. The app remains a lightweight Rust and Win32/GDI desktop program. Detailed monitoring runs only when it is useful; ordinary idle cost stays low.

The existing product includes game profiles and detection, session diagnostics and the Black Box recorder, maintenance tools, reversible tweaks and journal, startup management, system diagnostics, appearance settings, tray behavior, and recovery paths. New shell work must preserve those features and the worker architecture.

## Non-negotiable product constraints

- Keep changes opt-in, transparent, journaled before mutation, and reversible where the operation changes system state.
- Preserve process identity checks, serialized worker actions, crash recovery, and the existing page/action IDs.
- Do not add temperatures, fan control, voltage control, overclocking, telemetry uploads, or automatic closure of user applications.
- Do not start GameLink or its workspace during this work.
- Never claim a native Windows behavior was verified from a cross-compile or host-side unit test.

## Architecture and stable interfaces

The application is Rust 2021 with a native Win32 owner-drawn/GDI UI. `src/core` contains the platform-independent logic. The Win32 executable uses `src/main.rs`, `src/app.rs`, `src/ui.rs`, the page modules, and the serialized worker modules.

Existing page IDs remain stable: 0 Overview, 1 Game Library, 2 Live Session, 3 Maintenance, 4 Tweaks, 5 Startup & Apps, 6 Diagnostics, 7 PC & Hardware, 8 Change Journal, 9 Settings, and 10 Appearance. Sidebar order is separately defined in `src/core/shell.rs` and maps back to these IDs.

The responsive layout is calculated in 96-DPI logical client units. It defines a minimum client size of 780×500, a compact-navigation breakpoint at 860 logical pixels, and a maximum content width of 1280. Page drawing and hit regions apply the same content transform. Sidebar navigation has its own viewport, scroll range, collapsible groups, and compact mode; its viewport ends above the pinned footer.

## V11.4 status

The responsive shell and stable grouped navigation are implemented. Standard resizing, maximize/restore, F11 borderless fullscreen, Escape restore, window-placement persistence, `WM_SIZE`, `WM_GETMINMAXINFO`, and `WM_DPICHANGED` handling are present. Holding F11 no longer repeats the fullscreen toggle. The package executable links to the included `libunwind.dll`.

Verified in the sandbox on 2026-12-18:

- `cargo test --lib --target aarch64-unknown-linux-gnu`: 73 passed, 0 failed.
- `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm`: succeeded.
- `cargo build --release --locked --target x86_64-pc-windows-gnullvm`: succeeded using the installed target and linker wrapper configured for the matching packaged `libunwind.dll`.
- PE inspection reports a 64-bit Windows GUI executable with `.rsrc` and `.reloc` sections. Its import table includes `libunwind.dll`.

Native Windows launch and interaction have not been performed in this environment. Mixed-DPI behavior, fullscreen restoration, persistence across monitors, and existing Windows-only features still need the release acceptance pass below.

## Release acceptance gates

Before calling a release fully verified, test the exact packaged executable on supported Windows:

1. Resize continuously, use maximize/restore, minimize/restore, and close/reopen at minimum, default, and large sizes. Confirm the window remains usable and placement is restored.
2. Enter and leave F11 fullscreen from normal and maximized states. Escape must restore the exact prior window style, size, position, and show state. Check more than one monitor and a monitor with a different DPI.
3. Move between 100%, 125%, and 150% DPI displays. Confirm text, fonts, hitboxes, scrolling, and buttons track the same geometry after `WM_DPICHANGED`.
4. Collapse each navigation group, use compact mode, scroll the sidebar independently of page content, and confirm the pinned footer never covers a navigation item.
5. Click and use keyboard shortcuts for all original page IDs. Test game detection, live session/Black Box, journal and recovery, startup, system diagnostics, appearance settings, tray actions, and worker shutdown without removing existing capabilities.
6. Verify the exact ZIP members and `SHA256SUMS.txt`. Confirm the packaged DLL matches the binary import name and architecture.

## Priorities after V11.4

### P0 — release verification and correctness

Complete the native Windows acceptance pass. Fix defects found there before extending the feature set. Preserve the page-ID contract and add regression tests for every shell/layout defect found. Keep the package's executable and dependency hashes tied to the exact release files.

### P1 — diagnostic quality

Continue improving the game-session black box with clearly labeled system commit, target-process memory, page-read activity, disk latency, and available GPU counters. Use sustained evidence and correlate readings with user-marked stutters. Label unavailable counters as unavailable rather than zero. Keep detailed sampling bounded and off the UI thread.

### P2 — user-directed optimization

Prefer read-only Windows settings advice and isolated per-game experiments. Do not expand a “recommended tweaks” catalog without documented applicability, measurable benefit, and rollback testing. Preserve conflict-aware journal behavior and least-privilege operation.

### P3 — optional frame capture

Investigate an optional PresentMon/ETW workflow only after the core sampler is stable. Keep it opt-in, bounded, privacy-aware, and absent from idle monitoring.

## Change-control rule

Implement one bounded slice at a time. Inspect the current source and handoff before changing architecture. Run the relevant tests and target checks. Record exact commands and results in `CHANGELOG.md` and `NEXT_SESSION.md`. Separate verified facts from pending native acceptance; never infer runtime success from a successful link.
## V12.0 — Pulse Foundation (2026-12-18)
Direction: evidence-driven adaptive performance director (estimation → Pareto filtering → selection, inspired by SkyLLM). This session built ONLY the data foundation.
- `core/metric.rs`: canonical `Metric` (value Option, unit, scope Process/System/Volume/Device, source, timestamp, freshness, availability, quality). Missing is never zero; `usable()` is the only decision accessor.
- `core/pulse.rs`: `PulseContext` + `HardwareFacts` schema, V11 `Sample` adapter, cross-metric contradiction checks, `Association` (co-occurrence only, no causal type), and the catalog of missing metrics (`MISSING`).
- `PULSE_AUDIT.md`: full V11.4 metric audit and the defects still to fix.
- Not started: estimation, Pareto filter, selector, new sensors, UI, AI, game injection, registry tweaks.
- Release gate unchanged: no runtime-verified claim without a native Windows run.

## V12.1 — Pulse Wiring & Telemetry Correctness (2026-12-18)
Done (source): optional CPU/mem/commit end-to-end, `GetSystemTimes` check, no stale-as-fresh, honest cleanup reports, game volume identity, Windows `PulseContext` collector wired into the live session path (bounded history, observation only), DPC/interrupt/write-latency PDH counters, strict `decision()` accessor, MetricId↔Unit/Scope validation, CSV schema 2 (+ legacy loader). Evidence: 114 lib tests; Windows-target `cargo check` (gnu) clean.
Still open before V12.2: run the gnullvm check + release build, Wine/native smoke test, confirm the three PDH counters on a real Windows box. Non-goals unchanged: no estimator, Pareto selector, AI, GameLink, registry-tweak expansion or automatic mutations until the data layer is runtime-verified.


## V12.1.2 - Release validation & PULSE correctness (2026-12-18)
Status: source fixes written, **uncompiled and untested**. Gate to close: run `cargo test --lib` (expect 118), `cargo check --bin boostopia --target x86_64-pc-windows-gnullvm`, `tools/build-windows.sh` with the matching x64 `libunwind.dll` (`BOOSTOPIA_LIBUNWIND_DLL` or `../libunwind.dll`), inspect PE imports, package EXE + required DLLs, fresh SHA-256 manifest. Then native Windows acceptance checks (listed in NEXT_SESSION.md). V12.2 (durable evidence + baselines) stays blocked on this gate. No estimator, no automatic optimization.

## V12.1.3 - Final PULSE correctness gate (2026-12-18)
Status: source fixes complete, **uncompiled and untested**. The gate stays OPEN until `tools/REPRODUCIBLE_BUILD.md` has been executed on a machine with the pinned toolchain: `cargo test --lib` (expect 123), gnullvm `cargo check`, `tools/build-windows.sh`, PE import inspection, packaged EXE + DLLs with fresh SHA-256, then native Windows acceptance. V12.2 (durable evidence/baselines) is blocked until then. No classifier, AI or automatic optimization.

## V12.1.4 - Build pipeline (2026-12-18)
GitHub Actions workflow + pinned toolchain written; **never executed**. Build gate stays OPEN until a run passes (tests, gnullvm check, locked release build, PE inspection, packaged artifact with checksums). Then V12.1.5 (missing-data provenance), PDH timing validation on native Windows, then V12.2. No selector/classifier/optimization before the gate passes.

## V12.1.4.1 - Build pipeline fixes (2026-12-18)
Pipeline hardened (scripts invoked via `sh` + 100755 mode check, no cross-repo token, llvm-mingw archive SHA-256 pinned and fail-closed, PE32+ AMD64 gate with 14 packager tests). **Workflow still never executed**; build gate stays OPEN until a GitHub Actions run passes. Then V12.1.5 (missing-data provenance), native Windows PDH validation, V12.2. No estimator, AI or optimization work before the gate passes.


## V12.2 — Durable Evidence Foundation (development branch)

Working branch: `dev/evidence-foundation`, based on the exact `stable-version` clone of `session2-provenance`. This stage is isolated from the preserved Redline/WebView integration branch.

Implemented in source; CI and Windows runtime validation are pending:
- Conservative Kernel-Power Event 41 classification with pure-core tests. Ambiguous zero fields stay unclassified.
- Per-session run fingerprint includes the recorded machine/game/profile context. It is a reproducibility grouping key, not a cryptographic integrity proof.
- Versioned local JSON evidence sidecars for recorded sessions and marked incidents; CSV remains the sample time-series format.
- Bundle-aware retention preserves the configured number of sessions/incidents instead of counting each sidecar as a separate item.

Next gates:
1. Linux library tests and Windows x64 release pipeline on this branch.
2. Native Windows tests: recorded session produces matching CSV/JSON; marked incident produces CSV/TXT/JSON; unavailable values remain null; paths are absent from JSON; retention keeps 30 session bundles and 60 incident bundles.
3. Validate Event 41 fixtures for bugcheck, power-button hold, zero/zero ambiguity, and missing data.
4. Only after evidence persistence is trusted, proceed to baseline/run comparison and F01 experiment harness design. No automatic tuning selector or new mutating tweaks in this stage.


## V12.2 follow-up — Read-only platform and reliability facts

Source implementation added on `dev/evidence-foundation`; CI/native validation pending:
- PC & Hardware queries firmware-reported memory module capacity, configured clock speed, SMBIOS type, form factor, rank, manufacturer and part number. No channel topology is inferred from slot names. The legacy WMI `Speed` field (nanoseconds) is not used as clock frequency.
- Read-only security facts include Secure Boot state, TPM status/version, VBS status and Memory Integrity running/configured state. These are not a universal anti-cheat compatibility verdict and Boostopia never disables them.
- Physical disk HealthStatus, OperationalStatus, media type and capacity are shown only where the Windows Storage provider exposes them. Missing provider data stays unknown. No disk temperatures/serials/unique IDs are collected.
- BIOS vendor/version/date and system manufacturer/model are displayed as informational firmware facts.
- All slow CIM/PowerShell queries run on the serialized worker, not the UI thread.

Validation gate: confirm inventory behavior on UEFI/TPM-on, security-off, virtual/legacy and provider-unavailable Windows systems; confirm the UI remains responsive, all missing data remains unknown, and no state is modified. CI success is not a substitute for this Windows smoke test.


## V12.2.0-dev — current implementation and validation state (2026-12-20)

Branch: `dev/evidence-foundation`; stable base: exact clone `stable-version` of `session2-provenance`. The original branch and Redline/WebView branch are preserved.

Implemented:
- Event 41 conservative classification.
- Versioned local session/incident JSON evidence, with null-preserving samples, privacy-safe game basename, and a run fingerprint that uses executable size/mtime hints but no content hash or full path.
- Bundle-aware retention of CSV/JSON/TXT.
- Read-only memory module, firmware, platform security, physical disk health/model facts.
- Expanded cautious disk/controller/paging/NTFS reliability event findings.

CI on code head `cd3174104ac92d123ce630986a1138364de94014`: 205 Linux library tests passed; Windows x64 check/build/PE inspection/package passed. Artifact SHA-256 is recorded in `NEXT_SESSION.md`.

Release gate still open: native Windows smoke tests and independent review of the evidence schema, fingerprint privacy and platform inventory parser. V12.3 baseline comparison and F01 Experiment Harness remain blocked until those gates are complete.


## V12.2.1-dev — Evidence contract and reliability hardening (2026-12-20)

Implemented on the isolated dev/evidence-foundation branch:
- Session evidence is now schema v2. The profile object is explicitly configured_profile and records saved preference flags, not successful system changes.
- Published a JSON Schema 2020-12 contract at schemas/session-evidence-v2.schema.json; CI parses the schema on each build.
- Non-finite sample and summary values serialize to JSON null, with regression tests.
- TPM enablement and activation are read using current provider methods. The InitialValue snapshots are not used as live status.
- Read-only platform inventory has a 15-second process timeout; the manual Event Log fallback has a 12-second timeout.
- Session and incident sidecars use atomic replacement. Session append/index and retention failures are logged.

CI run 50635600606 passed on exact head a8068d6f817684652f29921c2bf84f94a4b04c74: 206 Linux library tests; Windows x64 target check, release build, PE inspection and artifact upload passed. The exact artifact and SHA-256 are recorded in NEXT_SESSION.md. Native Windows smoke tests and independent read-only review remain release gates. No experiment selector or new system-mutating optimization is enabled by this milestone.
