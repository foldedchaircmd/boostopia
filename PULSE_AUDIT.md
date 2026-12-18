# Pulse metric audit (V12.0) — every metric in V11.4, source-verified by reading code

| Metric (V11 field) | Producer | Scope | Unit | Finding |
|---|---|---|---|---|
| cpu | main.rs `sys_times` (GetSystemTimes delta) | system | % | `f32`, non-optional; GetSystemTimes return value ignored (main.rs:272); failure or first sample looks like 0. Kept, capped Estimated. |
| max_core | PDH `Processor(*)` minus `_Total` | system (max of logical CPUs) | % | Option. OK. |
| avail_mb | GlobalMemoryStatusEx | system | MB (u64) | Non-optional; `mem_status()` failure becomes 0 (worker.rs:205, exec.rs:347/350 → fake before/after deltas). |
| commit_pct | GetPerformanceInfo | system | % | `unwrap_or(0.0)` main.rs:370, `unwrap_or(0)` main.rs:261: missing becomes 0%. |
| page_reads | PDH `Memory\Page Reads/sec` | system | /s | Option. Not process-attributed; do not claim it is the game's. |
| disk_lat_ms | PDH `LogicalDisk(X:)\Avg. Disk sec/Read` | logical volume | ms | Read latency only, ONE drive chosen at capture start; the letter is not stored in `Sample`. Not a physical-device metric. |
| disk_queue | PDH `LogicalDisk(X:)\Current Disk Queue Length` | logical volume | count | Instantaneous, same single-drive caveat. |
| gpu_util | PDH `GPU Engine(pid)` 3D engine | process | % | 3D engine only (no compute/copy/video); cross-adapter aggregation not verified. |
| game_ws_mb / game_priv_mb | GetProcessMemoryInfo | process | MB | Option. OK. |
| game_io_kbs | GetProcessIoCounters delta | process | KB/s | Option; read/write combination not verified. |
| top_other_cpu | derived | system-derived | % | Derived from per-process CPU; depends on sample interval. |
| fg, mark | foreground window / user mark | context flags | flag | Not performance metrics. |
| Mem total/load | GlobalMemoryStatusEx | system | B / % | In `Mem`, not in `Sample`. |
| Perf: commit, limit, peak, cache, kernel paged/nonpaged, procs, threads, handles | GetPerformanceInfo | system | B / count | Not in `Sample`; only `commit_pct` survives. |
| Lists: free, standby, standby_low, modified | NtQuerySystemInformation class 80 (undocumented) | system | MB (integer-truncated) | Option, validated. Only in autoclean `Sample`. |
| Drive: free, total, seek, pagefile | worker.rs `Drive` | logical volume (`seek` is a device property) | B / flags | Option for `seek`. Slow-changing facts. |
| Configuration (power scheme, services, registry) | win.rs | config | n/a | Facts, not metrics; belong in `HardwareFacts`/future ConfigFacts. |

Defects found in V12.0 and their V12.1 resolution (code-level; native Windows runtime NOT yet verified):
1. `Sample.cpu`, `avail_mb`, `commit_pct` -> `Option`. FIXED (also `autoclean::Sample`, UI state, `Summary`).
2. `unwrap_or(0)` on `mem_status()`: exec.rs purge report, worker.rs auto-clean report, main.rs `ac_sample`/`Sample`. FIXED -> "unavailable"/`None`. Also fixed: `GetSystemTimes` result ignored; stale `s.avail_mb`/`s.commit` after a failed read; missing avail satisfying the auto-clean LowAvail trigger.
3. Sampled drive letter not stored. FIXED: `Sample.vol`; unknown stays unknown (`Scope::UnknownVolume`).
4. `PulseContext::get` bypassed contradictions. FIXED: returns `Reading{value,quality}`; `decision()` needs Estimated+; conflicting sources return None regardless of order.
5. Unit/scope not validated against `MetricId`. FIXED (`UnitMismatch`, `ScopeMismatch`, `scope_allows`); pid-0 process scope removed.
6. Global clock-skew false positives. FIXED (fast, non-stale readings only); clock domain documented on `PulseContext`.

## V12.1 collector contract
| Metric | Source | Scope | Unit | Missing when |
|---|---|---|---|---|
| CpuTotalPct | GetSystemTimes delta | system | % | call fails / first sample / zero-length interval |
| MemAvailBytes, MemTotalBytes, MemLoadPct | GlobalMemoryStatusEx | system | B, B, % | call fails |
| CommitPct, CommitUsedBytes, CommitLimitBytes | GetPerformanceInfo | system | %, B, B | call fails |
| Free/Standby/ModifiedBytes | NtQuerySystemInformation 80 | system | B | not read this session (observed time kept: ages to Stale) |
| DpcTimePct, InterruptTimePct | PDH `Processor(_Total)\% DPC Time` / `% Interrupt Time` | system | % (0-100) | counter add/read fails; first sample (rate counter) |
| VolReadLatencyMs, VolWriteLatencyMs | PDH `LogicalDisk(X:)\Avg. Disk sec/Read and /Write` (seconds x 1000) | logical volume | ms | volume unknown, counter add/read fails |
| VolQueueLength | PDH `Current Disk Queue Length` | logical volume | requests (fractional average) | as above |
Caveats: Avg. Disk sec/* is 0 in an interval with no I/O (a real value, not a failure). A logical volume is not a physical device (`Scope::Device` has no metric yet). OS/CPU/GPU strings, power plan, rotational and pagefile facts are NOT collected (None).

## V12.1.3 audit addendum
- Clock skew: variant removed as unreachable (shared session clock, Fresh max_age <= 3000 ms). Per-reading freshness is the only time gate. FIXED by removal.
- PDH collection status: previously ignored; failed collections could advance the interval. FIXED in source (`CollectState`), untested natively.
- PDH open leak on late function-pointer failure. FIXED in source.
- Volume GUID identity (V12.1.2): preserved, uncompiled, native cases still untested (junction, symlink, mounted folder, SUBST, UNC, remount, PDH instance naming).
- Still open: provisional 500 ms interval; HardwareFacts gaps; no PULSE consumer; schema-2 CSV does not persist all Extras.

## V12.1.4 finding - missing-data provenance gap (fix scheduled V12.1.5; not implemented)
`pulse.rs::opt()` maps EVERY `None` to `MissingReason::NotYetSampled`: PDH priming, `PdhCollectQueryData` failure, counter that could not be added, unusable per-counter CStatus, unverified LogicalDisk instance, and non-PDH gaps (game CPU, top-other CPU) all look identical. Volume metrics collapse to `UnknownVolume` even when the volume is known but the PDH instance is unverified/priming. `CollectState` knows its failure count and `cstatus_usable` knows invalid status, but neither reaches PULSE.
Required V12.1.5 fix: (1) `Pdh` read API returns a status enum (Valid, Priming, CollectFailed, CounterNotOpened, InvalidCStatus(u32), InstanceUnverified) instead of `Option<f64>`; (2) extend `MissingReason` with matching variants; (3) carry per-metric status from `sample_game()` to `from_live()` (a side struct beside `Extras`, keeping `Sample` and CSV schema 2 unchanged); (4) `opt()` takes the reason instead of defaulting; (5) tests per cause; (6) persist reasons in V12.2 records. No selector may interpret missing data before this lands.
