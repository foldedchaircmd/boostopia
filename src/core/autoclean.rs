//! Smart Auto-Clean: a memory guardian that is OFF by default. It never runs on a single sample:
//! a trigger must hold for `sustain_s`, runs are separated by a cooldown that backs off when a
//! clean frees little (prevents trim/purge thrash = stutter), optional hard-fault evidence can be
//! required, and game-aware modes decide whether it may run while a game is active.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode { Always, PauseInGame, InGameStandbyOnly }
impl GameMode {
    pub fn from_u32(v: u32) -> GameMode { match v { 1 => GameMode::PauseInGame, 2 => GameMode::InGameStandbyOnly, _ => GameMode::Always } }
    pub fn to_u32(self) -> u32 { match self { GameMode::Always => 0, GameMode::PauseInGame => 1, GameMode::InGameStandbyOnly => 2 } }
}
/// 0 off, 1 low-priority standby only (gentle), 2 whole standby list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standby { Off, Low, Full }
impl Standby {
    pub fn from_u32(v: u32) -> Standby { match v { 1 => Standby::Low, 2 => Standby::Full, _ => Standby::Off } }
    pub fn to_u32(self) -> u32 { match self { Standby::Off => 0, Standby::Low => 1, Standby::Full => 2 } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub enabled: bool,
    pub avail_on: bool, pub avail_mb: u32,
    pub commit_on: bool, pub commit_pct: u32,
    pub standby_on: bool, pub standby_mb: u32, pub standby_free_mb: u32,
    pub interval_min: u32,
    pub on_game_exit: bool,
    pub sustain_s: u32,
    pub cooldown_min: u32,
    pub need_hardfaults: bool, pub hardfault_rate: u32,
    pub game_mode: GameMode,
    pub standby: Standby, pub trim: bool, pub temp: bool, pub bin: bool, pub dns: bool,
    pub notify: bool,
}
impl Default for Cfg {
    fn default() -> Cfg { Cfg::preset(0) }
}
impl Cfg {
    /// 0 = Off (safe defaults, disabled), 1 = Gentle, 2 = Gamer.
    pub fn preset(p: u32) -> Cfg {
        let base = Cfg {
            enabled: false, avail_on: true, avail_mb: 1200, commit_on: true, commit_pct: 90,
            standby_on: false, standby_mb: 2048, standby_free_mb: 512, interval_min: 0, on_game_exit: false,
            sustain_s: 30, cooldown_min: 15, need_hardfaults: false, hardfault_rate: 150,
            game_mode: GameMode::PauseInGame, standby: Standby::Low, trim: false, temp: false, bin: false, dns: false, notify: true,
        };
        match p {
            1 => Cfg { enabled: true, ..base },
            2 => Cfg { enabled: true, avail_mb: 1500, standby_on: true, standby_mb: 1024, standby_free_mb: 1024, sustain_s: 15, cooldown_min: 5,
                       game_mode: GameMode::InGameStandbyOnly, on_game_exit: true, ..base },
            _ => base,
        }
    }
    pub fn keys() -> &'static [&'static str] {
        &["ac_on", "ac_avail_on", "ac_avail", "ac_commit_on", "ac_commit", "ac_stby_on", "ac_stby", "ac_stby_free", "ac_interval", "ac_exit", "ac_sustain", "ac_cool", "ac_hf", "ac_hf_rate", "ac_mode", "ac_standby", "ac_trim", "ac_temp", "ac_bin", "ac_dns", "ac_notify"]
    }
    pub fn to_pairs(&self) -> Vec<(&'static str, String)> {
        let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
        let v = [b(self.enabled), b(self.avail_on), self.avail_mb.to_string(), b(self.commit_on), self.commit_pct.to_string(), b(self.standby_on), self.standby_mb.to_string(), self.standby_free_mb.to_string(), self.interval_min.to_string(), b(self.on_game_exit), self.sustain_s.to_string(), self.cooldown_min.to_string(), b(self.need_hardfaults), self.hardfault_rate.to_string(), self.game_mode.to_u32().to_string(), self.standby.to_u32().to_string(), b(self.trim), b(self.temp), b(self.bin), b(self.dns), b(self.notify)];
        Cfg::keys().iter().copied().zip(v).collect()
    }
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Cfg {
        let d = Cfg::default();
        let b = |k: &str, dv: bool| get(k).map(|v| v == "1").unwrap_or(dv);
        let n = |k: &str, dv: u32| get(k).and_then(|v| v.parse().ok()).unwrap_or(dv);
        Cfg {
            enabled: b("ac_on", d.enabled), avail_on: b("ac_avail_on", d.avail_on), avail_mb: n("ac_avail", d.avail_mb),
            commit_on: b("ac_commit_on", d.commit_on), commit_pct: n("ac_commit", d.commit_pct),
            standby_on: b("ac_stby_on", d.standby_on), standby_mb: n("ac_stby", d.standby_mb), standby_free_mb: n("ac_stby_free", d.standby_free_mb),
            interval_min: n("ac_interval", d.interval_min), on_game_exit: b("ac_exit", d.on_game_exit), sustain_s: n("ac_sustain", d.sustain_s),
            cooldown_min: n("ac_cool", d.cooldown_min), need_hardfaults: b("ac_hf", d.need_hardfaults), hardfault_rate: n("ac_hf_rate", d.hardfault_rate),
            game_mode: GameMode::from_u32(n("ac_mode", 1)), standby: Standby::from_u32(n("ac_standby", 1)), trim: b("ac_trim", d.trim),
            temp: b("ac_temp", d.temp), bin: b("ac_bin", d.bin), dns: b("ac_dns", d.dns), notify: b("ac_notify", d.notify),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub now_ms: u64,
    /// None = the read failed this tick. A missing reading never counts as pressure.
    pub avail_mb: Option<u64>,
    pub commit_pct: Option<u32>,
    pub standby_mb: Option<u64>,
    pub free_mb: Option<u64>,
    pub page_reads: Option<f64>,
    pub gaming: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger { LowAvail, HighCommit, StandbyBloat, Interval, GameExit, Manual }
impl Trigger {
    pub fn name(self) -> &'static str {
        match self { Trigger::LowAvail => "low available RAM", Trigger::HighCommit => "high commit", Trigger::StandbyBloat => "large standby + low free", Trigger::Interval => "timer", Trigger::GameExit => "game closed", Trigger::Manual => "manual" }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan { pub trigger: Trigger, pub standby: Standby, pub trim: bool, pub temp: bool, pub bin: bool, pub dns: bool, pub reason: String, pub in_game: bool }
impl Plan {
    pub fn is_empty(&self) -> bool { self.standby == Standby::Off && !self.trim && !self.temp && !self.bin && !self.dns }
    pub fn actions(&self) -> String {
        let mut v = vec![];
        match self.standby { Standby::Low => v.push("purge low-priority standby"), Standby::Full => v.push("purge standby list"), Standby::Off => {} }
        if self.trim { v.push("trim background working sets"); }
        if self.temp { v.push("clear old temp files"); }
        if self.bin { v.push("empty recycle bin"); }
        if self.dns { v.push("flush DNS"); }
        v.join(", ")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcState {
    pub since: [Option<u64>; 3],
    pub last_run: Option<u64>,
    pub last_interval: Option<u64>,
    pub was_gaming: bool,
    pub backoff: u32,
    /// Human-readable reason why a met condition did not fire (shown in the UI).
    pub waiting: String,
    /// What the last evaluation concluded (the UI reads this instead of guessing from `waiting`).
    pub phase: Phase,
    /// Enabled triggers whose required measurements were missing in the last sample.
    pub missing: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase { #[default] Pending, Off, Paused, OnlyInGame, NoTriggers, SensorWait, Sustaining, HardFault, Cooldown, Quiet }

/// Measurements that an ENABLED pressure trigger needs but this sample lacks.
/// A genuine 0 is `Some(0)` and is never reported here; disabled triggers are never reported.
pub fn missing_inputs(cfg: &Cfg, s: &Sample) -> Vec<&'static str> {
    let mut m = Vec::new();
    if cfg.avail_on && s.avail_mb.is_none() { m.push("Available RAM"); }
    if cfg.commit_on && s.commit_pct.is_none() { m.push("Commit charge"); }
    if cfg.standby_on {
        match (s.standby_mb, s.free_mb) {
            (None, None) => m.push("Standby cache and free memory"),
            (None, Some(_)) => m.push("Standby cache"),
            (Some(_), None) => m.push("Free memory"),
            _ => {}
        }
    }
    m
}

/// One-line Auto-Clean status for the UI.
pub fn status_line(cfg: &Cfg, st: &AcState, running: bool) -> String {
    if !cfg.enabled { return "Off. Nothing runs automatically. Windows already manages memory well; turn this on if you see real low-memory stutter.".into(); }
    if running { return "Cleaning now…".into(); }
    let also = if st.missing.is_empty() || st.phase == Phase::SensorWait { String::new() } else { format!(" Also waiting for sensor data: {}.", st.missing.join(", ")) };
    match st.phase {
        Phase::Off | Phase::Pending => "Armed - waiting for the first reading.".into(),
        Phase::Paused => "Paused while gaming - nothing runs until the game closes.".into(),
        Phase::OnlyInGame => "Armed - only runs while a game is active.".into(),
        Phase::NoTriggers => {
            let mut on = Vec::new();
            if cfg.interval_min > 0 { on.push("the timer"); }
            if cfg.on_game_exit { on.push("the game-close trigger"); }
            if on.is_empty() { "No triggers are enabled - nothing will run automatically.".into() }
            else { format!("Armed - no pressure triggers enabled; only {} can run.", on.join(" and ")) }
        }
        Phase::SensorWait => format!("Waiting for sensor data: {}.", st.missing.join(", ")),
        Phase::Sustaining => format!("Armed - waiting for sustained pressure: {}.{}", st.waiting, also),
        Phase::HardFault => format!("Armed - {}.{}", st.waiting, also),
        Phase::Cooldown => format!("Armed - cooldown: {}.{}", st.waiting, also),
        Phase::Quiet => "Armed - all enabled pressure triggers have data and are quiet.".into(),
    }
}

const MIN_GAP_MS: u64 = 60_000;

pub fn cooldown_ms(cfg: &Cfg, st: &AcState) -> u64 { (cfg.cooldown_min.max(1) as u64 * 60_000) << st.backoff.min(2) }

/// Pure decision function, called once per sample.
pub fn evaluate(cfg: &Cfg, st: &mut AcState, s: &Sample) -> Option<Plan> {
    let was_gaming = st.was_gaming;
    st.was_gaming = s.gaming;
    st.waiting.clear();
    st.missing.clear();
    if !cfg.enabled { st.since = [None; 3]; st.phase = Phase::Off; return None; }
    if st.last_interval.is_none() { st.last_interval = Some(s.now_ms); }
    let recent = st.last_run.map(|t| s.now_ms.saturating_sub(t) < MIN_GAP_MS).unwrap_or(false);

    // Game-aware gating.
    let in_game_only = cfg.game_mode == GameMode::InGameStandbyOnly;
    if s.gaming && cfg.game_mode == GameMode::PauseInGame { st.since = [None; 3]; st.phase = Phase::Paused; st.waiting = "paused while a game runs".into(); return None; }

    let plan = |trigger: Trigger, reason: String| -> Plan {
        if in_game_only && s.gaming {
            Plan { trigger, standby: if cfg.standby == Standby::Off { Standby::Low } else { cfg.standby }, trim: false, temp: false, bin: false, dns: false, reason, in_game: true }
        } else {
            Plan { trigger, standby: cfg.standby, trim: cfg.trim, temp: cfg.temp, bin: cfg.bin, dns: cfg.dns, reason, in_game: s.gaming }
        }
    };

    // One-shot: game just closed.
    if cfg.on_game_exit && was_gaming && !s.gaming && !recent && !in_game_only {
        st.last_run = Some(s.now_ms);
        st.last_interval = Some(s.now_ms);
        st.since = [None; 3];
        st.phase = Phase::Quiet;
        return Some(plan(Trigger::GameExit, "game closed".into()));
    }
    if in_game_only && !s.gaming { st.since = [None; 3]; st.phase = Phase::OnlyInGame; st.waiting = "only runs while a game is active".into(); return None; }

    // Pressure triggers need to be sustained. A missing measurement yields no condition at all
    // (never a fabricated 0), which also resets that trigger's sustain timer below.
    st.missing = missing_inputs(cfg, s);
    let conds: [Option<(Trigger, String)>; 3] = [
        if cfg.avail_on { match s.avail_mb { Some(a) if a < cfg.avail_mb as u64 => Some((Trigger::LowAvail, format!("available RAM {} MB < {} MB", a, cfg.avail_mb))), _ => None } } else { None },
        if cfg.commit_on { match s.commit_pct { Some(c) if c >= cfg.commit_pct => Some((Trigger::HighCommit, format!("commit {}% >= {}%", c, cfg.commit_pct))), _ => None } } else { None },
        if cfg.standby_on { match (s.standby_mb, s.free_mb) { (Some(sb), Some(fr)) if sb >= cfg.standby_mb as u64 && fr < cfg.standby_free_mb as u64 => Some((Trigger::StandbyBloat, format!("standby {} MB, free {} MB", sb, fr))), _ => None } } else { None },
    ];
    let mut fire: Option<(Trigger, String)> = None;
    let mut sustaining = false;
    for (i, c) in conds.iter().enumerate() {
        let Some((trig, why)) = c else { st.since[i] = None; continue; };
        let since = *st.since[i].get_or_insert(s.now_ms);
        let held = s.now_ms.saturating_sub(since);
        if held < cfg.sustain_s as u64 * 1000 { st.waiting = format!("{} for {} s (needs {} s)", why, held / 1000, cfg.sustain_s); sustaining = true; continue; }
        if fire.is_none() { fire = Some((*trig, format!("{} for {} s", why, held / 1000))); }
    }
    st.phase = if sustaining { Phase::Sustaining }
        else if !st.missing.is_empty() { Phase::SensorWait }
        else if !(cfg.avail_on || cfg.commit_on || cfg.standby_on) { Phase::NoTriggers }
        else { Phase::Quiet };
    if !st.missing.is_empty() && st.waiting.is_empty() { st.waiting = format!("Waiting for sensor data: {}", st.missing.join(", ")); }
    if let Some((trig, why)) = fire {
        if cfg.need_hardfaults {
            match s.page_reads {
                Some(r) if r >= cfg.hardfault_rate as f64 => {}
                Some(r) => { st.phase = Phase::HardFault; st.waiting = format!("{}, but hard-fault reads {:.0}/s < {}/s", why, r, cfg.hardfault_rate); return interval_check(cfg, st, s, &plan); }
                None => { st.phase = Phase::HardFault; st.waiting = format!("{}, hard-fault counter unavailable", why); return interval_check(cfg, st, s, &plan); }
            }
        }
        if let Some(t) = st.last_run {
            let cd = cooldown_ms(cfg, st);
            if s.now_ms.saturating_sub(t) < cd { st.phase = Phase::Cooldown; st.waiting = format!("{} (cooldown {} min left)", why, (cd - (s.now_ms - t)) / 60_000 + 1); return interval_check(cfg, st, s, &plan); }
        }
        st.last_run = Some(s.now_ms);
        st.since = [None; 3];
        return Some(plan(trig, why));
    }
    interval_check(cfg, st, s, &plan)
}

fn interval_check(cfg: &Cfg, st: &mut AcState, s: &Sample, plan: &dyn Fn(Trigger, String) -> Plan) -> Option<Plan> {
    if cfg.interval_min == 0 { return None; }
    let last = st.last_interval.unwrap_or(s.now_ms);
    if s.now_ms.saturating_sub(last) >= cfg.interval_min as u64 * 60_000 {
        st.last_interval = Some(s.now_ms);
        if st.last_run.map(|t| s.now_ms.saturating_sub(t) < MIN_GAP_MS).unwrap_or(false) { return None; }
        st.last_run = Some(s.now_ms);
        return Some(plan(Trigger::Interval, format!("every {} min", cfg.interval_min)));
    }
    None
}

/// Feed back what a pressure-triggered clean achieved; tiny gains double the cooldown (max 4x).
/// `avail_gain_mb` None = before/after could not be read: the back-off learns nothing from a missing measurement.
pub fn report(st: &mut AcState, trigger: Trigger, avail_gain_mb: Option<i64>) {
    if let (true, Some(avail_gain_mb)) = (matches!(trigger, Trigger::LowAvail | Trigger::HighCommit | Trigger::StandbyBloat), avail_gain_mb) {
        if avail_gain_mb < 150 { st.backoff = (st.backoff + 1).min(2); } else { st.backoff = 0; }
    }
}

// ---------- trim exclusions ----------
pub const CRITICAL: &[&str] = &["system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "dwm.exe", "audiodg.exe", "memcompression", "memory compression", "secure system", "fontdrvhost.exe", "boostopia.exe", "svchost.exe"];
/// Never trimmed by default: shell, launchers, anti-cheat, Java, voice/audio/streaming/capture, remote sessions.
pub const PROTECTED: &[&str] = &[
    "explorer.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "galaxyclient.exe", "java.exe", "javaw.exe",
    "easyanticheat.exe", "easyanticheat_eos.exe", "beservice.exe", "beclient.exe", "vgc.exe", "vgtray.exe", "faceitclient.exe",
    "discord.exe", "teamspeak.exe", "ts3client_win64.exe", "mumble.exe", "voicemeeter.exe", "voicemeeterpro.exe", "voicemeeter8.exe", "voicemeeter8x64.exe",
    "obs64.exe", "obs32.exe", "streamlabs obs.exe", "xsplit.core.exe", "nvcontainer.exe", "amdrsserv.exe", "radeonsoftware.exe",
    "spotify.exe", "vlc.exe", "mpv.exe", "mstsc.exe", "teamviewer.exe", "anydesk.exe", "parsecd.exe", "sunshine.exe",
    "shellexperiencehost.exe", "startmenuexperiencehost.exe", "textinputhost.exe", "sihost.exe", "ctfmon.exe", "searchhost.exe", "lockapp.exe", "logonui.exe",
];

pub struct TrimCtx<'a> { pub foreground: u32, pub game_tree: &'a [u32], pub user_excl: &'a [String] }
pub fn trim_allowed(pid: u32, name: &str, ctx: &TrimCtx) -> bool {
    let n = name.to_ascii_lowercase();
    if pid < 8 || pid == ctx.foreground || ctx.game_tree.contains(&pid) { return false; }
    if CRITICAL.contains(&n.as_str()) || PROTECTED.contains(&n.as_str()) { return false; }
    !ctx.user_excl.iter().any(|e| e.eq_ignore_ascii_case(&n))
}
/// All descendants of `root` (inclusive), from (pid, parent) pairs.
pub fn descendants(root: u32, pairs: &[(u32, u32)]) -> Vec<u32> {
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() {
        let p = out[i];
        for &(c, pp) in pairs { if pp == p && c != p && !out.contains(&c) { out.push(c); } }
        i += 1;
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;
    fn s(t: u64, avail: u64) -> Sample { Sample { now_ms: t * 1000, avail_mb: Some(avail), commit_pct: Some(50), ..Default::default() } }
    fn on() -> Cfg { Cfg { enabled: true, game_mode: GameMode::Always, ..Cfg::preset(1) } }

    #[test]
    fn disabled_never_fires() {
        let mut st = AcState::default();
        let c = Cfg::default();
        assert!(!c.enabled);
        for t in 0..10_000 { assert!(evaluate(&c, &mut st, &s(t, 10)).is_none()); }
    }
    #[test]
    fn needs_sustain_then_cooldown() {
        let c = on(); // avail < 1200 for 30 s, cooldown 15 min
        let mut st = AcState::default();
        for t in 0..30 { assert!(evaluate(&c, &mut st, &s(t, 800)).is_none(), "fired early at {}", t); }
        let p = evaluate(&c, &mut st, &s(30, 800)).expect("should fire after 30 s");
        assert_eq!(p.trigger, Trigger::LowAvail);
        // still low: cooldown blocks for 15 min
        for t in 31..(30 + 15 * 60) { assert!(evaluate(&c, &mut st, &s(t, 800)).is_none()); }
        assert!(st.waiting.contains("cooldown"));
        assert!(evaluate(&c, &mut st, &s(30 + 15 * 60, 800)).is_some());
    }
    #[test]
    fn a_blip_resets_sustain() {
        let c = on();
        let mut st = AcState::default();
        for t in 0..25 { evaluate(&c, &mut st, &s(t, 800)); }
        assert!(evaluate(&c, &mut st, &s(25, 4000)).is_none()); // recovered
        for t in 26..55 { assert!(evaluate(&c, &mut st, &s(t, 800)).is_none()); }
        assert!(evaluate(&c, &mut st, &s(56, 800)).is_some());
    }
    #[test]
    fn backoff_after_useless_clean() {
        let c = on();
        let mut st = AcState::default();
        for t in 0..=30 { evaluate(&c, &mut st, &s(t, 800)); }
        assert!(st.last_run.is_some());
        report(&mut st, Trigger::LowAvail, Some(20));
        assert_eq!(cooldown_ms(&c, &st), 30 * 60_000);
        report(&mut st, Trigger::LowAvail, Some(20));
        report(&mut st, Trigger::LowAvail, Some(20));
        assert_eq!(cooldown_ms(&c, &st), 60 * 60_000); // capped at 4x
        report(&mut st, Trigger::LowAvail, Some(900));
        assert_eq!(cooldown_ms(&c, &st), 15 * 60_000);
    }
    #[test]
    fn interval_timer() {
        let c = Cfg { avail_on: false, commit_on: false, interval_min: 30, ..on() };
        let mut st = AcState::default();
        let mut fires = vec![];
        for t in 0..(2 * 3600 + 5) { if let Some(p) = evaluate(&c, &mut st, &s(t, 9000)) { assert_eq!(p.trigger, Trigger::Interval); fires.push(t); } }
        assert_eq!(fires, vec![1800, 3600, 5400, 7200]);
    }
    #[test]
    fn pause_in_game() {
        let c = Cfg { game_mode: GameMode::PauseInGame, interval_min: 15, ..on() };
        let mut st = AcState::default();
        for t in 0..3600 { let mut x = s(t, 100); x.gaming = true; assert!(evaluate(&c, &mut st, &x).is_none()); }
        assert!(st.waiting.contains("paused"));
    }
    #[test]
    fn in_game_standby_only() {
        let c = Cfg { game_mode: GameMode::InGameStandbyOnly, trim: true, temp: true, dns: true, standby: Standby::Off, ..on() };
        let mut st = AcState::default();
        // not gaming: never
        for t in 0..100 { assert!(evaluate(&c, &mut st, &s(t, 100)).is_none()); }
        let mut got = None;
        for t in 100..200 { let mut x = s(t, 100); x.gaming = true; if let Some(p) = evaluate(&c, &mut st, &x) { got = Some(p); break; } }
        let p = got.expect("fires in game");
        assert_eq!(p.standby, Standby::Low);
        assert!(!p.trim && !p.temp && !p.dns && !p.bin && p.in_game);
    }
    #[test]
    fn game_exit_trigger() {
        let c = Cfg { avail_on: false, commit_on: false, on_game_exit: true, ..on() };
        let mut st = AcState::default();
        let mut x = s(0, 9000); x.gaming = true;
        assert!(evaluate(&c, &mut st, &x).is_none());
        let p = evaluate(&c, &mut st, &s(100, 9000)).expect("exit fires");
        assert_eq!(p.trigger, Trigger::GameExit);
        assert!(evaluate(&c, &mut st, &s(101, 9000)).is_none());
    }
    #[test]
    fn hard_fault_requirement() {
        let c = Cfg { need_hardfaults: true, hardfault_rate: 150, ..on() };
        let mut st = AcState::default();
        for t in 0..100 { let mut x = s(t, 500); x.page_reads = Some(20.0); assert!(evaluate(&c, &mut st, &x).is_none()); }
        assert!(st.waiting.contains("hard-fault"));
        for t in 100..200 { let mut x = s(t, 500); x.page_reads = None; assert!(evaluate(&c, &mut st, &x).is_none()); }
        assert!(st.waiting.contains("unavailable"));
        let mut x = s(200, 500); x.page_reads = Some(400.0);
        assert!(evaluate(&c, &mut st, &x).is_some());
    }
    #[test]
    fn standby_trigger_needs_both_numbers() {
        let c = Cfg { avail_on: false, commit_on: false, standby_on: true, standby_mb: 1024, standby_free_mb: 1024, sustain_s: 5, ..on() };
        let mut st = AcState::default();
        for t in 0..60 { let mut x = s(t, 5000); x.standby_mb = None; x.free_mb = None; assert!(evaluate(&c, &mut st, &x).is_none()); }
        let mut fired = false;
        for t in 60..80 { let mut x = s(t, 5000); x.standby_mb = Some(4000); x.free_mb = Some(300); if evaluate(&c, &mut st, &x).is_some() { fired = true; break; } }
        assert!(fired);
    }
    #[test]
    fn cfg_roundtrip() {
        let c = Cfg::preset(2);
        let pairs = c.to_pairs();
        let back = Cfg::from_lookup(|k| pairs.iter().find(|p| p.0 == k).map(|p| p.1.clone()));
        assert_eq!(back, c);
        assert_eq!(Cfg::from_lookup(|_| None), Cfg::default());
    }
    #[test]
    fn exclusions() {
        let tree = descendants(100, &[(101, 100), (102, 101), (200, 1), (100, 4)]);
        assert_eq!(tree, vec![100, 101, 102]);
        let ex = vec!["myeditor.exe".to_string()];
        let ctx = TrimCtx { foreground: 300, game_tree: &tree, user_excl: &ex };
        assert!(!trim_allowed(102, "crashpad.exe", &ctx)); // game descendant
        assert!(!trim_allowed(300, "chrome.exe", &ctx)); // foreground
        assert!(!trim_allowed(400, "Discord.exe", &ctx)); // voice
        assert!(!trim_allowed(401, "audiodg.exe", &ctx));
        assert!(!trim_allowed(402, "MyEditor.exe", &ctx)); // user exclusion
        assert!(trim_allowed(403, "chrome.exe", &ctx));
    }
    #[test]
    fn failed_reads_never_trigger_or_count_as_zero() {
        let c = on(); let mut st = AcState::default();
        for t in 0..600 { assert!(evaluate(&c, &mut st, &Sample { now_ms: t * 1000, ..Default::default() }).is_none(), "missing data fired at {}", t); }
        // a real 0 MB still counts as pressure
        let mut st2 = AcState::default(); let mut fired = false;
        for t in 0..40 { fired |= evaluate(&c, &mut st2, &s(t, 0)).is_some(); }
        assert!(fired);
    }
    #[test]
    fn unknown_gain_does_not_move_backoff() {
        let mut st = AcState::default(); report(&mut st, Trigger::LowAvail, None); assert_eq!(st.backoff, 0);
        report(&mut st, Trigger::LowAvail, Some(10)); assert_eq!(st.backoff, 1);
    }
    // ---- sensor readiness (missing measurements are reported, never treated as quiet or zero) ----
    fn smp(t: u64, avail: Option<u64>, commit: Option<u32>, sb: Option<u64>, fr: Option<u64>, gaming: bool) -> Sample {
        Sample { now_ms: t * 1000, avail_mb: avail, commit_pct: commit, standby_mb: sb, free_mb: fr, gaming, ..Default::default() }
    }
    #[test]
    fn gentle_missing_avail_is_reported() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        assert!(evaluate(&c, &mut st, &smp(0, None, Some(50), None, None, false)).is_none());
        assert_eq!(st.missing, vec!["Available RAM"]);
        assert_eq!(st.phase, Phase::SensorWait);
        assert_eq!(st.waiting, "Waiting for sensor data: Available RAM");
        assert!(status_line(&c, &st, false).contains("Waiting for sensor data: Available RAM"));
    }
    #[test]
    fn gentle_missing_commit_is_reported() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        assert!(evaluate(&c, &mut st, &smp(0, Some(5000), None, None, None, false)).is_none());
        assert_eq!(st.missing, vec!["Commit charge"]);
        assert_eq!(st.phase, Phase::SensorWait);
        assert!(status_line(&c, &st, false).contains("Waiting for sensor data: Commit charge"));
    }
    #[test]
    fn gamer_missing_standby_or_free_is_reported() {
        let c = Cfg::preset(2); let mut st = AcState::default();
        evaluate(&c, &mut st, &smp(0, Some(5000), Some(50), None, Some(2000), true));
        assert_eq!(st.missing, vec!["Standby cache"]); assert_eq!(st.phase, Phase::SensorWait);
        evaluate(&c, &mut st, &smp(1, Some(5000), Some(50), Some(100), None, true));
        assert_eq!(st.missing, vec!["Free memory"]); assert_eq!(st.phase, Phase::SensorWait);
        evaluate(&c, &mut st, &smp(2, Some(5000), Some(50), None, None, true));
        assert_eq!(st.missing, vec!["Standby cache and free memory"]);
        assert!(status_line(&c, &st, false).contains("Waiting for sensor data: Standby cache and free memory"));
    }
    #[test]
    fn multiple_missing_inputs_are_listed_together() {
        let mut st = AcState::default();
        evaluate(&Cfg::preset(1), &mut st, &Sample { now_ms: 0, ..Default::default() });
        assert_eq!(st.waiting, "Waiting for sensor data: Available RAM, Commit charge");
        let mut st2 = AcState::default();
        evaluate(&Cfg::preset(2), &mut st2, &Sample { now_ms: 0, gaming: true, ..Default::default() });
        assert_eq!(st2.waiting, "Waiting for sensor data: Available RAM, Commit charge, Standby cache and free memory");
    }
    #[test]
    fn missing_data_for_a_disabled_trigger_is_not_reported() {
        // Gentle has the standby trigger off, so absent standby/free numbers are fine.
        let c = Cfg::preset(1); let mut st = AcState::default();
        evaluate(&c, &mut st, &smp(0, Some(5000), Some(50), None, None, false));
        assert!(st.missing.is_empty()); assert_eq!(st.phase, Phase::Quiet);
        // Custom config: only commit enabled, RAM unreadable -> still fine.
        let c2 = Cfg { avail_on: false, standby_on: false, ..on() };
        evaluate(&c2, &mut st, &smp(1, None, Some(50), None, None, false));
        assert!(st.missing.is_empty()); assert_eq!(st.phase, Phase::Quiet);
    }
    #[test]
    fn genuine_zero_is_a_valid_reading() {
        let c = Cfg { standby_on: true, standby_mb: 1024, standby_free_mb: 1024, ..on() };
        let mut st = AcState::default();
        evaluate(&c, &mut st, &smp(0, Some(0), Some(0), Some(0), Some(0), false));
        assert!(st.missing.is_empty());
        assert_eq!(st.phase, Phase::Sustaining);
        assert!(st.waiting.contains("available RAM 0 MB < 1200 MB"), "{}", st.waiting);
        // zero commit with plenty of RAM is a measured, quiet reading
        let mut st2 = AcState::default();
        evaluate(&on(), &mut st2, &smp(0, Some(5000), Some(0), None, None, false));
        assert!(st2.missing.is_empty()); assert_eq!(st2.phase, Phase::Quiet);
    }
    #[test]
    fn fully_measured_quiet_is_quiet() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        for t in 0..5 { assert!(evaluate(&c, &mut st, &s(t, 5000)).is_none()); }
        assert_eq!(st.phase, Phase::Quiet); assert!(st.waiting.is_empty()); assert!(st.missing.is_empty());
        assert!(status_line(&c, &st, false).contains("all enabled pressure triggers have data and are quiet"));
    }
    #[test]
    fn avail_trigger_still_fires_when_commit_is_missing() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        evaluate(&c, &mut st, &smp(0, Some(500), None, None, None, false));
        assert_eq!(st.phase, Phase::Sustaining);
        let line = status_line(&c, &st, false);
        assert!(line.contains("sustained pressure") && line.contains("Also waiting for sensor data: Commit charge"), "{}", line);
        let mut fired = None;
        for t in 1..40 { if let Some(p) = evaluate(&c, &mut st, &smp(t, Some(500), None, None, None, false)) { fired = Some(p.trigger); break; } }
        assert_eq!(fired, Some(Trigger::LowAvail));
    }
    #[test]
    fn interval_timer_runs_without_pressure_sensors() {
        let c = Cfg { interval_min: 1, ..on() }; let mut st = AcState::default();
        let mut fired_at = None;
        for t in 0..=70 {
            if let Some(p) = evaluate(&c, &mut st, &Sample { now_ms: t * 1000, ..Default::default() }) { fired_at = Some((t, p.trigger)); break; }
            assert_eq!(st.phase, Phase::SensorWait);
        }
        assert_eq!(fired_at, Some((60, Trigger::Interval)));
    }
    #[test]
    fn game_exit_is_unaffected_by_missing_sensors() {
        let c = Cfg { on_game_exit: true, ..on() }; let mut st = AcState::default();
        assert!(evaluate(&c, &mut st, &Sample { now_ms: 0, gaming: true, ..Default::default() }).is_none());
        let p = evaluate(&c, &mut st, &Sample { now_ms: 5_000, gaming: false, ..Default::default() });
        assert_eq!(p.map(|p| p.trigger), Some(Trigger::GameExit));
    }
    #[test]
    fn game_pause_and_in_game_only_beat_sensor_wait() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        assert!(evaluate(&c, &mut st, &Sample { now_ms: 0, gaming: true, ..Default::default() }).is_none());
        assert_eq!(st.phase, Phase::Paused); assert!(st.missing.is_empty());
        assert_eq!(st.waiting, "paused while a game runs");
        assert!(status_line(&c, &st, false).starts_with("Paused while gaming"));
        let g = Cfg::preset(2); let mut st2 = AcState::default();
        assert!(evaluate(&g, &mut st2, &Sample { now_ms: 0, gaming: false, ..Default::default() }).is_none());
        assert_eq!(st2.phase, Phase::OnlyInGame); assert!(st2.missing.is_empty());
        assert_eq!(st2.waiting, "only runs while a game is active");
    }
    #[test]
    fn missing_reading_resets_the_sustain_timer() {
        let c = Cfg::preset(1); let mut st = AcState::default();
        for t in 0..=20 { assert!(evaluate(&c, &mut st, &smp(t, Some(500), Some(50), None, None, false)).is_none()); }
        assert!(st.since[0].is_some());
        assert!(evaluate(&c, &mut st, &smp(21, None, Some(50), None, None, false)).is_none());
        assert!(st.since[0].is_none(), "missing data must reset the sustain timer");
        // pressure resumes at t=22: needs a fresh 30 s, not the 20 s accumulated before the gap
        for t in 22..52 { assert!(evaluate(&c, &mut st, &smp(t, Some(500), Some(50), None, None, false)).is_none(), "fired early at {}", t); }
        assert!(evaluate(&c, &mut st, &smp(52, Some(500), Some(50), None, None, false)).is_some());
    }
    #[test]
    fn disabled_clears_stale_status() {
        let mut st = AcState { waiting: "stale".into(), missing: vec!["Available RAM"], phase: Phase::SensorWait, ..Default::default() };
        assert!(evaluate(&Cfg::preset(0), &mut st, &Sample::default()).is_none());
        assert!(st.waiting.is_empty() && st.missing.is_empty()); assert_eq!(st.phase, Phase::Off);
        assert!(status_line(&Cfg::preset(0), &st, false).starts_with("Off."));
    }
    #[test]
    fn no_pressure_triggers_status() {
        let c = Cfg { avail_on: false, commit_on: false, standby_on: false, ..on() }; let mut st = AcState::default();
        evaluate(&c, &mut st, &Sample { now_ms: 0, ..Default::default() });
        assert_eq!(st.phase, Phase::NoTriggers);
        assert!(status_line(&c, &st, false).starts_with("No triggers are enabled"));
        let c2 = Cfg { interval_min: 5, ..c };
        assert!(status_line(&c2, &st, false).contains("only the timer can run"));
    }

}
