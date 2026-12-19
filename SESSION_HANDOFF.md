# Boostopia SESSION_HANDOFF — Session 2: P0 measurement provenance

## Milestone
Boostopia now records WHY a PDH-backed measurement is unavailable and carries that cause from the Windows collector into Pulse metrics. A genuine 0 stays a value; an unavailable reading is never zero.

## Session 1 integration (done here)
`src/core/diag.rs` in the repo did NOT contain the Session 1 patch (no `nf()`); the Session 1 file was copied in, then extended (below). `evidence_never_prints_missing_averages_as_zero` and `legitimate_zero_averages_still_print_as_zero` are in and pass.
One Session 1 test fixture changed: the storage-stall sample in `evidence_never_prints_missing_averages_as_zero` now sets `vol: Some('D')` (a verified volume is now required for that finding). Its assertions are unchanged.

## Files changed
- `src/core/collect.rs` — `CollectState` keeps the raw code of the latest failed collection (`record_code`, `gate()`); new `ReadStatus` enum; `classify_collect_error/classify_read/classify_ret/is_access_denied`; `PDH_ACCESS_DENIED=0xC0000BDB` (pdhmsg.h, verified against ReactOS header listing) and Win32 `ERROR_ACCESS_DENIED=5`. `record(now, ok)` kept (wrapper).
- `src/core/metric.rs` — `MissingReason` + `CounterNotOpened, CollectFailed, InvalidStatus, InstanceUnverified, NoInstances`; new `Unusable {Missing(reason), Stale, Invalid}` and `Metric::why_unusable(now)`.
- `src/core/pulse.rs` — `Provenance` (side struct beside `Extras`; `Sample` and CSV schema 2 unchanged), `from_sample_with`, `from_live_with` (old `from_sample`/`from_live` kept as wrappers), `opt_why`, `PulseContext::why_unavailable(id)`. A value always wins over a recorded reason.
- `src/core/diag.rs` — Session 1 `nf()` fix + disk finding now requires `Sample.vol` (verified volume). Latency from `vol == None` yields only "Disk latency seen, game drive unverified" (explicitly not attributed to the game). Evidence names the drive: "on the verified game drive D:".
- `src/win.rs` (`Pdh`) — `collect()` stores the raw return code; new `gate`, `volume_gate`, `value_st`, `dvalue_st`, `array_st`, `max_core_st`, `gpu_3d_st` return `Result<_, ReadStatus>`; old `Option` methods are thin `.ok()` wrappers; `drive_verified()` built on `volume_gate`.
- `src/main.rs` — `sample_game()` reads each PDH metric once as a `Result`, fills `Sample` from `.ok()` and a `Provenance` from the errors; `pulse_snapshot(&smp, &why)` -> `from_live_with`.
- `tools/toolchain.env` — `EXPECTED_LIB_TESTS` 123 -> 136 (CI compares this count; revert if the final count differs).
- NOT touched: journal/undo/tweaks, CSV schema, workflows, `tools/ci/package_windows.py`, root-level duplicate .rs files (stale mirrors).

## Availability states (what the architecture can now say)
| State | Evidence in the collection path | `MissingReason` |
|---|---|---|
| Not yet sampled / PDH priming | <2 successful collections, or interval < 500 ms, no failure | `NotYetSampled` |
| Counter not opened | handle 0 (add failed) or whole PDH query not open | `CounterNotOpened` |
| Collection failure | `PdhCollectQueryData` / `PdhGetFormattedCounter*` non-success code | `CollectFailed` |
| Invalid counter status | formatted read OK but CStatus not 0/1 (also all array items invalid) | `InvalidStatus` |
| Access denied | code is `0xC0000BDB` or `5` on collect or read | `AccessDenied` |
| Volume unresolved | no game drive letter, no LogicalDisk counter opened | `UnknownVolume` |
| Volume instance unverified | letter known, `LogicalDisk(X:)` not in live PDH instance list | `InstanceUnverified` |
| Wildcard counter empty | array call returned 0 instances | `NoInstances` |
| Stale / expired | present value older than 3x `max_age_ms` | not Missing: `Unusable::Stale` (`Freshness::Stale`) |
| Invalid value | out of range / unit or scope mismatch | `Unusable::Invalid` |

## Collection paths changed
Provenance is recorded for: `CpuMaxCorePct, PageReadsPerSec, DpcTimePct, InterruptTimePct, ProcGpu3dPct, VolReadLatencyMs, VolWriteLatencyMs, VolQueueLength`.

## Tests (run here)
Command: `cargo test --lib --locked --target x86_64-unknown-linux-gnu` with **rustc/cargo 1.97.0** (stable, host). Result: **136 passed, 0 failed** (125 before provenance + 11 new). `Cargo.lock` untouched; `--locked` accepted.
New: collect.rs x5 (priming != failure, failure != priming/unopened, access denied incl. read path, invalid CStatus, volume reasons distinct); pulse.rs x4 (causes survive into metrics, genuine zero beats a recorded reason, unverified volume yields no disk reading, stale != missing); metric.rs x1 (`why_unusable`); diag.rs x1 (unverified volume cannot give a verified disk finding).

## Build verification — what is NOT verified
- Pinned toolchain 1.100.1 could NOT be installed here (rustup download blocked by the sandbox proxy). Re-run with `cargo +1.100.1 test --lib --locked --target x86_64-unknown-linux-gnu` (expect 136).
- `src/win.rs` and `src/main.rs` are Windows-only and were NOT compiled (no Windows target/linker here); they only passed a `rustfmt` syntax parse. The CI `windows-build` run is the first real compile. Likely trouble spots if it fails: `Pdh` closure type in `sample_game` (`&dyn Fn(&Pdh) -> Result<f64, ReadStatus>`), the new `use` lines in main.rs/win.rs.
- Native behaviour untested: real PDH return codes (does `PdhCollectQueryData` ever return access denied for these counters? is the first `PdhGetFormattedCounterArrayW` call really `PDH_MORE_DATA`?), `NoInstances` on machines without GPU Engine counters.
- `cargo fmt --check` not run (repo style is dense one-liners).

## Remaining availability gaps
1. `PdhAddEnglishCounterW` error code is not retained, so access-denied at OPEN time shows as `CounterNotOpened`.
2. Non-PDH gaps still default to `NotYetSampled`: `game_cpu`, `game_io_kbs`, `top_other_cpu` (delta metrics: first sample vs `proc_times/proc_io` failure vs OpenProcess access denied are indistinguishable), `cpu` (`GetSystemTimes`).
3. Win32 readers (`GlobalMemoryStatusEx`, `GetPerformanceInfo`, `GetProcessMemoryInfo`) map failure to `SensorFailed` without an error code.
4. Provenance is not persisted: CSV schema 2 and Black Box rings carry values only; reasons live in the in-memory Pulse history (`s.pulse`, 30 contexts). `diagnose()` works on `Sample`s so it only uses `vol` as the verification signal; it does not see per-metric reasons.
5. `gpu_3d_st` returns a valid 0.0 when instances exist but none match the game PID (pre-existing; "game not on 3D engine" vs "PID has no engine instance" is not distinguished).
6. `PULSE_AUDIT.md` still describes the V12.1.4 gap as open; update in a documentation task.

## Next exact task (Session 3)
1. Run CI `windows-build`; fix any compile error in `src/win.rs` / `src/main.rs` first (no other work until green).
2. Surface reasons to the user: Live Session page / Black Box incident text should show "Disk: game drive not verified" / "Counter priming" etc. from `s.pulse.back().why_unavailable(id)` (files: `src/pages_*.rs`, `src/main.rs`). Do not redesign the UI.
3. Then close gaps 2–3 (delta-metric and Win32 reasons) one reader at a time, and gap 1 (retain open error code).

---
# Session 3 — Windows verification + diagnostic visibility

## Was Session 2 already integrated?
No. Repo `main` (f810f9b, 2026-12-18) had Session 1's `nf()` fix only (`diag.rs`); the other Session 2 files were the originals and `EXPECTED_LIB_TESTS` was 123. Session 2 was applied once, on branch `session2-provenance` (main untouched).

## Windows workflow outcome (actual evidence)
- `windows-build` run 50423380160 (workflow_dispatch on `session2-provenance`, commit "Session 2: measurement availability provenance"): **success**. Linux lib tests 136 passed; "Check Windows compilation" and "Build Boostopia release" (x86_64-pc-windows-gnullvm) compiled `src/win.rs`/`src/main.rs` with rustc 1.100.1; PE import inspection/packaging/artifact upload passed. No compiler errors; the only warnings are 3 pre-existing dead-code ones (`stat`, `THEMES`, `level`). Native runtime behaviour of the new code is still unverified (CI cannot run the .exe).
- The separate `Rust` workflow (plain `cargo test`, windres missing) fails on main too: pre-existing, unrelated.
- The UI/diagnostics commit that follows is verified by a second `windows-build` run (see result recorded in the final reply; re-check Actions).

