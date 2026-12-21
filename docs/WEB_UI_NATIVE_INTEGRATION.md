# Web UI and native integration contract

**Status:** active architecture for `dev/webui-integrated-foundation`  
**UI baseline:** Redline Phantom v7.4, supplied in the Windows package built from `fb96edb25ae9d67c6f381ea560614c5d2f4a685b`.

## Product boundary

The bundled `web/index.html` is Boostopia's primary user interface. HTML, CSS and JavaScript own the application pages, navigation, controls, visual state, loading/error/empty states and user confirmations.

The native Win32 executable remains the application host. Its responsibilities are:
- Create and own the top-level window, tray icon, keyboard hooks and process lifetime.
- Host the bundled page through WebView2, size and reveal the WebView controller, and handle system window events.
- Expose a narrow, allowlisted command/event bridge.
- Provide Windows services through Rust and the serialized worker: process discovery, game launch, registry/service operations, cleanup, startup inventory, event logs, hardware queries, journal/rollback and local persistence.

**Do not build new user-facing feature pages in the old owner-drawn/GDI UI.** Retain the native drawing path only as an explicit startup/failure fallback where it is useful. A feature is not complete until the Redline Web UI can operate it and show the native result.

## Source-of-truth map

| Layer | Responsibility |
|---|---|
| `web/index.html` | Canonical product UI, routes, page state and user interaction |
| `src/webui.rs` | WebView2 lifecycle, bridge receive/send, controller bounds and visibility |
| `src/core/web_protocol.rs` | Pure, unit-tested request-envelope parser and validation |
| `src/main.rs` | Allowlisted request router, current UI snapshot serialization and Win32 host events |
| `src/worker.rs` | Serialized slow/privileged Windows operations and result delivery |
| `src/exec.rs` / `src/win.rs` | Windows operations, verification, journal and platform API wrappers |
| `src/core/*` | Platform-independent policies, evidence formats, parsing, diagnosis and tests |

The Web UI may keep presentation-only preferences locally. Windows state, active sessions, game records, startup entries, tweak ownership, conflicts, inventory and operation outcomes must come from native state. Never treat browser localStorage as proof of a Windows setting.

## Versioned bridge v1

The current string-envelope transport is:

```text
boostopia:v1:req|<request-id>|<command>|<url-encoded-key=value-pairs>
```

Limits enforced by `src/core/web_protocol.rs`:
- Entire message: 8,192 bytes maximum.
- Request ID: 64 bytes maximum; ASCII alphanumeric, underscore or hyphen.
- Command: 96 bytes maximum; lowercase command segments with dots, underscores or hyphens.
- Query: 4,096 bytes maximum and 32 key/value fields.
- Parameter names: 64 bytes maximum; duplicate keys, malformed percent escapes, invalid UTF-8 and control characters are rejected.

The request ID is echoed in:

```json
{"id":"ui-17","ok":true,"message":"Native connection established."}
```

or:

```json
{"id":"ui-18","ok":false,"message":"The requested item is no longer available."}
```

The UI uses `window.boostopiaNative.request(command, params)` and resolves/rejects the matching Promise through `receiveResponse`. Native snapshots and worker updates are delivered through `receiveNativeEvent(name, payload)`, `receiveGames`, `receiveMetrics`, `receiveOptions`, `receiveStartup` and `receiveStatus`.

Legacy plain-string actions remain temporarily supported so the existing page can be migrated in bounded slices. New feature code must use the versioned command API. Do not add new legacy action strings. Once every legacy call is migrated and verified, remove the compatibility path in a later protocol version.

### Current allowlisted command families

- `app.connect`, `app.get-snapshot`
- `session.boost-now`, `session.restore`, `session.mark-lag`, `session.close-browsers`
- `games.scan`, `games.add-executable`, `games.pick-running`, `games.select`, `games.launch`, `games.remove`, `games.set-cover`, `games.open-folder`, `games.set-flag`
- `startup.load`, `startup.open-settings`, `startup.toggle`, `startup.set-enabled`
- `settings.set-option`, `settings.reset-options`, `settings.set-auto-boost`, `settings.set-hotkey`
- `diagnostics.load-crashes`, `diagnostics.open-dumps`, `diagnostics.open-incidents`, `diagnostics.open-latest-incident`, `diagnostics.export-report`
- `hardware.refresh`, `hardware.open-check`
- `journal.refresh`, `journal.undo-all`, `journal.forget-conflicts`
- `tweaks.refresh`, `tweaks.apply`, `tweaks.apply-recommended`
- `maintenance.scan`, `maintenance.purge-standby`, `maintenance.set-category`, `maintenance.run-cleanup`, `maintenance.set-auto-clean`
- `tools.project-zomboid`, `tools.set-pz-heap`, `tools.apply-pz-heap`, `tools.restore-pz-heap`

Unknown commands are rejected. Browser-provided IDs and parameters are validated again in native code. Never accept arbitrary shell commands, registry paths, file paths or executable names from the Web UI.

## Native data events

The Web UI currently receives authoritative snapshots/events for:
- `journal`: active entries, conflicts, groups and redacted descriptions.
- `tweaks`: catalogue metadata, ownership, target-state presence, privilege and conflict indicators.
- `startup`: startup items, location, enabled state and ownership.
- `events`: Windows reliability events and conservative explanatory details.
- `hardware`: system summary, GPUs, display, power plan, checks, volumes and advice.
- `clean`: cleanup categories, preview size/count, selected categories and Auto-Clean enabled state.

Events are sent after native worker results, not synthesized by the browser. A page must show a loading state while awaiting the native result, a genuine empty state when the provider returns no records, and an error/unavailable state when a provider fails.

