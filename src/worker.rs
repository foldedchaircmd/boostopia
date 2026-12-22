//! The single serialized worker thread. Owns the journal. Every state-changing or slow operation
//! runs here, in order; results go back to the UI thread as owned messages (no shared mutable state).
use crate::exec::{self, Cmd, StartItem, TwView};
use crate::win::*;
use boostopia::core::autoclean::{self, Plan, Standby, TrimCtx};
use boostopia::core::cleanup;
use boostopia::core::diag::{self, Sample};
use boostopia::core::journal::*;
use boostopia::core::parse::{self, csv, csv_row};
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

pub const WM_RES: u32 = 0x400 + 10;
pub static HWND_UI: AtomicIsize = AtomicIsize::new(0);

#[derive(Default)]
struct RequestTracker {
    submitted: AtomicUsize,
    pending: AtomicUsize,
    dispatching: AtomicBool,
    started: AtomicBool,
    finished: AtomicBool,
    failed: AtomicBool,
    messages: Mutex<Vec<String>>,
}

impl RequestTracker {
    fn record(&self, message: &str, succeeded: bool) {
        if !succeeded { self.failed.store(true, Ordering::SeqCst); }
        let message = message.trim();
        if message.is_empty() { return; }
        let mut messages = self.messages.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if messages.iter().any(|existing| existing == message) || messages.len() >= 8 { return; }
        messages.push(message.chars().take(600).collect());
    }

    fn summary(&self) -> String {
        let messages = self.messages.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if messages.is_empty() {
            if self.failed.load(Ordering::SeqCst) {
                "One or more worker operations could not be completed.".into()
            } else {
                "All worker tasks for this request have finished.".into()
            }
        } else {
            messages.join(" · ")
        }
    }
}

#[derive(Clone)]
struct RequestContext { request_id: String, tracker: Arc<RequestTracker> }
struct WorkItem { job: Job, request: Option<RequestContext> }
static TX: Mutex<Option<Sender<WorkItem>>> = Mutex::new(None);

thread_local! {
    static REQUEST_CONTEXT: RefCell<Option<RequestContext>> = const { RefCell::new(None) };
}

