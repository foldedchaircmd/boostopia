# Boostopia master plan

**Current development line:** Redline Phantom v7.4 Web UI integration  
**Canonical interface:** bundled `web/index.html`, hosted by WebView2  
**Current integration branch:** `dev/webui-integrated-foundation`  
**Stable recovery point:** `stable-version` (exact clone of `session2-provenance`)

## Product direction

Boostopia is a Windows gaming diagnostics and controlled-optimization tool. The bundled Redline HTML/CSS/JavaScript interface is the actual product UI. The Rust/Win32 executable is the host, tray/window manager and operating-system integration layer; it is not a second feature UI.

Every feature must be integrated end-to-end:
- A real Web UI page/control with loading, success, error and empty states.
- A versioned WebView2 request/response/event route.
- A validated native command handler and the existing Windows worker/service.
- Native-authoritative state, persistence and outcome synchronization back into the Web UI.
- Change Journal/rollback for system mutations, with permissions and identity checks.
- Automated core, bridge, UI syntax and Windows cross-build checks, followed by native Windows acceptance.

A control is not complete merely because it appears in the Web UI or updates browser localStorage. Browser preferences may control presentation; Windows state and operation outcomes must come from the native host.

## Branch and source-of-truth layout

- `session2-provenance` is retained as the original stable reference.
- `stable-version` is an exact clone of `session2-provenance`.
- The supplied Redline/WebView package is based on merge commit `fb96edb25ae9d67c6f381ea560614c5d2f4a685b`, combining the stable source with the Redline UI branch.
- `dev/webui-integrated-foundation` starts from that exact supplied Web UI build. PR #6 targets `stable-version` and remains draft.
- The earlier `dev/evidence-foundation` branch is preserved only as a reference for selectively porting evidence/platform work. It is not the active foundation and must not be merged wholesale.
- The old native-UI-only PR #5 is closed as superseded. Its branch is retained for recovery/reference.
- The separate Redline/WebView integration branch is not overwritten.

The bundled `web/index.html` owns page layout and presentation. Native code owns authoritative settings, Windows operations, persistence, permissions and results. No new feature should be implemented only in the owner-drawn pages.

## Architecture map

| Layer | Responsibility |
|---|---|
| `web/index.html` | Canonical Redline UI, routes, controls, presentation state and confirmations |
| `src/webui.rs` | WebView2 lifecycle, transport, controller visibility/bounds and native-to-web execution |
| `src/core/web_protocol.rs` | Pure parser/validation for versioned bridge messages |
| `src/main.rs` | Allowlisted native request routing, host events and state serialization |
| `src/worker.rs` | Serialized Windows operations and async result delivery |
| `src/exec.rs`, `src/win.rs` | Journaled mutations and Win32/Windows service operations |
| `src/core/*` | Platform-independent parsing, policy, evidence, diagnostics and tests |

The v1 bridge uses `boostopia:v1:req|<id>|<command>|<query>`. Request IDs correlate native responses with Web UI Promises. Native snapshots are sent through `receiveNativeEvent`, `receiveMetrics`, `receiveGames`, `receiveOptions`, `receiveStartup` and `receiveStatus`. The parser caps request size, field count and parameter sizes, rejects malformed UTF-8/percent encoding and unknown protocol versions, and temporarily supports existing legacy action strings while migration continues. See `docs/WEB_UI_NATIVE_INTEGRATION.md`.

## Current implementation state

- **Bridge foundation:** versioned request parser, response correlation and allowlisted native handlers are in place. Legacy message compatibility remains temporarily enabled.
- **Game Library:** native game scan, add/pick, select, launch, remove and covers are connected. Per-game Auto-Boost, High Performance, Above Normal priority, lower-background priority and crash-dump options are exposed through native state/actions.
- **Overview / Live Session:** live CPU, memory, commit and detected-game state are synchronized from the native host. Global Auto-Boost is read/written through persisted native state. Mark Lag and boost/restore actions use native handlers.
- **Tweaks:** saved game-session and application preferences now use native persisted options; reset-to-defaults is native. The separate native Windows tweak catalogue reports actual ownership/target/conflict state and can submit confirmed journaled actions.
- **Startup:** native inventory and enable/disable requests are connected; the page loads the inventory when opened.
- **Hardware:** the page loads and displays available native system, graphics, display, power-plan, Windows-check and logical-volume data. Unsupported readings remain unavailable.
- **Crash Center:** Windows event records, incident/dump folder actions and report export are connected.
- **Change Journal:** native ownership, entry groups and conflicts are displayed; undo and forget-conflict requests remain native-authoritative.
- **Maintenance:** Auto-Clean enablement, cleanup-category selection, size preview, confirmed cleanup, standby-list action and Project Zomboid heap assistant are connected. Full Auto-Clean thresholds/presets/exclusions/history remain to be exposed.
- **Remaining gates:** full UI polish, Windows runtime smoke tests, additional page functionality, extended event/evidence rendering and selective evidence-foundation port. CI success is not native Windows validation.

## Delivery roadmap

### P0 — WebView host and bridge reliability
- Validate startup reveal, WebView2 controller visibility, first paint, resize/DPI, minimize/restore, tray and orderly shutdown.
- Complete bridge error/timeout tests, WebView restart behavior and JavaScript syntax CI.
- Run the exact package on Windows before declaring the host stable.

### P1 — Complete existing feature integration
- Finish every page's native state, actions, loading/empty/error behavior and UI feedback.
- Move any remaining slow/privileged registry, process or filesystem work out of WebView callbacks and into the serialized worker.
- Remove preview/demo-only behavior only after a real native route and result display exist.
- Add bridge and UI-state tests; preserve rollback and conflict protections.

### P2 — Port the evidence foundation into this Web UI branch
- Selectively port the local evidence schema/fingerprint, conservative Event 41 classification and read-only hardware inventory from `dev/evidence-foundation`.
- Preserve this branch's Redline UI and WebView host. Do not merge the native-only branch wholesale.
- Expose evidence export, session history and incident packets through Black Box and Crash Center.
- Verify local-only privacy, JSON schema, redaction, retention and UI rendering.

### P3 — V12.3 baselines and evidence importer
- Import local session/incident evidence without executing imported content.
- Compare only sufficiently compatible runs; show sample coverage, missing metrics, capture quality and uncertainty.
- Keep comparisons read-only and local.

### P4 — F01 controlled experiment harness
- Design and run one-variable-at-a-time baseline/test experiments from the Web UI.
- Record exact configuration, confirmed native application state, session identity and restoration outcomes.
- Report improvement, regression or inconclusive results with measurement uncertainty.
- Require explicit start/stop/restore actions; no automatic selector.

### P5 — Explainable recommendations
- Derive per-game recommendations only from repeated comparable captures and documented applicability.
- Show rationale, expected scope, privilege/reboot needs, measured results and rollback behavior.
- Keep automatic application disabled until the data and safety case are independently validated.

### Later optional work
PresentMon/ETW capture, timeline/regression radar and deeper diagnostics can follow after the evidence and experiment pipeline are trusted. Do not add temperatures, fan/voltage control, overclocking, game injection, security weakening, telemetry uploads or blanket FPS promises.

## Change-control and release rule

Implement one bounded slice at a time on `dev/webui-integrated-foundation`. The stable branch is a recovery point, not a feature-development target. A feature is complete only when Web UI, versioned bridge, native operation, result event, persistence, safety/rollback and tests are all connected. A successful cross-build never proves physical Windows runtime behavior.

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
