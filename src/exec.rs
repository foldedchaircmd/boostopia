//! Everything that changes the system lives here. Runs on the single worker thread, or inside the
//! one-shot elevated helper (`Boostopia.exe --helper <request>`), never on the UI thread.
use crate::win::{self, *};
use boostopia::core::cleanup;
use boostopia::core::journal::*;
use boostopia::core::kv::{join, split};
use boostopia::core::parse;
use boostopia::core::profiles;
use std::fs;

// ---------------- tweak catalogue (re-classified; TDR + VBS removed) ----------------
#[derive(Clone, Copy)]
pub enum V { D(u32), S(&'static str) }
pub struct RegOp { pub hklm: bool, pub path: &'static str, pub name: &'static str, pub on: V }
#[derive(Clone, Copy, PartialEq)]
pub enum Extra { No, Svc(&'static str), Hiber, Disk, Plan }
pub struct Tweak { pub id: &'static str, pub section: &'static str, pub name: &'static str, pub desc: &'static str, pub rec: bool, pub reboot: bool, pub ops: &'static [RegOp], pub extra: Extra }
const GD: &str = "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers";
const fn r(hklm: bool, path: &'static str, name: &'static str, on: V) -> RegOp { RegOp { hklm, path, name, on } }
pub const SECTIONS: [&str; 5] = ["Gaming preference", "Troubleshooting", "Windows preferences", "Maintenance", "Advanced services"];
pub static TWEAKS: &[Tweak] = &[
    Tweak { id: "gamedvr", section: "Gaming preference", name: "Game DVR / background recording off", desc: "Disables Xbox Game Bar capture + background recording. Skip if you record clips.", rec: true, reboot: false, extra: Extra::No, ops: &[r(false, "System\\GameConfigStore", "GameDVR_Enabled", V::D(0)), r(false, "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled", V::D(0))] },
    Tweak { id: "mpo", section: "Troubleshooting", name: "Multiplane Overlay (MPO) off", desc: "Only for black squares / flicker with a browser beside a game. Undocumented; reboot, then A/B test.", rec: false, reboot: true, extra: Extra::No, ops: &[r(true, "SOFTWARE\\Microsoft\\Windows\\Dwm", "OverlayTestMode", V::D(5))] },
    Tweak { id: "hags", section: "Troubleshooting", name: "Hardware GPU scheduling off", desc: "A/B test only; results vary by driver and game. Reboot needed.", rec: false, reboot: true, extra: Extra::No, ops: &[r(true, GD, "HwSchMode", V::D(1))] },
    Tweak { id: "webview", section: "Troubleshooting", name: "WebView2 apps: GPU off", desc: "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--disable-gpu (Zephium/Helium etc.). Restart those apps.", rec: false, reboot: false, extra: Extra::No, ops: &[r(false, "Environment", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", V::S("--disable-gpu"))] },
    Tweak { id: "disk", section: "Troubleshooting", name: "HDD never sleeps (current plan, mains)", desc: "Only if loading stalls match disk spin-up in Black Box. Refuses if the old timeout can't be read.", rec: false, reboot: false, extra: Extra::Disk, ops: &[] },
    Tweak { id: "transp", section: "Windows preferences", name: "Window transparency off", desc: "Cosmetic. No measured FPS gain.", rec: false, reboot: false, extra: Extra::No, ops: &[r(false, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency", V::D(0))] },
    Tweak { id: "throttle", section: "Windows preferences", name: "Power throttling off (machine-wide)", desc: "Global policy: background apps stop being slowed down. Uses more power.", rec: false, reboot: false, extra: Extra::No, ops: &[r(true, "SYSTEM\\CurrentControlSet\\Control\\Power\\PowerThrottling", "PowerThrottlingOff", V::D(1))] },
    Tweak { id: "bgapps", section: "Windows preferences", name: "Store apps: no background running", desc: "Affects Store apps only, not normal desktop programs.", rec: false, reboot: false, extra: Extra::No, ops: &[r(false, "Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications", "GlobalUserDisabled", V::D(1))] },
    Tweak { id: "widgets", section: "Windows preferences", name: "Widgets / News policy off", desc: "Policy value; effect depends on the Windows version.", rec: false, reboot: false, extra: Extra::No, ops: &[r(true, "SOFTWARE\\Policies\\Microsoft\\Dsh", "AllowNewsAndInterests", V::D(0))] },
    Tweak { id: "edge", section: "Windows preferences", name: "Edge startup boost + background off", desc: "Only matters if Edge is installed. Edge policy.", rec: false, reboot: false, extra: Extra::No, ops: &[r(true, "SOFTWARE\\Policies\\Microsoft\\Edge", "StartupBoostEnabled", V::D(0)), r(true, "SOFTWARE\\Policies\\Microsoft\\Edge", "BackgroundModeEnabled", V::D(0))] },
    Tweak { id: "consumer", section: "Windows preferences", name: "Consumer features / suggestions off", desc: "Fewer promoted apps. Privacy preference, not FPS.", rec: false, reboot: false, extra: Extra::No, ops: &[r(true, "SOFTWARE\\Policies\\Microsoft\\Windows\\CloudContent", "DisableWindowsConsumerFeatures", V::D(1))] },
    Tweak { id: "faststart", section: "Maintenance", name: "Fast Startup off", desc: "Shutdown becomes a full restart. Boot behaviour, not FPS.", rec: false, reboot: false, extra: Extra::No, ops: &[r(true, "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power", "HiberbootEnabled", V::D(0))] },
    Tweak { id: "hiber", section: "Maintenance", name: "Hibernation off (frees disk space)", desc: "Removes hiberfil.sys; also disables Fast Startup. Storage only.", rec: false, reboot: false, extra: Extra::Hiber, ops: &[] },
    Tweak { id: "plan", section: "Maintenance", name: "High-performance power plan (always)", desc: "Balanced already boosts on demand; more idle power. Prefer the per-game option.", rec: false, reboot: false, extra: Extra::Plan, ops: &[] },
    Tweak { id: "sysmain", section: "Advanced services", name: "SysMain (Superfetch) disabled", desc: "Prefetch helps HDD games (your A:). Start type + running state are snapshotted.", rec: false, reboot: false, extra: Extra::Svc("SysMain"), ops: &[] },
    Tweak { id: "diagtrack", section: "Advanced services", name: "DiagTrack (telemetry) disabled", desc: "Privacy preference. No measured in-game gain.", rec: false, reboot: false, extra: Extra::Svc("DiagTrack"), ops: &[] },
];
pub fn tweak(id: &str) -> Option<&'static Tweak> { TWEAKS.iter().find(|t| t.id == id) }
pub fn tweak_admin(t: &Tweak) -> bool { t.ops.iter().any(|o| o.hklm) || !matches!(t.extra, Extra::No | Extra::Plan) }
fn target(v: V) -> RegVal { match v { V::D(d) => RegVal::dword(d), V::S(s) => RegVal::sz(s) } }
fn gkey(t: &Tweak) -> String { format!("tweak:{}", t.id) }

#[derive(Clone, Copy, Debug, Default)]
pub struct TwView { pub owned: bool, pub already: bool, pub conflicts: usize }

// ---------------- journal store ----------------
pub fn journal_path() -> String { format!("{}\\journal.txt", data_dir()) }
pub fn load_journal() -> Journal { Journal::parse(&fs::read_to_string(journal_path()).unwrap_or_default()) }
pub fn save_journal(j: &Journal) -> Result<(), String> { let _ = fs::create_dir_all(data_dir()); atomic_write(&journal_path(), j.text().as_bytes()) }
fn now() -> u64 { unix_now() as u64 }

/// Records `op` durably, runs `apply`, verifies via `check`; marks Applied only on success.
fn journaled(j: &mut Journal, group: &str, op: Op, apply: impl FnOnce() -> Result<(), String>, check: impl FnOnce() -> bool) -> Result<u64, String> {
    let id = j.begin(group, op, now());
    save_journal(j).map_err(|e| format!("could not write the undo journal ({}); nothing changed", e))?;
    match apply() {
        Ok(()) if check() => { j.set_state(id, State::Applied); let _ = save_journal(j); Ok(id) }
        Ok(()) => { let e = j.entries.iter().find(|e| e.id == id).cloned(); if let Some(e) = e { let _ = restore_entry(&e); } j.remove(id); let _ = save_journal(j); Err("change did not stick (verification failed); rolled back".into()) }
        Err(m) => { j.remove(id); let _ = save_journal(j); Err(m) }
    }
}

fn reg_apply(j: &mut Journal, group: &str, hklm: bool, path: &str, name: &str, after: RegVal) -> Result<bool, String> {
    let before = reg_read(hklm, path, name).map_err(|e| format!("cannot read {} (error {})", name, e))?;
    if before == after { return Ok(false); }
    if !key_exists(hklm, path) {
        journaled(j, group, Op::Key { hklm, path: path.into() }, || Ok(()), || true)?;
    }
    let a2 = after.clone();
    let (p, n) = (path.to_string(), name.to_string());
    journaled(j, group, Op::Reg { hklm, path: path.into(), name: name.into(), before, after: after.clone() },
        move || reg_write(hklm, &p, &n, &a2).map(|_| ()).map_err(|e| if e == 5 { "access denied (needs administrator)".to_string() } else { format!("registry write failed (error {})", e) }),
        || reg_read(hklm, path, name).ok() == Some(after))?;
    if path == "Environment" { broadcast_env(); }
    Ok(true)
}

pub fn tweak_states(j: &Journal) -> Vec<TwView> {
    TWEAKS.iter().map(|t| {
        let g = gkey(t);
        let already = match t.extra {
            Extra::No => !t.ops.is_empty() && t.ops.iter().all(|o| reg_read(o.hklm, o.path, o.name).ok() == Some(target(o.on))),
            Extra::Svc(s) => svc_get(s).map(|x| x.start == 4 && !x.running).unwrap_or(false),
            Extra::Hiber => reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled") == Some(0),
            Extra::Disk => scheme_active().and_then(|s| pval_read(&s, SUB_DISK, DISKIDLE)) == Some(0),
            Extra::Plan => scheme_active().as_deref() == Some(SCHEME_HIGH),
        };
        TwView { owned: j.owns(&g), already, conflicts: j.group_conflicts(&g) }
    }).collect()
}

pub fn tweak_on(j: &mut Journal, t: &Tweak) -> Result<String, String> {
    let g = gkey(t);
    let mark = j.next_id;
    let mut changed = 0;
    let res: Result<(), String> = (|| {
        for o in t.ops { if reg_apply(j, &g, o.hklm, o.path, o.name, target(o.on))? { changed += 1; } }
        match t.extra {
            Extra::No => {}
            Extra::Svc(s) => {
                let before = svc_get(s)?;
                let after = SvcState { start: 4, delayed: false, running: false };
                if before != after {
                    journaled(j, &g, Op::Svc { name: s.into(), before, after }, || { svc_set_config(s, 4, false)?; if before.running { svc_stop(s)?; } Ok(()) }, || svc_get(s).map(|x| x.start == 4 && !x.running).unwrap_or(false))?;
                    changed += 1;
                }
            }
            Extra::Hiber => {
                let cur = reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled").ok_or("cannot read the current hibernation state; nothing changed")?;
                if cur != 0 {
                    journaled(j, &g, Op::Hiber { before: true, after: false }, || { let (c, o) = run("powercfg", &["/h", "off"]); if c == 0 { Ok(()) } else { Err(format!("powercfg /h off failed ({}): {}", c, o.trim())) } }, || reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled") == Some(0))?;
                    changed += 1;
                }
            }
            Extra::Disk => {
                let sch = scheme_active().ok_or("cannot read the active power plan; nothing changed")?;
                let cur = pval_read(&sch, SUB_DISK, DISKIDLE).ok_or("cannot read the current disk timeout; nothing changed")?;
                if cur != 0 {
                    let s2 = sch.clone();
                    journaled(j, &g, Op::PowerVal { scheme: sch.clone(), sub: SUB_DISK.into(), setting: DISKIDLE.into(), before: cur, after: 0 }, move || { pval_write(&s2, SUB_DISK, DISKIDLE, 0)?; scheme_set(&s2) }, || pval_read(&sch, SUB_DISK, DISKIDLE) == Some(0))?;
                    changed += 1;
                }
            }
            Extra::Plan => {
                let cur = scheme_active().ok_or("cannot read the active power plan; nothing changed")?;
                if cur != SCHEME_HIGH {
                    if scheme_name(SCHEME_HIGH).is_none() { return Err("this PC has no High performance plan".into()); }
                    journaled(j, &g, Op::Scheme { before: cur, after: SCHEME_HIGH.into() }, || scheme_set(SCHEME_HIGH), || scheme_active().as_deref() == Some(SCHEME_HIGH))?;
                    changed += 1;
                }
            }
        }
        Ok(())
    })();
    match res {
        Ok(()) if changed == 0 => Ok(format!("{}: already set before Boostopia - left alone (nothing to undo).", t.name)),
        Ok(()) => { log(&format!("tweak {} on ({} change(s))", t.id, changed)); Ok(format!("{}: on{}.", t.name, if t.reboot { " - reboot to take effect" } else { "" })) }
        Err(e) => {
            // roll back whatever this attempt already applied
            let ids: Vec<Entry> = j.undo_order(Some(&g)).into_iter().filter(|e| e.id >= mark).collect();
            let mut s = UndoSummary::default();
            for e in ids { s.add(restore_and_update(j, &e)); }
            let _ = save_journal(j);
            log(&format!("tweak {} failed: {}", t.id, e));
            Err(format!("{}: {}{}", t.name, e, if s.restored > 0 { format!(" (rolled back {} change(s))", s.restored) } else { String::new() }))
        }
    }
}

// ---------------- restore engine ----------------
#[derive(Debug, PartialEq)]
enum Probe { Before, After, Other(String), Unknown(String) }
fn probe(op: &Op) -> Probe {
    fn cmp<T: PartialEq + std::fmt::Debug>(c: T, b: &T, a: &T) -> Probe { if &c == a { Probe::After } else if &c == b { Probe::Before } else { Probe::Other(format!("{:?}", c)) } }
    match op {
        Op::Reg { hklm, path, name, before, after } => match reg_read(*hklm, path, name) { Ok(c) => cmp(c, before, after), Err(e) => Probe::Unknown(format!("read error {}", e)) },
        Op::Key { .. } => Probe::After,
        Op::Svc { name, before, after } => match svc_get(name) { Ok(c) => if c == *after { Probe::After } else if c == *before { Probe::Before } else { Probe::Other(format!("{:?}", c)) }, Err(e) => Probe::Unknown(e) },
        Op::Scheme { before, after } => match scheme_active() { Some(c) => cmp(c, before, after), None => Probe::Unknown("cannot read plan".into()) },
        Op::PowerVal { scheme, sub, setting, before, after } => match pval_read(scheme, sub, setting) { Some(c) => cmp(c, before, after), None => Probe::Unknown("cannot read power setting".into()) },
        Op::Hiber { before, after } => match reg_dword(true, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled") { Some(c) => cmp(c != 0, before, after), None => Probe::Unknown("cannot read hibernation".into()) },
        Op::FileTok { path, before, after, .. } => match fs::read_to_string(path) { Ok(t) => match parse::xmx_span(&t) { Ok((a, b)) => cmp(t[a..b].to_string(), before, after), Err(e) => Probe::Other(e) }, Err(e) => Probe::Unknown(e.to_string()) },
        Op::Prio { pid, created, path, before, after } => {
            if !same_process(*pid, *created, path) { return Probe::Before; } // process gone or PID reused: nothing of ours left
            match prio_get(*pid) { Some(c) => cmp(c, before, after), None => Probe::Unknown("cannot read priority".into()) }
        }
    }
}
fn write_before(op: &Op) -> Result<(), String> {
    match op {
        Op::Reg { hklm, path, name, before, .. } => { reg_write(*hklm, path, name, before).map_err(|e| format!("registry write error {}", e))?; if path == "Environment" { broadcast_env(); } Ok(()) }
        Op::Key { hklm, path } => reg_delete_key_if_empty(*hklm, path).map(|_| ()).map_err(|e| format!("key delete error {}", e)),
        Op::Svc { name, before, after } => {
            let cur = svc_get(name)?;
            let p = svc_plan(cur, *before, *after);
            if p.set_config { svc_set_config(name, before.start, before.delayed)?; }
            if p.start_it { svc_start(name)?; }
            if p.stop_it { svc_stop(name)?; }
            Ok(())
        }
        Op::Scheme { before, .. } => scheme_set(before),
        Op::PowerVal { scheme, sub, setting, before, .. } => { pval_write(scheme, sub, setting, *before)?; if scheme_active().as_deref() == Some(scheme.as_str()) { scheme_set(scheme)?; } Ok(()) }
        Op::Hiber { before, .. } => { let (c, o) = run("powercfg", &["/h", if *before { "on" } else { "off" }]); if c == 0 { Ok(()) } else { Err(format!("powercfg exit {}: {}", c, o.trim())) } }
        Op::FileTok { path, before, .. } => {
            let t = fs::read_to_string(path).map_err(|e| e.to_string())?;
            let (a, b) = parse::xmx_span(&t)?;
            let n = format!("{}{}{}", &t[..a], before, &t[b..]);
            if !parse::json_balanced(&n) { return Err("result would not be valid JSON; left unchanged".into()); }
            atomic_write(path, n.as_bytes())
        }
        Op::Prio { pid, before, .. } => if prio_set(*pid, *before) { Ok(()) } else { Err("cannot set priority".into()) },
    }
}
#[derive(Debug, PartialEq)]
pub enum Outcome { Restored, Already, Conflict(String), Failed(String) }
pub fn restore_entry(e: &Entry) -> Outcome {
    if let Op::Svc { name, before, after } = &e.op {
        // services restore config and run-state independently
        return match svc_get(name) {
            Err(m) => Outcome::Failed(m),
            Ok(cur) => {
                let p = svc_plan(cur, *before, *after);
                if p.nothing_left { return Outcome::Already; }
                match write_before(&e.op) { Err(m) => Outcome::Failed(m), Ok(()) => if p.conflict { Outcome::Conflict("start type changed outside Boostopia".into()) } else { Outcome::Restored } }
            }
        };
    }
    match probe(&e.op) {
        Probe::Before => Outcome::Already,
        Probe::Other(c) => Outcome::Conflict(c),
        Probe::Unknown(m) => Outcome::Failed(m),
        Probe::After => match write_before(&e.op) {
            Err(m) => Outcome::Failed(m),
            Ok(()) => match probe(&e.op) { Probe::Before => Outcome::Restored, _ if matches!(e.op, Op::Key { .. }) => Outcome::Restored, p => Outcome::Failed(format!("verify failed: {:?}", p)) },
        },
    }
}
fn restore_and_update(j: &mut Journal, e: &Entry) -> UndoSummary {
    let mut s = UndoSummary::default();
    if e.state == State::Conflict { s.conflicts += 1; return s; }
    let o = restore_entry(e);
    match &o {
        Outcome::Restored => { s.restored += 1; j.remove(e.id); }
        Outcome::Already => { s.already += 1; j.remove(e.id); }
        Outcome::Conflict(c) => {
            s.conflicts += 1;
            if matches!(e.op, Op::Prio { .. }) { j.remove(e.id); } else { j.set_state(e.id, State::Conflict); }
            log(&format!("restore conflict: {} (now {})", e.op.describe(), c));
        }
        Outcome::Failed(m) => { s.failed += 1; log(&format!("restore failed: {}: {}", e.op.describe(), m)); }
    }
    s
}
pub fn undo(j: &mut Journal, group: Option<&str>) -> UndoSummary {
    let mut s = UndoSummary::default();
    for e in j.undo_order(group) { s.add(restore_and_update(j, &e)); }
    let _ = save_journal(j);
    s
}
/// Startup recovery: decide what Pending entries mean now (crash between journal write and verify).
pub fn resolve_pendings(j: &mut Journal) -> usize {
    let pend: Vec<Entry> = j.entries.iter().filter(|e| e.state == State::Pending).cloned().collect();
    for e in &pend {
        match probe(&e.op) {
            Probe::After => j.set_state(e.id, State::Applied),
            Probe::Before => j.remove(e.id),
            Probe::Other(_) => j.set_state(e.id, State::Conflict),
            Probe::Unknown(_) => {}
        }
    }
    if !pend.is_empty() { let _ = save_journal(j); }
    pend.len()
}

// ---------------- requests that may need the elevated helper ----------------
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Tweak { id: String, on: bool },
    UndoAll,
    UndoGroup(String),
    ForgetConflicts,
    Purge { full: bool },
    RestorePoint,
    Wer { exe: String, on: bool, folder: String },
    Clean { cats: Vec<String> },
    Startup { key: String },
    Task { mode: u32, exe: String },
    Pz { path: String, gb: u32 },
    PzRestore,
}
impl Cmd {
    pub fn enc(&self) -> String {
        let f: Vec<String> = match self {
            Cmd::Tweak { id, on } => vec!["tweak".into(), id.clone(), (*on as u8).to_string()],
            Cmd::UndoAll => vec!["undoall".into()],
            Cmd::UndoGroup(g) => vec!["undogroup".into(), g.clone()],
            Cmd::ForgetConflicts => vec!["forget".into()],
            Cmd::Purge { full } => vec!["purge".into(), (*full as u8).to_string()],
            Cmd::RestorePoint => vec!["restorepoint".into()],
            Cmd::Wer { exe, on, folder } => vec!["wer".into(), exe.clone(), (*on as u8).to_string(), folder.clone()],
            Cmd::Clean { cats } => { let mut v = vec!["clean".to_string()]; v.extend(cats.iter().cloned()); v }
            Cmd::Startup { key } => vec!["startup".into(), key.clone()],
            Cmd::Task { mode, exe } => vec!["task".into(), mode.to_string(), exe.clone()],
            Cmd::Pz { path, gb } => vec!["pz".into(), path.clone(), gb.to_string()],
            Cmd::PzRestore => vec!["pzrestore".into()],
        };
        join(&f)
    }
    /// Strict parser: unknown verbs, bad ids or unsafe arguments are rejected.
    pub fn dec(l: &str) -> Option<Cmd> {
        let f = split(l);
        let b = |s: &String| s == "1";
        Some(match (f.first()?.as_str(), f.len()) {
            ("tweak", 3) => { tweak(&f[1])?; Cmd::Tweak { id: f[1].clone(), on: b(&f[2]) } }
            ("undoall", 1) => Cmd::UndoAll,
            ("undogroup", 2) => Cmd::UndoGroup(f[1].clone()),
            ("forget", 1) => Cmd::ForgetConflicts,
            ("purge", 2) => Cmd::Purge { full: b(&f[1]) },
            ("restorepoint", 1) => Cmd::RestorePoint,
            ("wer", 4) => { if !profiles::safe_exe_name(&f[1]) || f[3].contains("..") || f[3].len() < 4 { return None; } Cmd::Wer { exe: f[1].clone(), on: b(&f[2]), folder: f[3].clone() } }
            ("clean", n) if n >= 2 => { let cats: Vec<String> = f[1..].to_vec(); if cats.iter().any(|c| cleanup::cat(c).is_none()) { return None; } Cmd::Clean { cats } }
            ("startup", 2) => { if !f[1].contains('|') { return None; } Cmd::Startup { key: f[1].clone() } }
            ("task", 3) => { let m: u32 = f[1].parse().ok()?; if m > 2 || !f[2].to_lowercase().ends_with(".exe") { return None; } Cmd::Task { mode: m, exe: f[2].clone() } }
            ("pz", 3) => { if !f[1].to_lowercase().ends_with("\\projectzomboid64.json") { return None; } Cmd::Pz { path: f[1].clone(), gb: f[2].parse().ok().filter(|g| (1..=16).contains(g))? } }
            ("pzrestore", 1) => Cmd::PzRestore,
            _ => return None,
        })
    }
    pub fn needs_admin(&self, j: &Journal) -> bool {
        match self {
            Cmd::Tweak { id, .. } => tweak(id).map(tweak_admin).unwrap_or(true),
            Cmd::UndoAll | Cmd::ForgetConflicts => j.entries.iter().any(|e| entry_admin(&e.op)),
            Cmd::UndoGroup(g) => j.entries.iter().any(|e| &e.group == g && entry_admin(&e.op)),
            Cmd::Purge { .. } | Cmd::RestorePoint | Cmd::Wer { .. } => true,
            Cmd::Clean { cats } => cats.iter().any(|c| cleanup::cat(c).map(|x| x.admin).unwrap_or(true)),
            Cmd::Startup { key } => key.starts_with("HKLM") || key.starts_with("Common"),
            Cmd::Task { mode, .. } => *mode == 2,
            Cmd::Pz { path, .. } => !can_write(path),
            Cmd::PzRestore => j.entries.iter().any(|e| matches!(&e.op, Op::FileTok { path, .. } if !can_write(path))),
        }
    }
}
fn can_write(path: &str) -> bool { fs::OpenOptions::new().append(true).open(path).is_ok() }
fn entry_admin(op: &Op) -> bool {
    match op { Op::Reg { hklm, .. } | Op::Key { hklm, .. } => *hklm, Op::Svc { .. } | Op::Hiber { .. } | Op::PowerVal { .. } => true, Op::FileTok { path, .. } => !can_write(path), _ => false }
}

/// Executes one command against the journal. Ok(message) / Err(message), always honest.
pub fn exec(j: &mut Journal, c: &Cmd) -> Result<String, String> {
    match c {
        Cmd::Tweak { id, on } => {
            let t = tweak(id).ok_or("unknown tweak")?;
            if *on { tweak_on(j, t) } else {
                let g = gkey(t);
                if !j.has_group(&g) { return Ok(format!("{}: Boostopia did not change this, so there is nothing to undo.", t.name)); }
                let s = undo(j, Some(&g));
                Ok(format!("{}: {}", t.name, s.text()))
            }
        }
        Cmd::UndoAll => { let s = undo(j, None); log(&format!("undo all: {}", s.text())); Ok(s.text()) }
        Cmd::UndoGroup(g) => { let s = undo(j, Some(g)); Ok(s.text()) }
        Cmd::ForgetConflicts => { let n = j.entries.iter().filter(|e| e.state == State::Conflict).count(); j.entries.retain(|e| e.state != State::Conflict); save_journal(j)?; Ok(format!("Forgot {} conflicting entr{} (your newer values stay).", n, if n == 1 { "y" } else { "ies" })) }
        Cmd::Purge { full } => {
            let page = perf_info().map(|p| p.page).unwrap_or(4096);
            let b = mem_lists(page);
            let a0 = mem_status().map(|m| m.avail / 1048576);
            purge_standby(!*full).map_err(|e| format!("Standby purge: {}", e))?;
            std::thread::sleep(std::time::Duration::from_millis(300));
            let a1 = mem_status().map(|m| m.avail / 1048576);
            let msg = match (b, mem_lists(page)) {
                (Some(x), Some(y)) => format!("Standby purge ({}) OK. Free {} -> {} MB, standby {} -> {} MB. Available RAM did not change much: standby memory was already available.", if *full { "whole list" } else { "low priority" }, x.free_mb, y.free_mb, x.standby_mb, y.standby_mb),
                _ => format!("Standby purge OK (status checked). Available {} -> {}.", boostopia::core::diag::fmt_mb(a0), boostopia::core::diag::fmt_mb(a1)),
            };
            log(&msg);
            Ok(msg)
        }
        Cmd::RestorePoint => {
            // Supported cmdlet only; VSS size and restore-point frequency are NOT modified.
            let script = "$ErrorActionPreference='Stop'; try { Checkpoint-Computer -Description 'Boostopia' -RestorePointType MODIFY_SETTINGS -WarningVariable w 3>$null; if ($w) { 'SKIPPED: ' + $w } else { 'OK' } } catch { 'FAIL: ' + $_.Exception.Message }";
            let (_, out) = run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
            let o = out.trim().to_string();
            log(&format!("restore point: {}", o));
            if o.ends_with("OK") { Ok("Restore point created.".into()) }
            else if o.contains("SKIPPED") { Err(format!("Windows skipped it: a restore point was already made in the last 24 h, or System Protection is off. ({})", o.chars().take(200).collect::<String>())) }
            else { Err(format!("Could not create a restore point: {}", o.chars().take(300).collect::<String>())) }
        }
        Cmd::Wer { exe, on, folder } => {
            let g = format!("wer:{}", exe.to_lowercase());
            if !*on { if !j.has_group(&g) { return Ok("Crash dumps were not enabled by Boostopia.".into()); } return Ok(format!("Crash dumps off: {}", undo(j, Some(&g)).text())); }
            let _ = fs::create_dir_all(folder);
            let p = format!("SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\{}", exe);
            let ex: RegVal = RegVal::Val { ty: 2, data: folder.encode_utf16().chain(Some(0)).flat_map(|c| c.to_le_bytes()).collect() };
            let r = (|| { reg_apply(j, &g, true, &p, "DumpFolder", ex)?; reg_apply(j, &g, true, &p, "DumpType", RegVal::dword(1))?; reg_apply(j, &g, true, &p, "DumpCount", RegVal::dword(3))?; Ok::<(), String>(()) })();
            match r { Ok(()) => Ok(format!("Crash dumps on for {} (mini dumps, max 3) -> {}", exe, folder)), Err(e) => { let s = undo(j, Some(&g)); Err(format!("{} ({})", e, s.text())) } }
        }
        Cmd::Clean { cats } => clean(cats),
        Cmd::Startup { key } => startup_toggle(j, key),
        Cmd::Task { mode, exe } => task(*mode, exe),
        Cmd::Pz { path, gb } => pz_set(j, path, *gb),
        Cmd::PzRestore => { let gs: Vec<String> = j.groups().into_iter().filter(|g| g.starts_with("pz:")).collect(); if gs.is_empty() { return Err("Nothing to restore: Boostopia has not changed the heap.".into()); } let mut s = UndoSummary::default(); for g in gs { s.add(undo(j, Some(&g))); } Ok(format!("Java heap: {}", s.text())) }
    }
}

// ---------------- elevated helper protocol ----------------
pub const REQ_HEADER: &str = "BOOSTOPIA-REQ\t1";
/// Runs `cmds` elevated in a one-shot helper. The worker's journal is saved before and reloaded after.
pub fn run_helper(j: &mut Journal, cmds: &[Cmd]) -> Vec<Result<String, String>> {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let req = format!("{}\\req-{}.txt", dir, std::process::id());
    let out = format!("{}.out", req);
    let _ = fs::remove_file(&out);
    let mut text = format!("{}\n{}\n", REQ_HEADER, join(&["dir".into(), dir.clone()]));
    for c in cmds { text.push_str(&c.enc()); text.push('\n'); }
    let fail = |m: String| cmds.iter().map(|_| Err(m.clone())).collect::<Vec<_>>();
    if let Err(e) = save_journal(j) { return fail(format!("journal: {}", e)); }
    if let Err(e) = atomic_write(&req, text.as_bytes()) { return fail(e); }
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    log(&format!("asking for admin rights for: {}", cmds.iter().map(|c| c.enc().split('\t').next().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ")));
    let r = run_elevated_wait(&exe, &format!("--helper \"{}\"", req), 10 * 60_000);
    let _ = fs::remove_file(&req);
    *j = load_journal();
    match r {
        Err(e) => fail(e),
        Ok(_) => {
            let t = fs::read_to_string(&out).unwrap_or_default();
            let _ = fs::remove_file(&out);
            let mut res: Vec<Result<String, String>> = t.lines().map(|l| { let f = split(l); match (f.first().map(|s| s.as_str()), f.get(1)) { (Some("ok"), Some(m)) => Ok(m.clone()), (_, Some(m)) => Err(m.clone()), _ => Err("no result".into()) } }).collect();
            while res.len() < cmds.len() { res.push(Err("admin helper returned no result".into())); }
            res
        }
    }
}
/// Entry point of `--helper <file>` (already elevated by UAC).
pub fn helper_main(req: &str) -> i32 {
    let t = match fs::read_to_string(req) { Ok(t) => t, Err(_) => return 2 };
    let mut lines = t.lines();
    if lines.next() != Some(REQ_HEADER) { return 3; }
    let dirline = split(lines.next().unwrap_or(""));
    if dirline.len() != 2 || dirline[0] != "dir" { return 3; }
    // journal + logs belong to the user who asked, even when an admin account approved the prompt
    std::env::set_var("LOCALAPPDATA", dirline[1].trim_end_matches("\\Boostopia"));
    let mut j = load_journal();
    let mut out = String::new();
    for l in lines {
        if l.trim().is_empty() { continue; }
        let r = match Cmd::dec(l) { Some(c) => exec(&mut j, &c), None => Err("rejected request".into()) };
        out.push_str(&match r { Ok(m) => join(&["ok".into(), m]), Err(m) => join(&["err".into(), m]) });
        out.push('\n');
    }
    let _ = save_journal(&j);
    if atomic_write(&format!("{}.out", req), out.as_bytes()).is_ok() { 0 } else { 4 }
}

// ---------------- disk cleanup ----------------
pub fn env_lookup(k: &str) -> Option<String> { win::known(k) }
#[derive(Clone, Debug, Default)]
pub struct CleanPreviewReport {
    pub items: Vec<(String, u64, u64)>,
    pub unavailable_roots: u64,
    pub read_errors: u64,
    pub truncated_categories: u64,
    pub recycle_bin_unavailable: bool,
}
impl CleanPreviewReport {
    pub fn is_complete(&self) -> bool {
        self.unavailable_roots == 0 && self.read_errors == 0 && self.truncated_categories == 0 && !self.recycle_bin_unavailable
    }
    pub fn note(&self) -> String {
        let mut parts = Vec::new();
        if self.unavailable_roots > 0 { parts.push(format!("{} cleanup root(s) unavailable", self.unavailable_roots)); }
        if self.read_errors > 0 { parts.push(format!("{} read/enumeration error(s)", self.read_errors)); }
        if self.truncated_categories > 0 { parts.push(format!("{} category scan(s) reached the file limit", self.truncated_categories)); }
        if self.recycle_bin_unavailable { parts.push("Recycle Bin size could not be queried".into()); }
        parts.join("; ")
    }
}
pub fn clean_preview_report() -> CleanPreviewReport {
    let now = std::time::SystemTime::now();
    let mut report = CleanPreviewReport { recycle_bin_unavailable: false, ..Default::default() };
    for category in cleanup::CATS {
        if category.id == "bin" {
            match recycle_bin() {
                Some((bytes, files)) => report.items.push((category.id.to_string(), bytes, files)),
                None => { report.recycle_bin_unavailable = true; report.items.push((category.id.to_string(), 0, 0)); }
            }
            continue;
        }
        let resolved = cleanup::roots_report(category, &env_lookup);
        report.unavailable_roots += resolved.unavailable_roots;
        report.read_errors += resolved.read_errors;
        let mut tally = cleanup::Tally::default();
        for root in resolved.roots {
            let current = cleanup::walk(&root, category.min_age_h, false, 200_000, now);
            tally.files += current.files;
            tally.bytes += current.bytes;
            tally.unavailable_roots += current.unavailable_roots;
            tally.read_errors += current.read_errors;
            tally.truncated |= current.truncated;
        }
        report.unavailable_roots += tally.unavailable_roots;
        report.read_errors += tally.read_errors;
        if tally.truncated { report.truncated_categories += 1; }
        report.items.push((category.id.to_string(), tally.bytes, tally.files));
    }
    report
}
pub fn clean_preview() -> Vec<(String, u64, u64)> { clean_preview_report().items }
pub fn clean(cats: &[String]) -> Result<String, String> {
    let now = std::time::SystemTime::now();
    let (mut freed, mut files, mut failed) = (0u64, 0u64, 0u64);
    let mut parts = vec![];
    for id in cats {
        let c = cleanup::cat(id).ok_or("unknown category")?;
        if c.id == "bin" {
            let b = recycle_bin().map(|x| x.0).unwrap_or(0);
            match empty_recycle_bin() { Ok(()) => { freed += b; parts.push(format!("Recycle Bin {}", cleanup::fmt_bytes(b))); } Err(e) => parts.push(format!("Recycle Bin: {}", e)) }
            continue;
        }
        if c.id == "browser" && procs().iter().any(|p| ["chrome.exe", "msedge.exe", "brave.exe", "firefox.exe"].contains(&p.name.as_str())) { parts.push("browser caches skipped (a browser is open)".into()); continue; }
        let mut t = cleanup::Tally::default();
        for r in cleanup::roots(c, &env_lookup) { let x = cleanup::walk(&r, c.min_age_h, true, 200_000, now); t.files += x.files; t.bytes += x.bytes; t.failed += x.failed; t.failed_bytes += x.failed_bytes; }
        let got = t.bytes - t.failed_bytes;
        freed += got; files += t.files - t.failed; failed += t.failed;
        parts.push(format!("{} {}", c.name, cleanup::fmt_bytes(got)));
    }
    let msg = format!("Freed {} ({} files){}. {}", cleanup::fmt_bytes(freed), files, if failed > 0 { format!(", {} in use and skipped", failed) } else { String::new() }, parts.join(" · "));
    log(&format!("cleanup: {}", msg));
    Ok(msg)
}

// ---------------- startup apps (Task Manager-compatible StartupApproved, journaled) ----------------
#[derive(Clone, Debug)]
pub struct StartItem { pub key: String, pub name: String, pub cmd: String, pub place: String, pub enabled: bool, pub owned: bool, pub admin: bool, pub exe: String }
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
fn approved_path(key_scope: &str) -> (bool, String) {
    match key_scope { "HKCU" => (false, format!("{}\\Run", APPROVED)), "HKLM" => (true, format!("{}\\Run", APPROVED)), "HKLM32" => (true, format!("{}\\Run32", APPROVED)), "User" => (false, format!("{}\\StartupFolder", APPROVED)), _ => (true, format!("{}\\StartupFolder", APPROVED)) }
}
fn approved_enabled(v: &RegVal) -> bool { match v { RegVal::Val { data, .. } if !data.is_empty() => data[0] & 1 == 0, _ => true } }
fn exe_of(cmd: &str) -> String {
    let lc = cmd.trim().to_lowercase();
    let c = lc.as_str();
    let p = if let Some(r) = c.strip_prefix('"') { r.split('"').next().unwrap_or("") } else { c.split(".exe").next().map(|x| if c.to_lowercase().contains(".exe") { x } else { c }).unwrap_or(c) };
    let p = if c.starts_with('"') { p.to_string() } else if c.to_lowercase().contains(".exe") { format!("{}.exe", p) } else { p.to_string() };
    p.rsplit('\\').next().unwrap_or(&p).to_lowercase()
}
#[derive(Clone, Debug, Default)]
pub struct StartupInventoryReport {
    pub items: Vec<StartItem>,
    pub unavailable_sources: Vec<String>,
    pub enumeration_errors: u64,
    pub truncated_sources: u64,
}
impl StartupInventoryReport {
    pub fn is_complete(&self) -> bool {
        self.unavailable_sources.is_empty() && self.enumeration_errors == 0 && self.truncated_sources == 0
    }
    pub fn note(&self) -> String {
        let mut parts = Vec::new();
        if !self.unavailable_sources.is_empty() { parts.push(format!("unavailable: {}", self.unavailable_sources.join(", "))); }
        if self.enumeration_errors > 0 { parts.push(format!("{} enumeration error(s)", self.enumeration_errors)); }
        if self.truncated_sources > 0 { parts.push(format!("{} registry source(s) exceeded the 512-value limit", self.truncated_sources)); }
        parts.join("; ")
    }
}
fn startup_enabled(hklm: bool, path: &str, name: &str, report: &mut StartupInventoryReport) -> bool {
    match reg_read(hklm, path, name) {
        Ok(value) => approved_enabled(&value),
        Err(_) => { report.enumeration_errors += 1; true }
    }
}
pub fn startup_inventory_report(j: &Journal) -> StartupInventoryReport {
    let mut report = StartupInventoryReport::default();
    for (scope, hklm, path, place) in [("HKCU", false, RUN, "Your Run key"), ("HKLM", true, RUN, "All users Run key"), ("HKLM32", true, RUN32, "All users Run key (32-bit)")] {
        let (ah, ap) = approved_path(scope);
        let values = match win::reg_values_report(hklm, path) {
            Ok(values) => values,
            Err(error) => { report.unavailable_sources.push(format!("{} (registry error {})", place, error)); continue; }
        };
        report.enumeration_errors += values.enumeration_errors;
        if values.truncated { report.truncated_sources += 1; }
        for (name, value) in values.values {
            let cmd = value.as_text().unwrap_or_default();
            if name.is_empty() { continue; }
            let key = format!("{}|{}", scope, name);
            let enabled = startup_enabled(ah, &ap, &name, &mut report);
            report.items.push(StartItem { enabled, owned: j.has_group(&format!("startup:{}", key)), admin: hklm, exe: exe_of(&cmd), key, name, cmd, place: place.into() });
        }
    }
    for (scope, var, sub, place) in [("User", "APPDATA", "Microsoft\\Windows\\Start Menu\\Programs\\Startup", "Your Startup folder"), ("Common", "ProgramData", "Microsoft\\Windows\\Start Menu\\Programs\\StartUp", "All users Startup folder")] {
        let Some(base) = known(var) else {
            report.unavailable_sources.push(format!("{} ({} environment variable unavailable)", place, var));
            continue;
        };
        let dir = format!("{}\\{}", base, sub);
        let (ah, ap) = approved_path(scope);
        match fs::read_dir(&dir) {
            Ok(entries) => for entry in entries {
                let e = match entry { Ok(entry) => entry, Err(_) => { report.enumeration_errors += 1; continue; } };
                let n = e.file_name().to_string_lossy().to_string();
                if n.eq_ignore_ascii_case("desktop.ini") { continue; }
                let key = format!("{}|{}", scope, n);
                let enabled = startup_enabled(ah, &ap, &n, &mut report);
                report.items.push(StartItem { enabled, owned: j.has_group(&format!("startup:{}", key)), admin: scope == "Common", exe: n.trim_end_matches(".lnk").to_lowercase() + ".exe", cmd: format!("{}\\{}", dir, n), key, name: n, place: place.into() });
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => report.unavailable_sources.push(format!("{} ({})", place, error)),
        }
    }
    report
}
pub fn startup_items(j: &Journal) -> Vec<StartItem> { startup_inventory_report(j).items }
fn startup_toggle(j: &mut Journal, key: &str) -> Result<String, String> {
    let (scope, name) = key.split_once('|').ok_or("bad item")?;
    let g = format!("startup:{}", key);
    if j.has_group(&g) { let s = undo(j, Some(&g)); return Ok(format!("{}: {}", name, s.text())); }
    let (ah, ap) = approved_path(scope);
    let cur = reg_read(ah, &ap, name).map_err(|e| format!("cannot read state (error {})", e))?;
    let enable = !approved_enabled(&cur);
    // Same binary format Task Manager writes: 0x02/0x03 + 11 bytes (FILETIME when disabled).
    let mut data = vec![if enable { 2u8 } else { 3u8 }, 0, 0, 0];
    let t = unix_now() as u64 * 10_000_000 + 116_444_736_000_000_000;
    data.extend_from_slice(&(if enable { 0 } else { t }).to_le_bytes());
    reg_apply(j, &g, ah, &ap, name, RegVal::Val { ty: 3, data })?;
    log(&format!("startup {} {}", if enable { "enabled" } else { "disabled" }, key));
    Ok(format!("{} {} at next sign-in (undo any time).", name, if enable { "will start" } else { "won't start" }))
}

// ---------------- Start with Windows (scheduled task) ----------------
pub fn task_state() -> u32 {
    let (c, out) = run("schtasks", &["/query", "/tn", "BoostopiaApp", "/xml"]);
    if c != 0 { return 0; }
    if out.contains("HighestAvailable") { 2 } else { 1 }
}
fn task(mode: u32, exe: &str) -> Result<String, String> {
    let (c0, o0) = run("schtasks", &["/delete", "/tn", "BoostopiaApp", "/f"]);
    if mode == 0 {
        if c0 == 0 || task_state() == 0 { return Ok("Boostopia no longer starts with Windows.".into()); }
        return Err(format!("could not remove the startup task: {}", o0.trim()));
    }
    let tr = format!("\"{}\" --tray", exe);
    let rl = if mode == 2 { "highest" } else { "limited" };
    let (c, o) = run("schtasks", &["/create", "/tn", "BoostopiaApp", "/tr", &tr, "/sc", "onlogon", "/rl", rl, "/f"]);
    if c != 0 { return Err(format!("schtasks failed ({}): {}", c, o.trim())); }
    Ok(if mode == 2 { "Starts with Windows in Privileged mode (admin, no prompt). Needed for automatic standby purge.".into() } else { "Starts with Windows, hidden in the tray, without admin rights.".into() })
}

// ---------------- Project Zomboid heap ----------------
pub fn pz_set(j: &mut Journal, path: &str, gb: u32) -> Result<String, String> {
    let t = fs::read_to_string(path).map_err(|e| format!("cannot read config: {}", e))?;
    if !parse::json_balanced(&t) { return Err("ProjectZomboid64.json does not look like valid JSON; not touching it.".into()); }
    let (a, b) = parse::xmx_span(&t)?;
    let cur = t[a..b].to_string();
    let new_tok = format!("-Xmx{}g", gb);
    if cur == new_tok { return Ok(format!("Heap is already {} GB.", gb)); }
    let g = format!("pz:{}", profiles::normalize(path));
    // External change (Steam update) since our last edit: drop stale ownership instead of clobbering
    if let Some(e) = j.entries.iter().find(|e| e.group == g).cloned() { if let Op::FileTok { after, .. } = &e.op { if *after != cur { j.remove(e.id); log("PZ json changed outside Boostopia; previous journal entry dropped"); } } }
    let before = j.entries.iter().find(|e| e.group == g).and_then(|e| if let Op::FileTok { before, .. } = &e.op { Some(before.clone()) } else { None });
    let n = format!("{}{}{}", &t[..a], new_tok, &t[b..]);
    if !parse::json_balanced(&n) { return Err("edit would break the JSON; aborted".into()); }
    let dir = data_dir();
    let backup = format!("{}\\backup\\ProjectZomboid64-{:x}.json", dir, path.bytes().fold(5381u64, |h, c| h.wrapping_mul(33) ^ c as u64));
    if fs::metadata(&backup).is_err() { let _ = fs::create_dir_all(format!("{}\\backup", dir)); fs::copy(path, &backup).map_err(|e| format!("backup failed: {}", e))?; }
    // keep the ORIGINAL token as `before` across several edits
    j.entries.retain(|e| e.group != g);
    let orig = before.unwrap_or(cur.clone());
    let p2 = path.to_string();
    let n2 = n.clone();
    journaled(j, &g, Op::FileTok { path: path.into(), backup: backup.clone(), before: orig.clone(), after: new_tok.clone() }, move || atomic_write(&p2, n2.as_bytes()),
        || fs::read_to_string(path).ok().and_then(|t| parse::xmx_span(&t).ok().map(|(a, b)| t[a..b].to_string())) == Some(new_tok.clone()))?;
    log(&format!("PZ heap {} -> -Xmx{}g", cur, gb));
    Ok(format!("Maximum Java heap set to {} GB (was {}). Restart Project Zomboid. Backup: {}", gb, orig.trim_start_matches("-Xmx"), parse::redact(&backup, &user_name())))
}

// ---------------- v0.5 migration ----------------
/// v0.5 kept originals in C:\ProgramData\Boostopia\undo.ini. Convert them into journal entries
/// (owned changes) so Undo still restores the user's original values after upgrading.
pub fn migrate_v05(j: &mut Journal) -> Option<String> {
    let old = fs::read_to_string("C:\\ProgramData\\Boostopia\\undo.ini").ok()?;
    let mut n = 0;
    for l in old.lines() {
        let Some((k, v)) = l.rsplit_once('=') else { continue };
        let parts: Vec<&str> = k.split('|').collect();
        if parts.len() == 3 {
            let hklm = parts[0] == "1";
            let before = if v == "none" { RegVal::Absent } else { match v.parse::<u32>() { Ok(d) => RegVal::dword(d), Err(_) => continue } };
            let Ok(cur) = reg_read(hklm, parts[1], parts[2]) else { continue };
            if cur == before { continue; }
            let group = TWEAKS.iter().find(|t| t.ops.iter().any(|o| o.hklm == hklm && o.path == parts[1] && o.name == parts[2])).map(gkey).unwrap_or_else(|| "legacy-v0.5".into());
            let id = j.begin(&group, Op::Reg { hklm, path: parts[1].into(), name: parts[2].into(), before, after: cur }, now());
            j.set_state(id, State::Applied); n += 1;
        } else if k == "plan" {
            if scheme_active().as_deref() == Some(SCHEME_HIGH) && v != SCHEME_HIGH { let id = j.begin("tweak:plan", Op::Scheme { before: v.into(), after: SCHEME_HIGH.into() }, now()); j.set_state(id, State::Applied); n += 1; }
        } else if let Some(name) = k.strip_prefix("env|") {
            let before = if v == "none" { RegVal::Absent } else { RegVal::sz(v) };
            if let Ok(cur) = reg_read(false, "Environment", name) { if cur != before { let id = j.begin("tweak:webview", Op::Reg { hklm: false, path: "Environment".into(), name: name.into(), before, after: cur }, now()); j.set_state(id, State::Applied); n += 1; } }
        } else if k == "disk" {
            if let (Some(sch), Ok(b)) = (scheme_active(), v.parse::<u32>()) { if pval_read(&sch, SUB_DISK, DISKIDLE) == Some(0) && b != 0 { let id = j.begin("tweak:disk", Op::PowerVal { scheme: sch, sub: SUB_DISK.into(), setting: DISKIDLE.into(), before: b, after: 0 }, now()); j.set_state(id, State::Applied); n += 1; } }
        }
    }
    let kv: std::collections::HashMap<&str, &str> = old.lines().filter_map(|l| l.rsplit_once('=')).collect();
    if let (Some(orig), Some(path)) = (kv.get("pz_orig"), kv.get("pz_path")) {
        if let Ok(t) = fs::read_to_string(path) { if let Ok((a, b)) = parse::xmx_span(&t) { let cur = t[a..b].to_string(); if cur != *orig {
            let id = j.begin(&format!("pz:{}", profiles::normalize(path)), Op::FileTok { path: path.to_string(), backup: "C:\\ProgramData\\Boostopia\\ProjectZomboid64.json.bak".into(), before: orig.to_string(), after: cur }, now());
            j.set_state(id, State::Applied); n += 1; } } }
    }
    if n > 0 { let _ = save_journal(j); }
    Some(format!("Imported {} change(s) from Boostopia v0.5 so Undo still restores your originals.", n))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn cmd_roundtrip_and_rejection() {
        let cmds = vec![
            Cmd::Tweak { id: "mpo".into(), on: true }, Cmd::UndoAll, Cmd::UndoGroup("boost".into()), Cmd::ForgetConflicts, Cmd::Purge { full: false },
            Cmd::RestorePoint, Cmd::Wer { exe: "ProjectZomboid64.exe".into(), on: true, folder: "C:\\Users\\a\\AppData\\Local\\Boostopia\\dumps".into() },
            Cmd::Clean { cats: vec!["utemp".into(), "wu".into()] }, Cmd::Startup { key: "HKCU|Discord".into() }, Cmd::Task { mode: 2, exe: "C:\\x\\Boostopia.exe".into() },
            Cmd::Pz { path: "C:\\S\\ProjectZomboid64.json".into(), gb: 6 }, Cmd::PzRestore,
        ];
        for c in &cmds { assert_eq!(Cmd::dec(&c.enc()).as_ref(), Some(c)); }
        for bad in ["tweak\tnope\t1", "wer\t..\\x.exe\t1\tC:\\d", "clean\trm-rf", "pz\tC:\\Windows\\system.ini\t6", "pz\tC:\\a\\ProjectZomboid64.json\t99", "task\t5\tx.exe", "exec\tcmd.exe", ""] { assert!(Cmd::dec(bad).is_none(), "{}", bad); }
    }
    #[test]
    fn startup_exe_names() {
        assert_eq!(exe_of("\"C:\\Program Files\\Discord\\Update.exe\" --processStart Discord.exe"), "update.exe");
        assert_eq!(exe_of("C:\\Tools\\thing.exe /min"), "thing.exe");
        assert!(approved_enabled(&RegVal::Absent));
        assert!(!approved_enabled(&RegVal::Val { ty: 3, data: vec![3, 0, 0, 0] }));
        assert!(approved_enabled(&RegVal::Val { ty: 3, data: vec![2, 0, 0, 0] }));
    }
}