struct RequestContextGuard(Option<RequestContext>);
impl RequestContextGuard {
    fn replace(next: Option<RequestContext>) -> Self {
        Self(REQUEST_CONTEXT.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), next)))
    }
}
impl Drop for RequestContextGuard {
    fn drop(&mut self) {
        REQUEST_CONTEXT.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

pub struct RequestDispatch { pub queued: bool, pub failure: Option<String> }

pub fn with_request_context<T>(request_id: &str, action: impl FnOnce() -> T) -> (T, RequestDispatch) {
    let tracker = Arc::new(RequestTracker { dispatching: AtomicBool::new(true), ..Default::default() });
    let context = RequestContext { request_id: request_id.to_string(), tracker: tracker.clone() };
    let guard = RequestContextGuard::replace(Some(context.clone()));
    let result = action();
    tracker.dispatching.store(false, Ordering::SeqCst);
    let queued = tracker.submitted.load(Ordering::SeqCst) > 0;
    if queued { maybe_finish_request(&context); }
    let failure = if !queued && tracker.failed.load(Ordering::SeqCst) { Some(tracker.summary()) } else { None };
    drop(guard);
    (result, RequestDispatch { queued, failure })
}

fn maybe_finish_request(context: &RequestContext) {
    let tracker = &context.tracker;
    if tracker.dispatching.load(Ordering::SeqCst)
        || tracker.pending.load(Ordering::SeqCst) != 0
        || tracker.submitted.load(Ordering::SeqCst) == 0
        || tracker.finished.swap(true, Ordering::SeqCst) {
        return;
    }
    let failed = tracker.failed.load(Ordering::SeqCst);
    send_raw(Res::RequestProgress {
        request_id: context.request_id.clone(),
        phase: if failed { "failed" } else { "completed" }.into(),
        message: tracker.summary(),
    });
}

fn record_request_result(context: &RequestContext, result: &Res) {
    let outcome: Option<(String, bool)> = match result {
        Res::CommandResult { message, succeeded } | Res::OperationResult { message, succeeded } => Some((message.clone(), *succeeded)),
        Res::Status(message) | Res::Popup(message) | Res::CleanDone(message) => Some((message.clone(), true)),
        Res::Boost(lines) if !lines.is_empty() => Some((lines.join(" · "), true)),
        Res::AutoClean(record) => Some((record.result.clone(), record.succeeded)),
        Res::Clean(items) => Some((format!("Cleanup scan finished: {} category row(s) returned.", items.len()), true)),
        Res::Startup(items) => Some((format!("Startup inventory loaded: {} item(s).", items.len()), true)),
        Res::CleanPreview(report) => {
            let note = report.note();
            Some((if note.is_empty() { format!("Cleanup preview loaded: {} category row(s).", report.items.len()) } else { format!("Cleanup preview is partial: {}", note) }, report.is_complete()))
        },
        Res::StartupInventory(report) => {
            let note = report.note();
            Some((if note.is_empty() { format!("Startup inventory loaded: {} item(s).", report.items.len()) } else { format!("Startup inventory is partial: {}", note) }, report.is_complete()))
        },
        Res::Events(events, note) => Some((
            if note.is_empty() { format!("Crash/event records loaded: {} item(s).", events.len()) }
            else { format!("Crash/event query completed with unavailable sources: {}", note) },
            note.is_empty(),
        )),
        Res::Incident { findings, .. } => Some((format!("Lag analysis finished: {} finding(s). Report saved.", findings.len()), true)),
        Res::Exported(path) => Some((format!("Report saved: {}", path), true)),
        Res::Frames { res: Ok((_, name)), .. } => Some((format!("Frame-time import completed: {}.", name), true)),
        Res::Frames { res: Err(error), .. } => Some((format!("Frame-time import failed: {}", error), false)),
        Res::ShutdownDone { remaining, .. } => Some((format!("Shutdown restore finished; {} journal entr(ies) remain.", remaining), *remaining == 0)),
        _ => None,
    };
    if let Some((message, succeeded)) = outcome { context.tracker.record(&message, succeeded); }
}

fn finish_request_item(context: &RequestContext) {
    let previous = context.tracker.pending.fetch_sub(1, Ordering::SeqCst);
    if previous <= 1 { maybe_finish_request(context); }
}

pub fn spawn() {
    let (tx, rx) = channel::<WorkItem>();
    *TX.lock().unwrap() = Some(tx);
    std::thread::spawn(move || {
        let mut j = Journal::default();
        let mut closing = false;
        while let Ok(item) = rx.recv() {
            let WorkItem { job, request } = item;
            let _context = RequestContextGuard::replace(request.clone());
            if closing && !matches!(job, Job::Shutdown { .. }) {
                if let Some(context) = request {
                    context.tracker.record("The operation was not started because Boostopia is shutting down.", false);
                    finish_request_item(&context);
                }
                continue;
            }
            if matches!(job, Job::Shutdown { .. }) { closing = true; }
            if let Some(context) = request.as_ref() {
                if !context.tracker.started.swap(true, Ordering::SeqCst) {
                    send_raw(Res::RequestProgress {
                        request_id: context.request_id.clone(),
                        phase: "running".into(),
                        message: "The native worker has started this operation.".into(),
                    });
                }
            }
            handle(&mut j, job);
            if let Some(context) = request.as_ref() { finish_request_item(context); }
        }
    });
}

pub fn post(job: Job) {
    let request = REQUEST_CONTEXT.with(|slot| slot.borrow().clone());
    let sender = TX.lock().unwrap().as_ref().cloned();
    let Some(sender) = sender else {
        if let Some(context) = request { context.tracker.record("The native worker queue is unavailable; the operation was not queued.", false); }
        return;
    };
    if let Some(context) = request.as_ref() { context.tracker.pending.fetch_add(1, Ordering::SeqCst); }
    if sender.send(WorkItem { job, request: request.clone() }).is_ok() {
        if let Some(context) = request { context.tracker.submitted.fetch_add(1, Ordering::SeqCst); }
    } else if let Some(context) = request {
        context.tracker.record("The native worker queue rejected the operation.", false);
        finish_request_item(&context);
    }
}

fn send(r: Res) {
    let request = REQUEST_CONTEXT.with(|slot| slot.borrow().clone());
    match request {
        Some(context) => {
            record_request_result(&context, &r);
            send_raw(Res::Correlated { request_id: context.request_id, result: Box::new(r) });
        }
        None => send_raw(r),
    }
}

fn send_raw(r: Res) {
    let hw = HWND_UI.load(Ordering::SeqCst);
    if hw == 0 { return; }
    let p = Box::into_raw(Box::new(r));
    unsafe { if windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hw, WM_RES, 0, p as isize) == 0 { drop(Box::from_raw(p)); } }
}

pub struct BoostReq { pub pid: u32, pub created: u64, pub path: String, pub above_normal: bool, pub high_perf: bool, pub lower_bg: bool, pub pause_search: bool, pub game_tree: Vec<u32> }
pub struct IncidentReq { pub samples: Vec<Sample>, pub game: String, pub mark_unix: i64 }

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

#[derive(Default)]
struct GameScanReport {
    games: Vec<Cand>,
    steam_libraries: usize,
    inaccessible_steam_libraries: usize,
    steam_entry_errors: usize,
    unreadable_manifests: usize,
    malformed_manifests: usize,
    unreadable_epic_manifests: usize,
}
#[derive(Clone, Debug)]
pub struct Ev { pub t: i64, pub level: u8, pub title: String, pub detail: String, pub during: String, pub kind: &'static str }
#[derive(Clone, Debug, Default)]
pub struct Check { pub label: String, pub state: String, pub note: String, pub uri: String, pub warn: bool }
#[derive(Clone, Debug, Default)]
pub struct Drive { pub letter: char, pub free: u64, pub total: u64, pub seek: Option<bool>, pub holds: Vec<String>, pub pagefile: bool }
#[derive(Clone, Debug, Default)]
pub struct SysInfo { pub os: String, pub cpu: String, pub ram: String, pub gpus: Vec<String>, pub display: String, pub plan: String, pub checks: Vec<Check>, pub drives: Vec<Drive>, pub pagefile: String, pub commit: String, pub advice: Vec<String> }
#[derive(Clone, Debug, Default)]
pub struct AcRecord { pub when: String, pub trigger: String, pub result: String, pub gain_mb: Option<i64>, pub trigger_kind: Option<autoclean::Trigger>, pub succeeded: bool }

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
    CleanPreview(exec::CleanPreviewReport),
    CleanDone(String),
    Startup(Vec<StartItem>),
    StartupInventory(exec::StartupInventoryReport),
    Events(Vec<Ev>, String),
    Sys(SysInfo),
    Incident { findings: Vec<diag::Finding>, path: String, events: Vec<String> },
    Exported(String),
    Frames { slot: usize, res: Result<(diag::FrameStats, String), String> },
    Elevated(bool),
    /// `remaining` = boost-group journal entries still present (kept in the journal, NOT restored).
    ShutdownDone { remaining: usize, elevate: bool },
    RequestProgress { request_id: String, phase: String, message: String },
    Correlated { request_id: String, result: Box<Res> },
    CommandResult { message: String, succeeded: bool },
    OperationResult { message: String, succeeded: bool },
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
            send(Res::CommandResult { message: msg.clone(), succeeded: res.iter().all(|result| result.is_ok()) });
            if is_clean { send(Res::CleanDone(msg.clone())); post(Job::CleanPreview); }
            if task { send(Res::Task(exec::task_state())); }
            if cmds.iter().any(|c| matches!(c, Cmd::Startup { .. })) { send(Res::StartupInventory(exec::startup_inventory_report(j))); }
            let popup = cmds.iter().any(|c| matches!(c, Cmd::UndoAll | Cmd::RestorePoint | Cmd::Purge { .. })) || res.iter().any(|r| r.is_err());
            if popup { send(Res::Popup(msg)); } else { send(Res::Status(msg)); }
            refresh(j);
        }
        Job::BoostStart(b) => {
            let mut lines = vec![];
            let mut succeeded = true;
            let g = "boost";
            if b.high_perf {
                match scheme_active() {
                    None => { succeeded = false; lines.push("Power plan: not changed (could not read the current plan)".into()); },
                    Some(cur) if cur == SCHEME_HIGH => lines.push("Power plan: already High performance".into()),
                    Some(cur) => {
                        let id = j.begin(g, Op::Scheme { before: cur, after: SCHEME_HIGH.into() }, unix_now() as u64);
                        let _ = exec::save_journal(j);
                        match scheme_set(SCHEME_HIGH) { Ok(()) if scheme_active().as_deref() == Some(SCHEME_HIGH) => { j.set_state(id, State::Applied); lines.push("Power plan: High performance (restored after)".into()); } r => { succeeded = false; j.remove(id); lines.push(format!("Power plan: failed ({})", r.err().unwrap_or_else(|| "did not switch".into()))); } }
                    }
                }
            }
            if b.above_normal {
                if boost_prio(j, b.pid, 0x8000) { lines.push("Game priority: Above normal (experiment)".into()); }
                else { succeeded = false; lines.push("Game priority: unchanged (the process could not be safely verified or updated)".into()); }
            }
            if b.lower_bg {
                let mut n = 0;
                for p in procs() {
                    if b.game_tree.contains(&p.pid) || !crate::BG_LOWER.contains(&p.name.as_str()) { continue; }
                    if boost_prio(j, p.pid, 0x4000) { n += 1; }
                }
                lines.push(format!("Lowered priority of {} browser/launcher process(es)", n));
            }
            if b.pause_search {
                if !is_elevated() { succeeded = false; lines.push("Windows Search: left running (needs Privileged mode)".into()); }
                else { match svc_get("WSearch") {
                    Err(error) => { succeeded = false; lines.push(format!("Windows Search: could not read service state ({})", error)); }
                    Ok(cur) if !cur.running => lines.push("Windows Search: already stopped".into()),
                    Ok(cur) => {
                        let after = SvcState { running: false, ..cur };
                        let id = j.begin(g, Op::Svc { name: "WSearch".into(), before: cur, after }, unix_now() as u64);
                        let _ = exec::save_journal(j);
                        match svc_stop("WSearch") { Ok(()) => { j.set_state(id, State::Applied); lines.push("Windows Search: paused".into()); } Err(e) => { succeeded = false; j.remove(id); lines.push(format!("Windows Search: {}", e)); } }
                    }
                }}
            }
            let _ = exec::save_journal(j);
            log(&format!("boost start {}: {}", b.path, lines.join("; ")));
            send(Res::OperationResult { message: lines.join(" · "), succeeded });
            send(Res::Boost(lines));
            refresh(j);
        }
        Job::BoostStop => {
            if j.has_group("boost") {
                let summary = exec::undo(j, Some("boost"));
                let message = summary.text();
                let status = format!("Boost ended - {}", message);
                let succeeded = summary.failed == 0 && summary.conflicts == 0;
                log(&format!("boost stop: {}", message));
                send(Res::OperationResult { message: status.clone(), succeeded });
                send(Res::Status(status));
            }
            refresh(j);
        }
        Job::AutoClean { plan, game_tree, fg, excl, manual } => {
            let avail = || mem_status().map(|m| (m.avail / 1048576) as i64);
            let a0 = avail();
            let mut parts: Vec<String> = vec![];
            let mut succeeded = true;
            if plan.standby != Standby::Off {
                let full = plan.standby == Standby::Full;
                if is_elevated() { match purge_standby(!full) { Ok(()) => parts.push(format!("standby purge ({}) ok", if full { "full" } else { "low priority" })), Err(e) => { succeeded = false; parts.push(format!("standby purge: {}", e)); } } }
                else if manual { for r in run_cmds(j, &[Cmd::Purge { full }]) { match r { Ok(_) => parts.push("standby purge ok".into()), Err(e) => { succeeded = false; parts.push(format!("standby purge: {}", e)); } } } }
                else { succeeded = false; parts.push("standby purge skipped (needs Privileged mode)".into()); }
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
                match exec::clean(&cats) { Ok(m) => parts.push(m.split('.').next().unwrap_or("").to_lowercase()), Err(e) => { succeeded = false; parts.push(format!("temp: {}", e)); } }
            }
            if plan.bin { let b = recycle_bin().map(|x| x.0).unwrap_or(0); match empty_recycle_bin() { Ok(()) => parts.push(format!("recycle bin emptied ({})", cleanup::fmt_bytes(b))), Err(e) => { succeeded = false; parts.push(format!("recycle bin: {}", e)); } } }
            if plan.dns { match flush_dns() { Ok(()) => parts.push("DNS cache flushed".into()), Err(e) => { succeeded = false; parts.push(format!("DNS: {}", e)); } } }
            std::thread::sleep(std::time::Duration::from_millis(400));
            let a1 = avail();
            let mut rec = AcRecord { when: stamp(), trigger: format!("{} ({})", plan.trigger.name(), plan.reason), result: format!("{}. Available RAM {} -> {}.", parts.join("; "), diag::fmt_mb(a0.map(|x| x.max(0) as u64)), diag::fmt_mb(a1.map(|x| x.max(0) as u64))), gain_mb: a0.zip(a1).map(|(x, y)| y - x), trigger_kind: Some(plan.trigger), succeeded };
            let path = data_dir() + "\\autoclean.csv";
            let new = fs::metadata(&path).is_err();
            let history_saved = if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
                let header_ok = !new || writeln!(f, "time,trigger,result,avail_gain_mb").is_ok();
                let row_ok = writeln!(f, "{}", csv_row(&[rec.when.clone(), rec.trigger.clone(), rec.result.clone(), rec.gain_mb.map(|g| g.to_string()).unwrap_or_default()])).is_ok();
                header_ok && row_ok
            } else { false };
            if !history_saved {
                rec.succeeded = false;
                rec.result.push_str(" Auto-Clean history could not be saved.");
            }
            log(&format!("auto-clean: {} -> {}", rec.trigger, rec.result));
            send(Res::OperationResult { message: rec.result.clone(), succeeded: rec.succeeded });
            send(Res::AutoClean(rec));
        }
        Job::ScanGames => {
            let report = scan_games();
            let issues = report.inaccessible_steam_libraries + report.steam_entry_errors + report.unreadable_manifests + report.malformed_manifests + report.unreadable_epic_manifests;
            let message = if report.games.is_empty() && issues == 0 {
                "Game scan completed: no installed store-managed games were found in the available sources. This does not rule out games in unsupported or custom libraries.".to_string()
            } else {
                format!("Game scan found {} title(s) across available stores; Steam libraries: {}, inaccessible Steam libraries: {}, Steam directory-entry errors: {}, unreadable Steam manifests: {}, malformed Steam manifests: {}, unreadable Epic manifests: {}.", report.games.len(), report.steam_libraries, report.inaccessible_steam_libraries, report.steam_entry_errors, report.unreadable_manifests, report.malformed_manifests, report.unreadable_epic_manifests)
            };
            send(Res::OperationResult { message, succeeded: issues == 0 });
            send(Res::Games(report.games));
        },
        Job::CleanPreview => send(Res::CleanPreview(exec::clean_preview_report())),
        Job::StartupList => send(Res::StartupInventory(exec::startup_inventory_report(j))),
        Job::Events { sessions } => {
            let (v, note) = events(&sessions);
            send(Res::OperationResult { message: if note.is_empty() { format!("Crash/event records loaded: {} item(s).", v.len()) } else { format!("Crash/event query completed with unavailable sources: {}", note) }, succeeded: note.is_empty() });
            send(Res::Events(v, note));
        }
        Job::SysInfo { game_paths } => {
            let info = sysinfo(&game_paths);
            let (message, succeeded) = sysinfo_result(&info);
            send(Res::OperationResult { message, succeeded });
            send(Res::Sys(info));
        },
        Job::Incident(r) => match incident(r) {
            Ok((findings, path, events)) => {
                send(Res::OperationResult { message: format!("Lag analysis finished: {} finding(s). Report saved.", findings.len()), succeeded: true });
                send(Res::Incident { findings, path, events });
            }
            Err(error) => {
                send(Res::OperationResult { message: format!("Lag analysis failed: {}", error), succeeded: false });
                send(Res::Status(format!("Lag analysis failed: {}", error)));
            }
        },
        Job::SessionAppend { path, text } => {
            let result = fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut file| file.write_all(text.as_bytes()));
            let (message, succeeded) = match result { Ok(()) => ("Session samples saved.".to_string(), true), Err(error) => (format!("Session sample save failed: {}", error), false) };
            send(Res::OperationResult { message: message.clone(), succeeded });
            send(Res::Status(message));
        }
        Job::SessionEnd { row } => {
            let dir = data_dir();
            let idx = format!("{}\\sessions.csv", dir);
            let new = fs::metadata(&idx).is_err();
            let result = fs::OpenOptions::new().create(true).append(true).open(&idx).and_then(|mut file| {
                if new { writeln!(file, "session_id,start_utc,end_utc,game,minutes,samples,cpu_avg,game_cpu_p95,avail_p5_mb,commit_peak_pct,private_peak_mb,ws_peak_mb,page_reads_p95,disk_ms_p95,gpu_avg,file")?; }
                writeln!(file, "{}", csv_row(&row))
            });
            let (message, succeeded) = match result { Ok(()) => ("Session summary saved.".to_string(), true), Err(error) => (format!("Session history save failed: {}", error), false) };
            send(Res::OperationResult { message: message.clone(), succeeded });
            send(Res::Status(message));
            rotate(&format!("{}\\sessions", dir), 30);
        }
        Job::Export { status } => match export(j, &status) {
            Ok(path) => { send(Res::OperationResult { message: format!("Report saved: {}", path), succeeded: true }); send(Res::Exported(path)); }
            Err(error) => send(Res::OperationResult { message: format!("Report export failed: {}", error), succeeded: false }),
        },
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
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut v: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if v.len() <= keep { return; }
    v.sort();
    for (_, p) in v.iter().take(v.len() - keep) { let _ = fs::remove_file(p); }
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
fn scan_games() -> GameScanReport {
    let mut report = GameScanReport::default();
    let roots = steam_library_roots();
    report.steam_libraries = roots.len();
    let mut manifests_seen = 0usize;
    let mut installed_games = 0usize;
    let mut exe_candidates = 0usize;
    let mut games_needing_selection = 0usize;

    // Each returned path is a Steam root or a configured Steam library root.
    // Check every steamapps folder rather than assuming the HKCU default location.
    for root in &roots {
        let steamapps = root.join("steamapps");
        let rd = match fs::read_dir(&steamapps) {
            Ok(rd) => rd,
            Err(_) => { report.inaccessible_steam_libraries += 1; continue; }
        };
        for entry in rd {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => { report.steam_entry_errors += 1; continue; }
            };
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !(file_name.starts_with("appmanifest_") && file_name.ends_with(".acf")) { continue; }
            manifests_seen += 1;
            let contents = match fs::read_to_string(entry.path()) {
                Ok(contents) => contents,
                Err(_) => { report.unreadable_manifests += 1; continue; }
            };
            let Some((id, name, installdir)) = parse::appmanifest(&contents) else {
                report.malformed_manifests += 1;
                continue;
            };
            let install_path = steamapps.join("common").join(&installdir);
            if !install_path.is_dir() { continue; }

            installed_games += 1;
            let install_dir = install_path.to_string_lossy().into_owned();
            let paths = candidates(&install_dir, &installdir);
            if paths.is_empty() { games_needing_selection += 1; }
            else { exe_candidates += paths.len(); }
            let source = format!("steam:{}", id);
            if !report.games.iter().any(|game| game.source.eq_ignore_ascii_case(&source)) {
                report.games.push(Cand { name, source, paths, install_dir });
            }
        }
    }

    let epic_dir = std::path::PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if epic_dir.exists() {
        match fs::read_dir(&epic_dir) {
            Ok(rd) => for entry in rd {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(_) => { report.unreadable_epic_manifests += 1; continue; }
                };
                if entry.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("item")) {
                    match fs::read_to_string(entry.path()).ok().and_then(|text| parse::epic_manifest(&text)) {
                        Some((name, path, id)) => {
                            let install_dir = std::path::Path::new(&path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                            report.games.push(Cand { name, source: format!("epic:{}", id), paths: vec![path], install_dir });
                        }
                        None => report.unreadable_epic_manifests += 1,
                    }
                }
            },
            Err(_) => report.unreadable_epic_manifests += 1,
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
                format!("{}\\{}", reg_text(true, &registry_path, "path").unwrap_or_default().trim_end_matches('\\'), exe)
            };
            if let Some((install_dir, _)) = full.rsplit_once('\\') {
                let install_dir = install_dir.to_string();
                report.games.push(Cand {
                    name,
                    source: format!("gog:{}", key),
                    paths: vec![full],
                    install_dir,
                });
            }
        }
    }

    report.games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    log(&format!(
        "Store scan: Steam roots={} [{}], appmanifest files={}, installed Steam games={}, EXE candidates={}, games needing EXE selection={}, inaccessible Steam roots={}, Steam directory-entry errors={}, unreadable Steam manifests={}, malformed Steam manifests={}, unreadable Epic manifests={}, total discovered={}",
        roots.len(),
        roots.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("; "),
        manifests_seen,
        installed_games,
        exe_candidates,
        games_needing_selection,
        report.inaccessible_steam_libraries,
        report.steam_entry_errors,
        report.unreadable_manifests,
        report.malformed_manifests,
        report.unreadable_epic_manifests,
        report.games.len()
    ));
    report
}

