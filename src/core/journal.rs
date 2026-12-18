//! Applied-change journal. Every system mutation is recorded (exact typed "before" + the exact
//! "after" Boostopia writes) and flushed BEFORE it happens, marked Applied only after it is
//! verified, and undone per operation with conflict detection:
//!   current == after  -> restore `before`
//!   current == before -> already restored, drop entry
//!   anything else     -> conflict: the user/Windows changed it since; leave it alone.
//! Ownership is never inferred from the current system state.
use super::kv::{hex, join, split, unhex};

pub const HEADER: &str = "BOOSTOPIA-JOURNAL";
pub const VERSION: u32 = 1;

/// Exact registry value: absent, or (type, raw bytes). Never coerced to DWORD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegVal { Absent, Val { ty: u32, data: Vec<u8> } }
impl RegVal {
    pub fn dword(v: u32) -> RegVal { RegVal::Val { ty: 4, data: v.to_le_bytes().to_vec() } }
    pub fn sz(s: &str) -> RegVal { RegVal::Val { ty: 1, data: s.encode_utf16().chain(Some(0)).flat_map(|c| c.to_le_bytes()).collect() } }
    pub fn as_dword(&self) -> Option<u32> {
        match self { RegVal::Val { ty: 4, data } if data.len() == 4 => Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]])), _ => None }
    }
    /// REG_SZ / REG_EXPAND_SZ as text (trailing NULs removed).
    pub fn as_text(&self) -> Option<String> {
        match self {
            RegVal::Val { ty: 1 | 2, data } => {
                let u: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                Some(String::from_utf16_lossy(&u).trim_end_matches('\0').to_string())
            }
            _ => None,
        }
    }
    fn enc(&self) -> String { match self { RegVal::Absent => "-".into(), RegVal::Val { ty, data } => format!("{}:{}", ty, hex(data)) } }
    fn dec(s: &str) -> Option<RegVal> {
        if s == "-" { return Some(RegVal::Absent); }
        let (t, h) = s.split_once(':')?;
        Some(RegVal::Val { ty: t.parse().ok()?, data: unhex(h)? })
    }
    pub fn show(&self) -> String {
        match self {
            RegVal::Absent => "(not set)".into(),
            v => if let Some(d) = v.as_dword() { d.to_string() } else if let Some(t) = v.as_text() { format!("\"{}\"", t) } else if let RegVal::Val { ty, data } = v { format!("type {} ({} bytes)", ty, data.len()) } else { String::new() },
        }
    }
}

/// Service configuration that Boostopia may touch. Trigger-start info is never modified, so it
/// survives untouched; only start type / delayed flag / running state are snapshotted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SvcState { pub start: u32, pub delayed: bool, pub running: bool }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Reg { hklm: bool, path: String, name: String, before: RegVal, after: RegVal },
    /// A registry key Boostopia created (deleted on undo only if still empty).
    Key { hklm: bool, path: String },
    Svc { name: String, before: SvcState, after: SvcState },
    Scheme { before: String, after: String },
    PowerVal { scheme: String, sub: String, setting: String, before: u32, after: u32 },
    Hiber { before: bool, after: bool },
    /// One token inside a text file (Project Zomboid -Xmx). `backup` = full copy taken first.
    FileTok { path: String, backup: String, before: String, after: String },
    /// Process priority; identity = pid + creation FILETIME + normalized image path.
    Prio { pid: u32, created: u64, path: String, before: u32, after: u32 },
}

