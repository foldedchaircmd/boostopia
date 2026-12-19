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
# Session 3 — verification only; STOPPED at the Windows build gate

## Was Session 2 already integrated?
Unknown. This session had no access to the repository's Git state (no GitHub account linked, `gh` token invalid), and no new repo archive was uploaded. Verification below was done on the Session 2 working copy (original `boostopia-main.zip` + the eight Session 2 files), not on the user's live repo.

## Verified (offline, on the Session 2 copy)
- `nf()` present once in `src/core/diag.rs`; Session 1 tests present and passing.
- `EXPECTED_LIB_TESTS=136`; `cargo test --lib --locked --target x86_64-unknown-linux-gnu` = 136 passed on rustc 1.97.0 (pinned 1.100.1 still not installable from the sandbox).
- Changed vs original archive: only `src/core/{collect,metric,pulse,diag}.rs`, `src/win.rs`, `src/main.rs`, `tools/toolchain.env`, `SESSION_HANDOFF.md`. Journal, undo, tweaks, other `src/*.rs`, `Cargo.lock`, `Cargo.toml`, workflows: byte-identical to the original.
- CSV `HEADER`/`HEADER_V1`/`SCHEMA` constants unchanged.
- No `deny(warnings)` / `-D warnings` / clippy in `main.rs`, `lib.rs`, `Cargo.toml`, `.cargo`, `windows-build.yml`, `tools/ci`: unused `Pdh` wrapper methods (`value`, `dvalue`, `array`, `max_core`, `gpu_3d`) can only produce dead-code WARNINGS, not errors.
- Formatting: `cargo fmt --check` already reports 551 diffs on the ORIGINAL repo (569 now); the repo is not rustfmt-formatted and CI does not enforce it. Not a regression gate.

## NOT verified
- Windows compile of `src/win.rs` / `src/main.rs`. Windows workflow result unknown. No code was changed this session.
- Task 3 (UI reasons, incident wording) NOT started, by rule: no UI work until `windows-build` is green.

## Information needed to continue
1. Confirm the Session 2 files are on `main` (commit SHA).
2. `windows-build` result for that commit. If red: the first `error[E....]` block from the failed job's "cargo build" step (file:line, message, and the lines under it).
3. Or upload a fresh `boostopia-main.zip` of the current repo.

## Next session objective
Fix only the first real Windows compiler error(s), rerun `windows-build`, then start Task 3 (see Session 2 "Next exact task" step 2).