fn sysinfo_result(info: &SysInfo) -> (String, bool) {
    let mut unavailable = Vec::new();
    if info.os.trim().is_empty() || info.os.eq_ignore_ascii_case("unknown") { unavailable.push("Windows version"); }
    if info.cpu.trim().is_empty() || info.cpu.eq_ignore_ascii_case("unknown") { unavailable.push("CPU"); }
    if info.ram.eq_ignore_ascii_case("RAM: unavailable") { unavailable.push("physical memory"); }
    if info.gpus.is_empty() { unavailable.push("graphics adapter"); }
    if info.display.eq_ignore_ascii_case("unknown") { unavailable.push("display mode"); }
    if info.plan.eq_ignore_ascii_case("unknown") { unavailable.push("active power plan"); }
    if info.commit.trim().is_empty() { unavailable.push("commit usage"); }
    if info.pagefile.trim().is_empty() { unavailable.push("pagefile configuration"); }
    if unavailable.is_empty() {
        ("Hardware inventory refreshed; primary system, display, graphics and memory fields were reported.".into(), true)
    } else {
        (format!("Hardware inventory is partial; unavailable: {}. Other reported fields remain available.", unavailable.join(", ")), false)
    }
}

// ---------------- Crash / Freeze Center ----------------
fn hex32(s: &str) -> String { s.parse::<u64>().map(|v| format!("0x{:X}", v)).unwrap_or_else(|_| s.to_string()) }
fn first_data(x: &str) -> String { x.split("<Data>").nth(1).and_then(|r| r.split('<').next()).map(parse::xml_unescape).unwrap_or_default() }
fn events(sessions: &[(i64, i64, String)]) -> (Vec<Ev>, String) {
    let days = 14u64;
    let tw = format!("TimeCreated[timediff(@SystemTime) <= {}]", days * 86_400_000);
    let sysq = format!("*[System[(Provider[@Name='Microsoft-Windows-WHEA-Logger'] or EventID=41 or EventID=6008 or EventID=1074 or EventID=4101 or EventID=46 or EventID=129 or EventID=153 or EventID=157 or EventID=1001) and {}]]", tw);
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
                let bc = d("BugcheckCode");
                let btn = d("PowerButtonTimestamp");
                let detail = if bc.is_empty() || bc == "0" { format!("No bugcheck recorded (power loss, hard hang or forced reset are all possible). Power button: {}. Sleep in progress: {}.", if btn.is_empty() || btn == "0" { "not pressed" } else { "pressed" }, if d("SleepInProgress").is_empty() { "?".into() } else { d("SleepInProgress") }) }
                             else { format!("Bugcheck {} recorded (a blue screen). Parameter 1: {}. Look for a minidump in C:\\Windows\\Minidump.", hex32(&bc), d("BugcheckParameter1")) };
                ("k41", 1, "Unexpected restart (Kernel-Power 41)".into(), detail)
            }
            (_, 6008) => ("6008", 2, "Previous shutdown was unexpected (EventLog 6008)".into(), "Windows did not shut down cleanly before this boot.".into()),
            (_, 1074) => ("1074", 4, format!("Restart/shutdown requested by {}", d("param1").rsplit('\\').next().unwrap_or("?")), format!("Reason: {}", d("param3"))),
            (p, 4101) if p.contains("Display") || p.is_empty() || p == "Display" => ("4101", 3, "Display driver stopped responding and recovered (4101)".into(), "A GPU timeout/reset (TDR). Check driver version; note whether it happens in-game.".into()),
            ("volmgr", 46) => ("46", 2, "Crash dump could not be initialized (volmgr 46)".into(), "If Windows blue-screens, no dump may be written. Keep a pagefile on C:.".into()),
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

