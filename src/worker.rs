//! The single serialized worker thread. Owns the journal. Every state-changing or slow operation
//! runs here, in order; results go back to the UI thread as owned messages (no shared mutable state).
use crate::exec::{self, Cmd, StartItem, TwView};
use crate::win::*;
use boostopia::core::autoclean::{self, Plan, Standby, TrimCtx};
use boostopia::core::cleanup;
use boostopia::core::diag::{self, Sample};
use boostopia::core::journal::*;
use boostopia::core::parse::{self, csv, csv_row};
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

pub const WM_RES: u32 = 0x400 + 10;
pub static HWND_UI: AtomicIsize = AtomicIsize::new(0);
static TX: Mutex<Option<Sender<Job>>> = Mutex::new(None);

pub struct BoostReq { pub pid: u32, pub created: u64, pub path: String, pub above_normal: bool, pub high_perf: bool, pub lower_bg: bool, pub pause_search: bool, pub game_tree: Vec<u32> }
pub struct IncidentReq { pub samples: Vec<Sample>, pub game: String, pub mark_unix: i64, pub context: Option<boostopia::core::evidence::SessionContext> }

pub enum Job {
    Init,
    Cmds(Vec<Cmd>),
    Refresh,
    BoostStart(BoostReq),
    BoostStop,
    AutoClean { plan: Plan, game_tree: Vec<u32>, fg: u32, excl: Vec<String>, manual: bool },
    ScanGames,
    CleanPreview,
    StartupList,
    Events { sessions: Vec<(i64, i64, String)> },
    SysInfo { game_paths: Vec<String> },
    Incident(IncidentReq),
    SessionAppend { path: String, text: String },
    EvidenceWrite { path: String, content: String },
    SessionEnd { row: Vec<String> },
    Export { status: String },
    PresentMon { path: String, slot: usize },
    /// Orderly shutdown: restore the temporary "boost" group. `elevate` = also run admin-only restores through the UAC helper.
    Shutdown { elevate: bool },
}

#[derive(Clone, Debug, Default)]
pub struct JView { pub active: usize, pub conflicts: usize, pub rows: Vec<(String, String, bool)>, pub groups: Vec<String> }
#[derive(Clone, Debug)]
pub struct Cand {
    pub name: String,
    pub source: String,
    pub paths: Vec<String>,
    /// Installed folder used only to seed the user's explicit EXE picker when discovery
    /// cannot safely identify an executable automatically.
    pub install_dir: String,
}
#[derive(Clone, Debug)]
pub struct Ev { pub t: i64, pub level: u8, pub title: String, pub detail: String, pub during: String, pub kind: &'static str }
#[derive(Clone, Debug, Default)]
pub struct Check { pub label: String, pub state: String, pub note: String, pub uri: String, pub warn: bool }
#[derive(Clone, Debug, Default)]
pub struct Drive { pub letter: char, pub free: u64, pub total: u64, pub seek: Option<bool>, pub holds: Vec<String>, pub pagefile: bool }
#[derive(Clone, Debug, Default)]
pub struct MemoryModule {
    pub locator: String, pub manufacturer: String, pub part_number: String,
    pub capacity_bytes: Option<u64>, pub configured_mhz: Option<u32>, pub smbios_type: Option<u32>,
    pub form_factor: Option<u32>, pub rank: Option<u32>,
}
#[derive(Clone, Debug, Default)]
pub struct SecurityFacts {
    pub secure_boot: Option<bool>, pub tpm_present: Option<bool>, pub tpm_enabled: Option<bool>,
    pub tpm_activated: Option<bool>, pub tpm_version: String, pub tpm_manufacturer_version: String,
    /// 0 = disabled, 1 = enabled but not running, 2 = running (Windows DeviceGuard status).
    pub vbs_status: Option<u32>,
    pub security_services_configured: Vec<u32>, pub security_services_running: Vec<u32>,
}
#[derive(Clone, Debug, Default)]
pub struct PhysicalDisk {
    pub health: String, pub operational: String, pub media_type: String, pub size_bytes: Option<u64>,
}
#[derive(Clone, Debug, Default)]
pub struct FirmwareFacts {
    pub bios_vendor: String, pub bios_version: String, pub bios_date: String,
    pub system_manufacturer: String, pub system_model: String,
}
#[derive(Clone, Debug, Default)]
pub struct SysInfo {
    pub os: String, pub cpu: String, pub ram: String, pub gpus: Vec<String>, pub display: String, pub plan: String,
    pub checks: Vec<Check>, pub drives: Vec<Drive>, pub pagefile: String, pub commit: String, pub advice: Vec<String>,
    pub memory_modules: Vec<MemoryModule>, pub security: SecurityFacts, pub physical_disks: Vec<PhysicalDisk>,
    pub firmware: FirmwareFacts,
}
#[derive(Clone, Debug, Default)]
pub struct AcRecord { pub when: String, pub trigger: String, pub result: String, pub gain_mb: Option<i64>, pub trigger_kind: Option<autoclean::Trigger> }

pub enum Res {
    Status(String),
    Popup(String),
    Journal(JView),
    Tweaks(Vec<TwView>),
    Task(u32),
    Boost(Vec<String>),
    AutoClean(AcRecord),
    Games(Vec<Cand>),
    Clean(Vec<(String, u64, u64)>),
    CleanDone(String),
    Startup(Vec<StartItem>),
    Events(Vec<Ev>, String),
    Sys(SysInfo),
    Incident { findings: Vec<diag::Finding>, path: String, events: Vec<String> },
    Exported(String),
    Frames { slot: usize, res: Result<(diag::FrameStats, String), String> },
    Elevated(bool),
    /// `remaining` = boost-group journal entries still present (kept in the journal, NOT restored).
    ShutdownDone { remaining: usize, elevate: bool },
}

pub fn spawn() {
    let (tx, rx) = channel::<Job>();
    *TX.lock().unwrap() = Some(tx);
    std::thread::spawn(move || {
        let mut j = Journal::default();
        let mut closing = false;
        while let Ok(job) = rx.recv() {
            // once shutdown has started, accept no new state-changing work (only another Shutdown phase)
            if closing && !matches!(job, Job::Shutdown { .. }) { continue; }
            if matches!(job, Job::Shutdown { .. }) { closing = true; }
            handle(&mut j, job);
        }
    });
}
pub fn post(job: Job) { if let Some(tx) = TX.lock().unwrap().as_ref() { let _ = tx.send(job); } }
fn send(r: Res) {
    let hw = HWND_UI.load(Ordering::SeqCst);
    if hw == 0 { return; }
    let p = Box::into_raw(Box::new(r));
    unsafe { if windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hw, WM_RES, 0, p as isize) == 0 { drop(Box::from_raw(p)); } }
}