## Features implemented (Task 3 slice)
- `src/core/reasons.rs` (new, pure): `short()` labels, `tip()` one-sentence explanations, `shown()`, `why_line()`, `expired_line()`, `is_expired()` (`DISPLAY_MAX_AGE_MS` = 5000). No error codes in text.
- `src/pages_a.rs` Black Box / Live Session: under the three graphs a single line "Why n/a - Disk: Game drive not verified | ..." appears ONLY for metrics of the newest sample that have no value, using `PulseContext::why_unavailable`; unknown causes are skipped. If the newest sample is older than 5 s the graph status lines read "Data expired" and the line says how old it is. Genuine zeros still print as numbers (formatting code untouched).
- `src/core/diag.rs`: new finding "Insufficient sensor data" when the window has no pressure counters AND no CPU/RAM/commit at all (mentions an unverified disk). Existing behaviour kept: CPU/RAM/commit-only windows still say "No sustained pressure in these counters". Disk stall still needs a verified volume; otherwise "Disk latency seen, game drive unverified".
- `src/core/mod.rs`: `pub mod reasons;`. `tools/toolchain.env`: `EXPECTED_LIB_TESTS=143`.

## Tests
`cargo test --lib --locked --target x86_64-unknown-linux-gnu` (host rustc 1.97.0): 143 passed. New: reasons.rs x6 (labels/tips complete and code-free, distinct causes, zero stays numeric, why_line, expired), diag.rs x1 (insufficient vs no-pressure vs verified stall). No existing test expectation was changed. Formatting: repo is not rustfmt-clean at baseline (551 diffs); not enforced.

## Remaining gaps
1. Reasons are the coarse `MissingReason`; raw PDH/Win32 codes (`ReadStatus(code)`) are not stored anywhere, so there is no "detailed diagnostic view" yet. Next: keep the code in `Provenance` and log/show it in a diagnostics panel.
2. No real tooltips: the GDI UI has no tooltip mechanism; `tip()` text is unused by the UI so far.
3. Expiry in the UI uses sample age vs session clock; `PulseContext` itself judges staleness at its own capture time.
4. Not covered: Home page cards, Overview Memory/Processor/Commit tiles, Auto-Clean; non-PDH gaps (game CPU/IO, top-other CPU) still default to NotYetSampled; open-time counter error codes; reasons not persisted to CSV.
5. Native Windows run of the provenance path is unverified (e.g. real PDH codes, GPU "No instances").

## Next recommended session
Run the new build on Windows during a game session and report what the "Why n/a" line shows at start, with a drive that is/isn't verified. Then: retain raw codes in `Provenance` + diagnostics log view; extend reasons to Home tiles; close non-PDH delta-metric reasons.


---
# Session 4 — Auto-Clean sensor readiness

## Problem
`autoclean::evaluate()` treated a missing measurement as "condition false", so the UI could say "Armed - all triggers quiet." while an enabled trigger had no data to evaluate.

## Changes (branch `session2-provenance`, main untouched)
- `src/core/autoclean.rs`
  - New `Phase` enum (`Pending, Off, Paused, OnlyInGame, NoTriggers, SensorWait, Sustaining, HardFault, Cooldown, Quiet`) and `AcState.phase` / `AcState.missing`.
  - New `missing_inputs(cfg, sample)`: lists only measurements needed by ENABLED triggers (Available RAM; Commit charge; Standby cache / Free memory / "Standby cache and free memory"). `Some(0)` is a valid reading and is never reported.
  - New `status_line(cfg, state, running)` builds the UI text (Off / Cleaning now / Waiting for sensor data / Paused while gaming / waiting for sustained pressure / cooldown / quiet / no pressure triggers). Missing data is appended ("Also waiting for sensor data: ...") when another status is more specific, never replacing it.
  - `evaluate()`: gates (disabled, PauseInGame, in-game-only, game-exit one-shot) run before the sensor check, so their behavior and messages are unchanged and they never show a sensor warning. `st.waiting` gets "Waiting for sensor data: ..." only if nothing more useful was already set.
  - False-zero fallback formatting was removed defensively. Review found the old fallback strings were only displayed after a trigger had real measurements, so this was not a user-visible bug.
  - Unchanged: thresholds, sustain/cooldown/backoff math, interval timer, game-exit logic, presets. A missing value resets that trigger's sustain timer.
- `src/pages_b.rs`: status line calls `autoclean::status_line()`. No layout/design change, no new settings, no raw error codes.
- `tools/toolchain.env`: `EXPECTED_LIB_TESTS` 143 -> 157.

## Regression tests
14 new tests in `core::autoclean::t`: Gentle missing RAM/commit; Gamer missing standby/free/both; multiple missing; disabled-trigger missing not reported; genuine zero; fully measured quiet; RAM trigger fires with commit missing; interval timer without pressure sensors; game-exit unaffected; pause/in-game-only precedence; missing reading resets sustain; disabled clears stale status; no-pressure-triggers status.

## Verification status at integration
- The previous isolated session reported 157 passed, 0 failed on Rust 1.75 in an unlocked scratch copy. This is preliminary only; pinned Rust 1.100.1 with `--locked` must be verified by CI.
- Formatting check is not clean on the base branch (large pre-existing rustfmt diff); the source formatting was left unchanged outside this patch.
- Windows-only `src/pages_b.rs` must be verified by the `windows-build` workflow. No native Windows runtime test has been performed.
- Branch publication and CI run details are recorded after integration.

## Remaining notes
- When several triggers are sustaining simultaneously, `st.waiting` continues to show only the last one (pre-existing behavior).
- `Sample.standby_mb/free_mb` come from one `mem_lists()` read; if it fails, both are None and the standby trigger reports "Standby cache and free memory". The read cadence/failure cause is not exposed.
- Root-level duplicate `.rs` files remain stale mirrors and were not modified.

## Next recommended session
After pinned CI and Windows cross-build pass, test the status message on a real Windows machine with Auto-Clean enabled (Gentle and Gamer). Only then proceed to the next diagnostics/telemetry milestone.


