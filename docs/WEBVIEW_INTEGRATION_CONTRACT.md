# Boostopia WebView Integration Contract

**Purpose:** prevent future feature work from becoming detached from the actual Redline Phantom v7.4 product UI.

## Authoritative starting point

- Repository: `foldedchaircmd/boostopia`
- Source commit supplied in the user's working Windows package: `fb96edb25ae9d67c6f381ea560614c5d2f4a685b`
- Bundled interface: `web/index.html` (Redline Phantom v7.4, approximately 600 KB)
- WebView host: `src/webui.rs`
- Native action/state owner: `src/main.rs`
- Serialized background worker: `src/worker.rs`
- Existing reversible-operation journal and process identity logic must be reused.

The uploaded package's `BUILD_INFO.txt` identifies the above source commit. The development branch `dev/redline-integrated-foundation` is based directly on that commit. The native-only `stable-version` branch and the previous `dev/evidence-foundation` experiment are not the feature foundation for this work.

## Product/UI invariants

1. The supplied Redline HTML/CSS/JS is the product interface and visual source of truth. Preserve its layout, typography, colors, transitions, artwork, startup animation and interaction design. Do not recreate the UI in native GDI, replace it with a new design, or partially reproduce it.
2. Every user-visible feature must be implemented end-to-end: Web UI control/view, native command handling, worker/OS implementation where required, persisted state where appropriate, result/error feedback, and tests.
3. No fake telemetry, decorative toggles, localStorage-only settings represented as system controls, preview-only actions represented as successful operations, or toast messages claiming success before native confirmation.
4. The UI must show actual backend state. A setting is not enabled because the browser toggled its own `aria-checked`; the native state snapshot is authoritative.
5. The UI must not poll Windows directly. Rust owns collection and sends snapshots/events to the WebView.
6. Keep all existing data local. No accounts, telemetry upload, anonymous sharing, background network dependency or hidden auto-update service.
7. Missing, unsupported or stale measurements must remain explicitly unavailable/unknown, with source, unit, timestamp and reason where available.
8. All Windows/process mutations must use the existing serialized worker and journal-before-mutation, exact pre-state capture, PID + creation-time + path validation, post-write verification, conflict-safe restoration and crash recovery. Never create a parallel mutation path.
9. No CPU/GPU temperature metrics. Do not claim memory-channel topology from DIMM slot labels. Never promise generic FPS gains.

## Current WebView bridge observed at the supplied commit

### Browser to native

- WebView2 receives string messages in `src/webui.rs` and forwards them to `handle_web_action` in `src/main.rs`.
- Existing action families include `get-games`, `get-startup`, `select:<id>`, `launch:<id>`, `remove:<id>`, `game-folder:<id>`, `game-cover:<id>`, `game-flag:<id>:<flag>`, startup/hotkey commands, game scans, hardware refresh, crash records and maintenance actions.
- `data-demo` buttons send human-readable strings. Unsupported actions are only logged by native code; the browser currently displays a generic "Sent to Boostopia" toast regardless of whether the action was accepted.
- Game detail buttons have explicit `data-game-action` routing and stable game IDs.
- The five Game Experiments switches (`o_power`, `o_search`, `o_bg`, `o_prio`, `o_focus`) currently write only to `localStorage` as preview state. They do not invoke a native Windows operation. The browser explicitly says "No Windows setting was modified." They must not be treated as functional tuning controls until fully connected.

### Native to browser

