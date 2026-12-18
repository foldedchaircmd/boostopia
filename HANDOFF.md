# Boostopia v1.0 (2026-12-16)
NEXT (user, 5 min): Tray > Exit old Boostopia (v0.5 ran as admin; v1.0 does not need to). Run new Boostopia.exe. Do the welcome guide (Scan libraries > pick ProjectZomboid64.exe). Play PZ, press Ctrl+Alt+B on a stutter, then send Black Box > "Open full report" + any screenshot that looks clipped. Optional: Clean > Gentle preset.
Changed: split into lib (src/core: journal, autoclean, diag, parse, profiles, cleanup, kv; host-tested) + Win32 bin (main/app/ui/pages_a-c/exec/win/worker). Typed pre-mutation journal with conflict-aware exact undo + crash recovery (P0 1-10 / audit P0 1-15 addressed in core). Non-admin UI + one-shot elevated --helper with strict Cmd parser. Worker thread for all slow work (UI never blocks). Data in %LOCALAPPDATA%\Boostopia; v0.5 undo.ini + game list migrated.
Added: Smart Auto-Clean (off by default; avail/commit/standby triggers, 15/30/60/120 min timer, on game exit, sustain, cooldown+backoff, optional hard-fault gate, game modes Pause/Always/Standby-only, trim exclusions + built-in protected apps, before/after history + autoclean.csv + balloon). Disk Cleanup with size preview (temp, WU cache, shader caches, dumps, thumbs, browser caches opt-in). Black Box (1 Hz only while gaming, 90 s ring, PDH page reads/disk latency/queue/per-core/GPU engine, Ctrl+Alt+B mark -> evidence-based findings + incident file). Session CSV + sessions.csv. PresentMon A/B frame-time lab. Crash & Freeze Center (14 days, K41/bugcheck/LiveKernel/WHEA/storage/app crash, tagged "during <game>"). Per-game profiles (exact path; Steam/Epic/GOG scan; per-game plan/priority/bg/WER dumps). Startup manager (StartupApproved, journaled). System tab (gaming settings audit read-only, storage seek-penalty + where games/pagefile live, commit/pagefile advice). Safety tab (journal view, undo all, forget conflicts, restore point, export redacted report, self-test, Privileged restart). Welcome wizard, Ocean theme, scroll everywhere, keys 1-9/0, adaptive tick 1/2/5 s, single instance.
Tested: cross-built (rust 1.100.1 + llvm-mingw, target x86_64-pc-windows-gnullvm), 0 warnings, 922 KB. Host unit tests 51/51 (journal/undo decisions, pending recovery, autoclean sustain/cooldown/backoff/game modes/interval, trim protection, parsers VDF/ACF/Epic/-Xmx/events/pagefile/PresentMon, diagnosis, frame stats, Cmd encode/decode rejects unsafe input). Wine 12 + Xvfb: launched, welcome + all 11 tabs opened (keys + sidebar click), each scrolled, Crashes scan run, System info loaded; WINEDEBUG=warn+seh: 0 c0000005, still running at end. Screenshots looked at: no clipping found.
NOT verified (Wine can't): admin helper/UAC, standby purge, real trim gains, PDH counters, event log contents, StartupApproved toggles, WER dumps, game detection with a real game, balloons/sounds, PresentMon import with a real file, DPI >100%.
TODO: real-Windows pass of the above; "top other CPU" process in Black Box samples (field exists, always n/a); heuristic game suggestion is basic (fullscreen foreground only); tweak list is the v0.5 set reclassified, no new registry tweaks added (per handoff: undo/privilege first); no installer/signing.

---
# Boostopia v0.5 (2026-12-16)
NEXT (user, 3 min): exit old app from tray, run the new Boostopia.exe, click every tab, try Style > sounds.
Fixed: Games tab crash (v0.4 passed an empty string to DrawTextW -> access violation).
Added: 4 themes, Style tab (sounds Off/Pop/Click/Chime, size, mascot), synthesized sounds, silent message boxes and balloons, card UI, GOG scan, exact-path match for "Add game", atomic journal writes, sc/powercfg failures logged, Event 41 BugcheckCode.
Tested under Wine 10 (portable build from GitHub Kron4ek/Wine-Builds): all tabs click, no exceptions. Test by clicking with xdotool and grepping c0000005 with WINEDEBUG=warn+seh. NOT tested on real Windows; sound not heard.
TODO: non-admin UI; PDH disk/GPU counters.

---
# Boostopia v0.4 (2026-12-16)
NEXT (user, 3 min): Tray > Exit old app, run the new Boostopia.exe, press keys 1-5, screenshot anything clipped.
Status: cross-compiled, no warnings. NOT run on Windows (Wine crashed in the container, so UI is still unseen).
Done: undo only reverts journaled changes; restore point no longer edits VSS/frequency; WSearch/power plan restored only if Boostopia changed them; jobs serialized; game priority unchanged by default; auto trim/purge off by default; Recommended = Game DVR only; Options tab; Steam + Epic scan with Add all; list scrolling; commit charge on Home; session stats (sessions.csv); log rotation at 1 MB.
TODO: exact-path game detection; non-admin UI; check every sc/powercfg exit code; atomic journal writes; Event 41 details; PDH disk/GPU counters; GOG scan.

---
(previous hand-off below)

# Boostopia - hand-off v3 (paste into a new chat, attach boostopia-source.tar.gz)

## NEXT ACTION (user, 3 min)
1. Tray > Exit old Boostopia. Run new `Boostopia.exe` (v0.3, admin prompt).
2. Look at it: mascot header, tabs (keys 1-4 switch), Games > **Add game...** and **Scan Steam**.
3. Games > add `ProjectZomboid64.exe`. Under "Project Zomboid memory" press **Apply** (default 6 GB).
4. Play 1+ hour, then send `C:\ProgramData\Boostopia\log.txt` (look for `mem:` lines) + a screenshot of any UI glitch.

## Status
v0.3 compiled (487 KB, zero warnings). NEVER RUN ON WINDOWS. UI never seen rendered (no Wine/Windows here). Expect small layout nits: fix from screenshot.
Project/hardware/user style: same as v2 (Ryzen 7 5700G, ~15.4 GB RAM, C: SSD, A: HDD, Project Zomboid B42 modded, Helium/Zephium). Style: ADHD mode, token-efficient, reversible, app must stay tiny, NO heat features.

## Done in v0.3
- UI rewrite: ONE owner-drawn window, no child controls (less RAM, no flicker), per-DPI scaling (system DPI aware), 760x540 design px.
  Mascot header (icon.ico from user's JPEG, background removed) + status line + context button. Tabs: Home / Games / Tweaks / Safety.
  Home: big RAM %, 58-tick gauge (in use | cache | free), CPU %, top 5 RAM users, Free RAM / Clear cache.
  Games: auto-boost toggle, game list with x remove (no typing), Add game..., Scan Steam (popup menu of installed games, picks exe heuristically).
  Tweaks: scrollable toggle rows (mouse wheel), dot = recommended. Safety: restore point, health report, log, autostart, undo.
  Fonts: Segoe UI + Bahnschrift. Palette from the mascot (lavender, plum, Santa red = boost/danger only). Title bar tinted plum on Win11. Hover + hand cursor.
- Project Zomboid heap tool: finds `ProjectZomboid64.json` via Steam `libraryfolders.vdf`, edits ONLY the `-Xmx` token, saves original token + full .bak copy to `C:\ProgramData\Boostopia` (once), Restore + "Undo everything" put it back. Stepper 3..half of RAM (max 12).
- Browser guard: while boosted, browsers open -> header + tray menu get **Close browsers** (polite WM_CLOSE).
- Tray menu while boosted: Close browsers, Restore normal.
- New tweak (not recommended): "HDD never sleeps on mains power" (DISKIDLE=0 on current + High-performance scheme, originals saved).
- SysMain off is NO LONGER in Recommended (A: is an HDD; prefetch helps).
- Flush message shows free/cache before and after. Tweak states cached (no powercfg spawn per repaint).

## Research verified this session (Steam Community, supercraft.host wiki; read snippets only)
- PZ default `-Xmx3072m`. Community: 6-8 GB for modded B42, up to 12g for big modpacks, never more than ~half of RAM. B42 uses ZGC by default. Big heaps can stutter more (dev note). Game updates overwrite the json.
- In-game "Texture Compression" ON is recommended when VRAM/iGPU memory is the problem (mentioned in UI hint).
- `NtQuerySystemInformation(80)` layout (22 x usize) matches Process Hacker/ntdoc from memory; still check `free=`/`standby=` in log look plausible.

## Build (Linux container; verified again this session, ~55 s)
```
apt-get update; apt-get install -y rustc cargo gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 rust-src
curl -sfL https://raw.githubusercontent.com/rust-lang/rust/1.75.0/Cargo.lock -o /usr/src/rustc-1.75.0/Cargo.lock
mkdir -p /usr/lib/rustlib/x86_64-pc-windows-gnu/lib; echo > /tmp/e.c; for o in rsbegin rsend; do x86_64-w64-mingw32-gcc -c /tmp/e.c -o /usr/lib/rustlib/x86_64-pc-windows-gnu/lib/$o.o; done
cd boostopia && PATH=/usr/bin:$PATH RUSTC_BOOTSTRAP=1 /usr/bin/cargo build --release -Zbuild-std=std,panic_abort
```
Use `/usr/bin/cargo` (1.75). Output: `target/x86_64-pc-windows-gnu/release/boostopia.exe`. Needs `icon.ico` next to `boostopia.rc`.

## TODO (priority)
1. Read user's log.txt (1+ h game): `boostopia=` growth? `avail=` < 500 MB? auto-trim / auto standby purge right before lag?
2. Fix UI nits from user's screenshot (text clipping, hover, DPI at 125/150%).
3. Live iGPU/dwm memory (DXGI or perf counters) on Home; temps without drivers.
4. Startup-app manager, pagefile advisor (system-managed, C:, >= 8 GB), first-run wizard.
5. Kernel-Power 41: still unsolved (BIOS: XMP/DOCP, Power Supply Idle Control, C-states). Check BugcheckCode in Event Viewer.
6. Unverified: OverlayTestMode=5 on 24H2, HDD DISKIDLE tweak actually helping stalls, fullscreen-heuristic false positives (add exe to MEDIA).

---

# RESEARCH EXPANSION — 2026-12-16

This section is new research and a static review of the supplied v0.3 Rust source. It supplements the earlier hand-off; it does not claim the executable has been run on Windows. Keep the original build instructions above unless the next developer explicitly changes the toolchain.

## Product direction

**Make Boostopia a lightweight gaming diagnostics and reversible tuning tool, not a RAM-cleaner.** Prioritize measurement, per-game profiles, and exact rollback. A displayed increase in “free RAM” is not evidence of better game performance.

Constraints remain:
- Keep the native Win32/Rust implementation small. Prefer Windows APIs already available over large frameworks, bundled services, overlays, or background agents.
- No temperature/heat features. Do not add constant sensor polling.
- No telemetry uploads or network calls. Session reports stay local and are user-exported.
- Idle cost should remain close to zero. Collect deeper metrics only while a game is running or when the user starts a diagnostic capture.
- Every system change must be opt-in, checked for success, recorded before mutation, and reversible.

## CRITICAL: fix these v0.3 correctness and safety issues before adding more tweaks

### 1. `UndoAll` can change settings Boostopia never changed

`Act::UndoAll` currently iterates every tweak and calls `tweak_set(false)` whenever `tweak_on()` returns true. That tests the present state, not whether Boostopia applied the setting. `ApplyRec` deliberately skips tweaks already enabled, so those tweaks may have no saved original value. `UndoAll` can then use fallback values or defaults and overwrite the user's pre-existing configuration.

Examples from the current code:
- If High Performance was already the active plan, `tweak_on(Extra::Plan)` is true. With no saved `plan`, undo falls back to `SCHEME_BALANCED`.
- If hibernation was already off, undo can run `powercfg /h on`.
- If a registry value was already at its `on` value before Boostopia touched it, undo may write the tweak's fallback `off` value or delete it.
- An environment variable that already had the configured value can be removed when no original snapshot exists.

**Required fix:** implement an applied-change journal. Before each mutation, record the exact original state and a unique change/session ID. Mark a change as owned by Boostopia only after the operation succeeds. `UndoAll` must replay only journal entries owned by Boostopia, in reverse order. If a setting has changed again since Boostopia applied it, show a conflict and do not silently overwrite the newer user change. Never infer ownership from `tweak_on()`.

### 2. Restore-point creation currently changes more than it needs to

`restore_point()` currently:
- runs `vssadmin resize shadowstorage ... /maxsize=5%`;
- writes `SystemRestorePointCreationFrequency=0`;
- does not restore either setting afterwards.

Microsoft warns that resizing shadow storage can cause existing shadow copies to disappear. The `SystemRestorePointCreationFrequency` value of `0` disables the normal skip when a restore point was made within the previous 24 hours. These are persistent system changes, not harmless prerequisites.

**Required fix:** do not resize a user's shadow storage or persistently alter restore-point frequency just to create a restore point. Use the supported restore-point API/path, report when Windows skips or blocks creation, and leave the user's existing VSS and restore configuration intact. If a temporary setting is absolutely unavoidable, capture and restore its exact prior type/value in a `finally`-style path.

References:
- https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/vssadmin-resize-shadowstorage
- https://learn.microsoft.com/en-us/windows/win32/sr/createrestorepoint-systemrestore
- https://learn.microsoft.com/en-us/windows/win32/sr/calling-srsetrestorepoint

### 3. Boost restoration is incomplete

Current behavior observed in `boost_start()` / `boost_stop()`:
- The game is set to `HIGH_PRIORITY_CLASS`, but its old priority is not stored. If the user selects **Restore normal** while the game is still running, the game remains HIGH priority.
- `WSearch` is stopped on boost and then started on restore, regardless of whether it was running before the boost.
- `SysMain` is also started on restore unless its registry `Start` value is `4`; a service that was manually stopped with a non-disabled startup type can therefore be started unexpectedly.
- The power plan is snapshotted, but a user who deliberately changes the active plan while gaming may have that newer choice overwritten on restore.
- The asynchronous start/stop worker operations can race if the user restores immediately after enabling Boost.

**Required fix:** snapshot service configuration and running state, target priority, and active power scheme before applying anything. Restore only the properties Boostopia changed, and only if the current value still matches the value Boostopia set. Serialize start/stop actions through one worker/command queue. Check every `sc`/`powercfg` exit status and display partial failures instead of claiming the whole boost succeeded.

### 4. High process priority should not be the default

The source uses `HIGH_PRIORITY_CLASS` (`0x80`) for the game. Microsoft says to use this class with extreme care because a high-priority CPU-bound process can consume nearly all available CPU cycles. Keep the game at its existing priority by default. At most, offer `ABOVE_NORMAL_PRIORITY_CLASS` as an optional per-game A/B test, with exact restoration. Never use REALTIME priority.

Reference: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setpriorityclass

### 5. Working-set trimming and standby purging must be accurately described

`trim_bg()` uses `K32EmptyWorkingSet()` on large background processes. This removes resident pages from a process working set; those pages may need to be faulted back in when the app uses them. It does not mean the app's private commit has been released. A working-set reduction can therefore trade a temporary RAM reading for later paging and stutter.

The current auto-trim trigger uses available RAM below 1,500 MB, without also requiring evidence of sustained hard-page-read activity, excessive commit pressure, or a measurable improvement in game frametimes. The auto standby purge uses `NtSetSystemInformation` class 80; `NtSetSystemInformation` is exported from ntdll but is not defined in a Windows SDK header and must be manually declared. The return status is currently ignored, so the UI/log can imply a purge worked when it did not.

**Required policy:**
- Remove automatic working-set trimming and automatic standby purging from the default boost profile until session telemetry proves they help this machine/game.
- Keep manual trim/purge only under an Advanced or Troubleshooting area, with a clear warning that later page faults/I/O can increase.
- Rename **Free RAM** to something honest such as **Trim background working sets**. Report before/after available memory and process working-set reduction separately; never call the latter released private memory.
- Check privilege adjustment and NTSTATUS return values. If unavailable, report “not supported/permission denied” rather than success.
- Use the system page size instead of assuming every page is exactly 4096 bytes.

References:
- https://learn.microsoft.com/en-us/windows/desktop/Memory/working-set
- https://learn.microsoft.com/en-us/windows/desktop/api/psapi/nf-psapi-emptyworkingset
- https://learn.microsoft.com/en-us/windows/win32/sysinfo/ntsetsysteminformation

### 6. Tweak catalog needs a safety and evidence reclassification

Do not expand the current “Recommended” group until each existing entry has a documented purpose, OS/build applicability, measured benefit, and rollback test. Suggested reclassification:

| Existing tweak | New classification | Reason / handling |
|---|---|---|
| Longer GPU timeout (`TdrDelay`, `TdrDdiDelay`) | Remove from normal UI; developer troubleshooting only | Microsoft documents TDR registry keys for graphics-driver testing/debugging, not normal gaming optimization. Diagnose driver resets instead of masking them. |
| Disable MPO (`OverlayTestMode=5`) | Troubleshooting only | This is an undocumented registry workaround, not a universal FPS boost. MPO is a normal display-composition feature; NVIDIA says it can improve performance and reduce power use. Disable only for a reproducible flicker/black-artifact issue, then reboot and A/B test. Verify the exact Windows build; do not assume an old registry value remains effective on newer builds. |
| HAGS forced off (`HwSchMode`) | Per-machine troubleshooting only | Hardware/driver/game behavior varies. Prefer the Windows Graphics settings control and a measured before/after comparison; do not label “off” as universally stable. |
| Power throttling off | Remove from Recommended | It is a machine-wide policy, not a game-specific switch. Do not disable Windows power management globally without evidence. |
| Window transparency off | Cosmetic/accessibility preference | No demonstrated gaming gain in this project. Leave to the user. |
| Game DVR/background capture off | Optional user preference | Use Windows Gaming settings and explain that capture/recording features will be disabled. Only change if the user does not use them. |
| Fast Startup off | Troubleshooting/boot behavior | It changes shutdown/startup behavior; it is not a game-FPS optimization. |
| Hibernation off | Storage-space option only | May free `hiberfil.sys` space but is not a gaming-performance tweak and affects hibernation/Fast Startup. |
| SysMain off | Advanced troubleshooting only | Keep enabled by default, especially where games/assets are on an HDD. Snapshot service state before any temporary change. |
| DiagTrack off | Remove from gaming recommendations | No project evidence of a meaningful in-game improvement; avoid disabling services for vague “less background load” claims. |
| Background apps off | Per-app Windows setting | Does not mean all traditional desktop apps stop running. Prefer per-app controls instead of a global policy. |
| Widgets/News policy | Version-specific optional cleanup | The current policy value may not map cleanly to Widgets on every Windows release. Do not claim a performance gain without version testing. |
| Edge startup/background policies | Browser-specific optional cleanup | Show only when Edge is installed/used; do not impose browser policy on all users. |
| Windows consumer features off | Suggestions/privacy preference | Not a gaming-performance tweak. |
| Memory Integrity/VBS off | Keep out of normal optimization | This weakens kernel protection. Never advertise a guaranteed 5–10% FPS gain; leave enabled unless a measured compatibility/performance case justifies a deliberate security trade-off. |
| HDD never sleeps | User experiment only | Not a general FPS fix. First measure the game drive and determine whether stalls coincide with disk latency or spin-up. |

Relevant references:
- TDR registry purpose: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/tdr-registry-keys
- MPO purpose: https://nvidia.custhelp.com/app/answers/detail/a_id/5157/kw/gfn%20xbox
- Power throttling policy: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-power
- Memory Integrity security role: https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity

### 7. Admin elevation and startup need least-privilege review

The manifest requests `requireAdministrator`, and the Startup task is created with `/rl highest`. This means the whole tray application runs elevated at logon even while it is only displaying metrics.

Preferred architecture: make ordinary monitoring/UI run as the signed-in user and request UAC elevation only for a specific operation that truly needs it. If a separate helper is too large, investigate a same-executable one-shot elevated command mode. Do not keep an always-running elevated agent just to poll RAM/CPU. Make the startup task opt-in and explain its privilege level.

### 8. Game identity should use executable paths, not only basenames

`browse_add()` and Steam scan ultimately save only the executable basename. Two games can share the same executable name, and the basename match can accidentally boost the wrong process. The full path selected in the file dialog is discarded. The fullscreen heuristic can also classify unrelated borderless applications as games.

Store normalized full executable paths and Steam app identity where available. Show the exact process path before first auto-boost; require confirmation for heuristic-only matches; allow a per-game detection mode (exact executable, known child process, or manual). Keep an editable exclusion list. Do not assume the Steam scanner's “largest EXE” heuristic always finds the real game process.

### 9. Health Report must not over-diagnose Event ID 41

The current report says that Kernel-Power 41 with no WHEA events points to power/heat/RAM/C-state issues. Event 41 only records that Windows restarted without a clean shutdown; Microsoft says it may reflect a crash, loss of power, hang, or other unexpected stop and may not identify the cause by itself. Absence of WHEA in the most recent 300 queried events does not prove a PSU or C-state fault.

Improve the report to show the actual event details and correlate times:
- Kernel-Power 41: `BugcheckCode`, parameters, `PowerButtonTimestamp`, and `SleepInProgress`.
- WER-SystemErrorReporting 1001 and dump availability.
- volmgr 46 / dump initialization failure.
- EventLog 6008 and User32 1074.
- Relevant WHEA and Display 4101 events near the same timestamp.
- Recent driver/Windows update/install events before the restart.

Use language such as “possible direction to investigate,” not a definite root-cause diagnosis. Run the report off the UI thread and return a bounded summary.

Reference: https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/event-id-41-restart

### 10. Other correctness details

- `reg_get()` only reads `REG_DWORD`. A future generic undo system must preserve registry type and raw data; treating a non-DWORD as “missing” and deleting it on rollback can destroy a pre-existing value.
- `tweak_set()` currently ignores many registry, service, and powercfg failures. Only mark a change applied after confirming success.
- `kv_set()` rewrites files directly. Use temp-file + flush + atomic replace for the transaction journal; keep a versioned schema and recover safely from partial writes.
- Check `AdjustTokenPrivileges` with the documented `GetLastError()==ERROR_NOT_ALL_ASSIGNED` behavior; clear last error before calling and do not treat stale last-error state as proof of failure/success.
- Rotate or cap `log.txt`. Add an export option that redacts user profile paths and other identifying local paths by default. The fullscreen heuristic currently logs full executable paths.
- Run expensive Steam scans, `wevtutil` queries, and external power/service commands off the UI thread. Serialize state-changing commands to avoid races.

## High-value features to add

### P1 — Game Session Diagnostics (highest-value new feature)

Add a small **Diagnostics** page or session panel. It should answer “what is limiting this game right now?” rather than trying to make every machine use the same tweaks.

Collect only while a game is active or while the user records a session. A 1–2 second sample interval is a reasonable starting point; use one persistent PDH query rather than launching `typeperf`, PowerShell, or `wevtutil` every tick. Reuse existing process snapshots and avoid collecting every expensive counter when the UI is hidden.

Recommended telemetry:

| Signal | Windows API / source | Why it matters |
|---|---|---|
| System RAM available, load | Existing `GlobalMemoryStatusEx` | Basic physical-memory pressure. |
| System commit used / limit / peak, cache, kernel pool | `GetPerformanceInfo` | Distinguishes physical RAM availability from commit-limit exhaustion. |
| Game working set, private commit, peak working set, page-fault count | `GetProcessMemoryInfo` with `PROCESS_MEMORY_COUNTERS_EX` | Shows resident memory and private commitment separately. `PageFaultCount` is total page faults, not a hard-fault count. |
| System hard-page activity | PDH counters such as `\Memory\Page Reads/sec` and `\Memory\Page Inputs/sec` | Helps identify disk-backed page reads; not all hard faults are pagefile faults. Correlate with disk activity. |
| Game process read/write bytes and operations | `GetProcessIoCounters` | Shows whether the game process is actively doing I/O. These are process totals, not guaranteed physical-disk latency. |
| Disk read/write latency, transfers and queue | PDH `LogicalDisk` / `PhysicalDisk` counters | Detects storage stalls. Correlate the game's actual install/mod volume with disk activity. |
| Game CPU use and system CPU | `GetProcessTimes` deltas plus existing `GetSystemTimes` | Adds per-process CPU to the current total CPU gauge. Consider per-core counters; total CPU alone can hide a single saturated thread. |
| GPU engine utilization / per-process memory | PDH GPU Engine and GPU Process Memory counters when present; ETW as a later option | Gives actual per-PID GPU workload and memory where the driver exposes it. Probe counter availability and degrade gracefully. |
| GPU adapter identity and memory architecture | DXGI adapter enumeration / `DXGI_ADAPTER_DESC1` | Distinguishes dedicated video memory from shared system memory. Important on an iGPU. |
| Frame time / displayed FPS / CPU-GPU frame timing | Optional PresentMon/ETW capture | Measures stutter and frame pacing, not just average FPS. Keep optional and avoid a bundled background service. |

Implementation notes:
- `GetPerformanceInfo` provides `CommitTotal`, `CommitLimit`, `CommitPeak`, `PhysicalAvailable`, `SystemCache`, and kernel pool data. Show commit as `used / limit` with a percentage.
- `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage` / `PagefileUsage` is process commit charge; do not label it “pagefile bytes actually written.”
- `GetProcessIoCounters` gives process I/O accounting. For physical disk latency, use disk counters separately.
- `PDH` is Microsoft's high-level API for consuming performance counters and is generally easier than reading performance data directly from the registry. Discover counters at runtime and handle missing/localized counters.
- `DXGI_QUERY_VIDEO_MEMORY_INFO` reports the budget and usage for the calling process. Do **not** call it in Boostopia and label the result as the target game's memory. For game-specific GPU memory use GPU Process Memory counters or ETW, matched to the target PID. Use DXGI adapter descriptions to explain the adapter's shared/dedicated memory architecture.
- On integrated graphics, show **shared graphics memory** and the OS budget; do not invent a fixed “VRAM size” from the maximum shared-system-memory figure.
- Never interpret “GPU memory allocated” alone as a problem. Compare process use against the OS-provided budget and look for sustained pressure or frame-time correlation.

References:
- https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information
- https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex
- https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getprocessiocounters
- https://learn.microsoft.com/en-us/windows/win32/perfctrs/about-performance-counters
- https://learn.microsoft.com/en-us/windows/desktop/PerfCtrs/using-the-pdh-functions-to-consume-counter-data
- https://learn.microsoft.com/en-us/windows/win32/api/dxgi/ns-dxgi-dxgi_adapter_desc1
- https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiadapter3-queryvideomemoryinfo

### P1 — Stutter diagnosis / explainable alerts

Do not label a single sample as a bottleneck. Look for sustained conditions and correlate them with a timestamped frame-time spike or user bookmark.

Possible evidence-based hints:
- **Possible memory pressure:** low available memory together with high commit use and elevated system page reads. Do not base this solely on the RAM percentage.
- **Possible storage bottleneck:** long average read latency / queue on the volume containing the game or its assets, coinciding with stutter. Identify the game volume first.
- **Possible GPU pressure:** the game's GPU engine activity is sustained and/or its GPU memory usage approaches/exceeds its assigned budget. Check which engine/counter is available.
- **Possible CPU bottleneck:** high game CPU time or a saturated core while GPU activity is low. Total CPU percent alone is not enough to rule out a CPU bottleneck.
- **Possible background-app contention:** a user-approved background process consumes meaningful CPU, memory, or I/O at the same time as a frame-time spike. Present it as a suggestion; never kill it automatically.

The thresholds should be configurable or based on sustained readings. Avoid hard-coded claims such as “under 1 GB free always means lag.” Microsoft performance guidance treats short spikes differently from sustained pressure.

### P1 — Local session recorder and benchmark comparison

Add a **Record session** button. Write a CSV (or compact line-based log) containing timestamp, game path/PID, CPU, available RAM, commit ratio, game working set/private bytes, page-read activity, disk latency, GPU counters (when available), and user bookmarks. Rotate the log and cap its size.

Add a simple before/after comparison with:
- median frame time;
- 95th and 99th percentile frame time;
- 1% low FPS when enough frame samples exist;
- average FPS as a secondary metric;
- concurrent RAM/commit/disk/GPU measurements.

Test the same save, location, camera, settings, and workload. Warm up the game and repeat each configuration several times. Change one thing at a time. A tweak is only “recommended” if the improvement is repeatable and does not create a stability or security regression. “Freed 800 MB” is not a benchmark result.

PresentMon is a useful optional reference/tool because it captures frame durations and CPU/GPU/display latency through Windows tracing across multiple graphics APIs. It is substantially more complex than Boostopia's current native UI, so do not bundle its service or turn it into an always-on dependency. Consider an opt-in external capture/CSV import later.

Reference: https://github.com/GameTechDev/PresentMon

### P1 — Storage / game-install inspector

The hand-off says C: is an SSD and A: is an HDD. Add a read-only check for the actual game EXE, Steam library, and (where discoverable) mod/workshop folders:
- resolve the path to its volume;
- report free space;
- query `DEVICE_SEEK_PENALTY_DESCRIPTOR` through `IOCTL_STORAGE_QUERY_PROPERTY` when supported;
- show “seek penalty reported / not reported / unknown,” not an overconfident HDD/SSD label;
- show disk read latency and queue during play.

If Project Zomboid or a frequently accessed mod folder is on the HDD and sustained read latency coincides with chunk-loading stutters, recommend moving the game/library to the SSD using Steam's own storage move function. Do not silently move files or keep a drive awake without evidence.

References:
- https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-device_seek_penalty_descriptor
- https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-ioctl_storage_query_property
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-performance-problems-in-windows

### P1 — Pagefile / commit advisor (read-only)

Show:
- current commit charge / commit limit / peak;
- percentage of commit limit used;
- pagefile(s) detected, volume, and current configuration where it can be read safely;
- free space on the pagefile volume;
- a warning if commit usage approaches the limit or if there is insufficient room for growth/crash-dump requirements.

Keep Windows' system-managed pagefile as the default recommendation. Do not disable the pagefile, set a universal fixed 8 GB size, or promise that a pagefile makes RAM access fast. A pagefile supports the system commit limit and crash-dump requirements; hard page faults can also read executable/DLL/mapped-file data, not only pagefile contents.

References:
- https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/introduction-to-the-page-file
- https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/how-to-determine-the-appropriate-page-file-size-for-64-bit-versions-of-windows

### P2 — Startup app manager (read-only first)

Build a small inventory of per-user and machine startup entries (Run keys, Startup folders, and optionally scheduled tasks). First release should be **read-only** with “open Windows Startup Apps” and “show file location” actions. Later, allow disabling only selected entries with a backup of the exact original registry/file/task state and a visible Undo action.

Do not mass-disable services. Do not fabricate Windows' “Low/Medium/High startup impact” rating from static file size or RAM usage: Microsoft's Task Manager impact is based on CPU time and disk I/O measured during startup.

Reference: https://learn.microsoft.com/en-us/windows/win32/w8cookbook/startup-apps

### P2 — Per-game profiles and a safe boost mode

Add a per-game profile, stored by normalized full path / Steam app ID, with separate opt-in actions. Default profile should be observation-only.

Potential profile entries:
- game detection confidence and child-process mapping;
- user's preferred Windows power mode (do not force High Performance by default);
- optional Above Normal process priority experiment;
- optional close-browser action, never automatic close;
- user-selected background apps to remind/offer to close;
- game install volume and memory/graphics hints;
- per-game diagnostics history.

Use a transaction journal for every change. If a user changes a setting manually during a session, Boostopia must detect the conflict rather than overwrite their choice on restore.

### P2 — Windows Gaming settings advisor / shortcuts

Prefer opening supported Windows Settings pages and showing a checklist over writing undocumented registry values.

Useful user-controlled checks:
- Game Mode status;
- Game Bar and background capture preference;
- **Optimizations for windowed games** on Windows 11, for supported DirectX 10/11 games in windowed or borderless modes; Microsoft says it transitions compatible games to flip-model presentation to reduce frame latency;
- per-app GPU preference when the PC has multiple GPUs;
- current Windows and graphics-driver version, with a link to the vendor's official driver page.

Do not force any setting where the user prefers recording, accessibility effects, power saving, or another GPU. Game Mode is already a first-party Windows feature; Boostopia should expose/verify it rather than duplicate it with undocumented values.

References:
- https://support.microsoft.com/en-au/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11
- https://support.microsoft.com/en-us/windows/experience/performance-optimization/tips-to-improve-pc-performance-in-windows
- https://support.microsoft.com/en-us/accessibility/windows/understand-and-explore-windows-settings

### P2 — Project Zomboid memory assistant improvements

Keep the current good principle: edit only the `-Xmx` token and preserve the rest of `ProjectZomboid64.json`.

Improve it as follows:
- Show the exact config path, installed game/build version if available, current `-Xmx`, and whether there are multiple `-Xmx` entries.
- If the JSON/argument list is unusual or multiple entries exist, stop and explain rather than guess which token is effective.
- Create a unique, path-specific full backup before every first edit; store the original token and file hash/metadata in the journal. Use an atomic replacement and validate the resulting JSON.
- Re-check after Steam updates and report if the file was changed externally.
- Name the control **Maximum Java heap (`-Xmx`)**, not generic “game RAM.” The JVM process uses additional native memory beyond the Java heap.
- Recommend a heap change only when there is evidence such as an out-of-memory error or repeatable heap pressure, and make the user test one size at a time. The half-of-physical-RAM ceiling is a safety guard, not a target or guarantee.
- Do not change `-Xms`, `-XX:+AlwaysPreTouch`, the garbage collector, or other JVM flags automatically. The effect of GC choice and heap size depends on the exact bundled Java/game build and workload. Leave the game's shipped collector intact unless a controlled test proves otherwise.
- Do not claim to know Java heap occupancy from Windows working-set/private-byte metrics. Without in-process JVM telemetry, those are OS-level process-memory measurements, not exact heap-used values.

Oracle documents `-Xmx` as the maximum Java heap size; it is not the total process footprint. Oracle's ZGC guidance also explains that heap headroom and the application's live set matter, and that forcing `-Xms` equal to `-Xmx` changes memory-return behavior. Treat that as JVM background, not as a recommendation to change Project Zomboid's collector.

References:
- https://docs.oracle.com/en/java/javase/21/docs/specs/man/java.html
- https://docs.oracle.com/en/java/javase/21/gctuning/z-garbage-collector2.html

### P3 — Optional frame-time capture

Investigate PresentMon's current CLI/library only after core telemetry works. It can supply CPU/GPU/display frame-duration metrics that Boostopia's current Win32 APIs do not measure. Keep it opt-in, separate from the base executable if licensing/dependency size or compatibility demands it, and make missing ETW/anti-cheat access a graceful “unavailable” result. No always-on overlay and no bundled privileged telemetry service.

Reference: https://github.com/GameTechDev/PresentMon

## Evidence-based quick wins to expose (not blindly apply)

1. **Game Mode:** verify the Windows Gaming setting and open it for the user if needed.
2. **Capture/recording:** identify whether background recording is enabled; let the user choose whether to disable it.
3. **Windowed games:** on Windows 11, point users to Optimizations for windowed games for compatible DX10/DX11 titles. This does not apply universally to every game/API.
4. **Game-on-SSD check:** if the game and frequently read assets are on the HDD, compare disk latency before recommending a move.
5. **iGPU texture settings:** retain the Project Zomboid Texture Compression hint as a user-controlled in-game setting when graphics-memory pressure is suspected. Verify it exists in the installed Build 42 version; do not claim guaranteed FPS gains.
6. **Driver / OS maintenance:** show versions and point to official updates. Do not silently install drivers or run third-party driver cleaners.

Microsoft's general Windows performance guidance also emphasizes startup apps, background apps, available storage, updates, and power mode. These are context-dependent checks, not proof that a registry-tweak pack will increase FPS.

## Optimization rules — do not add these as “boost” features

- No REALTIME priority, forced CPU affinity/core pinning, “unpark all cores,” HPET/timer-resolution tweaks, registry cleaners, network latency registry packs, or blanket service disabling.
- No pagefile disabling or universal fixed pagefile size.
- No automatic full standby-list purge or repeated working-set emptying on a timer.
- No automatic closure/suspension of browsers, launchers, chat, audio, anti-cheat, or user applications.
- No Memory Integrity/VBS, Defender, firewall, Windows Update, or security-feature disabling as a default performance profile.
- No temperatures, fan control, voltage control, GPU overclocking, or heat-oriented features (explicit user constraint).
- No “X MB freed = X% faster” language. Report measured frame-time/latency changes only.

## Updated implementation priority for the next Claude session

**P0 — correctness and trust**
1. Fix transaction-based undo so pre-existing user values are never overwritten.
2. Remove unintended System Restore/VSS configuration changes.
3. Snapshot/restore game priority, service status/configuration, and power plan safely; serialize boost transitions.
4. Remove TDR timeout edits from normal Recommended; reclassify experimental/global tweaks.
5. Remove automatic RAM trimming/standby purging from the default profile until measured.
6. Fix least-privilege startup/elevation behavior and exact-path game detection.
7. Correct Event 41 report semantics and check all operation return codes.

**P1 — useful diagnostics**
1. Add `GetPerformanceInfo` commit telemetry and `PROCESS_MEMORY_COUNTERS_EX` for the target game.
2. Add a single PDH sampler for system hard-page activity, disk latency/queue, and available GPU counters.
3. Add per-process CPU and I/O rates; identify the physical volume containing the game.
4. Add an opt-in session CSV and basic “possible bottleneck” explanation.

**P2 — safe, user-directed optimization**
1. Read-only startup manager.
2. Per-game full-path profiles and Windows Gaming Settings shortcuts.
3. Improved PZ `-Xmx` advisor and atomic/config-safe rollback.
4. Optional PresentMon import/capture after the base sampler is stable.

## Research references (primary documentation first)

- Microsoft, Working Set: https://learn.microsoft.com/en-us/windows/desktop/Memory/working-set
- Microsoft, EmptyWorkingSet: https://learn.microsoft.com/en-us/windows/desktop/api/psapi/nf-psapi-emptyworkingset
- Microsoft, Performance Information: https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information
- Microsoft, Process Memory Counters: https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex
- Microsoft, Pagefile and commit: https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/introduction-to-the-page-file
- Microsoft, Pagefile sizing: https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/how-to-determine-the-appropriate-page-file-size-for-64-bit-versions-of-windows
- Microsoft, TDR registry keys: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/tdr-registry-keys
- Microsoft, process priority: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setpriorityclass
- Microsoft, PDH counters: https://learn.microsoft.com/en-us/windows/desktop/PerfCtrs/using-the-pdh-functions-to-consume-counter-data
- Microsoft, process I/O counters: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getprocessiocounters
- Microsoft, DXGI video memory budget: https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- Microsoft, integrated/shared adapter memory description: https://learn.microsoft.com/en-us/windows/win32/api/dxgi/ns-dxgi-dxgi_adapter_desc1
- Microsoft, disk seek-penalty query: https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-device_seek_penalty_descriptor
- Microsoft, windowed-game optimization: https://support.microsoft.com/en-au/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11
- Microsoft, Event ID 41: https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/event-id-41-restart
- Microsoft, System Restore frequency: https://learn.microsoft.com/en-us/windows/win32/sr/createrestorepoint-systemrestore
- Microsoft, VSS resize warning: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/vssadmin-resize-shadowstorage
- Oracle, Java `-Xmx` / `-Xms`: https://docs.oracle.com/en/java/javase/21/docs/specs/man/java.html
- Oracle, ZGC tuning: https://docs.oracle.com/en/java/javase/21/gctuning/z-garbage-collector2.html
- GameTechDev, PresentMon: https://github.com/GameTechDev/PresentMon

## Handoff instruction for the next AI developer

Do not implement the entire roadmap in one pass. First inspect the current source again, fix P0 transaction/restore bugs, cross-compile, and provide a concise diff/build report. Then implement one diagnostics slice at a time, starting with commit + target-process memory. Preserve the small Rust/Win32 design, current visual identity, reversible behavior, and the user's no-heat-features constraint. Do not claim Windows runtime validation unless it was actually run on Windows and tested there.

---

# RESEARCH EXPANSION 2 — Boostopia v0.5 source audit + product direction (2026-12-16)

This is an additional audit of the newly uploaded v0.5 source and executable. It supersedes older notes where they conflict. It does not claim that the current executable was launched in this analysis environment.

## Verification performed for this handoff

- The new Cargo package declares `boostopia` version `0.5.0`.
- The uploaded executable is a 64-bit Windows GUI PE. Its SHA-256 is `8563b529e692a9342aaf4924d8a09f27615a9d7f1508c4df8da1a3736891fe5e`.
- The executable extracted from `files (2).zip` has the exact same SHA-256 as the separately uploaded `Boostopia(1).exe`; the two binaries are byte-identical.
- The PE import table includes standard Windows libraries plus `ntdll.dll`, `comdlg32.dll`, and `winmm.dll`. The PE security directory is empty, so this build is not Authenticode-signed.
- The ZIP preview shows the six-tab UI: Home, Games, Tweaks, Safety, Options, Style; it also shows the theme picker and several current tweak rows.
- The archive's preceding handoff reports that v0.5 was tested under Wine 10 and that all tabs were clicked. That is a report contained in the supplied handoff, not an independently repeated test here.
- This execution container is Linux and has no `wine`, `rustc`, `cargo`, or MinGW cross-compiler installed. Therefore I could inspect the PE, source, manifest, build files, archive, and image, but could not launch the Windows UI or rebuild the binary here. Do not claim a new runtime or compile test based on this audit.

## Product strategy: build a gaming incident recorder, not another tweak catalogue

The most defensible differentiator is a **game-performance black box**: Boostopia passively measures the game and system while a session is running, preserves a short rolling history, and captures the evidence around a stutter, freeze, driver reset, application crash, or unexpected reboot. It then explains what the evidence supports and suggests one reversible experiment.

Possible feature name: **Boostopia Black Box** or **Stutter Forensics**.

The value proposition should be:

> “When a game lags, freezes, or crashes, Boostopia shows what was happening just before it happened, saves useful evidence, and helps you test the right fix.”

This is more distinctive and technically credible than “free 2 GB RAM” or a list of registry tweaks. Do not promise to predict every crash, prevent every freeze, or increase FPS by a universal percentage. Hardware faults, driver bugs, unstable memory/CPU settings, game bugs, anti-cheat interactions, and power problems cannot be reliably diagnosed from one RAM or CPU percentage.

Keep the product constraints:
- Tiny native Win32/Rust base app; no framework rewrite.
- No temperatures, fans, voltage, overclocking, or heat features.
- No cloud telemetry and no automatic upload of logs/dumps.
- No forced overlay; frame-time capture is optional and off unless the user asks for it.
- Near-zero idle cost. Detailed capture only during an active game session or after the user explicitly starts it.
- Evidence-first, one-variable-at-a-time, reversible changes.

## P0 — source defects and safety issues to fix before shipping more tweaks

These are based on the uploaded v0.5 `src/main.rs`, not hypothetical concerns.

### 1. The app runs permanently elevated

`app.manifest` specifies `requestedExecutionLevel level="requireAdministrator"`. The Start with Windows action also registers `BoostopiaApp` with Task Scheduler `/rl highest` and runs the app hidden at logon.

That means the entire UI, game scanner, log writer, event report, and background process monitor run with administrator privileges, not just the few operations that need them. This increases the impact of a bug or compromised dependency and causes an elevation prompt for ordinary viewing/monitoring.

**Required direction:** change the main UI/monitoring process to `asInvoker`. Elevate only the individual operation that actually requires administrator rights, with a clear UAC prompt and a one-shot helper/command mode. If using a helper, keep its API narrow, validate every request, and do not leave a permanently elevated helper listening in the background. The log and ordinary settings should live in the current user's LocalAppData, not require administrator access to ProgramData. The startup task should run at the user's normal privilege level; do not register `/rl highest` by default.

Acceptance criteria:
- Opening Boostopia, viewing stats, scanning a game list, and exporting a report do not require elevation.
- A protected operation explains why elevation is required and elevates only for that operation.
- Startup is non-elevated unless the user separately opts into a clearly described privileged mode.

### 2. Undo ownership is incomplete for hibernation and services

`keys_of()` adds journal keys for registry operations, power plans, environment variables, and disk idle. It does **not** add keys for `Extra::Hib` or `Extra::Svc`.

As a result, `owned(t)` returns false for the Hibernation, SysMain, and DiagTrack tweaks unless some unrelated operation has a journal key. `Act::UndoAll` skips them, even if Boostopia changed them. Manually toggling a service tweak off calls `sc start` without knowing whether that service was running or what its original startup type was.

**Required fix:** journal the exact pre-change state for every extra operation. For services, preserve at least the original running/stopped state and startup configuration (including disabled/manual/automatic/trigger-start details as available). Restore only the properties Boostopia changed. Never start a service just because the user clicked a generic “off” toggle.

### 3. Registry rollback loses non-DWORD values

`reg_get()` only reads `REG_DWORD`. Any missing value and any pre-existing value of another registry type both become `None`. `tweak_set()` saves that as `"none"`; rollback then deletes the value. A pre-existing `REG_SZ`, `REG_EXPAND_SZ`, `REG_QWORD`, or binary value can therefore be destroyed.

**Required fix:** create a generic registry snapshot containing:
- whether the value existed;
- the exact registry type;
- the exact raw data bytes and size;
- the expected value Boostopia will write;
- whether the write succeeded.

Rollback must restore the original type and bytes, not coerce it to DWORD. If a value was absent before the change, delete it only if the current value still equals the value Boostopia wrote. Check every Win32 registry return code.

### 4. `UndoAll` is still all-or-nothing per tweak and can leave partial changes behind

`Act::UndoAll` requires both `owned(t)` and `tweak_on(t)`. `tweak_on()` for a multi-value tweak requires every operation to be at its “on” value. If the user or Windows changes one member while Boostopia is active, the entire tweak is skipped even if Boostopia's other values remain applied. The journal keys are then left behind, but the UI still displays a generic success message.

**Required fix:** restore each journaled operation independently. Before restoring, compare the current value with the exact value Boostopia applied:
- if equal, restore the snapshot;
- if different, mark a **restore conflict** and leave the user's new value untouched;
- if unavailable, report the reason and retain the journal entry for a later retry.

Show a completion summary such as “12 restored, 2 changed outside Boostopia and left untouched, 1 could not be restored.” Do not state that everything was reverted when it was not.

### 5. Disk idle rollback has a dangerous guessed fallback

`Extra::Disk` stores `disk_idle_secs(...).unwrap_or(1200)`. If `powercfg /q` fails or its output cannot be parsed, Boostopia still writes zero and assumes the old setting was 1200 seconds. Undo can then overwrite the actual previous value with a guess.

**Required fix:** do not mutate when the old value cannot be read and validated. Snapshot every scheme/AC/DC value actually changed. Check each `powercfg` exit code, re-query after applying, and only mark the operation committed after verification. Do not change both a current scheme and `SCHEME_MIN` unless the UI clearly tells the user that two distinct plans will be modified.

This tweak has no demonstrated universal FPS benefit. Keep it hidden under a specific HDD spin-up troubleshooting scenario or remove it from the gaming-boost path.

### 6. Power-plan restore still contains a guessed Balanced fallback

`boost_start()` parses `powercfg /getactivescheme` but substitutes `SCHEME_BALANCED` when it cannot find a GUID. It can therefore change the active plan and later “restore” Balanced even if the user originally had an OEM/custom plan. The process also does not give the user a reliable apply/restore result because the plan change is queued asynchronously and its result is not surfaced to the UI.

**Required fix:** if the active scheme cannot be read and parsed, do not change it. Persist the original GUID before changing it. Check the command exit status and verify the resulting scheme. On restore, restore only if the active scheme still equals the scheme Boostopia set; otherwise report a conflict and leave the user's new selection alone.

High Performance is not a universal gaming win. Balanced/OEM plans can already boost CPU frequency on demand. Make this an A/B experiment, not an always-on default. Microsoft documents `powercfg /getactivescheme` and `/setactive`, but these commands only switch schemes; they do not prove the new scheme improves a particular game's frame times.

### 7. A Boostopia crash can leave temporary changes active

`boost_start()` stores the original power plan in `St.plan_before` and the Windows Search restoration flag in the in-memory `WS` atomic. It also records changed process priorities in the in-memory `St.prio` vector. If Boostopia is force-killed, crashes, or the PC loses power while a game is active, the in-memory restore data disappears.

Possible leftovers include:
- High Performance power scheme remaining active;
- Windows Search remaining stopped if Boostopia stopped it;
- browser/launcher processes remaining at Below Normal priority;
- the game process remaining at Above Normal if that option was used.

**Required fix:** use a durable **active boost session journal**. Write and flush the exact original state before each mutation. Mark each mutation applied only after success. On every startup, detect an incomplete session and offer/reliably perform recovery. Use process identity (PID + creation FILETIME + normalized full executable path), not PID alone, before restoring a process priority. Never alter a new process that reused an old PID.

Do not rely on WM_DESTROY as the only restoration mechanism.

### 8. The restore-point worker writes shared UI state from a background thread

`restore_point()` starts a detached thread. That thread writes `st().result = m` using the process-wide mutable static `St`, then posts `WM_DONE`. The UI thread also accesses the same `St`. This is unsynchronized shared mutable state and is a Rust data-race/undefined-behavior risk.

**Required fix:** background workers must never call `st()` or mutate the UI state. Return results through a channel or a `PostMessage` carrying an owned result payload, and update `St` only on the UI thread. Keep a worker handle/queue so shutdown can cancel or wait safely. Apply the same rule to future diagnostics and capture workers.

Also serialize log writes or use a thread-safe logger so concurrent worker/UI writes cannot interleave.

### 9. Game discovery is still guess-prone despite exact-path support in Add game

`browse_add()` preserves an executable's full selected path (lowercased), so manually added games can match by full path. However:
- the configured list is stored as comma-separated text, so an executable/folder name containing a comma breaks parsing;
- Steam scanning's `find_exe()` returns only the selected executable basename, not its full path;
- Steam picks the largest non-helper `.exe` under a shallow directory scan and gives files whose names contain `64` an arbitrary size bonus;
- Epic scanning strips `LaunchExecutable` to its basename;
- GOG scanning may store whatever is in the `exe` registry value, which is not consistently guaranteed to be a full normalized path;
- therefore two games sharing a basename can still match the wrong executable, and “largest EXE” can select a launcher/tool rather than the actual game.

**Required fix:** store a structured profile file (JSON or a versioned escaped format), not comma-separated paths. Keep normalized full paths and launcher identity (Steam AppID / Epic manifest identity / GOG game ID) where available. The scanner should locate candidate executable paths and show the user a confirmation list with path and publisher/product metadata. Do not silently choose the biggest EXE. Add a “Pick the running process” setup flow so users can launch a game and select its actual process.

Default heuristic-only fullscreen detection should be OFF. The current code treats unknown borderless/fullscreen foreground programs as games when `o_full` is true by default. It uses primary-monitor dimensions, which is unreliable on multi-monitor setups. Use explicit profiles first; unknown candidates should require confirmation. If retaining heuristics, use the actual monitor containing the window and make false-positive behavior transparent.

### 10. Background working-set trim can target user-important apps

`trim_bg()` skips `CRITICAL` and `KEEP`, but it does not use the separate `MEDIA` exclusion list. A manual or optional automatic trim can therefore trim processes such as OBS, VLC/mpv, remote desktop, photo/video apps, IDEs, or other user workloads if they cross the memory threshold. It also skips only direct children of the game, not the full descendant process tree.

`EmptyWorkingSet` removes pages from a process's resident working set; it does not mean the process released that amount of committed memory. Those pages can need to be faulted back in later. The measured “available RAM gained” immediately after a trim is not evidence of lower frame time or improved performance.

**Required fix:** make trim an advanced manual action, default OFF. Exclude the foreground process, media/capture/streaming/audio tools, remote-session tools, launchers, anti-cheat, all game descendants, and a persistent user-managed protected-process list. Report “working set reduced by X; system available memory changed by Y” separately. Prefer not to trim at all unless a captured session demonstrates that a specific background process is creating measurable pressure.

Microsoft describes `EmptyWorkingSet` as primarily useful for testing and tuning. The Windows memory manager already trims working sets as needed. Keep standby-list purging manual/advanced and do not run it on a timer.

### 11. The Native API memory-list calls need a compatibility fallback and status checks

The code statically imports `NtQuerySystemInformation` and `NtSetSystemInformation`, uses information class 80 with a hand-laid-out 22-word buffer, hard-codes 4096-byte pages, and ignores the NTSTATUS returned by `NtSetSystemInformation`. It also ignores the result of `enable_priv()` in `purge_standby()`.

Microsoft explicitly documents `NtQuerySystemInformation` and its returned structures as internal and subject to change, and recommends runtime dynamic linking if it is used. The current `enable_priv()` checks `GetLastError()` but does not clear last error immediately before `AdjustTokenPrivileges`; Microsoft requires checking `ERROR_NOT_ALL_ASSIGNED` because the function can return nonzero while not enabling all requested privileges.

**Required fix:** use documented APIs for normal dashboards. If retaining the memory-list display/purge as a best-effort advanced capability:
- resolve Native API functions at runtime;
- validate NTSTATUS and returned length;
- use the actual page size from `GetPerformanceInfo.PageSize`;
- validate the buffer layout before reading it;
- check privilege enablement with cleared last-error state and `ERROR_NOT_ALL_ASSIGNED` handling;
- return an explicit “unsupported/permission denied/failed” state rather than claiming success;
- disable the feature gracefully if an OS build changes the interface.

### 12. Several commands and scans still block the UI thread

`Act::Health` calls `health_report()` synchronously. That launches multiple `wevtutil` processes (four event counts plus a latest Kernel-Power query). `Act::Scan` performs Steam/Epic/GOG file and registry scanning synchronously, including recursive executable searches. Large libraries or slow HDDs can make Boostopia itself appear frozen.

**Required fix:** put event-log queries, game scans, restore-point creation, and deep captures on a single serialized worker queue or a small bounded worker pool. Use progress/cancel status. Keep all UI-state mutations on the UI thread. Add command timeouts and clear error results. Do not spawn a new polling process every tick.

### 13. The Event 41 report is still too speculative and likely misparses BugcheckCode

`health_report()` counts events but does not correlate timestamps. It counts all WHEA events equally, regardless of severity or proximity to the shutdown. It recommends XMP/DOCP, Typical Current Idle, and disabling Global C-states when Kernel-Power 41 exists without any WHEA event. That is not a diagnosis and can encourage users to change BIOS settings without evidence.

The BugcheckCode parser searches for the literal text `"'BugcheckCode'>"` (single quote around the XML attribute name). Windows event XML normally uses a double-quoted `Name="BugcheckCode"` attribute, so this parsing path is likely to return `unknown` instead of the actual value.

The TDR branch says “Longer GPU timeout and MPO off target exactly this.” MPO and TDR are different graphics paths; a Display 4101 event is not proof that either registry tweak is the fix. Increasing the TDR timeout changes recovery timing; it does not repair the driver/hardware cause.

**Required fix:** query structured event data, render XML safely, and correlate events around the same time. Report evidence and uncertainty. Remove automatic BIOS prescriptions and the statement that TDR/MPO tweaks target every 4101. Link users to the relevant vendor support/Windows settings instead of guessing.

### 14. Project Zomboid JSON modification is not crash-safe and its low-RAM bound is unsafe

`pz_set()` uses `fs::write()` directly after saving a one-time `.bak`. A power loss or process termination during write can leave the JSON truncated. It stores the original token only once, even if the discovered path later changes. It does not verify that the file still matches the version/token it originally edited before restoring.

The initial heap selection uses `max(floor(total_RAM/2), 4)`, and the increase limit also clamps to a minimum of 4 GB. On a machine with 4–8 GB of RAM this can permit a 4 GB Java heap, leaving Windows, the launcher, drivers, and other processes too little physical memory.

**Required fix:** use same-directory temp-file + flush + `ReplaceFileW`/safe replacement, verify JSON remains valid, preserve metadata, and compare the current token before restoring. If a file has changed unexpectedly, report a conflict instead of overwriting it. Do not apply a universal “at least 4 GB” rule; cap against RAM and a conservative OS reserve, and disable the assistant or give a warning on low-memory systems. Base recommendations on the game's own memory behavior, mod count, and measured commit pressure, not half-RAM as a universal law.

### 15. Other correctness and UX items

- `GetExitCodeProcess` failure is currently treated like “game ended.” Distinguish a dead process from access denied/transient query failure. Store PID + creation time + path to avoid PID reuse.
- A process snapshot can find a configured game that is running in the background. Decide whether auto-boost means “any configured game running” or “configured game focused”; expose that policy.
- `s.peak_ws` is the target process working set, not its private commit. The UI calls it “peak game RAM.” Add `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage` and label resident working set and private commit separately.
- `peak_commit` is system commit percentage, not the game's own commit percentage. Label it accordingly.
- `GetProcessIoCounters` can report process I/O accounting, but those counters are not physical disk latency. Do not equate process bytes with disk service time.
- `mem_info()` and `commit()` should surface API failure/unknown rather than rendering failed reads as valid zero values.
- `purge_standby()` ignores the NTSTATUS result, so the “cache cleared” success message can be false.
- `Apply recommended` checks current registry values but the wider boost options default to High Performance, stopping Windows Search, and lowering browser/launcher priority. These are not universal recommendations. Make each behavior independently visible, default conservative, and measure before/after.
- There is no single-instance mutex. Two Boostopia instances can write the same `.tmp` journal, create duplicate timers, and race changes. Add a named mutex and route the second launch to the existing window or exit cleanly.
- `save()` writes a temp file then renames, but it does not explicitly flush file data/metadata before considering the journal durable. Use a versioned journal, flush to disk before mutation, safe replace, and recovery handling for a partial transaction.
- `log.txt` rotation leaves one `.old` file and export paths contain full local executable paths. Redact user names/profile folders by default and offer explicit “include full paths” when needed.
- `sessions.csv` is hand-built without CSV escaping, timestamps, or a session ID. Game names containing commas/newlines can corrupt the report. Use RFC 4180 CSV escaping or JSONL and record UTC start/end plus session/build identifiers.
- UI thread uses `GetSystemMetrics(0/1)` for fullscreen detection, so multi-monitor cases can false-match. Use monitor-specific bounds.
- The manifest is System-DPI aware, not Per-Monitor-V2; the current window does not handle `WM_DPICHANGED`. Add mixed-DPI/multi-monitor testing before claiming full per-monitor DPI support.
- Repeated Style > Window size changes reload an icon into `s.icon` without an obvious corresponding `DestroyIcon` for the previous non-shared icon. Check handle ownership and clean it up.

## P1 — implement Boostopia Black Box / Stutter Forensics

This should become the main new feature. It gives users real information when a game is slow or unstable.

### A. Low-overhead session sampler

Start a sampler only after a configured game process is identified. Use one worker thread and one persistent PDH query; send bounded samples to the UI/log writer. Do not launch PowerShell, `typeperf`, `wevtutil`, or `powercfg` repeatedly to collect live metrics.

Suggested sampling model:
- Lightweight direct Win32 API samples once per second while the game is active.
- PDH samples no faster than once per second. Microsoft notes that performance counters are for diagnostic collection and are not appropriate for high-frequency profiling above once per second.
- Frame-level data only when the user enables optional PresentMon capture.
- Do not sample deeply while idle. Keep a fixed-size ring buffer rather than an unbounded log.

System-level signals:
- `GetSystemTimes` delta for aggregate CPU use.
- Optional per-logical-processor usage from PDH; total CPU usage can hide one fully saturated game thread.
- `GlobalMemoryStatusEx` for total/available physical memory.
- `GetPerformanceInfo` for system commit used/limit/peak, page size, system cache, available physical pages, and kernel pools.
- PDH `Memory\Page Reads/sec` and `Memory\Page Inputs/sec` for hard-page activity; these do not mean every page read came from the pagefile.
- PDH `PhysicalDisk` / `LogicalDisk` read/write latency, transfer rates, queue length, and utilization. Identify the volume holding the game before suggesting a disk bottleneck.
- Optional Processor `% DPC Time`, `% Interrupt Time`, queue length, and context switches for driver/interrupt contention.

Target-process signals:
- `GetProcessTimes` delta for game CPU use.
- `GetProcessMemoryInfo` with `PROCESS_MEMORY_COUNTERS_EX`: working set, private commit (`PrivateUsage`/`PagefileUsage`), peak values, and page-fault count.
- `GetProcessIoCounters` deltas for process read/write operation and byte rates. Label these as process I/O accounting, not physical-device latency.
- process ID, process creation FILETIME, normalized full path, parent/child process tree, and image version.

GPU signals:
- Enumerate adapters with DXGI and display adapter name/vendor/device ID and whether the adapter uses shared/system memory or dedicated memory.
- Probe PDH GPU Engine / GPU Process Memory counters when present; match instances to the target PID, and gracefully display “not exposed by this driver/OS” when absent.
- `DXGI_QUERY_VIDEO_MEMORY_INFO` describes the budget/usage for the calling process. Do not call it from Boostopia and label the result as the target game's GPU memory.
- On integrated graphics, clearly distinguish shared graphics memory from dedicated VRAM. Never invent an iGPU VRAM capacity from the maximum shared-memory allocation reported by Windows.
- GPU utilization or memory allocation alone does not prove a bottleneck. Look for sustained budget pressure and correlate it with frame-time spikes.

Technical references:
- `PERFORMANCE_INFORMATION`: https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information
- `PROCESS_MEMORY_COUNTERS_EX`: https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex
- Process I/O counters: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getprocessiocounters
- PDH overview and functions: https://learn.microsoft.com/en-us/windows/win32/perfctrs/about-performance-counters and https://learn.microsoft.com/en-us/windows/win32/perfctrs/using-the-pdh-functions-to-consume-counter-data
- Locale-neutral counter paths: https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcountera
- DXGI video-memory budget: https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- `GetSystemTimes`: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes

### B. Triggered ring-buffer capture

Create a **Mark Lag / Mark Freeze** action available from the app, tray menu, and a configurable global hotkey. Keep the previous 30–60 seconds of the low-overhead samples in a bounded ring buffer. After a trigger, collect another 10–20 seconds, then save a report with a clear marker at the trigger time.

Do not rely solely on “CPU low” or “RAM high” to auto-detect a freeze. A loading screen, pause menu, frame limiter, alt-tab, shader compilation, and a real hang can look similar. Let the user mark the incident; optional automatic hints must be labelled as hints, not definitive freeze detection.

Each capture should contain:
- UTC and monotonic timestamps;
- target game identity (PID + creation time + path);
- before/after samples for CPU, RAM, commit, hard-page activity, target private commit/working set, process I/O, disk latency/queue, and GPU counters if available;
- whether the game was foreground/minimized;
- an incident marker and user note (optional);
- recent related Windows events;
- collection status, missing counters, and data-quality warnings.

Use a small compressed JSONL or robust CSV format with an index/manifest. Cap the total report size, rotate old sessions, and never collect command lines or arbitrary file contents by default. Provide a “Review before export” screen and redact Windows user-profile paths unless the user explicitly includes them.

### C. Optional deep ETW/WPR capture

For incidents that need more detail than counters, add a separate **Deep Capture (30–60 seconds)** action. Investigate Windows Performance Recorder (WPR) and ETW rather than writing a kernel trace engine immediately.

WPR's General profile can include CPU scheduling, context switches, disk I/O, DPC, hard faults, interrupts, process/thread activity, and sampled profiles. WPR supports file mode and circular in-memory mode. Memory mode is appropriate for unpredictable events because it uses circular buffers; file mode can grow until the disk fills. ETW buffer sizing is a real memory/performance cost: Microsoft guidance discusses sizing memory traces as a percentage of physical RAM, so use a conservative bounded profile and expose the memory cost.

Implementation guardrails:
- Detect whether WPR is installed and query `wpr -status` first.
- If another WPR capture is active, do not start or stop it. Explain the conflict and leave it untouched.
- Prefer a light/custom profile with only the events needed for game stutter: CPU scheduling, disk I/O, hard faults, DPC/ISR, process/thread, and GPU when available.
- Do not use unbounded `-filemode` for a long background trace.
- Give a clear stop/export path and cap output size.
- Do not leave a trace running after the user closes Boostopia; persist capture ownership and recover it safely.
- ETL traces can contain process names, file paths, kernel stacks, and activity details. Show a privacy warning and ask before exporting.

References:
- WPR basic system profile and collected events: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/recording-for-basic-system-diagnosis
- WPR profiles: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/built-in-recording-profiles
- WPR memory/file logging modes: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/logging-mode
- WPR command line: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/wpr-command-line-options
- ETW session setup: https://learn.microsoft.com/en-us/windows/win32/etw/configuring-and-starting-an-event-tracing-session
- GPUView uses ETL traces for graphics/CPU analysis: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/using-gpuview

### D. Frame Pacing Lab — optional PresentMon integration

Boostopia currently measures system CPU and memory but does not measure game FPS or frame times. This is a major blind spot: average FPS can look acceptable while the 95th/99th percentile frame time is poor.

Investigate the current GameTechDev PresentMon project. It can collect CPU, GPU, and display frame durations/latencies and supports different graphics APIs, including DirectX, OpenGL, and Vulkan. Its documented metrics include frame time, CPU busy/wait, GPU busy/wait, displayed/presented FPS, dropped frames, and display-related timing.

Recommended approach:
- Keep PresentMon optional and separate from the tiny base executable if the library/dependency or service model is too large.
- Pin a specific upstream release and review its license/build requirements before bundling anything.
- Use a supported CLI/library interface; don't parse a constantly changing undocumented internal format.
- Match the capture to the exact game PID and process lifetime.
- Gracefully show “unavailable” if ETW access, anti-cheat policy, or the installed build prevents collection.
- Do not create an always-on overlay.

Metrics to surface:
- median frame time (P50);
- P95 and P99 frame time;
- 1% low FPS, with a clearly documented calculation;
- dropped/displayed frame rate when supported;
- CPU Busy vs CPU Wait;
- GPU Busy vs GPU Wait;
- displayed FPS versus presented FPS where frame generation or display composition makes them differ.

Compare profiles only across comparable runs: same game scene/save, resolution, graphics settings, power source, and background conditions. Run a warm-up, then repeat an A/B test several times. Change one variable at a time. Do not declare a winner when run-to-run variance is larger than the measured difference.

References:
- PresentMon project: https://github.com/GameTechDev/PresentMon
- Capture application and metric definitions: https://github.com/GameTechDev/PresentMon/blob/main/README-CaptureApplication.md
- Console metric definitions: https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md

## P1 — Crash / Freeze Center

Make crash/freeze diagnosis a first-class feature, separate from ordinary performance monitoring.

### 1. Structured Windows Event Log timeline

Replace repeated `wevtutil` calls and brittle string counting with the native Windows Event Log API (`EvtQuery`, `EvtNext`, `EvtRender`, `EvtClose`) on a worker thread. Query a time window around the session start/end or marked freeze. Preserve provider, event ID, level, timestamp, and relevant event data fields.

Useful starting points to correlate, not treat as automatic proof:
- Application Error 1000: application crash and faulting module details.
- Windows Error Reporting 1001: report/failure data; interpret by provider and event schema.
- Application Hang 1002: possible application-hang record where emitted.
- Display 4101: display driver reset/timeout-related event; inspect nearby events and driver context.
- Kernel-Power 41 and EventLog 6008: unexpected shutdown context, not a root cause by themselves.
- WER-SystemErrorReporting 1001: bugcheck and dump details when present.
- WHEA-Logger events: hardware error records; inspect severity and timestamp, not just total count.
- Storage events such as 129, 153, and 157: storage reset, retried I/O, or surprise removal context. Correlate device/volume and timing.

A provider/event ID can be missing or behave differently across Windows versions and drivers. Query what exists; report “not present in the queried window,” not “hardware is healthy.”

References:
- `EvtQuery`: https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtquery
- Application crash guidance (1000/1001): https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-application-service-crashing-behavior
- Event ID 41: https://learn.microsoft.com/en-us/windows/client-management/troubleshoot-event-id-41-restart
- Unexpected reboot event sequence: https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-unexpected-reboots-system-event-logs
- Storage 129/153/157 examples and cautions: https://learn.microsoft.com/en-us/troubleshoot/windows-server/backup-and-storage/troubleshoot-data-corruption-and-disk-errors

### 2. Optional per-game crash dumps via Windows Error Reporting

Offer an explicit **Enable crash dump for this game** option using WER LocalDumps. Configure only the selected executable's per-application key under `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\Game.exe`; do not overwrite global WER settings.

Conservative defaults:
- Mini dump (`DumpType=1`), not full memory dump.
- Small bounded `DumpCount` (for example 2 or 3).
- A user-visible dump folder under LocalAppData with disk-space display.
- Save every pre-existing value with its exact registry type/data and restore only values still owned by Boostopia.
- Explain that dumps may contain private information from the game process and must not be uploaded automatically.
- Add “Open dump folder” and “Disable / restore previous WER settings.”

WER LocalDumps are for user-mode application crashes. They are not a universal capture mechanism for freezes, kernel crashes, or games with their own custom crash-reporting path. Do not promise a dump will always be produced.

Reference: https://learn.microsoft.com/en-us/windows/desktop/wer/collecting-user-mode-dumps

### 3. Manual hang snapshot (later phase)

A later, explicitly user-triggered **Create game dump** action can use `MiniDumpWriteDump` or an optional Microsoft Sysinternals ProcDump integration. Use a minidump by default and warn that even a minidump may contain private application data. Do not automatically create full dumps when a game stops responding. Do not terminate the game after capture.

This feature should come after process identity, dump-folder management, and privacy review are complete.

## P1 — explainable bottleneck diagnosis

Never produce a label from one metric alone. The diagnosis engine should combine sustained measurements and temporal correlation.

| Possible finding | Evidence required | What not to claim |
|---|---|---|
| Memory pressure | Low available physical memory + high commit/limit + elevated hard-page reads/inputs during the stutter | Do not call RAM percentage or page faults alone proof of a memory bottleneck. |
| Paging / hard-fault pressure | Sustained page reads/inputs at the incident time plus storage activity and frame-time correlation | Hard faults can be backed by mapped files, executables, and DLLs, not only the pagefile. |
| Storage bottleneck | High read/write latency or queue on the game volume while the game is doing I/O and the stutter occurs | Do not use a single global disk busy percentage or one short latency spike as proof. |
| CPU scheduling bottleneck | Per-core saturation or game CPU busy/ready wait, processor queue, DPC/ISR evidence | Total CPU usage can hide one saturated core. |
| GPU bottleneck | Frame-time data plus sustained GPU Busy and low GPU Wait, with GPU budget/engine context | Do not infer a bottleneck from a GPU memory allocation number alone. |
| Driver / interrupt issue | Correlated DPC/ISR spikes, driver reset events, and frame-time disruption | Event 4101 alone does not identify the exact faulty component. |
| Hardware instability | Time-correlated WHEA or bugcheck/dump evidence | Event 41 without a bugcheck is not proof of PSU failure, and absence of WHEA is not proof that hardware is healthy. |
| Background contention | A specific process consumes CPU, I/O, or memory at the same time as the game incident | Suggest reviewing it; never kill or suspend it automatically. |

Microsoft's general storage guidance says that short spikes can be tolerated and recommends investigating sustained latency; its example warning/critical values are broad diagnostic guidance, not universal gaming thresholds. Make thresholds advisory, configurable, and correlated with the game incident.

References:
- Windows storage latency counter guidance: https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-performance-problems-in-windows
- Hard page fault counters and their meaning: https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/how-to-determine-the-appropriate-page-file-size-for-64-bit-versions-of-windows
- Working-set and hard-fault explanation: https://learn.microsoft.com/en-us/windows/win32/memory/working-set
- Processor/DPC/interrupt counters: https://learn.microsoft.com/en-us/troubleshoot/windows-server/support-tools/troubleshoot-issues-performance-monitor

## P2 — Safe feature additions after Black Box works

### 1. Per-game tuning profiles

Store the exact executable path, launcher identity, process family, and user-selected options per game. Keep the current global options but allow a game profile to override them. Show which actions will be taken before launch. A profile should be a declarative list of approved actions, not arbitrary commands.

Potential profile data:
- game path + launcher/AppID;
- whether auto-boost is allowed;
- process detection mode and known child processes;
- user-approved background processes to protect;
- whether PresentMon/deep capture is enabled;
- whether WER crash dumps are enabled;
- optional per-game benchmark baseline and tested tweak outcomes.

### 2. Read-only Windows Gaming Settings auditor

Show current values/state and open the relevant Settings page instead of applying blanket registry edits:
- Game Mode state;
- Game Bar / background capture state;
- Windows 11 Optimizations for windowed games, where supported;
- current display mode / refresh rate and whether the game is windowed/borderless/exclusive where detectable;
- optional HDR/VRR status if reliably available.

A Microsoft Windows 11 settings reference documents Game Mode and Game Bar-related settings. Prefer the Settings UI and documented policy surfaces; do not assume legacy `GameDVR_Enabled` and `AppCaptureEnabled` registry values control every current Windows build.

References:
- Windows 11 settings catalog: https://learn.microsoft.com/en-us/windows/apps/develop/settings/settings-windows-11
- AllowGameDVR policy: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-ApplicationManagement
- Windowed games optimizations (also in earlier handoff): https://support.microsoft.com/en-au/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11

### 3. Storage / game-install inspector

For each configured game, show:
- install volume and free space;
- whether the OS reports the underlying device as rotational or non-rotational, when available;
- the game process's read/write activity;
- sustained latency and queue while playing;
- relevant recent storage reset/retry events.

Do not label a disk “slow” purely from the interface type or drive letter. Some systems use RAID, USB enclosures, Storage Spaces, virtual disks, or vendor drivers that do not expose a simple SSD/HDD answer. Keep SMART/health status vendor-dependent and read-only.

### 4. Driver / system fingerprint export

Create a small local diagnostics file containing OS edition/build, CPU model/core count, adapter name/vendor/driver version, storage controller/volume details, power plan, pagefile/commit summary, and recent relevant event IDs. Avoid collecting serial numbers, machine IDs, account names, or full paths by default. This helps compare incident reports across sessions without exposing unnecessary identifiers.

### 5. Startup manager — read-only first

Show startup applications, scheduled tasks, publishers, and their resource usage where reliably available. Allow a user to open Task Manager/Settings or disable only a selected entry with a clear restore point/journal. Do not bulk-disable services or startup entries as a one-click boost.

## Tweak catalogue reclassification

The visible Tweaks page currently includes several actions that should not be represented as broadly beneficial gaming optimizations.

- **Remove the “5–10% faster games” claim for disabling Memory Integrity/VBS.** It is an unsupported universal number and this is a security feature. Best option: remove this tweak from Boostopia entirely. If retained for expert troubleshooting, show the security trade-off, current state, exact scope, reboot requirement, and explicit confirmation; never include it in Recommended.
- **Remove TdrDelay/TdrDdiDelay from the product.** Microsoft's documentation places these values in driver testing/debugging material. They alter GPU timeout/recovery behavior and are not a general fix for a crashing GPU driver.
- **MPO off:** keep only as a narrowly scoped troubleshooting workaround for a user who actually has an MPO-related flicker/black-box symptom. Do not describe it as an FPS boost.
- **HAGS on/off:** read state and offer a controlled A/B test only. Do not set a universal preferred value.
- **Transparency off, power throttling off, Widgets off, Edge startup boost off, consumer features off, background apps off:** these are broad preference/system behavior changes with workload- and Windows-build-dependent effects. Hide them from Recommended; prefer a read-only auditor or user-directed settings shortcut.
- **SysMain and DiagTrack service changes:** remove from the default gaming path. Never stop a service without snapshotting both its running state and startup configuration.
- **Fast Startup off / hibernation off:** these do not directly optimize an active game session. Move them to a clearly separate Windows maintenance area or remove them. Restore exact prior state; do not assume hibernation was enabled before.
- **HDD never sleeps:** no universal benefit; only consider after diagnostics show a repeatable disk spin-up stall. Never guess the original timeout.
- **High Performance plan:** optional, reversible A/B experiment only. Balanced/OEM plans can boost dynamically. Default should preserve the current plan.
- **Game DVR off:** make it a read-only check first. Let the user choose to change supported settings after explaining that this can disable capture features.
- **RAM trimming / standby purge:** manual troubleshooting only, default OFF. Do not present these as normal FPS optimization.

Do not add HPET/timer-resolution hacks, forced CPU affinity, core unparking packs, REALTIME priority, blanket service disabling, pagefile disabling, network registry latency packs, driver cleaners, security disabling, or automatic process killing.

## Updated implementation plan

**P0 — before new feature work**
1. Make main UI `asInvoker`; move only protected writes to one-shot elevation.
2. Add a durable active boost transaction journal and startup recovery.
3. Replace registry snapshots with exact typed/raw snapshots; fix Hibernation, Service, Disk, and Power-plan ownership.
4. Change rollback to per-operation conflict-aware restore.
5. Fix shared `St` mutation from workers; all UI state changes return to UI thread.
6. Fix game path storage/discovery; default heuristic fullscreen detection OFF.
7. Default broad system actions conservative; remove TDR and VBS performance claims/tweaks.
8. Make every native API, registry, service, powercfg, scheduled-task, and file operation return a checked status.
9. Add single-instance mutex and safe journal recovery.
10. Move Health and Scan operations off the UI thread.

**P1 — differentiating diagnostics**
1. Add sampler core: system CPU, memory available, commit, target working set/private commit, process CPU, process I/O.
2. Add PDH once-per-second counters for hard-page activity, disk latency/queue, per-core CPU and GPU counters where available.
3. Add 30–60 second bounded telemetry ring buffer + Mark Lag/Freeze hotkey.
4. Add structured event timeline around marked/ended sessions.
5. Add PresentMon as an optional frame-time capture component.
6. Add WER LocalDumps per-game option after exact registry snapshot/restore is reliable.
7. Add optional deep WPR/ETW capture with collision checks, bounded memory/file output, and export privacy controls.

**P2 — workflow and polish**
1. Per-game profiles with explicit full-path process selection.
2. Read-only Game Mode / Game Bar / windowed-game settings auditor.
3. Game-volume storage inspector and read-only driver/system fingerprint.
4. Read-only startup manager.
5. PZ heap helper safety and evidence-based recommendations.
6. Per-monitor DPI and multi-monitor detection support.

## Acceptance tests for Claude / Windows validation

Do not call the product ready because the source cross-compiles or Wine opens the window. Run a real Windows test matrix and record build hash, OS build, test result, and logs.

### Safety / recovery
- Existing registry values absent, DWORD, QWORD, SZ, EXPAND_SZ, and binary: apply + undo must restore byte-for-byte type/data.
- Services initially running, stopped, disabled, manual, automatic, and trigger-start: Boostopia must restore the prior configuration and running state.
- Power plan initially Balanced, High Performance, Power Saver, and custom/OEM; simulate `powercfg` failure and malformed output. No guessed restore.
- Disk idle setting query unavailable or malformed: operation must refuse to modify anything.
- User changes a setting while boost is active: Undo reports conflict and leaves the new value intact.
- Kill Boostopia after each individual boost mutation; restart the app; incomplete journal must recover safely.
- Kill the target game, reuse PIDs where practical, and verify that no unrelated process priority is changed.
- Stop Boostopia during an active session, force-close it, and simulate Windows restart/reboot recovery.
- Two simultaneous app launches: only one instance may own the journal/session.
- Standard user launches app; ordinary pages work without UAC; protected operations elevate individually.

### Detection / file safety
- Same basename in different folders; Unicode paths; long paths; comma in folder/file name; spaces; non-ASCII game title; symlink/junction; Steam/Epic/GOG library on another drive.
- Launcher starts a child game process; multiple configured games run simultaneously; game process is elevated or protected by anti-cheat.
- A fullscreen video, browser, OBS, remote desktop, emulator, and benchmark utility must not trigger a false auto-boost unless explicitly configured.
- Steam/Epic/GOG scan must show exact candidate paths and never silently use a size-only heuristic as a definitive match.
- PZ JSON write: terminate during write, external file update, missing token, malformed JSON, and changed path. Original file must remain recoverable.

### Diagnostics / overhead
- No game active: no PDH polling, no ETW, bounded idle process polling, no repeated subprocess spawning.
- Game active: verify one-second PDH cadence and sample consistency; counters missing/unsupported must render “unavailable,” not zero.
- Compare game performance with Boostopia closed versus passive monitoring enabled. Measure CPU overhead, memory footprint, frame-time P95/P99, and disk writes.
- Trigger lag capture; verify pre-trigger and post-trigger windows and event timestamps align.
- Run a known disk-I/O load, CPU-bound load, memory-pressure scenario, and GPU-bound workload; ensure the explanation identifies evidence, not just a single metric.
- Test on iGPU and dGPU, HDD and SSD, Windows 10 and supported Windows 11 builds, standard/admin user, single/multiple monitors, 100/125/150% DPI.
- WPR absent, WPR already active, PDH counter unavailable, Event Log access denied, and PresentMon unavailable must all degrade gracefully.
- Logs and exports must have bounded size, stable CSV/JSONL escaping, and default path redaction.

### Runtime/build requirements
- Cross-compile and run formatting/static checks, but also execute the program on real Windows.
- Verify all six tabs and all interactive actions; test mouse, keyboard, tray, window close/hide, startup, and exit.
- Run at least one 60–120 minute game session and inspect memory growth, timer drift, file/log growth, CPU usage, and restore correctness.
- Verify the binary hash in the handoff matches the tested release artifact.
- Sign the distributed executable or document a trusted release process and publish its hash. The inspected v0.5 PE is unsigned; an admin-required unsigned utility is harder for users to trust.

## Research sources added in this expansion

- Microsoft, `NtQuerySystemInformation` compatibility warning: https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation
- Microsoft, `AdjustTokenPrivileges` and `ERROR_NOT_ALL_ASSIGNED`: https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-adjusttokenprivileges
- Microsoft, working set and hard/soft faults: https://learn.microsoft.com/en-us/windows/win32/memory/working-set
- Microsoft, `EmptyWorkingSet`: https://learn.microsoft.com/en-us/windows/desktop/api/psapi/nf-psapi-emptyworkingset
- Microsoft, PDH is diagnostic-rate collection, not high-frequency profiling: https://learn.microsoft.com/en-us/windows/desktop/perfctrs/about-performance-counters
- Microsoft, WPR profile includes CPU scheduling, disk I/O, DPC, hard faults, interrupt, process/thread, and other events: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/recording-for-basic-system-diagnosis
- Microsoft, WPR circular memory/file mode: https://learn.microsoft.com/en-us/windows-hardware/test/wpt/logging-mode
- Microsoft, WER LocalDumps per application: https://learn.microsoft.com/en-us/windows/desktop/wer/collecting-user-mode-dumps
- Microsoft, event-log query API: https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtquery
- Microsoft, storage latency/counter guidance: https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-performance-problems-in-windows
- Microsoft, storage reset/retry event examples 129/153/157: https://learn.microsoft.com/en-us/troubleshoot/windows-server/backup-and-storage/troubleshoot-data-corruption-and-disk-errors
- Microsoft, unexpected shutdown Event 41: https://learn.microsoft.com/en-us/windows/client-management/troubleshoot-event-id-41-restart
- Microsoft, task scheduler run level: https://learn.microsoft.com/en-us/windows/win32/taskschd/taskschedulerschema-runlevel-principaltype-element
- Microsoft, Per-Monitor DPI support and WM_DPICHANGED: https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows
- Microsoft, GameDVR policy: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-ApplicationManagement
- Microsoft, current Windows 11 Gaming settings catalog: https://learn.microsoft.com/en-us/windows/apps/develop/settings/settings-windows-11
- Microsoft, `ReplaceFile` and file replacement: https://learn.microsoft.com/en-us/windows/win32/fileio/moving-and-replacing-files
- GameTechDev, PresentMon source and current metrics: https://github.com/GameTechDev/PresentMon

## Handoff instruction for the next Claude session

Start by re-reading the actual v0.5 source, not just this handoff. Treat the P0 list as release blockers. Do not add more registry toggles before the undo journal, privilege model, and crash recovery are correct. Once the P0 fixes pass native Windows tests, build the low-overhead sampler and user-triggered ring buffer; add PresentMon and WPR only as optional capture paths. Keep the main executable tiny, keep detailed capture opt-in, and make every diagnosis cite the exact samples/events that support it. Do not claim an FPS improvement without a repeatable A/B frame-time measurement.

## S1 lifecycle status (2026-12-17) - UNVERIFIED, NOT COMPILED
Implemented in source only: mutex classifier (`src/core/instance.rs`, 4 unit tests), X = orderly quit (option `o_traymin` keeps tray-hide), `Job::Shutdown` / `Res::ShutdownDone` handshake with 15 s bounded timeout, UAC prompt for admin-only restores left in the journal, `--restarted` waits up to 20 s for the old instance. `core/journal.rs` untouched.
Not done: S2 (`static mut` UI state), WM_ENDSESSION, mutex DACL. No toolchain was available, so no build or test has run. First action for the next developer: `cargo test --lib && cargo build --release`, fix compile errors, then run the manual shutdown/UAC/duplicate-launch checks.