// ---------------- system auditor / storage / commit ----------------
fn sysinfo(game_paths: &[String]) -> SysInfo {
    let mut s = SysInfo { os: os_text(), cpu: cpu_text(), ..Default::default() };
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
fn incident(r: IncidentReq) -> Result<(Vec<diag::Finding>, String, Vec<String>), String> {
    let dir = data_dir() + "\\incidents";
    fs::create_dir_all(&dir).map_err(|error| format!("could not create incident folder: {}", error))?;
    let safe: String = r.game.chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect();
    let base = format!("{}\\{}-{}", dir, file_stamp(), safe);
    let mut csvt = format!("# Boostopia {} incident · game {} · marked at unix {}\n{}\n", env!("CARGO_PKG_VERSION"), csv(&r.game), r.mark_unix, Sample::HEADER);
    for s in &r.samples { csvt.push_str(&s.csv()); csvt.push('\n'); }
    fs::write(format!("{}.csv", base), csvt).map_err(|error| format!("could not write incident sample CSV: {}", error))?;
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
    let mut txt = format!("Boostopia Black Box incident\nGame: {}\nSamples: {} (1/s), marked sample #{}\n\nFindings (possible directions, not proof):\n", r.game, r.samples.len(), mark);
    for f in &findings { txt.push_str(&format!("- {}\n  evidence: {}\n  try: {}\n", f.title, f.evidence, f.hint)); }
    txt.push_str(&format!("\nWindows events within 5 min: {}\n", if evs.is_empty() { "none (warning level or worse)".to_string() } else { evs.join("\n  ") }));
    let txt_path = format!("{}.txt", base);
    fs::write(&txt_path, parse::redact(&txt, &user_name())).map_err(|error| format!("could not write incident report: {}", error))?;
    rotate(&dir, 60);
    log(&format!("incident saved {} ({} findings)", base, findings.len()));
    Ok((findings, txt_path, evs))
}


// ---------------- export (redacted) ----------------
fn export(j: &Journal, status: &str) -> Result<String, String> {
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
    fs::create_dir_all(&dir).map_err(|error| format!("could not create reports folder: {}", error))?;
    let p = format!("{}\\report-{}.txt", dir, file_stamp());
    fs::write(&p, parse::redact(&t, &user_name())).map_err(|error| format!("could not write report: {}", error))?;
    Ok(p)
}