## Session 4 publication record
- Implementation commit: `370d1a0ca11d04cef0547015945b3bdb2698c336` — [view commit](https://github.com/foldedchaircmd/boostopia/commit/370d1a0ca11d04cef0547015945b3bdb2698c336).
- Pushed successfully to `session2-provenance`; the remote branch head was verified to match this commit immediately after publication.
- Comparison after publication: `session2-provenance` is 3 commits ahead of `main`, 0 behind. `main` was not modified.
- Commit checks queried after publication: zero check runs and no commit statuses. There is no Windows workflow run URL to record yet.
- The `windows-build` workflow defines `workflow_dispatch`, `push` on `main` only, and `pull_request`. Therefore a push to `session2-provenance` does not start it. The available GitHub connection in this session can inspect runs but does not expose a workflow-dispatch action. Run it manually from [the windows-build Actions workflow](https://github.com/foldedchaircmd/boostopia/actions/workflows/windows-build.yml), select `session2-provenance`, and record its resulting run URL here.
- CI validation remains pending: pinned Rust 1.100.1 `cargo test --lib --locked` (expected 157) and Windows cross-build. The prior 157/157 result was from Rust 1.75 in an unlocked scratch copy, not this published commit.
- Native Windows runtime verification also remains pending.


## Session 4 CI verification (passed)
- Workflow: [windows-build run #32](https://github.com/foldedchaircmd/boostopia/actions/runs/50427372262), manually dispatched against branch `session2-provenance`.
- Tested commit: `1e45cad9d9e16d7f5d4d31180be21d001fbd5796` (the Session 4 handoff commit; same tree contains implementation commit `370d1a0`).
- Library tests: **157 passed, 0 failed**, using pinned `rustc 1.100.1 (20ddd0171)` and `cargo 1.100.1 (3acc79c0c)`, with `cargo test --lib --locked --target x86_64-unknown-linux-gnu`. CI also printed "All 157 expected library tests passed."
- Windows target: `x86_64-pc-windows-gnullvm`; "Check Windows compilation", "Build Boostopia release", "Inspect PE imports and package release", and "Upload portable Windows package" all succeeded.
- Release manifest: built `2026-12-19T01:47:45Z`; `Cargo.lock` SHA-256 `13e900d92f3a4949fabb7112284307aad2eee74f3fff8171d9fc6aa56e597715`; executable architecture PE32+ AMD64; PE GUI subsystem; pinned LLVM-MinGW tag `20260616`, asset digest `534b92e067b22a6b4441f48ae9240a3341b17825d04d577eab0cf85c44b4deda`.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50427372262/artifacts/17284715448) (artifact ID `17284715448`, 542,481 bytes, expires `2027-01-02T01:47:45Z`).
- Artifact manifest SHA-256: `BUILD_INFO.txt` = `a968908956ba34d74214d90cc2e9fb0c5ff73c1a033e5e5b524d36cf2f25f2b5`; `IMPORTS.txt` = `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`; `boostopia.exe` = `7aad6d04fd23bde9e3b9c167e750a54668ac43b7e015fd5f01aaa7cd68992762`.
- Result: **pinned Linux-host library tests and Windows cross-build/package verification passed**. This is not a native Windows execution test. Actual app launch, PDH collection, Auto-Clean status behaviour, and runtime effects remain unverified on Windows hardware.

---

# Session 5 — Native Windows runtime validation (status: BLOCKED, static review only)

## Environment (observed)
Linux x86_64 sandbox, no display, no Windows. Checkout fast-forwarded `62c82a1` -> `c684858` (clean tree; earlier uncommitted copy of the same patch kept in `git stash`, not needed). Binary SHA-256 `7aad6d04...2762` was NOT checked (artifact needs GitHub auth). **No native runtime test was performed.** Every runtime item below is BLOCKED / NOT TESTED.

| Area | Result |
|---|---|
| A. Startup, rendering, navigation, responsiveness | BLOCKED |
| B. Live Session readings, `Why n/a`, zero values, expiry | BLOCKED |
| C. Auto-Clean Gentle | BLOCKED |
| D. Auto-Clean Gamer (in-game-only gate, in-game sensors) | BLOCKED |
| E. Master switch off, persistence after restart, no unexpected cleanup | BLOCKED |

## Source analysis (NOT observations)
- Tick order is correct: `mem_status`/`perf_info`/`mem_lists` (main.rs ~305-313) run before `autoclean::evaluate` (~337), so the first sample is not missing data merely because of ordering. Lists are read whenever Auto-Clean is enabled.
- `Act::AcPreset` resets `s.acs` to default, so right after choosing a preset the line shows "Armed - waiting for the first reading." until the next tick. Expected.
- `evaluate` is only called while enabled, so `acs.phase/missing` go stale while Off; `status_line` checks `cfg.enabled` first (shows Off), but on re-enable the previous phase can show for one tick. Cosmetic.
- Game-exit evaluation (main.rs ~241) calls `evaluate` outside the tick with `gaming=false`; it can briefly overwrite `phase`. Cosmetic, pre-existing path.
- Gamer outside a game: the in-game-only gate runs before the sensor check, so no sensor warning is shown (also unit-tested).
- Settings persistence is unchanged by Session 4 (`Phase`/`missing` are runtime-only and not saved).
- RISK 1 (unverified): the status text is drawn single-line with end-ellipsis in a 716 px design-width box (`dt`, flags 0x20|0x8000). The longest new message ("Armed - waiting for sustained pressure: ... (needs 30 s). Also waiting for sensor data: Commit charge.") is ~137 chars vs ~118 for the existing Off text, so the "Also waiting..." tail may be truncated. Needs visual confirmation; no code change made.
- RISK 2 (unverified): standby/free come only from `NtQuerySystemInformation(80)` (`win.rs mem_lists`). If that call fails on a given Windows setup (e.g. not elevated), Gamer would show "Waiting for sensor data: Standby cache and free memory" permanently while the other triggers keep working. That would be correct reporting, but check whether it happens in normal use.

## Manual QA checklist (do in order; do NOT use Run now, do NOT create memory pressure)
1. Download artifact `boostopia-windows-x64-gnullvm` from run 50427372262; run `Get-FileHash boostopia.exe -Algorithm SHA256`; expect `7aad6d04...2762`. Note Windows version and whether you run it elevated.
2. Launch; confirm window renders, every sidebar page opens, UI stays responsive for 1 minute.
3. Live Session (start a game or session): CPU, RAM, commit show numbers; disk/GPU show numbers or a `Why n/a` reason; no `0` shown where a value is unavailable; note any `Why n/a` text exactly.
4. Auto-Clean page, master switch OFF: status starts with "Off."; wait 2 minutes; confirm no cleanup entry in history.
5. Click Gentle: expect briefly "Armed - waiting for the first reading.", then either "Armed - all enabled pressure triggers have data and are quiet." or "Waiting for sensor data: ...". Screenshot it. Confirm Standby trigger is off (no standby text).
6. If any "Waiting for sensor data" appears, record which names and for how long.
7. Click Gamer with no game running: expect "Armed - only runs while a game is active." even if sensors are missing.
8. Start a game with Gamer active: record status each ~30 s (quiet, sensor wait, sustained pressure, cooldown, or paused). Note if the line is cut off with "..." (RISK 1) and whether Standby/Free are ever reported missing (RISK 2).
9. Exit the game; confirm no unexpected cleanup beyond configured game-exit behavior, and check the history list.
10. Choose a preset, close Boostopia, reopen: confirm preset/thresholds persisted and the status line is sensible.
11. Report PASS/FAIL per step with screenshots and `Why n/a` / status texts.

## Code changes this session
None. No defect was confirmed by evidence, so nothing speculative was changed.

---
# Session 6 — Game Library UX (status: README + analysis done; UI redesign NOT started)

## Scope actually completed
- Start `d0aad22` (fast-forwarded, clean). README.md rewritten (15 required sections, 120 lines). Every claim was checked against source strings/code (option labels, presets, scanner sources, `Game` fields, journal/undo, data dir, no networking code found). Planned features are listed separately in section 15.
- NOT done: the `src/pages_a.rs` card/tile redesign, Add Game button, source badges, selected-game panel. Reasons: (1) the Windows target could not be compiled in this environment (no Windows std/linker; Ubuntu `libstd-rust-dev-windows` unavailable), so GDI layout code could not even be type-checked, and nothing can be rendered or DPI-tested; (2) the HONE reference screenshot was not attached to the session. Per the "no speculative commits" rule, no UI code was changed. No tests were run (no Rust source changed).

## Findings for the redesign (from source)
- `pages_a.rs::games()` (lines ~386-702) already has: Scan libraries, Pick running…, add `.exe`, per-game toggles (`auto`, `above_normal`, `high_perf`, `lower_bg`, `dumps`), Project Zomboid -Xmx, empty state text. Game data: `profiles::Game {path, name, source, auto, above_normal, high_perf, lower_bg, dumps}`; `source` = `manual | steam:<id> | epic:<id> | gog:<id> | running | legacy`. Scanner (`worker.rs::scan_games`, `Cand {name, source, paths}`) returns multiple candidate paths; the user confirms the exe (no silent import). A "verified path" badge can be derived from: full path (not legacy bare `x.exe`) + file exists; no new backend needed.
- Global Auto-Boost is `s.auto` (kv key `auto`, default on, toggled by `Act::Auto`); per-game is `Game.auto`. `find_game` requires both. They are already distinct in logic; the UI must label both.
- Cover art: no art system exists. Use text tiles with source badge and a deterministic color/monogram placeholder; no external art dependency.

## Known UX bug: Restore then immediate re-boost (confirmed in code)
`Act::Restore` -> `boost_stop("you pressed Restore")` sets `s.boosted=false`. On the next tick, `if !s.boosted && s.auto { find_game(&ps) -> boost_start }` (main.rs ~320) finds the same still-running game (`g.auto` and exe match) and boosts it again.
Proposed safe fix (not implemented, needs a test): add `restore_hold: Option<(u32 pid, u64 created)>` to state, set only by `Act::Restore` from `(s.gpid, s.gcreated)` before stopping; make `find_game` skip a process whose `(pid, creation time)` equals the hold (pid reuse is guarded by creation time); clear it when that process is no longer alive. Boost now (manual) clears it. This does not touch global or per-game Auto-Boost settings and does not affect other games or the same game after relaunch. Add a pure helper in `core` so it can be unit-tested on Linux.

## Next recommended session
1. Implement the `restore_hold` fix with a pure-logic unit test; verify via the Windows workflow.
2. With the screenshot attached and the CI workflow as the compile check, do the library redesign in small commits (cards + badges first, then selected-game panel with basic/advanced split, then Add Game/Scan header), using existing primitives (`card`, `dt`, `chips`, `toggle`, `hit`). Verify visually on Windows at 100%/150% DPI.


---
# Session 7 — Restore hold for user-restored game processes

## Problem
Pressing `Restore normal` stopped the current boost, but global Auto-Boost detected the still-running game again on the next tick and immediately re-applied the boost.

## Implementation
- Added pure policy module `src/core/restore.rs` with `RestoreHold` keyed by process ID and process creation FILETIME, plus observations for same process, PID reuse, confirmed exit and unknown state.
- `St.restore_hold` records only the process the user explicitly restored.
- Automatic game detection skips only the exact held process. If the held PID cannot be queried, it fails closed for that PID rather than risking a re-boost.
- The hold remains while the same process is alive or its state is unknown; it clears only after confirmed exit or when the PID is observed with a different creation time.
- Explicit manual `Boost now` clears the hold only when it targets that same process; manually boosting another game does not release the first game's hold. The global Auto-Boost and per-game Auto-Boost preferences are not modified. Other games remain eligible.
- No Windows settings, thresholds, process-priority rules, or cleanup behavior were changed.

## Tests
Four pure unit tests cover exact identity matching, non-matching PID/creation time, retaining the hold for same/unknown observations, clearing after exit, and clearing after PID reuse. Expected library test count: 161 (previously 157).

## Verification status
- Source changes published to `session2-provenance`.
- Pinned CI test and Windows cross-build still need a fresh run for this commit. This GitHub connection can publish commits and read Actions, but cannot dispatch a new workflow run.
- Native Windows behavior has not yet been re-tested with this fix. On the user's Windows PC: enable Auto-Boost for a listed game, start it, click Restore normal, confirm it remains unboosted while that process stays open, then close and relaunch the game and confirm Auto-Boost works again. Do not change either Auto-Boost preference for this test.

## Next recommended task
After CI and native Restore validation pass, proceed with the first small Game Library UX redesign slice. Preserve page IDs, scanner behavior, per-game settings and the existing GDI architecture.


## Session 7 publication commits
- Initial implementation: [`15f1562`](https://github.com/foldedchaircmd/boostopia/commit/15f15623691cf3fbc70398dfb91f0a890ccd56df) — added process-identity restore hold, four unit tests, README behavior update, and expected test count 161.
- Follow-up refinement: [`ca09ee9`](https://github.com/foldedchaircmd/boostopia/commit/ca09ee99797e546fb959bb0dc9810019c8823b8f) — manual Boost now releases the hold only if it targets the exact held process; boosting a different process preserves the original hold.
- Final branch head at handoff update: `ca09ee99797e546fb959bb0dc9810019c8823b8f`; branch remains 9 commits ahead of `main`, 0 behind. `main` was not modified.
- Validation remains pending for this final head: run `cargo test --lib --locked --target x86_64-unknown-linux-gnu` with Rust 1.100.1 (expected 161), then the `windows-build` workflow on `session2-provenance`. Native regression test remains pending on Windows.


## Session 7 CI verification (passed)
- Workflow: [windows-build run #33](https://github.com/foldedchaircmd/boostopia/actions/runs/50432310868), manually dispatched against `session2-provenance`.
- Tested code + handoff commit: `12df31fefcd22758d84da8fb3d80b5bcc9675fce`.
- Library tests: **161 passed, 0 failed**, pinned `rustc 1.100.1 (20ddd0171)` and `cargo 1.100.1 (3acc79c0c)`, command `cargo test --lib --locked --target x86_64-unknown-linux-gnu`. Workflow logged "All 161 expected library tests passed."
- Windows cross-build: success for `x86_64-pc-windows-gnullvm`; Windows cargo check, release build, PE inspection/package and artifact upload all succeeded.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50432310868/artifacts/17287270603), artifact ID `17287270603`, 542,738 bytes, expires `2027-01-02T02:34:39Z`.
- Executable SHA-256: `d56ea635e3af9d46d5d10aa6ab8295e7e38ea7f830089ac1c446560786807b98`. Artifact package digest: `fb3e0c47f060a2da024c8c6d59340332a69e9c63fe2068567885f614415a36b5`.
- PE architecture: PE32+ AMD64. **This is still a Linux-hosted cross-build, not native Windows runtime verification.** Native Restore behavior remains to be tested manually on Windows.
- Native test checklist: with global and per-game Auto-Boost both enabled, start a listed game, press Restore, confirm it remains unboosted for the rest of that process; close and relaunch the game, confirm Auto-Boost works again. Then test manual Boost now during the held process and confirm it overrides the hold.


---
# Session 8 — Restore review hardening (implementation published; CI pending)

## Independent review findings assessed
Claude's read-only review identified single-slot holds (F1), restart persistence (F2), heuristic bypass (F4), early manual hold clearing (F5), exited-process object handling (F6), and a process identity race (F7). The following were addressed in source.

## Changes
- `src/core/restore.rs`
  - Holds are now a set of `RestoreHold { pid, created }` identities, rather than one optional item.
  - Added pure helpers to add/remove independent holds, fail closed when creation time is unavailable for a held PID, classify liveness/exit/PID reuse, and encode/decode the local settings representation.
  - Process liveness classification gives a confirmed exit precedence over readable process creation time, covering an exited process object that remains queryable.
  - Added four tests (8 restore-policy tests total) for multiple independent holds, exact removal, unavailable identity fail-closed behavior, confirmed exit/PID reuse classification, and persistence parsing/round-trip.
- `src/app.rs`: UI state now stores `Vec<RestoreHold>`.
- `src/main.rs`
  - Restore appends an independent hold and persists it to the local settings file.
  - Startup reloads persisted holds. They remain until confirmed exit or PID reuse; unknown state stays held.
  - Game detection checks the exact PID + creation time and passes the detected creation time into `boost_start`, which rechecks it before starting (reduces the detection-to-start identity race).
  - Fullscreen heuristic suggestions skip games already in the library and held processes. Restore clears any stale heuristic prompt.
  - Manual Boost now / Pick running / accepted heuristic requests remove a matching hold only after `boost_start` successfully starts the process. A failed/no-op boost no longer drops the hold.
- `README.md`: documents persistence and the exact-process scope.
- `tools/toolchain.env`: expected library tests changed 161 -> 165.

## Deliberate behavior and remaining review notes
- Holds are process-specific, not installation-wide: another distinct process using the same executable is considered independently eligible. This avoids suppressing a separate process the user did not restore. If native testing shows that launchers/bootstrapper child processes cause confusing behavior, revisit the scope with a process-tree identity model.
- The prior single-slot overwrite issue is fixed by independent holds.
- Restart persistence is implemented; stale holds are pruned on the first monitoring tick after startup.
- The heuristic cannot re-prompt for a registered or held process.
- Manual boost only removes a hold after a successful start for the exact resulting process identity.
- The small time-of-check/time-of-use window for manual process selection remains bounded by the existing Windows process-query model; automatic detection now passes the observed creation time through to the start function and revalidates it.
- No Auto-Boost preference, game profile, priority, power plan, Auto-Clean threshold, or game configuration is changed by the hold mechanism.

## Verification required
- Expected library tests: **165** using Rust 1.100.1 with `cargo test --lib --locked --target x86_64-unknown-linux-gnu`.
- Run the `windows-build` workflow on `session2-provenance`; no CI result is claimed until the new run completes.
- Native Windows test: with global and per-game Auto-Boost enabled, restore two listed games while both remain running and verify neither is re-boosted; restart Boostopia while one restored game remains open and verify it stays restored; close that game and relaunch to verify Auto-Boost resumes; test manual Boost now on the held process.


## Session 8 CI verification (passed)
- Workflow: [windows-build run #34](https://github.com/foldedchaircmd/boostopia/actions/runs/50433401033), automatically triggered by push to `session2-provenance`.
- Tested code and CI-trigger commit: `c85c6bce26e8e3b843fc8ada61264509bc37f82e`.
- Pinned library tests: **165 passed, 0 failed** with rustc 1.100.1 (20ddd0171), cargo 1.100.1 (3acc79c0c), command `cargo test --lib --locked --target x86_64-unknown-linux-gnu`. CI printed "All 165 expected library tests passed."
- Windows target: `x86_64-pc-windows-gnullvm`. Windows `cargo check`, release build, PE inspection, package checksum verification and artifact upload all succeeded.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50433401033/artifacts/17287655471), ID `17287655471`, 543,780 bytes, expires `2027-01-02T02:45:23Z`.
- `boostopia.exe` SHA-256: `7d0aedf4b2d32053c84173ad12fb867efb1b75e67d20b3186654cac803a4c10a`. ZIP SHA-256: `c6311ef85f6a76dfd3c351481d4c4a79b14755c59c8ee95acc8de34a0d1e398b`. Artifact package digest: `ca2234e43af32d19dae66f0d655a972bce53404b066c7af736a7ea73194c85af`.
- `BUILD_INFO.txt` SHA-256: `433cad677abf3e0ec8ae41d81150216382fc3c23071fe90969dd231893e378f4`; `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- The workflow now runs on pushes to `main` and `session2-provenance`; ordinary feature pushes no longer require manual dispatch. Main remains untouched.
- Result: **pinned tests and Windows cross-build/package pass**. This remains a Linux-hosted Windows cross-build, not native Windows runtime verification. The user still needs to run the Restore regression test on their PC.


---
# Session 9.1 - Game Library tile grid (status: published; CI passed; native Windows QA pending)

## What changed
- New `src/core/gamegrid.rs` (13 tests): `Grid::for_width/cell/height/index_at`, `Expand` (panel space under the selected row), selection policy (`key`, `id_of`, `find_by_key`, `find_by_id`, `toggle`, `after_remove`, `prune`), `Launcher::from_source`, `monogram`, `tile_art`.
- `src/pages_a.rs`: `games()` rewritten around `tile`, `detail`, `toolbar`, `empty_state`, `detail_h`. Toolbar/empty state/grid draw with `content_transform` off (true design px); heuristic banner, detail panel and Zomboid card keep the old mapping. Off-screen rows are not drawn or hit-registered.
- `src/app.rs`: `sel_game: Option<String>` (normalized exe path); `Act::SelGame(u64)` carries a hash of that path.
- `src/main.rs`: `SelGame` and `RemoveGame` arms use `gamegrid`; `use boostopia::core::gamegrid;`.
- `tools/toolchain.env`: `EXPECTED_LIB_TESTS` 165 -> 178.
- Unchanged: scanner, worker, profiles.rs, settings/profile formats, workflows.
- Behavior notes: the old amber "manual" pill now reads "auto off"; removing a non-selected game retains the current selection; full executable path is shown in the selected-game panel.

## Publication
- Implementation commit: `80fc48e98dde4e6536e1e85f1d01e49a2d3507af` — [view commit](https://github.com/foldedchaircmd/boostopia/commit/80fc48e98dde4e6536e1e85f1d01e49a2d3507af).
- Pushed to `session2-provenance`; the user's `git ls-remote` confirmed the remote ref at this exact commit. `main` was not modified.
- Workflow: [windows-build run #36](https://github.com/foldedchaircmd/boostopia/actions/runs/50438951244) — **completed successfully** for commit `80fc48e`.

## Verification actually done
- Pinned Rust `rustc 1.100.1` / `cargo 1.100.1`.
- Library tests: **178 passed, 0 failed, 0 ignored** with `cargo test --lib --locked --target x86_64-unknown-linux-gnu`. CI log confirms: "All 178 expected library tests passed."
- Windows target: `x86_64-pc-windows-gnullvm`; CI steps "Check Windows compilation", "Build Boostopia release", "Inspect PE imports and package release", and "Upload portable Windows package" all succeeded.
- The executable and every bundled DLL were verified as PE32+ AMD64. Executable PE subsystem is Windows GUI.
- `Cargo.lock` SHA-256: `13e900d92f3a4949fabb7112284307aad2eee74f3fff8171d9fc6aa56e597715`.
- Build timestamp: `2026-12-19T03:41:53Z`.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50438951244/artifacts/17288679503) (artifact ID `17288679503`, 552,201 bytes; expires `2027-01-02T03:41:53Z`).
- Artifact SHA-256: `25550aab2a665913b057c21c9ce4f288a508e4aa2eabbffa44b2ba664d412032`.
- `boostopia.exe` SHA-256: `c47f3ab1a9eab377191f26d4bd2d2e8070e43825a80d342f91566bf48924a273`.
- `BUILD_INFO.txt` SHA-256: `aaeea434f650d0804e7647253fb7e12480a404f5d6b9d60883de97d7b5f5c736`; `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- Formatting note: the previous local `cargo fmt --check` reported 604 diff lines at both the base and implementation trees (no increase); the GitHub workflow does not have a dedicated rustfmt gate. Do not describe rustfmt as passing.
- Environment limitation: this was a Windows cross-build on a GitHub-hosted Linux runner. It is **not** a native Windows runtime test.

## Needs native Windows testing
Test the downloaded artifact matching the executable SHA above:
- Launch Boostopia and open Game Library.
- Confirm game tiles, names, launcher badges, empty state, selection highlight, and toolbar.
- Resize the window and test scrolling with a large library.
- Check DPI scaling at 100%, 115%, and 130% if available.
- Check light/dark themes, monogram font fit, and "Epic Games" badge width.
- Select games, remove a non-selected game, remove the selected game, and toggle all existing per-game options.
- Confirm global Auto-Boost, per-game Auto-Boost, scanner, Pick Running, manual EXE addition, Project Zomboid controls, and Restore Hold behavior remain functional.

## Known limitations / Session 9.2
- No keyboard navigation for the new grid yet.
- Session 9.2: redesign and polish the selected-game details panel after native QA.
- Verify badge width with real text metrics.


---

# Session 10 — Game Library launcher redesign (implementation published; CI passed; native visual QA pending)

## User-approved visual direction
The user uploaded a HONE-style Game Library reference on 19 December 2026 and explicitly selected it as the design target. The reference shows a slim icon rail, a left optimization/profile column, and a right side with large cover-art cards in horizontally navigable game shelves. The implementation is guided by that composition while keeping Boostopia's own branding and actual capabilities. It does not copy the reference's proprietary branding or assets.

## What changed
- The existing Game Library navigation item (page ID 1) is redesigned in place. No additional navigation page was introduced.
- `src/pages_a.rs` replaces the previous small grid with a two-column launcher layout:
  - Left panel contains the real global Auto-Boost switch, foreground-only detection control, and existing global options for High-performance power plan, Above Normal priority, lowering browser/launcher priority, pausing Windows Search, offering to close browsers, and suggesting unknown fullscreen apps. These map to existing settings/actions; no fictitious optimization presets were added.
  - Right panel contains a horizontally paged `My Games` shelf, large portrait cover-card areas, launcher/source labels, previous/next controls, Scan Libraries, Pick Running, and a meaningful empty state.
  - Selecting a game opens a details panel with its executable path, the existing five per-game tuning flags, Choose Cover, Open Folder, and Launch Game.
  - Existing Project Zomboid `-Xmx` assistant remains available below the library composition.
- `src/app.rs`:
  - Default window dimensions increased to 1240 × 720 logical pixels to accommodate the two-column composition.
  - Added stable library shelf offset/page-size state and local artwork cache state.
  - Added actions for local cover selection, previous/next shelf page, and launching the selected game's executable.
  - New installations default to compact/icon-only navigation; an existing saved user preference remains respected.
- `src/ui.rs`:
  - Added native GDI BMP cover rendering with crop-to-fill behavior.
  - Bitmap handles are cached for the session; missing cover files are cached too, avoiding repeated file loads/probes on every repaint.
  - Cached GDI objects are released when a game profile is removed or its artwork is replaced.
  - The header is simplified for the Game Library page.
- `src/main.rs`:
  - Cover selection accepts BMP files only (maximum 25 MB) and copies them to `%LOCALAPPDATA%\\Boostopia\\artwork\\<profile-hash>.bmp`.
  - No artwork is downloaded; no network lookup or telemetry was added.
  - Launch Game starts the exact registered executable using its installation directory as the working directory. It warns for legacy name-only profiles and reports missing executables. Store-managed games may still need their original store client; this is direct executable launch, not a Steam/Epic/GOG protocol integration.
  - Removing a game also removes its local artwork and releases the cached bitmap.
- `README.md` documents the new launcher layout, local BMP artwork constraints, and direct-launch limitations.
- No changes were made to game scanning, stored profile format, reversible boost/restore engine, Change Journal, Restore Hold, Pulse provenance, or Auto-Clean policy.

## Publication
- Development branch: `session2-provenance`.
- Implementation HEAD: `40fef97107686f4f31b63ea6ce68ba22b03e10b9`.
- Main remains untouched at `f810f9b5e784d7ef2541d8c951dfbaf08398ff34`.
- Implementation files changed over the Session 10 commits: `src/app.rs`, `src/main.rs`, `src/ui.rs`, `src/pages_a.rs`, and `README.md`.
- No commits were pushed to `main`.

## CI verification — passed
- Workflow: [windows-build run #50442397429](https://github.com/foldedchaircmd/boostopia/actions/runs/50442397429).
- Tested HEAD: `40fef97107686f4f31b63ea6ce68ba22b03e10b9`.
- Pinned Linux library tests: **178 passed, 0 failed, 0 ignored** (Rust/cargo 1.100.1).
- Windows target `x86_64-pc-windows-gnullvm`: `cargo check`, release build, PE inspection, package checksum verification, and artifact upload all succeeded.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50442397429/artifacts/17290104395), artifact ID `17290104395`, size 555,844 bytes, expires `2027-01-02T04:18:54Z`.
- Artifact SHA-256 digest: `dcf11ffb3cb67c90e1dc24aae98d2c6fd0386b3657102e04359684a89b64a3dd`.
- `boostopia.exe` SHA-256: `e8edc428c7ad0386931412e8c911d11fb49e984af6567c690796892ee3943506`.
- `BUILD_INFO.txt` SHA-256: `bfac845d0eda04434c5a74e4637e37d1555b5a215a59f4f7079e78a3b8d1bef9`.
- `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- All shipped executable/DLL files were verified as PE32+ AMD64. Checksum verification reported all three package entries OK.
- The current branch has an unused-import cleanup in `src/pages_a.rs` combined with this handoff refresh; it does not change runtime behavior.

## Native Windows visual QA — NOT YET VERIFIED
This workflow is a Windows cross-build from a GitHub-hosted Linux runner. It is not proof that the application has launched or rendered correctly on the user's Windows machine. Do not claim visual acceptance from CI alone.

The user must run the artifact above and provide a screenshot of the Game Library at a normal desktop size. Compare it with the user-uploaded HONE-style reference and check:
1. Overall split proportions, compact navigation rail, card sizes, vertical fit, title hierarchy, and scrolling.
2. Cover imports: choose a BMP cover, restart Boostopia, confirm it persists, replace it, and remove a game with a cover.
3. Horizontal paging with 1, 4, 5, and many games; verify arrow visibility and selection remains correct when paging.
4. Per-game settings, global settings, Add EXE, Scan Libraries, Pick Running, direct launch, and Project Zomboid controls.
5. 100%, 115%, and 130% DPI; resize; dark/light themes; old saved expanded-navigation preference.
6. Restore Hold and reversible boost regression behavior.

## Known limitations / next pass
- Local artwork importer currently accepts BMP only (25 MB max); PNG/JPEG support and artwork selection from a built-in artwork manager are not implemented.
- No online cover lookup, no automatic popular-games catalog, and no web feeds; those would require an explicit product/privacy decision.
- Direct launch invokes the registered executable; some launcher-managed games need the launcher client or title-specific launch URI/adapter.
- Search, sorting, favorites, keyboard navigation, hover animations, and more sophisticated game-shelf grouping remain future work.
- Some global actions (such as Pause Windows Search) retain their pre-existing privilege requirements.
- Visual acceptance remains dependent on native screenshot review. Do not advance to hardware matching or AI Insights until the user accepts the Game Library redesign.


---

# Session 11.1 — Design system and application shell (implementation published; CI passed; native visual QA pending)

## Scope
The user approved a full application-wide UI overhaul, beginning with a foundation stage. This stage updates the reusable design system and shell only. It does **not** claim that the individual content pages have been redesigned.

## What changed
- `src/core/theme.rs`
  - Added `Metrics` design tokens: spacing scale, radii, control heights and typography scale.
  - Expanded semantic surfaces and borders: alternate/raised/hover surfaces, subtle border, focus border.
  - Updated the default dark palette to a neutral navy/slate foundation, with controlled blue/purple accent usage. Light/dark/accent/custom accent behaviour remains supported.
  - Kept the theme generation pure and covered by the existing unit tests.
- `src/core/shell.rs`
  - Replaced the wide/expanded sidebar geometry with a fixed 68px icon rail.
  - Reduced the in-client header from 92px to 56px and content top from 104px to 72px.
  - Rebased the legacy content coordinate canvas from x=180 / width=716 to x=84 / width=900, with a 1080px maximum content width.
  - Set compact icon-rail layout as the only shell presentation. Existing page IDs and navigation order remain unchanged.
  - Navigation geometry now uses 48px rows with compact group separators and a matching scroll range.
- `src/app.rs`
  - Binds the legacy page constants to the new shell geometry.
  - Added a cached resolved-theme value to UI-thread state.
  - New state defaults to icon-rail navigation. The legacy persisted `nav_compact` value remains readable but no longer expands the rail.
- `src/ui.rs`
  - Replaced two-letter page labels in navigation with native GDI vector glyphs for all 11 destinations.
  - Added active/hover states, accent selection marker, group separators and hover labels rendered as small tooltips.
  - Replaced the large header/banner with a compact page-title/status header. Boost Now remains available when idle; Mark Lag, Close Browsers and Restore remain available during a live session.
  - Preserved the application icon/mascot preference in the rail, with a Boostopia monogram fallback.
  - Theme colors are resolved once at the start of a paint and then read from `St::resolved_theme`; color sentinel resolution no longer recalculates the theme per primitive.
  - Shared button/card primitives now consume radius tokens, and font creation uses the type scale.
  - Titlebar color/text now follows the active theme.
  - Vector icon GDI pens are created, restored and deleted within each draw call. Existing hit-list and owner-drawn paint architecture is retained.
  - Removed the obsolete static `THEMES` palette, unused color mixer, unused status-level helper and old header-only color sentinel.
- `src/main.rs`
  - Nav-wheel scroll calculation uses the fixed icon-rail geometry.
  - Existing keyboard page shortcuts, fullscreen handling, tray actions, Restore and live-session actions remain in place.
- `src/pages_a.rs`
  - Removed the obsolete, unused statistic helper / detail-heading constant left behind by the prior Game Library implementation.
  - Normalized the local card-gap constant name. This does not redesign the page content.
- No new crate dependencies were added.
- No game-profile, settings, optimization-worker, process-detection, Restore Hold, Change Journal, Pulse, Black Box or Auto-Clean business logic was intentionally changed.

## Current architecture and known migration boundary
- The application remains a native Win32 owner-drawn GDI application. No WebView, browser runtime or frontend framework was introduced.
- The shell continues to call the existing page render functions and rebuild the same hit-test list during paint.
- Pages A, B and C still contain many fixed `CX/CW`-anchored coordinates. The wider 900px base canvas reduces the old stretching, but it is not a substitute for width-aware page layouts. These pages remain in scope for later stages.
- The visual token metrics are established and are consumed by the shared card/button primitives and font creation. Not every old page drawing call has been migrated to the new tokens yet.
- The new rail uses immediate hover labels rather than a separate delayed Win32 tooltip window. No keyboard tab/focus navigation was added in this stage; existing numeric page shortcuts remain.
- Old navigation group-collapse and compact/expanded state fields remain persisted for compatibility but are no longer visually exposed by the fixed icon rail.
- The HONE reference is a design direction only. Boostopia keeps its own branding and capabilities.

## Publication
- Development branch: `session2-provenance`.
- Implementation/tested source commit: `ff5eba06c9ea09f31bd77d66431d8d20b0bfb4c0`.
- Latest source HEAD before this handoff update: `ff5eba06c9ea09f31bd77d66431d8d20b0bfb4c0`.
- `main` remains untouched at `f810f9b5e784d7ef2541d8c951dfbaf08398ff34`.
- Changed source files: `src/core/theme.rs`, `src/core/shell.rs`, `src/app.rs`, `src/ui.rs`, `src/main.rs`, and `src/pages_a.rs`.
- No changes were pushed to `main`.

## CI verification — passed
- Workflow: [windows-build run #50444043816](https://github.com/foldedchaircmd/boostopia/actions/runs/50444043816).
- Tested HEAD: `ff5eba06c9ea09f31bd77d66431d8d20b0bfb4c0`.
- Pinned Linux library tests: **178 passed, 0 failed, 0 ignored**.
- Windows target `x86_64-pc-windows-gnullvm`: Windows `cargo check`, release build, PE inspection, package checksum verification and artifact upload all succeeded.
- The final Linux and Windows jobs completed without compiler warnings.
- All shipped executable/DLL files were validated as PE32+ AMD64.
- Artifact: [boostopia-windows-x64-gnullvm](https://github.com/foldedchaircmd/boostopia/actions/runs/50444043816/artifacts/17292186563), ID `17292186563`, 557,294 bytes, expires `2027-01-02T04:35:57Z`.
- Artifact ZIP SHA-256: `a3831deb7f19f9d28fc0c9dd9d5af41ef4cfaf771aed55d6a5b0e7a44fbb4346`.
- `boostopia.exe` SHA-256: `159b7414d8a7057b0e670d6cb0b572e3e5ff1820fe0b156cc318a7d560eaee90`.
- `BUILD_INFO.txt` SHA-256: `364455ecde53732bcb17c6722129e278b211cb136bfdab9d127f667b27fc7088`.
- `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- PE/package checksum verification reported all package entries OK.
- Library test count remains 178; `tools/toolchain.env` did not need to change.

## Native Windows QA — NOT YET VERIFIED
The CI job is a Linux-hosted Windows cross-build. It does not prove native rendering or interactions on the user's Windows machine.

Run the artifact and capture screenshots at:
1. 1240 × 720 logical pixels (default).
2. 920 × 640.
3. 1440 × 900.
4. 100%, 115% and 130% DPI if available.

Inspect:
- Fixed rail width, all 11 glyphs, active marker, hover tooltip placement, scroll range and pinned footer.
- Header height, title/subtitle truncation and all live-session actions.
- Light/dark modes, all accent choices and theme-aware Windows titlebar text.
- Every page at the new shell dimensions; legacy pages may still need page-specific layout fixes.
- Navigation click target alignment, hover cursor, mousewheel rail scrolling and numeric page shortcuts.
- Live-session Mark Lag / Close Browsers / Restore behaviour and Restore Hold regression.

Do not describe the shell as visually accepted until the user reviews native screenshots. Do not move to the next stage without the screenshot feedback.

## Next stages
- **11.2 — Game Library composition:** proper 30/70 split, wrapped settings labels, real game shelf/details hierarchy.
- **11.3 — Artwork:** Windows Imaging Component (WIC) PNG/JPEG decoder, executable-icon fallback, decode-once cache and GDI lifetime checks. Add required `windows-sys` features deliberately and update the PE import audit.
- **11.4 — Overview / Live Session / Diagnostics / Black Box:** page-specific, width-aware layouts and shared components.
- **11.5 — Remaining pages:** Tweaks, Maintenance, PC & Hardware, Startup & Apps, Change Journal, Settings and Appearance; then size/DPI regression and final handoff.


---

# Session 11.2 — Game Library composition and Reisen mascot (implementation published; CI passed; native visual QA pending)

## Scope and design direction
- Used the supplied HONE Game Library screenshot as a layout reference only: compact, cover-led game shelf; left optimization profile; clean hierarchy and dark surfaces. Boostopia branding and its native Win32/GDI implementation remain intact.
- Confirmed the existing `icon.ico` resource already contains the Boostopia Reisen mascot at multiple resolutions. Reused that asset; no new dependency, external image, online artwork lookup or new network behavior was added.
- Main-view visibility: Reisen now appears in both Overview and Game Library content, independent of the optional small rail mascot preference.

## Changes
- `src/ui.rs`
  - Added reusable `draw_mascot()`, which draws the already loaded HICON and uses a square target to preserve the mascot's aspect ratio.
  - Increased the DPI-refreshed icon resource size from 88px to 160px for larger in-content rendering. The icon remains shared/reused and is destroyed/reloaded through the existing `apply_size()` path; it is not created per paint.
- `src/pages_a.rs`
  - Overview: expanded the status hero and added Reisen; constrained the status/title/detail text widths to leave a clean gap before the Restore/Game Library action and mascot.
  - Game Library: added a mascot-led page header with game count and the existing Add Game action.
  - Global optimization panel: reorganized the real existing Auto-Boost, detection and optimization options into grouped rows. Option names/descriptions use word-wrapped drawing instead of fixed single-line labels. No fake presets or new optimization settings were added.
  - Selected-game details: stack the real per-game switches at narrow widths; actions remain wired to existing Launch, Choose Cover and Open Folder handlers.
- `src/main.rs`
  - Left/right shelf actions now advance by the visible page size, rather than moving a single card. Existing selection and boundary clamping remain.
- `README.md`
  - Removed the stale statement that the existing local card-style library and BMP cover support were unavailable. Search/filtering and other unimplemented items remain listed as planned.

## Publication
- Development branch: `session2-provenance`.
- Final implementation HEAD: `950e68888e2378877276db69c4d63ed548a242b7`.
- Implementation commits in this stage:
  - `00ea7b43cc918d2eb44f71db418a8914d4fc70ed` — initial UI and mascot pass.
  - `59d1c7094aae668f09ea94789b8216532131a7fd` — fixed panel declaration and narrow detail actions.
  - `0309ede1a627810dcc5471b55a73f918e62f8b7a` — preserve mascot aspect ratio.
  - `950e68888e2378877276db69c4d63ed548a242b7` — prevent Overview hero text colliding with mascot.
- `main` was not modified. No force-push was used.
- No dependency or Cargo package-version change.

## CI verification — passed
- Workflow: [windows-build run #67](https://github.com/foldedchaircmd/boostopia/actions/runs/50445839790).
- Tested HEAD: `950e68888e2378877276db69c4d63ed548a242b7`.
- Pinned Linux library tests: **178 passed, 0 failed, 0 ignored**.
- Windows x86_64-pc-windows-gnullvm `cargo check`: passed.
- Windows release build: passed.
- PE inspection: `boostopia.exe` verified as **PE32+ AMD64**; no non-system DLLs were required/shipped.
- Package checksum verification: `BUILD_INFO.txt`, `IMPORTS.txt` and `boostopia.exe` all reported OK.
- Build package ZIP: `Boostopia-950e6888-windows-x64-gnullvm.zip`, SHA-256 `bc65e2f727983f15f8be4e7eb7257fdcc823fc5facaba141a4911dcc8aa728d0`.
- Executable SHA-256: `af4101d1954135e502ccbf3ffc016123c82bf225c6f4307de052afe323fd225b`.
- `BUILD_INFO.txt` SHA-256: `6c01b1cc8989c3392b7f34394a1027d7ece0fbc43f092849202f0f66fd382cfa`.
- `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- GitHub Actions artifact: [boostopia-windows-x64-gnullvm, ID 17291924239](https://github.com/foldedchaircmd/boostopia/actions/runs/50445839790/artifacts/17291924239), 557,803 bytes; uploaded artifact digest `29812e28aff20669acd3e784c25b092e62574a30cc77ac25aa7683cc29857e9e`; expires `2027-01-02T04:55:30Z`.
- Build toolchain: pinned Rust 1.100.1 and LLVM-MinGW tag 20260616. No compiler warnings were reported in the Rust compile/build steps. GitHub runner emitted Node.js deprecation notices for workflow actions; unrelated to Boostopia source.

## Native Windows QA — NOT YET VERIFIED
CI is a Linux-hosted Windows cross-build. It does not prove runtime rendering, correct clipping, interaction geometry or actual HICON display on the user's Windows desktop.

Run the artifact and inspect:
- Overview and Game Library at 1240 × 720 first, then 920 × 640 and 1440 × 900.
- 100%, 115% and 130% display scale where available.
- Light/dark and existing accent themes.
- Reisen aspect ratio, transparency and scale; no clipping or text/action overlap.
- Global option row wrapping and hit targets, especially at the narrowest window.
- Selected game controls and Launch / Choose Cover / Open Folder boundaries.
- Shelf page-left/page-right behavior and final partial page.
- Existing scan/add/pick-running, Auto-Boost and per-game options.
- Existing Restore / journal / Auto-Clean behavior remains a regression check.

Do not describe native visual acceptance as complete until screenshots from the actual Windows build have been reviewed.

## Known remaining work
- The current card shelf still uses local BMP cover import only (25 MB max). PNG/JPEG WIC and executable-icon fallback remain Session 11.3 work.
- Search/filter/sort, favorites, recently-added ordering and store-protocol launching remain unimplemented; do not add persistent profile fields without checking compatibility and obtaining approval.
- Other pages still use legacy fixed coordinate layouts; Session 11.2 did not make the full application responsive.
- Existing accessibility gaps (Tab/focus rings, arrow-key navigation) remain.
- Next stage: complete native QA for the shell/Game Library, then Session 11.3 artwork subsystem (WIC PNG/JPEG decoding and executable icon fallback) only after careful COM/GDI lifetime review.



---

# Session 11.2 continuation — responsive shell foundation and bunny navigation (CI passed)

## Scope
This continuation completes the interrupted responsive-layout/icon work that had been started in the prior Claude session. It uses the supplied HONE Game Library screenshot as a layout reference and the supplied Reisen images as character/icon-direction references. The HONE branding/artwork is not copied.

## Implementation
- `src/core/shell.rs`
  - Removed the single `MAX_CONTENT_W = 1080` cap from the actual responsive content region.
  - Added `WidthClass::{Compact, Standard, Wide, UltraWide}` based on logical 96-DPI client width, with breakpoints at 1120, 1600 and 2200.
  - Added breakpoint-specific content gutters and shelf column limits (4/5/6/8).
  - Added reusable pure `columns_for_width()` geometry.
  - Split full available page bounds (`content_x/content_w`) from a centered compatibility canvas (`legacy_x/legacy_w`) for older page code that has not yet been migrated. This preserves drawing/hit-test alignment and prevents old pages from being naively stretched across the entire monitor.
- `src/pages_a.rs`
  - Game Library now lays out as many as 8 game covers depending on the available width and viewport class.
  - Cover heights now follow a poster-like 4:3 height-to-width ratio, clamped to a practical range, instead of flattening every cover to a fixed 216px height.
  - The existing game-profile/shelf paging and game actions remain in place.
- `src/ui.rs`
  - Added a small, reusable paired-ear accent above the existing semantic navigation glyphs. The rabbit motif is shared across the rail while each icon retains its recognizable page meaning.
  - The ears use existing GDI vector helpers and theme tokens; no dependency or external icon package was added.
- No launcher scanning, process optimization, restore behavior, profile schema, or network behavior was changed.

## Responsive layout tests
- Added explicit breakpoint coverage for 920, 1024, 1240, 1440, 1920 and 2560 logical pixels.
- Added tests for full content bounds, centered legacy canvas transforms, hit-test geometry, and responsive shelf column calculation.
- Library test count increased from 178 to **180**: two prior general geometry tests were replaced with four more focused tests (net +2).

## Publication
- Development branch: `session2-provenance`.
- Source implementation commit: `ccba8c163674e565c5e67e8619fcfe11a24fb015`.
- `main` remains untouched at `f810f9b5e784d7ef2541d8c951dfbaf08398ff34`.
- Updated `tools/toolchain.env` expected library test count from 178 to 180 after the new tests were added. Rust and LLVM-MinGW pins were not changed.

## CI verification — passed
- Workflow: [windows-build run #69](https://github.com/foldedchaircmd/boostopia/actions/runs/50449493598).
- Tested source HEAD: `ccba8c163674e565c5e67e8619fcfe11a24fb015`.
- Linux library tests: **180 passed, 0 failed, 0 ignored**.
- Windows `cargo check` for `x86_64-pc-windows-gnullvm`: passed.
- Windows release build: passed.
- PE inspection: `boostopia.exe` verified as PE32+ AMD64; no non-system runtime DLL was required/shipped.
- Package SHA verification: `BUILD_INFO.txt`, `IMPORTS.txt`, and `boostopia.exe` all reported OK.
- Packaged ZIP: `Boostopia-ccba8c16-windows-x64-gnullvm.zip`, SHA-256 `9bd30f7eee9e9bd8c81c5a485df2cc70638136245aa1b8867f814c4f93ffe67b`.
- Executable SHA-256: `00f4d6221ce9214db583e39be571ce40797b2f51939feecff88a75532e1961ee`.
- `BUILD_INFO.txt` SHA-256: `6c73733d4581fa6858f2dc19ba4f65b5bf85208aaac7c5251ab9bb4cf42bd570`.
- `IMPORTS.txt` SHA-256: `af72453e716b43a5381dd75bf89346d2ff7f9fba16ce477402daadb828275e80`.
- Artifact: [boostopia-windows-x64-gnullvm, ID 17293662962](https://github.com/foldedchaircmd/boostopia/actions/runs/50449493598/artifacts/17293662962), 557,907 bytes; uploaded ZIP digest `8b8f2fe85e13d2677e6963856c4fbbd25db61a38fd39906b0c7cefdafea4f963`; expires `2027-01-02T05:34:48Z`.
- Toolchain: Rust 1.100.1 and pinned LLVM-MinGW 20260616.
- The CI package helper emits Python `ResourceWarning` messages for unclosed files in `tools/ci/package_windows.py` and `tools/ci/test_package_windows.py`; these pre-existing packaging-test warnings are unrelated to the UI source. GitHub upload actions also emit Node.js deprecation notices. The Rust compile steps introduced no reported compiler warnings.

## Native Windows QA — NOT YET VERIFIED
The workflow is a Linux-hosted Windows cross-build. It does not demonstrate actual native rendering or fullscreen appearance.

Run the artifact and inspect at:
- 920 × 640, 1024 × 700, 1240 × 720, 1440 × 900, 1920 × 1080 and 2560 × 1440 where available.
- 100%, 115% and 130% DPI.
- Light, Dark and Follow System themes.

Specifically inspect:
- Fullscreen (F11) and maximize/restore transitions.
- Game Library at 1920 × 1080 and 2560 × 1440: card count, poster crop, hit regions, selection and paging.
- Bunny-ear accents at normal/hover/active states: ensure they remain subtle and do not collide with glyphs.
- Small-window behavior and rail scroll/hover.
- Existing launch/scan/add/remove/boost/restore/Change Journal/Auto-Clean behavior.

Do not claim native visual acceptance until screenshots from the actual Windows build are reviewed.

## Remaining work and next stage
- The responsive engine now exposes full content bounds and width classes, but many older pages still use the centered compatibility canvas. Migrate their sections to width-aware columns rather than increasing fixed-coordinate scaling.
- The current artwork importer is still BMP-only; local Steam/Epic artwork discovery and WIC PNG/JPEG decoding remain future work. No online fetching has been added.
- Existing semantic rail glyphs now have a shared bunny-ear motif; a full individually redrawn icon family may still be refined after visual review.
- Next: review native screenshots, then migrate Overview/Live Session/Diagnostics/Black Box to the fluid layout engine. After that, implement local launcher artwork discovery and WIC decoding with careful GDI/COM lifetime handling.


## Session 11.3 (partial)
- 98d6a96: Game Library duplicate in-page title and large mascot removed; compact toolbar (count, hint, Add game). Underlying clipping cause NOT reproduced or verified.
- a933c6d: `shell::shelf_for` sizes shelf cards by actual game count (165-250px, centered, paged by slots). Files: src/core/shell.rs, src/pages_a.rs, tools/toolchain.env.
- Tests: 183 passed on Linux (`EXPECTED_LIB_TESTS=183`). Windows cross-build/CI NOT run; native visual QA NOT done; pages_a.rs changes are uncompiled on Windows.
- Not done: Steam/Epic local artwork, WIC PNG/JPEG, icon refinement, compact-window fixes, Overview redesign. Artwork today: BMP only, monogram fallback.


## Session 11.3 follow-up — final shelf page alignment
- Fixed a paging edge case discovered during review of Claude's shelf implementation.
- Added `shell::page_start_for` so pages advance by page boundaries without overlapping most of the previous page when the total is not divisible by the number of visible slots. Example: 9 games with 8 slots now show cards 1–8, then card 9, rather than cards 2–9.
- The Game Library now calculates the visible count on the current page before calling `shelf_for`, so short final pages are centered just like short first pages.
- Added a pure test for forward/backward navigation, short final pages, stale offsets and empty collections.
- This source change adds one library test; expected count becomes 184.
- The accidental tracked Cargo `target/` cache from the previous handoff commit was removed in commit `aba2f474f4e4a22cbf530ca88e46c404464b350b`; root `.gitignore` now ignores `/target/`. No build cache remains tracked.

## Session 11.4 (partial)
- Added `src/core/steamart.rs`: offline resolver. `steam_appid("steam:<id>")` (digits only), `resolve(roots, appid)` over `<steam>/appcache/librarycache` only. Order: portrait (`<id>_library_600x900|library_capsule .jpg/.jpeg/.png`), header, hero. Also checks `<id>/<hash>/` one level deep (newer Steam layout). Logo is never used as a cover. Exact App ID only, no name matching. `cache_key` changes with the chosen file; custom cover outranks auto art. 6 new tests (fixtures in temp dirs). Layouts are from known Steam naming and are NOT verified against a real install.
- Removed the Reisen portrait from the optimization panel (src/pages_a.rs). Overview keeps the large mascot; Game Library toolbar has none.
- Tests: 190 passed on Linux; `EXPECTED_LIB_TESTS=190`. Windows CI not run for this commit.
- NOT done: wiring resolver into the card draw path, WIC JPEG/PNG decode (artwork_cache still BMP-only via LoadImageW, and it caches failures as 0 keyed by game id: replace with steamart::cache_key), icon refinement, sidebar brand mark. Steam art does NOT display yet.


## Session 11.4 — offline Steam artwork display integration (CI pending)
- Integrated the existing offline Steam App-ID resolver into Game Library selection. User-selected local BMP remains first priority; when absent, Steam-tagged games resolve a local App-ID match from the Steam install root and library roots. No network requests were introduced.
- Added `src/wic.rs`, a small Windows Imaging Component decoder for local JPEG/PNG using Windows COM/WIC and no new Cargo dependency. It returns bounded top-down 32bpp premultiplied BGRA pixels.
- Added cached GDI DIB-section rendering with AlphaBlend for WIC images. Existing BMP custom covers retain LoadImageW/StretchBlt.
- Cache entries now carry source path and file metadata stamp; source replacement or modification invalidates the previous HBITMAP. Failed-load results are tied to the specific source path/stamp.
- Steam artwork paths are resolved once per game and refreshed when the user explicitly rescans libraries. Manual covers always take precedence.
- Native Windows visual QA remains pending; verify actual file naming patterns on the user's Steam installation.


---

## Session 11.4 — Steam artwork display integration (CI passed; native visual QA pending)

### Implementation
- Integrated the existing `src/core/steamart.rs` offline App-ID artwork resolver into Game Library card rendering.
- Artwork priority is now: user-selected BMP in `%LOCALAPPDATA%\\Boostopia\\artwork`, then automatically resolved local Steam artwork, then existing monogram fallback.
- Steam lookup uses `steam:<appid>` source metadata, the locally registered Steam install root and paths parsed from `steamapps/libraryfolders.vdf`. It does not use game-name matching and makes no network requests.
- Lookup supports the existing resolver's flat App-ID filenames and one-level hashed subfolder layout; variant preference is portrait library capsule, header, then hero. It does not use logos.
- Added `src/wic.rs` with a small direct Windows Imaging Component COM decoder for local JPEG/PNG files. It converts to bounded top-down 32bpp premultiplied BGRA, which is copied into a cached GDI DIB section and drawn with `AlphaBlend`.
- Existing BMP custom-cover loading continues through `LoadImageW` and `StretchBlt`.
- Artwork bitmap cache now records path and file stamp, so a path change/file replacement invalidates the previous bitmap and cached failures are not pinned only to game identity.
- Explicit Scan Libraries clears the Steam artwork association map. Removing a game and replacing a manual cover safely clear the cached HBITMAP.
- No Cargo dependencies or Cargo.lock changes. No networking or online artwork services.

### Build verification
- Source implementation/fix commit: `0232c127367cd70a9bb5668b6dd5fd5a2d7d3a4b`.
- Previous failed compile attempt: `f257f423cacfcb08d705068d9b6547fccc9e9e6b`; Windows compiler diagnostics exposed the nested cache struct placement, Windows GDI failure sentinel name and path separator replacement. These were fixed in `0232c127`.
- Workflow: [windows-build run #50452568050](https://github.com/foldedchaircmd/boostopia/actions/runs/50452568050) — **SUCCESS**.
- Linux library tests: **190 passed, 0 failed, 0 ignored**.
- Windows `cargo check` for `x86_64-pc-windows-gnullvm`: passed.
- Windows release build: passed.
- PE inspection: `boostopia.exe` verified as PE32+ AMD64.
- No non-system runtime DLLs were required; `MSIMG32.dll` and `OLE32.dll` are Windows system imports and are not shipped.
- Package checksums: `BUILD_INFO.txt`, `IMPORTS.txt`, `boostopia.exe` all reported OK.
- ZIP: `Boostopia-0232c127-windows-x64-gnullvm.zip`, SHA-256 `2a3c900830717a197ca43f49b41335743665cdf2560cffd1af7db5a114f87462`.
- EXE SHA-256: `e32287b63c673facee32759ac19dabaed58315af18460a467b42314579d061e7`.
- BUILD_INFO.txt SHA-256: `93a0a6d3a89b0bf5f40bb51329689bc81886c7be1cbd4fad871f955bcd87443e`.
- IMPORTS.txt SHA-256: `cac8e8553b3df4fcd15521a47e1b6ee4a9946627e2ed62cc677719ed0f344eaf`.
- GitHub artifact: [boostopia-windows-x64-gnullvm, ID 17294758262](https://github.com/foldedchaircmd/boostopia/actions/runs/50452568050/artifacts/17294758262), 564,357 bytes; artifact ZIP digest `10c67d204acf31ad8eab5c51f2666363f4340a54f598da2ae2219924c43d901b`; expires `2027-01-02T06:09:20Z`.
- Toolchain remained Rust 1.100.1 and pinned LLVM-MinGW 20260616.

### Limitations / native QA
- This is a Linux-hosted Windows cross-build, not proof of native WIC decoding or correct visual rendering on the user's PC.
- Steam filename variants are based on the current resolver assumptions. The user's real `Steam\\appcache\\librarycache` filenames have not yet been inspected; if covers are missing, ask for a directory listing/sample filenames (filenames only; no personal data) and extend the resolver with exact App-ID patterns.
- PNG/JPEG decoding is connected for files returned by the resolver. Epic artwork discovery is not implemented. Manual Choose Cover still accepts BMP only.
- Executable icon fallback is not implemented; when custom or Steam art is unavailable, the generated monogram remains.
- WIC decode currently occurs on first paint for a given image on the UI thread; test startup/scroll responsiveness with a large library and consider moving decode to a worker if perceptible blocking occurs.
- Native QA is pending: run the artifact on Windows and check several Steam games with local cached art, custom BMP precedence, missing/corrupt images, scrolling, DPI changes, repeated navigation, and GDI handle stability. Do not mark Steam artwork fully accepted until actual covers render on the user's installation.