fn jview(j: &Journal) -> JView {
    let mut v = JView { active: j.entries.iter().filter(|e| e.state != State::Conflict).count(), conflicts: j.entries.iter().filter(|e| e.state == State::Conflict).count(), groups: j.groups(), ..Default::default() };
    for e in j.undo_order(None).iter().take(60) { v.rows.push((e.group.clone(), parse::redact(&e.op.describe(), &user_name()), e.state == State::Conflict)); }
    v
}
fn refresh(j: &Journal) { send(Res::Journal(jview(j))); send(Res::Tweaks(exec::tweak_states(j))); }

/// Runs commands, batching the ones that need admin into ONE elevated helper call.
fn run_cmds(j: &mut Journal, cmds: &[Cmd]) -> Vec<Result<String, String>> {
    let elevated = is_elevated();
    let mut res: Vec<Option<Result<String, String>>> = vec![None; cmds.len()];
    let mut admin: Vec<(usize, Cmd)> = vec![];
    for (i, c) in cmds.iter().enumerate() {
        if elevated || !c.needs_admin(j) { res[i] = Some(exec::exec(j, c)); } else { admin.push((i, c.clone())); }
    }
    if !admin.is_empty() {
        let list: Vec<Cmd> = admin.iter().map(|x| x.1.clone()).collect();
        for ((i, _), r) in admin.iter().zip(exec::run_helper(j, &list)) { res[*i] = Some(r); }
    }
    res.into_iter().map(|r| r.unwrap_or(Err("not run".into()))).collect()
}