impl Op {
    pub fn kind(&self) -> &'static str {
        match self { Op::Reg { .. } => "reg", Op::Key { .. } => "key", Op::Svc { .. } => "svc", Op::Scheme { .. } => "scheme", Op::PowerVal { .. } => "pval", Op::Hiber { .. } => "hiber", Op::FileTok { .. } => "file", Op::Prio { .. } => "prio" }
    }
    pub fn describe(&self) -> String {
        match self {
            Op::Reg { hklm, path, name, before, after } => format!("{}\\{}\\{}: {} -> {}", if *hklm { "HKLM" } else { "HKCU" }, path, name, before.show(), after.show()),
            Op::Key { hklm, path } => format!("created key {}\\{}", if *hklm { "HKLM" } else { "HKCU" }, path),
            Op::Svc { name, before, after } => format!("service {}: start {} -> {}, {} -> {}", name, start_name(before.start), start_name(after.start), if before.running { "running" } else { "stopped" }, if after.running { "running" } else { "stopped" }),
            Op::Scheme { before, after } => format!("power plan {} -> {}", before, after),
            Op::PowerVal { setting, before, after, .. } => format!("power setting {}: {} -> {}", setting, before, after),
            Op::Hiber { before, after } => format!("hibernation {} -> {}", onoff(*before), onoff(*after)),
            Op::FileTok { path, before, after, .. } => format!("{}: {} -> {}", path, before, after),
            Op::Prio { pid, path, before, after, .. } => format!("priority of {} (pid {}): {} -> {}", path.rsplit('\\').next().unwrap_or(path), pid, prio_name(*before), prio_name(*after)),
        }
    }
    fn enc(&self) -> Vec<String> {
        let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
        let sv = |s: &SvcState| format!("{}/{}/{}", s.start, s.delayed as u8, s.running as u8);
        match self {
            Op::Reg { hklm, path, name, before, after } => vec![b(*hklm), path.clone(), name.clone(), before.enc(), after.enc()],
            Op::Key { hklm, path } => vec![b(*hklm), path.clone()],
            Op::Svc { name, before, after } => vec![name.clone(), sv(before), sv(after)],
            Op::Scheme { before, after } => vec![before.clone(), after.clone()],
            Op::PowerVal { scheme, sub, setting, before, after } => vec![scheme.clone(), sub.clone(), setting.clone(), before.to_string(), after.to_string()],
            Op::Hiber { before, after } => vec![b(*before), b(*after)],
            Op::FileTok { path, backup, before, after } => vec![path.clone(), backup.clone(), before.clone(), after.clone()],
            Op::Prio { pid, created, path, before, after } => vec![pid.to_string(), created.to_string(), path.clone(), before.to_string(), after.to_string()],
        }
    }
    fn dec(kind: &str, f: &[String]) -> Option<Op> {
        let b = |s: &String| match s.as_str() { "1" => Some(true), "0" => Some(false), _ => None };
        let sv = |s: &String| -> Option<SvcState> {
            let p: Vec<&str> = s.split('/').collect();
            if p.len() != 3 { return None; }
            Some(SvcState { start: p[0].parse().ok()?, delayed: p[1] == "1", running: p[2] == "1" })
        };
        let need = |n: usize| if f.len() == n { Some(()) } else { None };
        Some(match kind {
            "reg" => { need(5)?; Op::Reg { hklm: b(&f[0])?, path: f[1].clone(), name: f[2].clone(), before: RegVal::dec(&f[3])?, after: RegVal::dec(&f[4])? } }
            "key" => { need(2)?; Op::Key { hklm: b(&f[0])?, path: f[1].clone() } }
            "svc" => { need(3)?; Op::Svc { name: f[0].clone(), before: sv(&f[1])?, after: sv(&f[2])? } }
            "scheme" => { need(2)?; Op::Scheme { before: f[0].clone(), after: f[1].clone() } }
            "pval" => { need(5)?; Op::PowerVal { scheme: f[0].clone(), sub: f[1].clone(), setting: f[2].clone(), before: f[3].parse().ok()?, after: f[4].parse().ok()? } }
            "hiber" => { need(2)?; Op::Hiber { before: b(&f[0])?, after: b(&f[1])? } }
            "file" => { need(4)?; Op::FileTok { path: f[0].clone(), backup: f[1].clone(), before: f[2].clone(), after: f[3].clone() } }
            "prio" => { need(5)?; Op::Prio { pid: f[0].parse().ok()?, created: f[1].parse().ok()?, path: f[2].clone(), before: f[3].parse().ok()?, after: f[4].parse().ok()? } }
            _ => return None,
        })
    }
}

pub fn onoff(b: bool) -> &'static str { if b { "on" } else { "off" } }
pub fn start_name(s: u32) -> &'static str { match s { 0 => "boot", 1 => "system", 2 => "automatic", 3 => "manual", 4 => "disabled", _ => "?" } }
pub fn prio_name(p: u32) -> &'static str {
    match p { 0x40 => "Idle", 0x4000 => "Below normal", 0x20 => "Normal", 0x8000 => "Above normal", 0x80 => "High", 0x100 => "Realtime", _ => "?" }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Pending, Applied, Conflict }