- `webui::sync_state` sends `window.boostopiaNative.receiveState(snapshot)` with `schemaVersion: 1`, a monotonically increasing delivery sequence and `observedAtUnixMs`.
- The canonical snapshot contains status, telemetry, a compact Game Library summary (count/selected game ID), distinct detected-game and active-session state, startup preference state, Startup Inventory items and Cleanup Preview category rows, plus application version/privilege/shutdown state. Startup records include their source, command, enabled/owned/admin state; cleanup rows include category identity, description, bytes/files, selected state and privilege/optional flags. Inventory detail includes loading/loaded state and partial-source notes.
- Detailed Game Library data and cover images remain on `receiveGames(snapshot)`; they are replayed after UI initialization and are not retransmitted in every telemetry tick.
- `sync_status` and `sync_startup` remain compatibility/event paths while the UI migrates to canonical state.
- `on_tick` sends a new canonical snapshot on the existing adaptive UI cadence (1 s boosted, 2 s visible, 5 s hidden).
- Redline retains the latest accepted sequence, ignores older/out-of-order snapshots, reapplies the latest state after SPA page rendering, and shows live/stale/connecting bridge freshness in the existing footer source line. Startup Inventory and Cleanup Preview rows/partial-source notes are rendered from the canonical snapshot; Startup entry switches dispatch validated native requests and reflect the refreshed worker result. Cleanup category switches dispatch validated `cleanup-toggle:<index>` actions, and Delete Selected dispatches `clean-selected` to the existing native confirmation and serialized cleanup worker. The selected estimate is advisory; partial-source warnings are repeated in the native confirmation before deletion. The Launch at Windows startup preference waits for the native registry response rather than saving an optimistic local value.
- Game detection intentionally distinguishes "registered game detected" from "Auto-boost is enabled"; the snapshot carries detected-game and active-session as separate fields.
- Missing telemetry values remain `null` in the snapshot and are rendered as unavailable by the existing metric receiver.

## Known integration debt to address before adding more features

1. **Request lifecycle contract (partially implemented).** The WebView uses bounded request IDs; native validation returns accepted/rejected acknowledgements, queued worker work emits one running event, and each request reaches one terminal completed/failed event only after native dispatch has stopped enqueueing and all top-level plus nested worker jobs have drained. Queue rejection and jobs skipped during shutdown become failures. Worker result summaries are deduplicated and bounded. Batched `Cmds` jobs carry explicit success from their individual `Result` values. Boost start/restore, Auto-Clean, event-log queries, report export, store-library scanning and hardware inventory now provide explicit outcomes; the store scan counts inaccessible roots/manifests, and hardware inventory lists unavailable primary fields rather than treating unknown values as success. Auto-Clean reports history-persistence failures, and report export reports directory/write failures. Startup inventory and cleanup preview return structured source-level reports: registry and Startup-folder availability, cleanup-root/read errors, bounded enumeration and Recycle Bin query availability are reflected in request success and canonical `ready` / `partial` / `not_loaded` capability states. Their detail and item/category rows are included in canonical state and rendered visibly in the Startup and Maintenance pages. Synchronous native actions report handler completion and point to the accompanying status message. Remaining work: richer source-level outcomes for other diagnostic jobs, worker cancellation/timeouts, and broader capability coverage.
2. **Stringly typed commands.** Replace ad-hoc labels as the long-term contract with a versioned command envelope and typed payloads. During migration, retain a compatibility adapter for existing actions and do not break current game-library commands.
3. **Canonical snapshot introduced (schema v1).** Status, telemetry, library summary, detected game, active session, startup preference and application metadata share one sequenced/timestamped snapshot. Metrics now carry per-metric provenance for CPU, memory, commit, process/thread counts, memory lists, and game/PDH readings: availability, missing reason, source, unit, freshness, quality, observation time, age and maximum age. System snapshots are retained during idle monitoring as well as game sessions. The canonical state also includes feature capability records (`supported`, `state`, `reason`) for Game Library, game detection, boost session, Black Box, privileged operations, startup inventory, event logs, hardware inventory and cleanup preview. Startup inventory and cleanup preview additionally expose a diagnostic `detail` string when their sources are only partially available.
4. **Bridge freshness introduced.** The footer distinguishes connecting/live/stale using the native snapshot timestamp. The visible Overview values expose source/freshness/quality and missing-reason details through accessible tooltips and `data-metric-*` attributes; per-feature capability states are retained on the document root for page controls. Extending source-level availability to every remaining diagnostic and action is still future work.
5. **Page re-entry can lose current state.** The latest canonical snapshot is retained and reapplied after SPA page rendering. Startup and Cleanup pages derive their current data from that snapshot. Monitor payload size because both inventory arrays are presently included at the regular canonical-state cadence.
6. **Preview labels and local-only toggles.** Continue auditing every `data-demo`, `data-tweak`, `data-pref`, `data-switch` and `data-game-action`. The Maintenance Auto-Clean switch is explicitly local preview, Disk Cleanup is a read-only scan, category selection and Delete Selected are native actions with confirmation, and Standby List purge is an immediate native action with confirmation. Startup registration and entry toggles adopt native results rather than optimistic browser state. Quick-drawer Boost/Mark Lag actions route to the native backend, while the power-down animation remains explicitly labelled as a preview because it does not close the application. Separate cosmetic preferences from Windows settings and never turn browser preview state into OS mutations.
7. **Error reporting is incomplete.** Log bridge receive, validation, dispatch, worker completion and UI delivery with correlation IDs. Never silently ignore unsupported or malformed actions.
8. **WebView thread ownership.** Keep WebView2 COM/controller operations on the owning STA/UI thread. Worker threads must post owned messages to the UI thread; never call WebView2 from arbitrary worker threads.