fn handle(j: &mut Journal, job: Job) {
    match job {
        Job::Init => {
            *j = exec::load_journal();
            if j.bad_lines > 0 { log(&format!("journal: {} unreadable line(s) ignored", j.bad_lines)); }
            let mut notes = vec![];
            let k = data_dir() + "\\migrated-v05";
            if fs::metadata(&k).is_err() {
                if let Some(m) = exec::migrate_v05(j) { notes.push(m); }
                let _ = fs::write(&k, "1");
            }
            let p = exec::resolve_pendings(j);
            if p > 0 { notes.push(format!("Checked {} change(s) interrupted by a crash or power loss.", p)); }
            if j.has_group("boost") {
                let s = exec::undo(j, Some("boost"));
                notes.push(format!("Recovered an unfinished game boost (Boostopia was closed or crashed): {}", s.text()));
            }
            send(Res::Elevated(is_elevated()));
            refresh(j);
            send(Res::Task(exec::task_state()));
            if !notes.is_empty() { let m = notes.join("\n"); log(&m); send(Res::Popup(m)); }
        }
        Job::Refresh => refresh(j),
        Job::Cmds(cmds) => {
            let is_clean = cmds.iter().any(|c| matches!(c, Cmd::Clean { .. }));
            let task = cmds.iter().any(|c| matches!(c, Cmd::Task { .. }));
            let res = run_cmds(j, &cmds);
            let text: Vec<String> = res.iter().map(|r| match r { Ok(m) => m.clone(), Err(e) => format!("Not done: {}", e) }).collect();
            let msg = text.join("\n");
            if is_clean { send(Res::CleanDone(msg.clone())); post(Job::CleanPreview); }
            if task { send(Res::Task(exec::task_state())); }
            if cmds.iter().any(|c| matches!(c, Cmd::Startup { .. })) { send(Res::Startup(exec::startup_items(j))); }
            let popup = cmds.iter().any(|c| matches!(c, Cmd::UndoAll | Cmd::RestorePoint | Cmd::Purge { .. })) || res.iter().any(|r| r.is_err());
            if popup { send(Res::Popup(msg)); } else { send(Res::Status(msg)); }
            refresh(j);
        }
        Job::BoostStart(b) => {
            let mut lines = vec![];
            let g = "boost";
            if b.high_perf {
                match scheme_active() {
                    None => lines.push("Power plan: not changed (could not read the current plan)".into()),
                    Some(cur) if cur == SCHEME_HIGH => lines.push("Power plan: already High performance".into()),
                    Some(cur) => {
                        let id = j.begin(g, Op::Scheme { before: cur, after: SCHEME_HIGH.into() }, unix_now() as u64);
                        let _ = exec::save_journal(j);
                        match scheme_set(SCHEME_HIGH) { Ok(()) if scheme_active().as_deref() == Some(SCHEME_HIGH) => { j.set_state(id, State::Applied); lines.push("Power plan: High performance (restored after)".into()); } r => { j.remove(id); lines.push(format!("Power plan: failed ({})", r.err().unwrap_or_else(|| "did not switch".into()))); } }
                    }
                }
            }
            if b.above_normal { if boost_prio(j, b.pid, 0x8000) { lines.push("Game priority: Above normal (experiment)".into()); } }
            if b.lower_bg {
                let mut n = 0;
                for p in procs() {
                    if b.game_tree.contains(&p.pid) || !crate::BG_LOWER.contains(&p.name.as_str()) { continue; }
                    if boost_prio(j, p.pid, 0x4000) { n += 1; }
                }
                lines.push(format!("Lowered priority of {} browser/launcher process(es)", n));
            }
            if b.pause_search {
                if !is_elevated() { lines.push("Windows Search: left running (needs Privileged mode)".into()); }
                else if let Ok(cur) = svc_get("WSearch") {
                    if cur.running {
                        let after = SvcState { running: false, ..cur };
                        let id = j.begin(g, Op::Svc { name: "WSearch".into(), before: cur, after }, unix_now() as u64);
                        let _ = exec::save_journal(j);
                        match svc_stop("WSearch") { Ok(()) => { j.set_state(id, State::Applied); lines.push("Windows Search: paused".into()); } Err(e) => { j.remove(id); lines.push(format!("Windows Search: {}", e)); } }
                    }
                }
            }
            let _ = exec::save_journal(j);
            log(&format!("boost start {}: {}", b.path, lines.join("; ")));
            send(Res::Boost(lines));
            refresh(j);
        }
        Job::BoostStop => {
            if j.has_group("boost") { let s = exec::undo(j, Some("boost")); log(&format!("boost stop: {}", s.text())); send(Res::Status(format!("Boost ended - {}", s.text()))); }
            refresh(j);
        }
        Job::AutoClean { plan, game_tree, fg, excl, manual } => {
            let avail = || mem_status().map(|m| (m.avail / 1048576) as i64);
            let a0 = avail();
            let mut parts: Vec<String> = vec![];
            if plan.standby != Standby::Off {
                let full = plan.standby == Standby::Full;
                if is_elevated() { match purge_standby(!full) { Ok(()) => parts.push(format!("standby purge ({}) ok", if full { "full" } else { "low priority" })), Err(e) => parts.push(format!("standby purge: {}", e)) } }
                else if manual { for r in run_cmds(j, &[Cmd::Purge { full }]) { parts.push(match r { Ok(_) => "standby purge ok".into(), Err(e) => format!("standby purge: {}", e) }); } }
                else { parts.push("standby purge skipped (needs Privileged mode)".into()); }
            }
            if plan.trim {
                let ctx = TrimCtx { foreground: fg, game_tree: &game_tree, user_excl: &excl };
                let (mut n, mut ws) = (0u32, 0u64);
                for p in procs() {
                    if !autoclean::trim_allowed(p.pid, &p.name, &ctx) { continue; }
                    if proc_mem(p.pid).map(|m| m.ws < 150 * 1048576).unwrap_or(true) { continue; }
                    if let Some((b, a)) = trim_pid(p.pid) { n += 1; ws += b.saturating_sub(a); }
                }
                parts.push(format!("trimmed {} app(s), working sets -{} MB (pages may fault back in)", n, ws / 1048576));
            }
            if plan.temp {
                let mut cats = vec!["utemp".to_string()];
                if is_elevated() { cats.push("wtemp".into()); }
                match exec::clean(&cats) { Ok(m) => parts.push(m.split('.').next().unwrap_or("").to_lowercase()), Err(e) => parts.push(format!("temp: {}", e)) }
            }
            if plan.bin { let b = recycle_bin().map(|x| x.0).unwrap_or(0); match empty_recycle_bin() { Ok(()) => parts.push(format!("recycle bin emptied ({})", cleanup::fmt_bytes(b))), Err(e) => parts.push(format!("recycle bin: {}", e)) } }
            if plan.dns { parts.push(match flush_dns() { Ok(()) => "DNS cache flushed".into(), Err(e) => format!("DNS: {}", e) }); }
            std::thread::sleep(std::time::Duration::from_millis(400));
            let a1 = avail();
            let rec = AcRecord { when: stamp(), trigger: format!("{} ({})", plan.trigger.name(), plan.reason), result: format!("{}. Available RAM {} -> {}.", parts.join("; "), diag::fmt_mb(a0.map(|x| x.max(0) as u64)), diag::fmt_mb(a1.map(|x| x.max(0) as u64))), gain_mb: a0.zip(a1).map(|(x, y)| y - x), trigger_kind: Some(plan.trigger) };
            let path = data_dir() + "\\autoclean.csv";
            let new = fs::metadata(&path).is_err();
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
                if new { let _ = writeln!(f, "time,trigger,result,avail_gain_mb"); }
                let _ = writeln!(f, "{}", csv_row(&[rec.when.clone(), rec.trigger.clone(), rec.result.clone(), rec.gain_mb.map(|g| g.to_string()).unwrap_or_default()]));
            }
            log(&format!("auto-clean: {} -> {}", rec.trigger, rec.result));
            send(Res::AutoClean(rec));
        }
        Job::ScanGames => send(Res::Games(scan_games())),
        Job::CleanPreview => send(Res::Clean(exec::clean_preview())),
        Job::StartupList => send(Res::Startup(exec::startup_items(j))),
        Job::Events { sessions } => { let (v, note) = events(&sessions); send(Res::Events(v, note)); }
        Job::SysInfo { game_paths } => send(Res::Sys(sysinfo(&game_paths))),
        Job::Incident(r) => incident(r),
        Job::SessionAppend { path, text } => { if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) { let _ = f.write_all(text.as_bytes()); } }
        Job::EvidenceWrite { path, content } => { if let Err(e) = fs::write(&path, content.as_bytes()) { log(&format!("evidence export failed for {}: {}", path, e)); } else { log(&format!("evidence export saved {}", path)); } }
        Job::SessionEnd { row } => {
            let dir = data_dir();
            let idx = format!("{}\\sessions.csv", dir);
            let new = fs::metadata(&idx).is_err();
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&idx) {
                if new { let _ = writeln!(f, "session_id,start_utc,end_utc,game,minutes,samples,cpu_avg,game_cpu_p95,avail_p5_mb,commit_peak_pct,private_peak_mb,ws_peak_mb,page_reads_p95,disk_ms_p95,gpu_avg,file"); }
                let _ = writeln!(f, "{}", csv_row(&row));
            }
            rotate(&format!("{}\\sessions", dir), 30);
        }
        Job::Export { status } => send(Res::Exported(export(j, &status))),
        Job::Shutdown { elevate } => {
            if j.has_group("boost") {
                if elevate {
                    let r = run_cmds(j, &[Cmd::UndoGroup("boost".to_string())]);
                    log(&format!("shutdown restore (UAC helper): {}", r.iter().map(|x| match x { Ok(m) => m.clone(), Err(e) => format!("not done: {}", e) }).collect::<Vec<_>>().join("; ")));
                } else {
                    let s = exec::undo(j, Some("boost"));
                    log(&format!("shutdown restore: {}", s.text()));
                }
            }
            let remaining = j.entries.iter().filter(|e| e.group == "boost").count();
            if remaining > 0 { log(&format!("shutdown: {} boost entr(ies) kept in the journal for later recovery", remaining)); }
            let _ = exec::save_journal(j);
            send(Res::ShutdownDone { remaining, elevate });
        }
        Job::PresentMon { path, slot } => {
            let r = fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| parse::presentmon_frametimes(&t)).and_then(|v| diag::frame_stats(&v).ok_or_else(|| "not enough frames".to_string()));
            let name = path.rsplit('\\').next().unwrap_or(&path).to_string();
            send(Res::Frames { slot, res: r.map(|s| (s, name)) });
        }
    }
}

/// Journals and applies a priority change for one process (identity = pid + creation time + path).
fn boost_prio(j: &mut Journal, pid: u32, want: u32) -> bool {
    let (Some(cur), Some((created, _)), Some(path)) = (prio_get(pid), proc_times(pid), proc_path(pid)) else { return false };
    if cur != 0x20 { return false; }
    let id = j.begin("boost", Op::Prio { pid, created, path, before: cur, after: want }, unix_now() as u64);
    let _ = exec::save_journal(j);
    if prio_set(pid, want) && prio_get(pid) == Some(want) { j.set_state(id, State::Applied); true } else { j.remove(id); false }
}