impl State {
    fn enc(self) -> &'static str { match self { State::Pending => "pending", State::Applied => "applied", State::Conflict => "conflict" } }
    fn dec(s: &str) -> Option<State> { match s { "pending" => Some(State::Pending), "applied" => Some(State::Applied), "conflict" => Some(State::Conflict), _ => None } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry { pub id: u64, pub group: String, pub ts: u64, pub state: State, pub op: Op }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Journal { pub next_id: u64, pub entries: Vec<Entry>, pub bad_lines: usize }

impl Journal {
    pub fn parse(t: &str) -> Journal {
        let mut j = Journal { next_id: 1, ..Default::default() };
        let mut lines = t.lines();
        match lines.next().map(split) {
            Some(h) if h.len() >= 3 && h[0] == HEADER => { j.next_id = h[2].parse().unwrap_or(1).max(1); }
            Some(_) => { j.bad_lines += 1; }
            None => return j,
        }
        for l in lines {
            if l.trim().is_empty() { continue; }
            let f = split(l);
            let e = (|| {
                if f.len() < 5 { return None; }
                Some(Entry { id: f[0].parse().ok()?, group: f[1].clone(), ts: f[2].parse().ok()?, state: State::dec(&f[3])?, op: Op::dec(&f[4], &f[5..])? })
            })();
            match e { Some(e) => { j.next_id = j.next_id.max(e.id + 1); j.entries.push(e); } None => j.bad_lines += 1 }
        }
        j
    }
    pub fn text(&self) -> String {
        let mut s = join(&[HEADER.into(), VERSION.to_string(), self.next_id.to_string()]);
        s.push('\n');
        for e in &self.entries {
            let mut f = vec![e.id.to_string(), e.group.clone(), e.ts.to_string(), e.state.enc().into(), e.op.kind().into()];
            f.extend(e.op.enc());
            s.push_str(&join(&f));
            s.push('\n');
        }
        s
    }
    /// Adds a Pending entry and returns its id. Caller must persist BEFORE mutating.
    pub fn begin(&mut self, group: &str, op: Op, ts: u64) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.entries.push(Entry { id, group: group.into(), ts, state: State::Pending, op });
        id
    }
    pub fn set_state(&mut self, id: u64, st: State) { if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) { e.state = st; } }
    pub fn remove(&mut self, id: u64) { self.entries.retain(|e| e.id != id); }
    pub fn owns(&self, group: &str) -> bool { self.entries.iter().any(|e| e.group == group && e.state != State::Conflict) }
    pub fn has_group(&self, group: &str) -> bool { self.entries.iter().any(|e| e.group == group) }
    pub fn group_conflicts(&self, group: &str) -> usize { self.entries.iter().filter(|e| e.group == group && e.state == State::Conflict).count() }
    /// Entries of a group (or all when None), newest first = undo order.
    pub fn undo_order(&self, group: Option<&str>) -> Vec<Entry> {
        let mut v: Vec<Entry> = self.entries.iter().filter(|e| group.map(|g| e.group == g).unwrap_or(true)).cloned().collect();
        v.sort_by(|a, b| b.id.cmp(&a.id));
        v
    }
    pub fn groups(&self) -> Vec<String> {
        let mut g: Vec<String> = vec![];
        for e in &self.entries { if !g.contains(&e.group) { g.push(e.group.clone()); } }
        g
    }
}

/// The restore decision for one operation, given the value read right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Restore, AlreadyRestored, Conflict }
pub fn decide<T: PartialEq>(current: &T, before: &T, after: &T) -> Decision {
    if current == after { Decision::Restore } else if current == before { Decision::AlreadyRestored } else { Decision::Conflict }
}

/// What a pending entry (crash between "journal written" and "mutation verified") means now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingFix { NowApplied, NeverHappened, Conflict }
pub fn resolve_pending<T: PartialEq>(current: &T, before: &T, after: &T) -> PendingFix {
    if current == after { PendingFix::NowApplied } else if current == before { PendingFix::NeverHappened } else { PendingFix::Conflict }
}

