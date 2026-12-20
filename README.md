# Boostopia

Boostopia is a Windows (64-bit) tool for gamers. It watches your PC while a game runs, applies a few small, **temporary and reversible** tweaks, records what happened, and can tidy memory when Windows runs low. It does not edit game files, and it makes no promises about FPS.

This manual describes what the current version actually does. Things that are not built yet are listed under **Planned, not available**.

## 1. What Boostopia does

- Keeps a **Game Library** (games it knows about) and detects when one starts.
- Optionally **boosts** a game while it runs (power plan, priorities, and similar - see section 6) and **restores** everything afterwards.
- **Live Session** and **Black Box** show and record how your PC behaved during a game session.
- **Pulse** explains each reading, including *why* a number is unavailable instead of showing a fake 0.
- **PC & Hardware** reports available memory-module, firmware, platform-security and physical-disk facts; unsupported provider fields remain unknown. It does not infer memory-channel topology or a universal anti-cheat compatibility result.
- **Smart Auto-Clean** can free memory automatically when pressure stays high.
- A **Change Journal** records system changes so they can be undone.

Pages: Overview, PC & Hardware, Game Library, Live Session, Tweaks, Startup & Apps, Maintenance, Diagnostics, Change Journal, Appearance, Settings.

## 2. Installation and first launch

Boostopia is distributed as a portable Windows x64 package (`boostopia.exe` plus the files that come with it). There is no installer step described in this repository. Unzip it to a folder you control and run `boostopia.exe`. Keep the bundled DLL next to the exe.

Your data lives in `%LOCALAPPDATA%\\Boostopia`. Windows may show a SmartScreen warning for an unsigned program; only run packages you built or downloaded from your own repository's build.

## 3. Game Library and launcher detection

Open **Game Library**. **Scan libraries** looks for installed games locally:

- **Steam** - from your Steam library manifests on disk.
- **Epic Games** - from the Epic launcher's local manifests.
- **GOG** - from GOG entries in the Windows registry.

No Boostopia account or launcher login is needed; scanning only reads local files. For safety, **you confirm the exact `.exe`** before a game is added, so Boostopia never guesses which program is the game. Each entry remembers where it came from (a source tag such as `steam`, `epic`, `gog`, `manual` or `running`).

Older entries that only have a program name (no full path) are marked "name only - re-add with the exact .exe for safe matching". Re-adding gives safer matching.

The Game Library uses a launcher-style layout with a horizontally paged shelf of your own registered games. Select a game to see its existing per-game Auto-Boost and tuning controls. **Choose cover** imports a local BMP image into `%LOCALAPPDATA%\Boostopia\artwork`; covers are cached during the session and are not downloaded. Manual cover import still accepts BMP files (maximum file size 25 MB). Steam-tagged games can also display locally cached App-ID portrait/header/hero JPEG or PNG artwork through Windows Imaging Component. No artwork is downloaded.

**Launch game** starts the registered executable directly using its install folder as the working directory. Some store-managed games require Steam, Epic Games or GOG to be running, or must be launched through the original store client; use that client if direct launch does not work. This is not a store-protocol launcher.

## 4. Adding offline games

If a game is not found (non-launcher, offline, portable), add its `.exe` manually, or start the game and press **Pick running...** to choose it from running programs. If **Suggest unknown fullscreen apps as games** is on (Settings), Boostopia may *ask* whether a fullscreen app is a game; it never adds one silently.

## 5. Global and per-game Auto-Boost

There are two separate switches:

1. **Global Auto-Boost** (on by default): when on, Boostopia starts a boost when a listed game starts.
2. **Per-game "Auto-boost this game"**: lets you exclude a single game. A newly added game has it on. With either switch off, nothing starts automatically; you can still press **Boost now**.

Setting **Auto-boost only when the game is in front** (Settings) waits until the game window is focused.

## 6. What Boost actually changes

Per-game and global options, all off or optional unless you enable them:

- **High-performance power plan** while the game runs (restored afterwards, only if you did not change it yourself).
- **Game at Above Normal priority** (an experiment; never High or Realtime). Compare with it off.
- **Lower browser/launcher priority** while gaming.
- **Pause Windows Search** while gaming (needs Privileged mode; restarted only if it was running).
- **Offer to close browsers**: a polite request only, never automatic.
- **Save crash dumps** (Windows Error Reporting): mini dumps, up to 3, in your Boostopia folder. Asks for admin.

Boostopia does not change thresholds in your game, edit game files, or claim a specific FPS gain.

## 7. Restore normal and reversible changes

**Restore normal** ends the boost and puts temporary changes back. Changes are identity-checked, so only the process Boostopia boosted is touched. Every system change is written to the **Change Journal** before it happens, and **Undo everything** restores a value only if it still holds what Boostopia wrote.