## Required implementation pattern for every feature

1. **Data model:** typed Rust structs/enums, explicit units/scope/source/quality/timestamp/missing reason, schema version where persisted.
2. **Backend:** read-only collection or journaled operation in the correct worker. Add timeout/cancellation for slow collectors.
3. **Bridge:** versioned request/event type, validation, request ID, explicit response and state update.
4. **Web UI:** add the control/card/chart/detail to the existing Redline page; bind to the native snapshot; loading/empty/error/stale states included; preserve the current design language.
5. **Persistence:** migrations and backward compatibility for existing settings, games and CSV data.
6. **Tests:** pure model/serialization tests, bridge command tests, fixtures, failure/timeout/restore tests and UI contract tests.
7. **Acceptance:** verify on Windows that the exact UI control invokes the native operation, native state changes, UI reflects the confirmed result, failure is visible, and restoration/restart behavior is correct.

A feature is not complete when only the Rust code or only the HTML has been added.

## Recommended first work slice: reconnect and verify the existing UI

Before adding F02/F25 or any other research feature:

- Build a complete inventory of every browser-to-native command and every native-to-browser event.
- Add bridge acknowledgement/error results so the UI cannot report success on message-post alone.
- Define and send a canonical, timestamped state snapshot; cache/replay it across page navigation.
- Confirm metrics update cadence, registered-game detection, selected-game state, library changes and worker completion on the existing UI.
- Audit and visibly label every preview-only control. Keep them preview-only until its backend and restoration behavior exist.
- Add a bridge diagnostics page/panel in the existing Redline design (connection state, last snapshot, last action, pending request, last error); no secrets or external telemetry.
- Add integration tests for the actual action strings and payload shapes used by `web/index.html`.

Only after this reconnection slice passes native Windows testing should F02 + F25 (run fingerprint and open evidence format) be implemented, with their views integrated into the Web UI from the same PR.

## Feature roadmap integration requirements

The research roadmap F01–F30 remains the product roadmap, with its existing safety decisions:
- Build F02 + F25 before F01.
- F20 Event 41 classifier correction and fixture tests are an early correctness task.
- F08/F10/F11/F12 are read-only facts/advisors; show source, observation time, capability versus enabled/running state and unknown values correctly.
- F05/F04/F06/F21/F22 add import, timeline, crash packet and reliability history views in the existing Web UI.
- F01 Experiment Harness must be a complete Web UI workflow with baseline/test setup, progress, restore state and evidence-backed verdict.
- F15 is the first tuning candidate only after the Harness; use exact pre-state and restoration. Never apply process tuning to the foreground game or Boostopia/WebView2.
- F27/F29 can proceed as UI-led parallel work; F28 follows durable evidence.
- F17 service-blocking Update Guard is rejected; replace with read-only update activity notice and user-controlled Windows links.
- F18 fullscreen optimization flag remains deferred pending supported mechanism and real testing.
- F26 signed tuning recipes remain a moonshot, not near-term work.
- Keep local-first/offline, no anonymous sharing, no temperatures and no unsupported performance promises.

Every roadmap item must name the Redline page/component where it appears, the native snapshot/command it consumes, the worker or model that implements it, and its Windows acceptance tests.

## Definition of done

A feature may be marked complete only when:
- its Redline UI exists in `web/index.html`;
- its browser command/event is defined and validated;
- its Rust state/model and backend implementation exist;
- its UI displays confirmed backend state, including unavailable/error/stale states;
- persistence/migration and rollback behavior are tested where relevant;
- CI passes;
- the exact package is smoke-tested on Windows;
- the active handoff records the exact commit, artifact, CI and native test result.

Cross-compilation alone is not native acceptance.