## Safety and threading

1. The browser can request actions; it cannot write Windows registry/services/process state directly.
2. System changes continue through the Rust worker and existing Change Journal. Journal-before-mutation, verification, identity checks, privilege checks and safe restoration are mandatory.
3. Long-running filesystem, event log, CIM, process and privileged work belongs on the serialized worker, never in a WebView callback.
4. Every returned state must represent observed native state. A saved preference is not the same as an applied Windows operation; a missing provider reading is not zero or healthy.
5. A Web UI confirmation must happen before destructive actions. Native code must still validate the request and enforce a safe allowed operation.
6. Local diagnostics and evidence remain local. No telemetry or evidence upload is part of this architecture.

## Page integration status

| Web UI route | Current native connection | Remaining work |
|---|---|---|
| Overview | Live CPU/memory/commit, detected game, and persisted Global Auto-Boost control | Add durable session timeline and evidence summary |
| Game Library | Native scan, add/pick, selection, launch, remove, covers and per-game Auto-Boost, High Performance, Above Normal priority, lower-background priority and crash-dump flags | Finish polish, error states and artwork/scan coverage |
| Tweaks | Persisted global/per-game boost preferences plus native tweak ownership and journal state | Add detailed applicability, privilege, reboot and per-tweak outcome history |
| Black Box / Benchmarks | Live session status, Mark Lag, local PresentMon CSV comparison | Connect session list, JSON incident/session evidence, quality checks and baseline comparisons |
| Startup | Native startup inventory, enable/disable requests and Windows startup preference | Verify registry/folder toggle flows and elevated-item failures |
| PC & Hardware | Native system summary, checks, drives and advice | Port supplementary memory/firmware/TPM/VBS/physical-disk inventory from the preserved evidence branch |
| Change Journal | Native entries, ownership, conflict state, refresh, undo and forget-conflicts | Add before/after detail, grouping and restoration result history |
| Crash Center | Windows event list, event detail, dumps/incident folder and report export | Port conservative Event 41/storage classification and linked evidence packets |
| Maintenance | Native Auto-Clean enabled state, category selection, scan preview, confirmed cleanup and standby action | Expose all Auto-Clean thresholds/presets/history in Web UI |
| Settings / Appearance | Existing Web UI settings; Windows startup and hotkeys use native bridge | Separate browser-only visual preferences from persisted Windows preferences in docs and tests |

## Delivery roadmap

### P0 — Make WebView2 the stable application surface
- Keep the supplied Redline UI as the only normal feature interface.
- Validate hidden-window startup, navigation/first-paint readiness, controller visibility, resize/DPI, minimize/tray/restore and orderly shutdown.
- Lock down and test bridge request/response/event behavior, including timeout, invalid messages, unknown commands and WebView restart.
- Add automated JavaScript syntax validation to CI alongside Rust tests and Windows cross-build.
- Complete physical Windows smoke tests before calling the host integration release-ready.

### P1 — Finish end-to-end wiring of existing features
- Ensure every control maps to a real, allowlisted native service or is clearly labelled presentation-only.
- Finish Game Library and session lifecycle state; wire startup, hardware, Journal, Crash Center, cleanup and tweak results into their routes.
- Remove demo labels and preview-only actions only when their real native operation and error states are implemented.
- Move remaining synchronous registry/file operations out of WebView/UI callbacks and into the worker where appropriate.
- Add request/response integration tests and native-state rendering tests.

### P2 — Port evidence foundation into the Web UI branch
- Selectively port the existing local evidence schema/fingerprint, conservative Event 41 classification and read-only hardware inventory from the preserved `dev/evidence-foundation` reference branch.
- Do not merge that branch wholesale; retain the Redline/WebView host and bridge as the integration base.
- Show session JSON and incident evidence from Black Box and Crash Center; validate privacy and schema compatibility.
- Ensure evidence export, rotation and import errors appear in the Web UI.

### P3 — V12.3 Baselines and evidence importer
- Import local session/incident evidence into a browser-facing library while validating format ID/schema version and never executing imported content.
- Compare runs only when game identity, hardware, driver, display, effective configuration and capture quality are sufficiently comparable.
- Show sample coverage, missing metrics, confidence/uncertainty and incompatible conditions before drawing conclusions.
- Keep the import/comparison workflow local and reversible (read-only).

### P4 — F01 Controlled Experiment Harness
- Build experiment setup, baseline/test phases, one-variable-at-a-time changes, capture timers, run matching and restoration status directly in the Web UI.
- Use existing native journal/worker operations; record exact applied state rather than assuming a UI toggle succeeded.
- Report improvement, regression or inconclusive results with measurement coverage and uncertainty.
- Require explicit user start/stop/restore actions. No automatic optimization selection.

### P5 — Explainable recommendations, only after validation
- Generate per-game suggestions from repeated, comparable runs and documented applicability.
- Explain why each recommendation applies, what it changes, privilege/reboot requirements and how it will be rolled back.
- Keep automatic application disabled. Consider adaptive selection only after the experiment dataset demonstrates repeatable benefit and safety.

### Later optional work
- PresentMon/ETW integration, deeper frame-time capture and regression radar can follow once the session evidence and baseline pipeline are reliable.
- Do not add temperatures, fan/voltage controls, overclocking, game injection, security weakening, telemetry uploads or blanket “FPS boost” claims.

## Completion rule

A feature is complete only when its Web UI, versioned bridge route, native operation, result event, persistence, safety/rollback behavior and tests are implemented together. A successful cross-build does not count as physical Windows runtime validation.