/// Service restore plan: start type and running state are restored independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SvcPlan { pub set_config: bool, pub start_it: bool, pub stop_it: bool, pub conflict: bool, pub nothing_left: bool }
pub fn svc_plan(cur: SvcState, before: SvcState, after: SvcState) -> SvcPlan {
    let mut p = SvcPlan::default();
    let cfg_changed = before.start != after.start || before.delayed != after.delayed;
    let cfg_cur = (cur.start, cur.delayed);
    if cfg_changed {
        if cfg_cur == (after.start, after.delayed) { p.set_config = true; }
        else if cfg_cur != (before.start, before.delayed) { p.conflict = true; }
    }
    if before.running != after.running {
        if cur.running == after.running {
            // Only undo the run-state change we made, never start/stop a service on a guess.
            if before.running { p.start_it = true; } else { p.stop_it = true; }
        }
        // cur.running == before.running: already back; otherwise impossible for a bool.
    }
    p.nothing_left = !p.set_config && !p.start_it && !p.stop_it && !p.conflict;
    p
}

/// Summary shown after Undo: never claims "everything reverted" when it was not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UndoSummary { pub restored: u32, pub already: u32, pub conflicts: u32, pub failed: u32 }
impl UndoSummary {
    pub fn add(&mut self, o: UndoSummary) { self.restored += o.restored; self.already += o.already; self.conflicts += o.conflicts; self.failed += o.failed; }
    pub fn text(&self) -> String {
        if self.restored + self.already + self.conflicts + self.failed == 0 { return "Nothing to undo: Boostopia has no active changes.".into(); }
        let mut p = vec![format!("{} restored", self.restored)];
        if self.already > 0 { p.push(format!("{} were already back", self.already)); }
        if self.conflicts > 0 { p.push(format!("{} changed outside Boostopia and left untouched", self.conflicts)); }
        if self.failed > 0 { p.push(format!("{} could not be restored (kept for retry)", self.failed)); }
        p.join(", ") + "."
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn all_ops() -> Vec<Op> {
        vec![
            Op::Reg { hklm: true, path: "SOFTWARE\\X, y\tz".into(), name: "N=1".into(), before: RegVal::Absent, after: RegVal::dword(5) },
            Op::Reg { hklm: false, path: "Environment".into(), name: "WEBVIEW2".into(), before: RegVal::sz("--x"), after: RegVal::Val { ty: 3, data: vec![0, 1, 2] } },
            Op::Reg { hklm: false, path: "P".into(), name: "".into(), before: RegVal::Val { ty: 11, data: 7u64.to_le_bytes().to_vec() }, after: RegVal::Val { ty: 2, data: vec![] } },
            Op::Key { hklm: true, path: "SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\Game.exe".into() },
            Op::Svc { name: "SysMain".into(), before: SvcState { start: 2, delayed: true, running: true }, after: SvcState { start: 4, delayed: false, running: false } },
            Op::Scheme { before: "381b4222-f694-41f0-9685-ff5bb260df2e".into(), after: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into() },
            Op::PowerVal { scheme: "a".into(), sub: "b".into(), setting: "c".into(), before: 1200, after: 0 },
            Op::Hiber { before: true, after: false },
            Op::FileTok { path: "C:\\S\\ProjectZomboid64.json".into(), backup: "C:\\b.bak".into(), before: "-Xmx3072m".into(), after: "-Xmx6g".into() },
            Op::Prio { pid: 1234, created: 133_000_000_000_000_000, path: "c:\\games\\pz.exe".into(), before: 0x20, after: 0x8000 },
        ]
    }
    #[test]
    fn serialize_roundtrip_every_op() {
        let mut j = Journal::default();
        for (i, op) in all_ops().into_iter().enumerate() { let id = j.begin(&format!("g{}", i % 3), op, 1000 + i as u64); if i % 2 == 0 { j.set_state(id, State::Applied); } }
        j.set_state(3, State::Conflict);
        let p = Journal::parse(&j.text());
        assert_eq!(p.entries, j.entries);
        assert_eq!(p.next_id, j.next_id);
        assert_eq!(p.bad_lines, 0);
    }
    #[test]
    fn corrupt_lines_are_counted_not_fatal() {
        let mut j = Journal::default();
        j.begin("a", Op::Hiber { before: true, after: false }, 1);
        let mut t = j.text();
        t.push_str("garbage line\n5\tg\t1\tapplied\treg\t1\tonly-two\n");
        let p = Journal::parse(&t);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.bad_lines, 2);
        assert_eq!(Journal::parse("").entries.len(), 0);
        // truncated write: header only
        assert_eq!(Journal::parse(&format!("{}\t1\t9\n", HEADER)).next_id, 9);
    }
    #[test]
    fn decisions() {
        let (b, a) = (RegVal::Absent, RegVal::dword(0));
        assert_eq!(decide(&RegVal::dword(0), &b, &a), Decision::Restore);
        assert_eq!(decide(&RegVal::Absent, &b, &a), Decision::AlreadyRestored);
        assert_eq!(decide(&RegVal::dword(1), &b, &a), Decision::Conflict);
        // same number but a different registry TYPE is a conflict, not a match
        assert_eq!(decide(&RegVal::Val { ty: 11, data: vec![0; 8] }, &b, &a), Decision::Conflict);
        assert_eq!(resolve_pending(&a, &b, &a), PendingFix::NowApplied);
        assert_eq!(resolve_pending(&b, &b, &a), PendingFix::NeverHappened);
        assert_eq!(resolve_pending(&RegVal::dword(7), &b, &a), PendingFix::Conflict);
    }
    #[test]
    fn service_plans() {
        let before = SvcState { start: 3, delayed: false, running: true };
        let after = SvcState { start: 4, delayed: false, running: false };
        // untouched since: restore config and start it again
        let p = svc_plan(after, before, after);
        assert!(p.set_config && p.start_it && !p.conflict);
        // user set it to automatic meanwhile: config conflict, but we still undo our stop
        let p = svc_plan(SvcState { start: 2, delayed: false, running: false }, before, after);
        assert!(p.conflict && !p.set_config && p.start_it);
        // user already started it again: do not touch run state
        let p = svc_plan(SvcState { start: 4, delayed: false, running: true }, before, after);
        assert!(p.set_config && !p.start_it && !p.stop_it);
        // was stopped before, we only changed start type: never start it
        let b2 = SvcState { start: 3, delayed: false, running: false };
        let a2 = SvcState { start: 4, delayed: false, running: false };
        let p = svc_plan(a2, b2, a2);
        assert!(p.set_config && !p.start_it);
        // everything already back
        assert!(svc_plan(b2, b2, a2).nothing_left);
        // delayed-auto flag restored too
        let b3 = SvcState { start: 2, delayed: true, running: true };
        let a3 = SvcState { start: 4, delayed: false, running: false };
        assert!(svc_plan(a3, b3, a3).set_config);
    }
    #[test]
    fn undo_order_and_ownership() {
        let mut j = Journal::default();
        let a = j.begin("t1", Op::Hiber { before: true, after: false }, 1);
        let b = j.begin("t1", Op::Scheme { before: "x".into(), after: "y".into() }, 2);
        let c = j.begin("t2", Op::Hiber { before: false, after: true }, 3);
        j.set_state(a, State::Applied); j.set_state(b, State::Applied); j.set_state(c, State::Conflict);
        let o: Vec<u64> = j.undo_order(Some("t1")).iter().map(|e| e.id).collect();
        assert_eq!(o, vec![b, a]);
        assert!(j.owns("t1"));
        assert!(!j.owns("t2"));
        assert_eq!(j.group_conflicts("t2"), 1);
        assert_eq!(j.undo_order(None).len(), 3);
        j.remove(a);
        assert_eq!(j.entries.len(), 2);
    }
    #[test]
    fn summary_text_is_honest() {
        assert!(UndoSummary::default().text().starts_with("Nothing"));
        let s = UndoSummary { restored: 12, already: 0, conflicts: 2, failed: 1 };
        assert_eq!(s.text(), "12 restored, 2 changed outside Boostopia and left untouched, 1 could not be restored (kept for retry).");
    }
    #[test]
    fn regval_helpers() {
        assert_eq!(RegVal::dword(10).as_dword(), Some(10));
        assert_eq!(RegVal::sz("abc").as_text().as_deref(), Some("abc"));
        assert_eq!(RegVal::Absent.as_dword(), None);
        assert_eq!(RegVal::Val { ty: 4, data: vec![1, 2] }.as_dword(), None);
    }
}