fn rotate(dir: &str, keep: usize) {
    // CSV/JSON/TXT files sharing one stem form a single session or incident bundle.
    // Retention counts bundles, not individual files, so adding a sidecar does not
    // silently halve the number of sessions retained.
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut bundles: std::collections::HashMap<String, (std::time::SystemTime, Vec<std::path::PathBuf>)> = std::collections::HashMap::new();
    for entry in rd.flatten() {
        let Ok(metadata) = entry.metadata() else { continue };
        if !metadata.is_file() { continue; }
        let Ok(modified) = metadata.modified() else { continue };
        let path = entry.path();
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let bundle = bundles.entry(stem).or_insert_with(|| (modified, Vec::new()));
        if modified > bundle.0 { bundle.0 = modified; }
        bundle.1.push(path);
    }
    if bundles.len() <= keep { return; }
    let mut ordered: Vec<_> = bundles.into_values().collect();
    ordered.sort_by_key(|bundle| bundle.0);
    for (_, files) in ordered.iter().take(ordered.len() - keep) {
        for path in files { let _ = fs::remove_file(path); }
    }
}

// ---------------- game library scan: exact paths, candidates for the user to confirm ----------------
fn candidates(dir: &str, inst: &str) -> Vec<String> {
    let mut found: Vec<(i64, String)> = vec![];
    let mut stack = vec![(dir.to_string(), 0)];
    let mut seen = 0;
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 3000 { break; }
            let Ok(md) = e.metadata() else { continue };
            let n = e.file_name().to_string_lossy().to_lowercase();
            if md.is_dir() { if depth < 4 && !n.contains("redist") && !n.starts_with('_') && !n.contains("directx") && !n.contains("vcredist") { stack.push((e.path().to_string_lossy().to_string(), depth + 1)); } }
            else if n.ends_with(".exe") {
                let full = e.path().to_string_lossy().to_string();
                let rel = full.get(dir.len()..).unwrap_or(&full).trim_start_matches('\\').to_string();
                let s = parse::exe_score(&rel, md.len(), inst);
                if s >= 0 { found.push((s, full)); }
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(4).map(|x| x.1).collect()
}
fn scan_games() -> Vec<Cand> {
    let mut out: Vec<Cand> = vec![];
    let roots = steam_library_roots();
    let mut manifests_seen = 0usize;
    let mut installed_games = 0usize;
    let mut exe_candidates = 0usize;
    let mut games_needing_selection = 0usize;

    // Each returned path is a Steam root or a configured Steam library root.
    // Check every steamapps folder rather than assuming the HKCU default location.
    for root in &roots {
        let steamapps = root.join("steamapps");
        let Ok(rd) = fs::read_dir(&steamapps) else { continue };
        for entry in rd.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !(file_name.starts_with("appmanifest_") && file_name.ends_with(".acf")) {
                continue;
            }
            manifests_seen += 1;
            let Ok(contents) = fs::read_to_string(entry.path()) else { continue };
            let Some((id, name, installdir)) = parse::appmanifest(&contents) else { continue };
            let install_path = steamapps.join("common").join(&installdir);
            if !install_path.is_dir() { continue; }

            installed_games += 1;
            let install_dir = install_path.to_string_lossy().into_owned();
            let paths = candidates(&install_dir, &installdir);
            if paths.is_empty() {
                games_needing_selection += 1;
            } else {
                exe_candidates += paths.len();
            }
            let source = format!("steam:{}", id);
            if !out.iter().any(|game| game.source.eq_ignore_ascii_case(&source)) {
                out.push(Cand { name, source, paths, install_dir });
            }
        }
    }

    log(&format!(
        "Steam scan: roots={} [{}], appmanifest files={}, installed games={}, EXE candidates={}, games needing EXE selection={}",
        roots.len(),
        roots.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("; "),
        manifests_seen,
        installed_games,
        exe_candidates,
        games_needing_selection
    ));

    let epic_dir = std::path::PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if let Ok(rd) = fs::read_dir(epic_dir) {
        for entry in rd.flatten() {
            if let Some((name, path, id)) = fs::read_to_string(entry.path())
                .ok()
                .and_then(|text| parse::epic_manifest(&text))
            {
                let install_dir = std::path::Path::new(&path)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                out.push(Cand { name, source: format!("epic:{}", id), paths: vec![path], install_dir });
            }
        }
    }

    let gog_key = "SOFTWARE\\WOW6432Node\\GOG.com\\Games";
    for key in reg_subkeys(true, gog_key) {
        let registry_path = format!("{}\\{}", gog_key, key);
        if let (Some(name), Some(exe)) = (
            reg_text(true, &registry_path, "gameName"),
            reg_text(true, &registry_path, "exe"),
        ) {
            let full = if exe.contains('\\') {
                exe
            } else {
                format!(
                    "{}\\{}",
                    reg_text(true, &registry_path, "path").unwrap_or_default().trim_end_matches('\\'),
                    exe
                )
            };
            if let Some((install_dir, _)) = full.rsplit_once('\\') {
                let install_dir = install_dir.to_string();
                out.push(Cand {
                    name,
                    source: format!("gog:{}", key),
                    paths: vec![full],
                    install_dir,
                });
            }
        }
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

// ---------------- Crash / Freeze Center ----------------
fn hex32(s: &str) -> String { s.parse::<u64>().map(|v| format!("0x{:X}", v)).unwrap_or_else(|_| s.to_string()) }
fn first_data(x: &str) -> String { x.split("<Data>").nth(1).and_then(|r| r.split('<').next()).map(parse::xml_unescape).unwrap_or_default() }
fn events(sessions: &[(i64, i64, String)]) -> (Vec<Ev>, String) {
    let days = 14u64;
    let tw = format!("TimeCreated[timediff(@SystemTime) <= {}]", days * 86_400_000);
    let sysq = format!("*[System[(Provider[@Name='Microsoft-Windows-WHEA-Logger'] or EventID=7 or EventID=11 or EventID=15 or EventID=41 or EventID=46 or EventID=51 or EventID=55 or EventID=98 or EventID=129 or EventID=153 or EventID=157 or EventID=4101 or EventID=6008 or EventID=1074 or EventID=1001) and {}]]", tw);
    let appq = format!("*[System[(EventID=1000 or EventID=1001 or EventID=1002) and {}]]", tw);
    let mut notes = vec![];
    let mut raw: Vec<String> = vec![];
    match query_events("System", &sysq, 300) { Ok(v) => raw.extend(v), Err(e) => notes.push(format!("System log: {}", e)) }
    match query_events("Application", &appq, 300) { Ok(v) => raw.extend(v), Err(e) => notes.push(format!("Application log: {}", e)) }
    let mut out: Vec<Ev> = vec![];
    for x in &raw {
        let id: u32 = parse::xml_tag(x, "EventID").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let prov = parse::xml_attr(x, "Provider", "Name").unwrap_or_default();
        let t = parse::xml_attr(x, "TimeCreated", "SystemTime").and_then(|s| parse::iso_to_unix(&s)).unwrap_or(0);
        let lvl: u8 = parse::xml_tag(x, "Level").and_then(|s| s.trim().parse().ok()).unwrap_or(4);
        let d = |n: &str| parse::event_data(x, n).unwrap_or_default();
        let (kind, level, title, detail): (&'static str, u8, String, String) = match (prov.as_str(), id) {
            ("Microsoft-Windows-Kernel-Power", 41) => {
                let parse_u32 = |value: String| value.trim().parse::<u32>().ok()
                    .or_else(|| value.trim().strip_prefix("0x").and_then(|v| u32::from_str_radix(v, 16).ok()));
                let parse_u64 = |value: String| value.trim().parse::<u64>().ok()
                    .or_else(|| value.trim().strip_prefix("0x").and_then(|v| u64::from_str_radix(v, 16).ok()));
                let classification = boostopia::core::reliability::classify_kernel_power_41(
                    parse_u32(d("BugcheckCode")),
                    parse_u64(d("PowerButtonTimestamp")),
                );
                let detail = match classification {
                    boostopia::core::reliability::KernelPower41::Bugcheck { code } =>
                        format!("Windows recorded bugcheck {} ({}). Parameter 1: {}. Check the matching minidump in C:\\Windows\\Minidump.", format!("0x{:X}", code), code, d("BugcheckParameter1")),
                    boostopia::core::reliability::KernelPower41::PowerButtonHoldRecorded =>
                        "Windows recorded a non-zero PowerButtonTimestamp, a documented pattern for a long power-button hold. This is evidence of a forced power-button shutdown, not proof of why the PC became unresponsive.".into(),
                    boostopia::core::reliability::KernelPower41::UnclassifiedAbruptRestart =>
                        "Windows recorded an unexpected restart, but both BugcheckCode and PowerButtonTimestamp are zero. The cause is unclassified: power interruption, hard hang, forced shutdown while disk writes were blocked, or a dump that could not be recorded remain possible. Check nearby volmgr, WHEA, storage and display events.".into(),
                    boostopia::core::reliability::KernelPower41::IncompleteEventData =>
                        "Windows recorded an unexpected restart, but BugcheckCode or PowerButtonTimestamp is missing or malformed. Event 41 alone cannot identify the cause; correlate nearby system events and dump records.".into(),
                };
                ("k41", 1, "Unexpected restart (Kernel-Power 41)".into(), detail)
            }
            (_, 6008) => ("6008", 2, "Previous shutdown was unexpected (EventLog 6008)".into(), "Windows did not shut down cleanly before this boot.".into()),
            (_, 1074) => ("1074", 4, format!("Restart/shutdown requested by {}", d("param1").rsplit('\\').next().unwrap_or("?")), format!("Reason: {}", d("param3"))),
            (p, 4101) if p.contains("Display") || p.is_empty() || p == "Display" => ("4101", 3, "Display driver stopped responding and recovered (4101)".into(), "A GPU timeout/reset (TDR). Check driver version; note whether it happens in-game.".into()),
            ("volmgr", 46) => ("46", 2, "Crash dump could not be initialized (volmgr 46)".into(), "If Windows blue-screens, no dump may be written. Keep a pagefile on C:.".into()),
            (p, 7) if p.eq_ignore_ascii_case("disk") => ("storage", 1, "Disk reported a bad block (Event 7)".into(), "Windows' disk driver reported a bad block. Back up important data and review the device manufacturer's diagnostics; this event alone does not identify the failing component.".into()),
            (p, 11) if p.eq_ignore_ascii_case("disk") => ("storage", 2, "Disk controller error (Event 11)".into(), "Windows' disk driver reported a controller error. Check whether similar events repeat and correlate them with storage latency or game stutters.".into()),
            (p, 15) if p.eq_ignore_ascii_case("disk") => ("storage", 2, "Disk device not ready (Event 15)".into(), "Windows reported that a storage device was not ready. Check cabling, power, enclosure and controller logs; the event is not by itself proof of disk failure.".into()),
            (p, 51) if p.eq_ignore_ascii_case("disk") => ("storage", 2, "I/O error during paging operation (Event 51)".into(), "Windows recorded an I/O error while paging. Correlate its device and time with disk latency, page reads and other storage events.".into()),
            (p, 55) if p.eq_ignore_ascii_case("ntfs") => ("ntfs", 2, "NTFS file-system structure issue (Event 55)".into(), "Windows reported a file-system structure error. Back up important data and use Windows' supported volume-check workflow; Boostopia does not attempt repairs.".into()),
            (p, 98) if p.eq_ignore_ascii_case("ntfs") => ("ntfs", 2, "NTFS volume requires an offline check (Event 98)".into(), "Windows reported that the volume needs an offline file-system check. Use Windows' supported repair workflow after backing up important data.".into()),
            (p, 129 | 153 | 157) => ("storage", 3, format!("Storage reset/retry ({} {})", p, id), "Disk/controller timeout or retried I/O. Note the drive and whether it matches stutters.".into()),
            (p, 1001) if p.contains("WER-SystemErrorReporting") => ("bsod", 1, "Recovered from a blue screen".into(), format!("{} Dump: {}", d("param1"), d("param2"))),
            (p, _) if p.contains("WHEA") => ("whea", if lvl <= 2 { 1 } else { 3 }, format!("Hardware error reported (WHEA {})", id), "Inspect severity/time; correlated WHEA events can point to CPU/RAM/PCIe instability.".into()),
            ("Application Error", 1000) => {
                let app = { let a = d("AppName"); if a.is_empty() { first_data(x) } else { a } };
                ("appcrash", 2, format!("App crash: {}", app), format!("Module {}, exception {}", d("ModuleName"), d("ExceptionCode")))
            }
            ("Application Hang", 1002) => { let a = d("AppName"); ("apphang", 3, format!("App stopped responding: {}", if a.is_empty() { first_data(x) } else { a }), "Windows recorded a hang (the app was closed or recovered).".into()) }
            ("Windows Error Reporting", 1001) => {
                let ev = if x.contains("LiveKernelEvent") { "LiveKernelEvent (often a GPU/driver timeout)" } else if x.contains("BlueScreen") { "BlueScreen report" } else if x.contains("APPCRASH") { "APPCRASH report" } else if x.contains("AppHang") { "AppHang report" } else { continue };
                ("wer", 3, format!("Windows Error Report: {}", ev), first_data(x).chars().take(80).collect())
            }
            _ => continue,
        };
        let during = sessions.iter().find(|s| t >= s.0 && t <= s.1 + 60).map(|s| format!("during {} session", s.2)).unwrap_or_default();
        out.push(Ev { t, level, title, detail: parse::redact(&detail, &user_name()), during, kind });
    }
    out.sort_by(|a, b| b.t.cmp(&a.t));
    // correlation: what happened within 10 minutes before each unexpected restart
    let snapshot = out.clone();
    for e in out.iter_mut().filter(|e| e.kind == "k41" || e.kind == "bsod") {
        let near: Vec<&str> = snapshot.iter().filter(|o| o.t < e.t && e.t - o.t <= 600 && o.kind != e.kind).map(|o| o.kind).collect();
        if !near.is_empty() { e.detail.push_str(&format!(" Within 10 min before: {}.", near.join(", "))); }
    }
    if raw.is_empty() && notes.is_empty() { notes.push(format!("No matching events in the last {} days.", days)); }
    (out, notes.join(" "))
}

// ---------------- read-only firmware / memory / security inventory ----------------
fn platform_inventory() -> (Vec<MemoryModule>, SecurityFacts, Vec<PhysicalDisk>, FirmwareFacts) {
    // PowerShell/CIM runs on the serialized worker, never the window thread. Individual
    // provider failures leave their fields unknown; we do not substitute zero/healthy.
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Clean-Field($v) {
  if ($null -eq $v) { return '' }
  return ([string]$v).Replace('|',' ').Replace("`r",' ').Replace("`n",' ').Trim()
}
function Emit-Row($values) { [Console]::Out.WriteLine(($values -join '|')) }
Get-CimInstance -ClassName Win32_PhysicalMemory | ForEach-Object {
  $speed = $_.ConfiguredClockSpeed
  Emit-Row @('MEM', (Clean-Field $_.DeviceLocator), (Clean-Field $_.Manufacturer),
    (Clean-Field $_.PartNumber), (Clean-Field $_.Capacity), (Clean-Field $speed),
    (Clean-Field $_.SMBIOSMemoryType), (Clean-Field $_.FormFactor), (Clean-Field $_.Attributes))
}
$g = Get-CimInstance -Namespace 'root\\Microsoft\\Windows\\DeviceGuard' -ClassName Win32_DeviceGuard
if ($null -ne $g) {
  $configured = [string]::Join(',', @($g.SecurityServicesConfigured))
  $running = [string]::Join(',', @($g.SecurityServicesRunning))
  Emit-Row @('GUARD', (Clean-Field $g.VirtualizationBasedSecurityStatus), $configured, $running)
}
try {
  $secure = Get-ItemPropertyValue -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\SecureBoot\\State' -Name UEFISecureBootEnabled -ErrorAction Stop
  Emit-Row @('SECUREBOOT', (Clean-Field $secure))
} catch {}
$tpm = Get-CimInstance -Namespace 'root\\cimv2\\security\\microsofttpm' -ClassName Win32_Tpm
if ($null -ne $tpm) {
  Emit-Row @('TPM', '1', (Clean-Field $tpm.IsEnabled_InitialValue),
    (Clean-Field $tpm.IsActivated_InitialValue), (Clean-Field $tpm.SpecVersion),
    (Clean-Field $tpm.ManufacturerVersion))
}
Get-PhysicalDisk | ForEach-Object {
  Emit-Row @('DISK', (Clean-Field $_.HealthStatus),
    (Clean-Field ([string]::Join(',', @($_.OperationalStatus)))),
    (Clean-Field $_.MediaType), (Clean-Field $_.Size))
}
$bios = Get-CimInstance -ClassName Win32_BIOS
if ($null -ne $bios) {
  $date = ''
  if ($bios.ReleaseDate) { $date = ([datetime]$bios.ReleaseDate).ToString('yyyy-MM-dd') }
  Emit-Row @('BIOS', (Clean-Field $bios.Manufacturer), (Clean-Field $bios.SMBIOSBIOSVersion), (Clean-Field $date))
}
$computer = Get-CimInstance -ClassName Win32_ComputerSystem
if ($null -ne $computer) {
  Emit-Row @('SYSTEM', (Clean-Field $computer.Manufacturer), (Clean-Field $computer.Model))
}
"#;
    let (code, output) = run("powershell.exe", &["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]);
    if code != 0 {
        log(&format!("read-only platform inventory unavailable (PowerShell exit {}): {}", code, output.trim().chars().take(180).collect::<String>()));
        return (vec![], SecurityFacts::default(), vec![], FirmwareFacts::default());
    }
    let mut memory = Vec::new();
    let mut security = SecurityFacts::default();
    let mut disks = Vec::new();
    let mut firmware = FirmwareFacts::default();
    let bool_value = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true), "0" | "false" => Some(false), _ => None,
    };
    let list_u32 = |v: &str| v.split(',').filter_map(|x| x.trim().parse::<u32>().ok()).collect::<Vec<_>>();
    for line in output.lines() {
        let f: Vec<&str> = line.trim().split('|').collect();
        match f.first().copied().unwrap_or("") {
            "MEM" if f.len() >= 9 => memory.push(MemoryModule {
                locator: f[1].to_string(), manufacturer: f[2].to_string(), part_number: f[3].to_string(),
                capacity_bytes: f[4].parse().ok(), configured_mhz: f[5].parse().ok().filter(|v| *v > 0),
                smbios_type: f[6].parse().ok().filter(|v| *v > 0), form_factor: f[7].parse().ok().filter(|v| *v > 0),
                rank: f[8].parse().ok().filter(|v| *v > 0),
            }),
            "GUARD" if f.len() >= 4 => {
                security.vbs_status = f[1].parse().ok().filter(|v| *v <= 2);
                security.security_services_configured = list_u32(f[2]);
                security.security_services_running = list_u32(f[3]);
            }
            "SECUREBOOT" if f.len() >= 2 => security.secure_boot = bool_value(f[1]),
            "TPM" if f.len() >= 6 => {
                security.tpm_present = Some(f[1] == "1");
                security.tpm_enabled = bool_value(f[2]);
                security.tpm_activated = bool_value(f[3]);
                security.tpm_version = f[4].to_string();
                security.tpm_manufacturer_version = f[5].to_string();
            }
            "DISK" if f.len() >= 5 => disks.push(PhysicalDisk {
                health: f[1].to_string(), operational: f[2].to_string(), media_type: f[3].to_string(),
                size_bytes: f[4].parse().ok(),
            }),
            "BIOS" if f.len() >= 4 => {
                firmware.bios_vendor = f[1].to_string(); firmware.bios_version = f[2].to_string(); firmware.bios_date = f[3].to_string();
            }
            "SYSTEM" if f.len() >= 3 => { firmware.system_manufacturer = f[1].to_string(); firmware.system_model = f[2].to_string(); }
            _ => {}
        }
    }
    (memory, security, disks, firmware)
}

// ---------------- system auditor / storage / commit ----------------
fn sysinfo(game_paths: &[String]) -> SysInfo {
    let mut s = SysInfo { os: os_text(), cpu: cpu_text(), ..Default::default() };
    (s.memory_modules, s.security, s.physical_disks, s.firmware) = platform_inventory();
    let m = mem_status();
    s.ram = m.map(|m| format!("{:.1} GB RAM ({} % in use)", m.total as f64 / 1073741824.0, m.load)).unwrap_or_else(|| "RAM: unavailable".into());
    let drivers = gpu_drivers();
    for a in adapters().iter().filter(|a| !a.software) {
        let drv = drivers.iter().find(|d| d.0.eq_ignore_ascii_case(&a.name)).map(|d| format!(" · driver {} ({})", d.1, d.2)).unwrap_or_default();
        let kind = if a.dedicated < 600 * 1048576 { format!("integrated: {:.0} MB carved out, uses shared system RAM (up to {:.1} GB budget)", a.dedicated as f64 / 1048576.0, a.shared as f64 / 1073741824.0) } else { format!("{:.1} GB dedicated VRAM", a.dedicated as f64 / 1073741824.0) };
        s.gpus.push(format!("{} - {}{}", a.name, kind, drv));
    }
    if s.gpus.is_empty() { for d in &drivers { s.gpus.push(format!("{} · driver {} ({})", d.0, d.1, d.2)); } }
    s.display = display_mode().map(|(w, h, f)| format!("{}x{} @ {} Hz", w, h, f)).unwrap_or_else(|| "unknown".into());
    s.plan = scheme_active().map(|g| format!("{}{}", scheme_name(&g).unwrap_or(g.clone()), if g == SCHEME_HIGH { " (High performance)" } else { "" })).unwrap_or_else(|| "unknown".into());
    let build = os_build();
    let gb = "Software\\Microsoft\\GameBar";
    let dvr = reg_dword(false, "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled");
    let ugp = reg_text(false, "Software\\Microsoft\\DirectX\\UserGpuPreferences", "DirectXUserGlobalSettings").unwrap_or_default();
    let flag = |k: &str| if ugp.contains(&format!("{}=1", k)) { Some(true) } else if ugp.contains(&format!("{}=0", k)) { Some(false) } else { None };
    let hags = reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "HwSchMode");
    let vbs = reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity", "Enabled");
    let fast = reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power", "HiberbootEnabled");
    let c = |label: &str, state: String, note: &str, uri: &str, warn: bool| Check { label: label.into(), state, note: note.into(), uri: uri.into(), warn };
    s.checks.push(c("Game Mode", match reg_dword(false, gb, "AutoGameModeEnabled") { Some(0) => "Off".into(), Some(_) => "On".into(), None => "On (Windows default)".into() }, "Windows' own game prioritisation. Keep it on.", "ms-settings:gaming-gamemode", reg_dword(false, gb, "AutoGameModeEnabled") == Some(0)));
    s.checks.push(c("Background recording (capture)", match dvr { Some(1) => "On".into(), Some(0) => "Off".into(), _ => "Not set (usually off)".into() }, "Records the last minutes continuously. Off unless you clip.", "ms-settings:gaming-gamedvr", dvr == Some(1)));
    if build >= 22000 { s.checks.push(c("Optimizations for windowed games", match flag("SwapEffectUpgradeEnable") { Some(true) => "On".into(), Some(false) => "Off".into(), None => "Windows default".into() }, "Flip-model for DX10/11 windowed/borderless games: lower latency.", "ms-settings:display-advancedgraphics", flag("SwapEffectUpgradeEnable") == Some(false))); }
    s.checks.push(c("Variable refresh rate (VRR)", match flag("VRROptimizeEnable") { Some(true) => "On".into(), Some(false) => "Off".into(), None => "Windows default".into() }, "Only matters with a FreeSync/G-Sync display.", "ms-settings:display-advancedgraphics", false));
    s.checks.push(c("Hardware-accelerated GPU scheduling", match hags { Some(2) => "On".into(), Some(1) => "Off".into(), _ => "Driver default".into() }, "A/B test; no universal winner.", "ms-settings:display-advancedgraphics", false));
    s.checks.push(c("Memory Integrity (security)", match vbs { Some(1) => "On".into(), Some(0) => "Off".into(), _ => "Not configured".into() }, "Kernel protection. Boostopia never turns it off.", "windowsdefender://coreisolation", false));
    s.checks.push(c("Power plan", s.plan.clone(), "Balanced boosts on demand; Boostopia can switch per game.", "ms-settings:powersleep", false));
    s.checks.push(c("Fast Startup", match fast { Some(0) => "Off".into(), Some(_) => "On".into(), None => "Default".into() }, "On = shutdown is not a full restart.", "ms-settings:powersleep", false));
    s.checks.push(c("Startup apps", "see the Startup tab".into(), "Fewer startup apps = more free RAM after boot.", "ms-settings:startupapps", false));
    s.checks.push(c("Graphics driver", s.gpus.first().cloned().unwrap_or_default(), "Get updates from amd.com / nvidia.com / intel.com.", "https://www.amd.com/en/support", false));
    // storage
    let pf = reg_multi(true, "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management", "PagingFiles");
    let pfs = parse::pagefiles(&pf);
    s.pagefile = pfs.iter().map(|p| match p { parse::PageFile::SystemManagedAll => "System managed on all drives".to_string(), parse::PageFile::SystemManaged(x) => format!("{} system managed", x), parse::PageFile::Custom(x, a, b) => format!("{} custom {}-{} MB", x, a, b), parse::PageFile::None => "No pagefile configured".into() }).collect::<Vec<_>>().join(", ");
    let pf_letters: Vec<char> = pf.iter().filter_map(|x| x.chars().next()).map(|c| c.to_ascii_uppercase()).collect();
    for l in drives() {
        if drive_type(l) != 3 { continue; }
        let (free, total) = disk_free(&format!("{}:\\", l)).unwrap_or((0, 0));
        let holds: Vec<String> = game_paths.iter().filter(|p| p.to_ascii_uppercase().starts_with(&format!("{}:", l))).map(|p| p.rsplit('\\').next().unwrap_or(p).to_string()).collect();
        s.drives.push(Drive { letter: l, free, total, seek: seek_penalty(l), holds, pagefile: pf_letters.contains(&l) || pf_letters.contains(&'?') && l == 'C' });
    }
    if let Some(p) = perf_info() {
        let pct = p.commit as f64 * 100.0 / p.limit.max(1) as f64;
        s.commit = format!("Commit {:.1} / {:.1} GB ({:.0}%), peak since boot {:.1} GB", p.commit as f64 / 1073741824.0, p.limit as f64 / 1073741824.0, pct, p.peak as f64 / 1073741824.0);
        if p.peak as f64 > p.limit as f64 * 0.9 { s.advice.push("Commit peaked above 90% of the limit: a bigger (system-managed) pagefile on the SSD prevents out-of-memory crashes.".into()); }
    }
    if pfs.contains(&parse::PageFile::None) { s.advice.push("No pagefile: Windows can run out of commit and cannot write crash dumps. Use 'System managed size' on C:.".into()); }
    for d in &s.drives {
        if d.seek == Some(true) && !d.holds.is_empty() { s.advice.push(format!("{}: reports a seek penalty (HDD) and holds {}. If Black Box shows read latency during stutters, move it to the SSD with Steam's Move install folder.", d.letter, d.holds.join(", "))); }
        if d.total > 0 && d.free * 100 / d.total < 10 { s.advice.push(format!("{}: has under 10% free space.", d.letter)); }
    }
    s
}

// ---------------- Black Box incident ----------------
fn incident(r: IncidentReq) {
    let dir = data_dir() + "\\incidents";
    let _ = fs::create_dir_all(&dir);
    let safe: String = r.game.chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
    let base = format!("{}\\{}-{}", dir, file_stamp(), safe);
    let mut csvt = format!("# Boostopia {} incident · game {} · marked at unix {}\n{}\n", env!("CARGO_PKG_VERSION"), csv(&r.game), r.mark_unix, Sample::HEADER);
    for s in &r.samples { csvt.push_str(&s.csv()); csvt.push('\n'); }
    let _ = fs::write(format!("{}.csv", base), csvt);
    let mark = r.samples.iter().position(|s| s.mark).unwrap_or(r.samples.len().saturating_sub(1));
    let w = &r.samples[mark.saturating_sub(20)..(mark + 6).min(r.samples.len())];
    let findings = diag::diagnose(w, &diag::Thresholds::default());
    let xp = "*[System[TimeCreated[timediff(@SystemTime) <= 900000] and (Level=1 or Level=2 or Level=3)]]";
    let mut evs = vec![];
    for ch in ["System", "Application"] {
        if let Ok(v) = query_events(ch, xp, 20) {
            for x in v {
                let prov = parse::xml_attr(&x, "Provider", "Name").unwrap_or_default();
                let id = parse::xml_tag(&x, "EventID").unwrap_or_default();
                let t = parse::xml_attr(&x, "TimeCreated", "SystemTime").and_then(|s| parse::iso_to_unix(&s)).unwrap_or(0);
                if (t - r.mark_unix).abs() <= 300 { evs.push(format!("{} {} event {} ({:+} s from mark)", ch, prov, id.trim(), t - r.mark_unix)); }
            }
        }
    }
    if let Some(context) = r.context.as_ref() {
        let json_path = format!("{}.json", base);
        let json = boostopia::core::evidence::to_json(context, Some(unix_now()), &r.samples, &findings, &evs);
        if let Err(e) = fs::write(&json_path, json.as_bytes()) {
            log(&format!("incident evidence JSON failed for {}: {}", json_path, e));
        } else {
            log(&format!("incident evidence JSON saved {}", json_path));
        }
    }
    let mut txt = format!("Boostopia Black Box incident\nGame: {}\nSamples: {} (1/s), marked sample #{}\n\nRun fingerprint: {}\nStructured evidence: {}.json\n\nFindings (possible directions, not proof):\n",
        r.game, r.samples.len(), mark,
        r.context.as_ref().map(|c| c.run_fingerprint.as_str()).unwrap_or("unavailable"), base);
    for f in &findings { txt.push_str(&format!("- {}\n  evidence: {}\n  try: {}\n", f.title, f.evidence, f.hint)); }
    txt.push_str(&format!("\nWindows events within 5 min: {}\n", if evs.is_empty() { "none (warning level or worse)".to_string() } else { evs.join("\n  ") }));
    let _ = fs::write(format!("{}.txt", base), parse::redact(&txt, &user_name()));
    rotate(&dir, 60);
    log(&format!("incident saved {} ({} findings)", base, findings.len()));
    send(Res::Incident { findings, path: base + ".txt", events: evs });
}

// ---------------- export (redacted) ----------------
fn export(j: &Journal, status: &str) -> String {
    let s = sysinfo(&[]);
    let mut t = format!("Boostopia {} report - {}\n\n== System ==\n{}\n{}\n{}\n", env!("CARGO_PKG_VERSION"), stamp(), s.os, s.cpu, s.ram);
    for g in &s.gpus { t.push_str(&format!("GPU: {}\n", g)); }
    t.push_str(&format!("Display: {}\nPower plan: {}\nPagefile: {}\n{}\n\n== Gaming settings ==\n", s.display, s.plan, s.pagefile, s.commit));
    for c in &s.checks { t.push_str(&format!("{}: {}\n", c.label, c.state)); }
    t.push_str("\n== Drives ==\n");
    for d in &s.drives { t.push_str(&format!("{}: {:.0}/{:.0} GB free, seek penalty: {}\n", d.letter, d.free as f64 / 1073741824.0, d.total as f64 / 1073741824.0, match d.seek { Some(true) => "yes (HDD-like)", Some(false) => "no (SSD-like)", None => "not reported" })); }
    for a in &s.advice { t.push_str(&format!("Advice: {}\n", a)); }
    t.push_str(&format!("\n== Boostopia changes ({} active, {} conflicts) ==\n", jview(j).active, jview(j).conflicts));
    for (g, d, c) in jview(j).rows { t.push_str(&format!("[{}] {}{}\n", g, d, if c { " (CONFLICT)" } else { "" })); }
    t.push_str(&format!("\n== Status ==\n{}\n\n== Recent sessions ==\n", status));
    if let Ok(x) = fs::read_to_string(data_dir() + "\\sessions.csv") { for l in x.lines().rev().take(10) { t.push_str(l); t.push('\n'); } }
    let (ev, _) = events(&[]);
    t.push_str("\n== Crash/freeze events (14 days) ==\n");
    for e in ev.iter().take(40) { let (y, mo, d, h, mi, _) = parse::unix_to_civil(e.t); t.push_str(&format!("{:04}-{:02}-{:02} {:02}:{:02} UTC  {} - {}\n", y, mo, d, h, mi, e.title, e.detail)); }
    t.push_str("\n(User-profile paths and the account name are redacted. Nothing was uploaded.)\n");
    let dir = data_dir() + "\\reports";
    let _ = fs::create_dir_all(&dir);
    let p = format!("{}\\report-{}.txt", dir, file_stamp());
    let _ = fs::write(&p, parse::redact(&t, &user_name()));
    p
}