When you press **Restore normal** while a game is running, Boostopia holds back automatic boosting for that exact process (PID plus process creation time). Holds are saved locally, so restarting Boostopia does not immediately re-boost a still-running process. Each restored process has its own hold; a separate process using the same executable is treated independently. Your global and per-game Auto-Boost settings remain enabled. Once the held process exits (or its PID is reused), the hold is removed and a later launch can be boosted normally. An explicit **Boost now** request clears the matching hold only after that process successfully starts a new boost.

If you close Boostopia with the window's X button and "Close button minimizes to tray" is off, it restores temporary changes and quits. If a Windows permission prompt for the restore is declined, remaining entries stay in the journal so you can undo them later.

## 8. Live Session and Black Box

While a game session runs, Boostopia samples your PC about once per second (CPU, memory, commit, disk, GPU where Windows provides them). If **Record a session CSV while gaming** is on, each session is saved locally in `%LOCALAPPDATA%\\Boostopia\\sessions` as a CSV time series plus a versioned JSON evidence sidecar (the last 30 session bundles are kept). JSON includes a run fingerprint and hardware/profile context; it omits the full executable path. The fingerprint uses the executable basename, file size and last-modified time as build hints, not a cryptographic content hash. Press **Ctrl+Alt+B** to mark a lag moment (a setting lets you turn this hotkey off). Afterwards a summary line shows lowest available RAM and peak commit.

## 9. Pulse and measurement quality

Some Windows counters are not always available (for example before the first sample, or without access). Pulse shows **n/a with a reason** ("Why n/a"), never a made-up zero; a real 0 is shown as 0. If too many readings are missing, diagnostics report "Insufficient sensor data" rather than guessing. Pulse currently measures and explains; it does **not** estimate FPS or tune anything automatically.

## 10. Smart Auto-Clean: Gentle and Gamer

Auto-Clean is **off by default**. Windows already manages memory well; enable it only if you see low-memory stutter. A pressure trigger must hold for a sustain time before anything runs, then a cooldown applies.

| | Gentle | Gamer |
|---|---|---|
| Available RAM below | 1200 MB | 1500 MB |
| Commit charge at or above | 90% | 90% |
| Standby cache | off | at least 1024 MB **and** free below 1024 MB |
| Must hold for | 30 s | 15 s |
| Cooldown | 15 min | 5 min |
| Games | paused while a game runs | runs only while a game is active; can also run when a game closes |

Standby purge needs **Privileged mode**. Extra steps (trimming working sets, temp files, recycle bin, DNS cache) are off unless you turn them on. You can also set a timer, add excluded programs, and press **Run now**.

The status line tells you the state: Off; Cleaning now; **Waiting for sensor data: ...** (it names the missing readings for triggers you enabled); Paused while gaming; waiting for sustained pressure; cooldown; or "all enabled pressure triggers have data and are quiet". Missing data never counts as "quiet" and never as zero.

## 11. Project Zomboid memory configuration

For Project Zomboid, Game Library offers **Maximum Java heap (-Xmx)**. Only the `-Xmx` value in the game's launch configuration is edited, after making a backup and writing a journal entry. A safe ceiling is shown for your PC (it keeps RAM for Windows and Java's own memory); the option is unavailable if there is not enough RAM to raise it safely. Raise it only if you actually run out of memory in the game.

## 12. Permissions and Privileged mode

Boostopia runs without admin rights by default (optionally hidden in the tray at startup). **Privileged mode** starts Boostopia with administrator rights at Windows startup without a prompt each time. It is needed for automatic standby purge and for pausing Windows Search. Some actions (like crash dumps) still ask for admin permission when used. You can use Boostopia without Privileged mode; those features are simply unavailable.

## 13. Privacy and local data handling

Settings, the journal, logs, session CSVs and JSON evidence sidecars are stored locally in `%LOCALAPPDATA%\\Boostopia`. Library scanning and platform inventory read local Windows data only. This version contains no networking code, no accounts, no telemetry upload and no AI features. Deleting that folder removes Boostopia's data (undo changes first).

## 14. Troubleshooting

- **Game not detected:** re-add it with its exact `.exe`; check the per-game and global Auto-Boost switches; if "only when in front" is on, click into the game.
- **Want to boost again before closing the game?** Use the explicit **Boost now** button; it overrides the temporary Restore hold.
- **"Waiting for sensor data":** Windows did not return that reading; it should recover. If it never does for standby/free memory, try Privileged mode and report it.
- **Standby purge or Search pause does nothing:** needs Privileged mode.
- **Something looks wrong after a crash:** open **Change Journal** and use **Undo everything**.

## 15. Known limitations

- Windows 64-bit only. Native Windows behavior has been verified only partly; treat results as experimental.
- Detection depends on the exact `.exe`; launchers other than Steam, Epic and GOG need manual adding. Bulk import is not available.
- Per-game tuning exists only for the options listed in section 6 and the Project Zomboid heap setting.
- **Limitations:** memory channel topology is not inferred; platform security facts are not a per-game anti-cheat compatibility verdict; physical-disk health depends on the Windows storage provider.
- **Planned, not available:** library search and filtering, richer frame-time analysis, FPS estimation, hardware recommendations and controlled A/B experiment results.
