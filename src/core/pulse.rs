//! Pulse system-context schema (V12.0): hardware facts + canonical metrics + contradictions.
//! Local, pure, no AI, no game injection. Observations only: Pulse reports co-occurrence, never cause.
use super::diag::Sample;
use super::metric::*;
use std::sync::Arc;
use MetricId::*;

pub const SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct VolumeFacts { pub letter: char, pub total_bytes: Option<u64>, pub free_bytes: Option<u64>, pub rotational: Option<bool>, pub hosts_pagefile: Option<bool> }

/// Slow-changing facts. Every field is Option: unknown stays unknown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HardwareFacts {
    pub os: Option<String>, pub cpu_model: Option<String>, pub logical_cores: Option<u32>, pub ram_total_bytes: Option<u64>,
    pub gpus: Vec<String>, pub display: Option<String>, pub power_plan: Option<String>, pub elevated: Option<bool>, pub volumes: Vec<VolumeFacts>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Contradiction {
    AvailExceedsTotal, CommitExceedsLimit, ProcessExceedsRam,
    LoadMismatch { reported: f64, derived: f64 }, CommitPctMismatch { reported: f64, derived: f64 },
    ListsExceedRam, SourcesDisagree(MetricId),
}

/// Clock domain: `captured_ms` and every `Metric.observed_ms` are milliseconds on ONE session-relative monotonic clock
/// (GetTickCount64 minus the session start). It is NOT UTC; a QPC<->UTC mapping is a later timeline milestone.
#[derive(Clone, Debug)]
pub struct PulseContext { pub schema_version: u32, pub captured_ms: u64, pub hardware: Arc<HardwareFacts>, pub metrics: Vec<Metric> }

/// A value together with the quality the CONTEXT assigned it (contradictions already applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading { pub value: f64, pub quality: Quality }

/// Two readings of one quantity disagree if they differ by more than 5 % (or 1e-9).
fn disagree(x: f64, y: f64) -> bool { (x - y).abs() > 1e-9_f64.max(x.abs().max(y.abs()) * 0.05) }

impl PulseContext {
    pub fn new(captured_ms: u64, hardware: impl Into<Arc<HardwareFacts>>, metrics: Vec<Metric>) -> PulseContext { PulseContext { schema_version: SCHEMA_VERSION, captured_ms, hardware: hardware.into(), metrics } }
    pub fn contradictions(&self) -> Vec<Contradiction> { find_contradictions(&self.metrics, self.captured_ms) }
    /// Quality after cross-checks: any metric named in a contradiction is capped at Suspect.
    pub fn quality(&self, m: &Metric) -> Quality { self.quality_with(m, &self.contradictions()) }
    fn quality_with(&self, m: &Metric, c: &[Contradiction]) -> Quality {
        let q = m.quality(self.captured_ms);
        if q > Quality::Suspect && c.iter().any(|x| involves(x, m.id)) { Quality::Suspect } else { q }
    }
    /// Display/diagnostic read. The value always carries the context-adjusted quality, so a Suspect value can never look clean.
    /// None when nothing usable exists OR when same-id/same-scope readings disagree (a source conflict is never resolved by order).
    pub fn get(&self, id: MetricId, scope: &Scope) -> Option<Reading> {
        let c = self.contradictions();
        let cands: Vec<(&Metric, Quality)> = self.metrics.iter().filter(|m| m.id == id && &m.scope == scope)
            .map(|m| (m, self.quality_with(m, &c))).filter(|(m, q)| *q >= Quality::Suspect && m.value.is_some()).collect();
        let v0 = cands.first()?.0.value?;
        if cands.iter().any(|(m, _)| m.value.map_or(true, |x| disagree(v0, x))) { return None; }
        let best = cands.iter().map(|x| x.1).max()?;
        let (m, q) = *cands.iter().find(|x| x.1 == best)?;
        Some(Reading { value: m.value?, quality: q })
    }
    /// Why `id` has no usable reading in this context (None = at least one usable reading exists). Stale/Invalid stay distinct from Missing.
    pub fn why_unavailable(&self, id: MetricId) -> Option<Unusable> {
        let mut first = None;
        for m in self.metrics.iter().filter(|m| m.id == id) {
            match m.why_unusable(self.captured_ms) { None => return None, w => { if first.is_none() { first = w; } } }
        }
        first
    }
    /// Strict read for decisions: Estimated or better. Suspect, stale, invalid, missing and conflicting data return None.
    pub fn decision(&self, id: MetricId, scope: &Scope) -> Option<f64> { self.decision_min(id, scope, Quality::Estimated) }
    /// Explicit lower bar (e.g. Quality::Suspect). Suspect data must never drive an automatic action.
    pub fn decision_min(&self, id: MetricId, scope: &Scope, min: Quality) -> Option<f64> { self.get(id, scope).filter(|r| r.quality >= min).map(|r| r.value) }
}

fn involves(c: &Contradiction, id: MetricId) -> bool {
    match c {
        Contradiction::AvailExceedsTotal => matches!(id, MemAvailBytes | MemTotalBytes),
        Contradiction::CommitExceedsLimit => matches!(id, CommitUsedBytes | CommitLimitBytes),
        Contradiction::ProcessExceedsRam => matches!(id, ProcWorkingSetBytes | MemTotalBytes),
        Contradiction::LoadMismatch { .. } => matches!(id, MemLoadPct | MemAvailBytes | MemTotalBytes),
        Contradiction::CommitPctMismatch { .. } => matches!(id, CommitPct | CommitUsedBytes | CommitLimitBytes),
        Contradiction::ListsExceedRam => matches!(id, FreeListBytes | StandbyBytes | ModifiedBytes | MemTotalBytes),
        Contradiction::SourcesDisagree(x) => *x == id,
    }
}

fn norm_guid(s: &str) -> Option<String> { let t = s.trim().trim_end_matches('\\').to_ascii_lowercase(); if t.starts_with("\\\\?\\volume{") && t.ends_with('}') { Some(t) } else { None } }
/// V12.1.2: a drive letter names the game's volume ONLY if its volume GUID path equals the game file's final-location volume GUID
/// and no other letter matches. Zero or several matches (directory-mounted volume, ambiguity) or any non-GUID input => None (unknown).
pub fn prove_volume_letter(game_guid: Option<&str>, letters: &[(char, Option<String>)]) -> Option<char> {
    let g = norm_guid(game_guid?)?;
    let mut hit = None;
    for (l, id) in letters {
        let Some(id) = id.as_deref().and_then(norm_guid) else { continue };
        if id == g { if hit.is_some() { return None; } hit = Some(l.to_ascii_uppercase()); }
    }
    hit
}

fn sys(ms: &[Metric], id: MetricId, now: u64) -> Option<f64> { ms.iter().find(|m| m.id == id && m.scope == Scope::System).and_then(|m| m.usable(now)) }

pub fn find_contradictions(ms: &[Metric], now: u64) -> Vec<Contradiction> {
    let mut v = Vec::new();
    let (total, avail) = (sys(ms, MemTotalBytes, now), sys(ms, MemAvailBytes, now));
    if let (Some(t), Some(a)) = (total, avail) { if a > t { v.push(Contradiction::AvailExceedsTotal); } }
    if let (Some(t), Some(a), Some(l)) = (total, avail, sys(ms, MemLoadPct, now)) {
        if t > 0.0 && a <= t { let d = 100.0 * (1.0 - a / t); if (d - l).abs() > 5.0 { v.push(Contradiction::LoadMismatch { reported: l, derived: d }); } }
    }
    let (cu, cl) = (sys(ms, CommitUsedBytes, now), sys(ms, CommitLimitBytes, now));
    if let (Some(u), Some(l)) = (cu, cl) { if u > l { v.push(Contradiction::CommitExceedsLimit); } }
    if let (Some(u), Some(l), Some(p)) = (cu, cl, sys(ms, CommitPct, now)) {
        if l > 0.0 { let d = 100.0 * u / l; if (d - p).abs() > 3.0 { v.push(Contradiction::CommitPctMismatch { reported: p, derived: d }); } }
    }
    if let Some(t) = total {
        if ms.iter().any(|m| m.id == ProcWorkingSetBytes && m.usable(now).map_or(false, |x| x > t)) { v.push(Contradiction::ProcessExceedsRam); }
        if let (Some(f), Some(s), Some(m)) = (sys(ms, FreeListBytes, now), sys(ms, StandbyBytes, now), sys(ms, ModifiedBytes, now)) {
            if f + s + m > t * 1.02 { v.push(Contradiction::ListsExceedRam); }
        }
    }
    // same id + scope reported twice with different values by different sources
    for (i, a) in ms.iter().enumerate() {
        for b in &ms[i + 1..] {
            if a.id == b.id && a.scope == b.scope && a.source != b.source {
                if let (Some(x), Some(y)) = (a.usable(now), b.usable(now)) {
                    if disagree(x, y) && !v.contains(&Contradiction::SourcesDisagree(a.id)) { v.push(Contradiction::SourcesDisagree(a.id)); }
                }
            }
        }
    }
    // Time base: every Metric.observed_ms and PulseContext.captured_ms come from ONE session-relative monotonic clock, and Fresh readings have
    // max_age_ms <= 3000, so their mutual gap cannot exceed 5000 ms. A cross-reading clock-skew detector is therefore unreachable and was removed
    // (V12.1.3). Time validity is enforced per reading by Metric::freshness()/usable(); a different clock domain would need its own domain id.
    v
}

/// Maps one diag::Sample to canonical metrics WITHOUT inventing data: None stays Missing, a real 0 stays a value.
/// `game` = (pid, creation time) of the session's game process; without it process metrics are NotApplicable (no pid 0 placeholder).
/// Disk counters carry the sample's volume; an unknown volume is UnknownVolume, never '?' or a guessed C:.
pub fn from_sample(s: &Sample, game: Option<(u32, u64)>) -> Vec<Metric> { from_sample_with(s, game, &Provenance::default()) }
/// Like `from_sample`, but a missing PDH-backed metric carries the cause the collector recorded in `why` (default NotYetSampled when none was recorded).
pub fn from_sample_with(s: &Sample, game: Option<(u32, u64)>, why: &Provenance) -> Vec<Metric> {
    let t = s.t_ms;
    let opt = |id: MetricId, val: Option<f64>, scope: Scope, src: Source, t: u64| opt_why(id, val, scope, src, t, why.get(id));
    let mut v = Vec::new();
    let sysm = |id: MetricId, val: Option<f64>, src: Source, why: MissingReason| match val {
        Some(x) => Metric::present(id, x, Scope::System, src, t),
        None => Metric::missing(id, why, Scope::System, src, Some(t)),
    };
    v.push(opt(CpuTotalPct, s.cpu.map(f64::from), Scope::System, Source::Win32("GetSystemTimes"), t));
    v.push(opt(CpuMaxCorePct, s.max_core.map(f64::from), Scope::System, Source::Pdh("Processor(*)\\% Processor Time"), t));
    v.push(sysm(MemAvailBytes, s.avail_mb.map(|x| x as f64 * 1048576.0), Source::Win32("GlobalMemoryStatusEx"), MissingReason::SensorFailed));
    v.push(sysm(CommitPct, s.commit_pct.map(f64::from), Source::Win32("GetPerformanceInfo"), MissingReason::SensorFailed));
    v.push(opt(PageReadsPerSec, s.page_reads.map(f64::from), Scope::System, Source::Pdh("Memory\\Page Reads/sec"), t));
    v.push(opt(DpcTimePct, s.dpc_pct.map(f64::from), Scope::System, Source::Pdh("Processor(_Total)\\% DPC Time"), t));
    v.push(opt(InterruptTimePct, s.int_pct.map(f64::from), Scope::System, Source::Pdh("Processor(_Total)\\% Interrupt Time"), t));
    v.push(opt(TopOtherProcCpuPct, s.top_other_cpu.map(f64::from), Scope::System, Source::Derived("max non-game process CPU"), t));
    for (id, val, src) in [
        (VolReadLatencyMs, s.disk_lat_ms, Source::Pdh("LogicalDisk\\Avg. Disk sec/Read")),
        (VolWriteLatencyMs, s.disk_write_ms, Source::Pdh("LogicalDisk\\Avg. Disk sec/Write")),
        (VolQueueLength, s.disk_queue, Source::Pdh("LogicalDisk\\Current Disk Queue Length")),
    ] {
        v.push(match s.vol {
            Some(letter) => opt(id, val.map(f64::from), Scope::Volume { letter }, src, t),
            None => Metric::missing(id, why.get(id).unwrap_or(MissingReason::UnknownVolume), Scope::UnknownVolume, src, Some(t)),
        });
    }
    let na = |id, src| Metric::missing(id, MissingReason::NotApplicable, Scope::NotApplicable, src, Some(t));
    let procs = [
        (ProcCpuPct, s.game_cpu.map(f64::from), Source::Derived("GetProcessTimes delta")),
        (ProcWorkingSetBytes, s.game_ws_mb.map(|x| x as f64 * 1048576.0), Source::Win32("GetProcessMemoryInfo")),
        (ProcPrivateBytes, s.game_priv_mb.map(|x| x as f64 * 1048576.0), Source::Win32("GetProcessMemoryInfo")),
        (ProcIoKbPerSec, s.game_io_kbs.map(f64::from), Source::Derived("GetProcessIoCounters delta")),
        (ProcGpu3dPct, s.gpu_util.map(f64::from), Source::Pdh("GPU Engine(pid)\\Utilization Percentage")),
    ];
    match game {
        Some((pid, created)) => {
            let sc = Scope::Process { pid, created };
            for (id, val, src) in procs { v.push(opt(id, val, sc.clone(), src, t)); }
            v.push(Metric::present(ProcIsForeground, if s.fg { 1.0 } else { 0.0 }, sc, Source::Win32("GetForegroundWindow"), t));
        }
        None => { for (id, _, src) in procs { v.push(na(id, src)); } v.push(na(ProcIsForeground, Source::Win32("GetForegroundWindow"))); }
    }
    v
}

/// Same-tick readings that diag::Sample does not carry. A failed read is None -> Missing; nothing is zero-filled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extras {
    pub mem_total: Option<u64>, pub mem_load_pct: Option<u32>, pub commit_used: Option<u64>, pub commit_limit: Option<u64>,
    pub process_count: Option<u32>, pub thread_count: Option<u32>,
    /// (observed_ms on the session clock, free, standby, modified) in bytes. None = not read during this session.
    pub lists: Option<(u64, u64, u64, u64)>,
}
pub fn extras_metrics(x: &Extras, t: u64) -> Vec<Metric> {
    let mut v = Vec::new();
    let mut put = |id: MetricId, val: Option<f64>, src: Source| v.push(match val {
        Some(n) => Metric::present(id, n, Scope::System, src, t),
        None => Metric::missing(id, MissingReason::SensorFailed, Scope::System, src, Some(t)),
    });
    put(MemTotalBytes, x.mem_total.map(|b| b as f64), Source::Win32("GlobalMemoryStatusEx"));
    put(MemLoadPct, x.mem_load_pct.map(f64::from), Source::Win32("GlobalMemoryStatusEx"));
    put(CommitUsedBytes, x.commit_used.map(|b| b as f64), Source::Win32("GetPerformanceInfo"));
    put(CommitLimitBytes, x.commit_limit.map(|b| b as f64), Source::Win32("GetPerformanceInfo"));
    put(ProcessCount, x.process_count.map(|n| n as f64), Source::Win32("GetPerformanceInfo"));
    put(ThreadCount, x.thread_count.map(|n| n as f64), Source::Win32("GetPerformanceInfo"));
    let src = Source::Win32("NtQuerySystemInformation(MemoryList)");
    match x.lists {
        Some((obs, free, standby, modified)) => for (id, b) in [(FreeListBytes, free), (StandbyBytes, standby), (ModifiedBytes, modified)] { v.push(Metric::present(id, b as f64, Scope::System, src, obs)); },
        None => for id in [FreeListBytes, StandbyBytes, ModifiedBytes] { v.push(Metric::missing(id, MissingReason::NotCollected, Scope::System, src, None)); },
    }
    v
}

/// One production snapshot: slow facts (Arc, shared) + per-sample metrics from the live Windows readers.
pub fn from_live(s: &Sample, game: Option<(u32, u64)>, x: &Extras, hw: Arc<HardwareFacts>) -> PulseContext { from_live_with(s, game, x, &Provenance::default(), hw) }
pub fn from_live_with(s: &Sample, game: Option<(u32, u64)>, x: &Extras, why: &Provenance, hw: Arc<HardwareFacts>) -> PulseContext {
    let mut m = from_sample_with(s, game, why);
    m.extend(extras_metrics(x, s.t_ms));
    PulseContext::new(s.t_ms, hw, m)
}

/// A value always wins over a reason (a real 0 stays a value). With no value, the recorded cause is kept; with none recorded: NotYetSampled.
fn opt_why(id: MetricId, val: Option<f64>, scope: Scope, src: Source, t: u64, why: Option<MissingReason>) -> Metric {
    match val { Some(x) => Metric::present(id, x, scope, src, t), None => Metric::missing(id, why.unwrap_or(MissingReason::NotYetSampled), scope, src, Some(t)) }
}

/// Per-metric causes for readings the collector could not obtain this tick. Side struct beside `Extras`: `Sample` and CSV schema 2 are unchanged.
/// Only metrics whose collection path reports a status appear here (PDH-backed ones); anything else defaults to NotYetSampled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Provenance { reasons: Vec<(MetricId, MissingReason)> }
impl Provenance {
    pub fn set(&mut self, id: MetricId, r: MissingReason) { self.reasons.retain(|x| x.0 != id); self.reasons.push((id, r)); }
    pub fn get(&self, id: MetricId) -> Option<MissingReason> { self.reasons.iter().find(|x| x.0 == id).map(|x| x.1) }
    /// Records the outcome of one read; an Ok value records nothing (it needs no excuse).
    pub fn note<T>(&mut self, id: MetricId, r: &Result<T, super::collect::ReadStatus>) { if let Err(e) = r { self.set(id, e.reason()); } }
}

/// Only co-occurrence is expressible. There is deliberately no causal variant.
pub struct Association { pub a: MetricId, pub b: MetricId, pub samples: usize }
impl Association {
    pub fn describe(&self) -> String { format!("{:?} and {:?} co-occurred in {} samples (association only; not shown to cause one another)", self.a, self.b, self.samples) }
}

pub struct Planned { pub name: &'static str, pub scope: &'static str, pub proposed_source: &'static str, pub why: &'static str, pub blocked_by: &'static str }
/// Metrics Boostopia does NOT collect yet. Nothing here is faked or zero-filled today.
pub const MISSING: &[Planned] = &[
    Planned { name: "frame_time_ms", scope: "process", proposed_source: "user-supplied PresentMon CSV (diag::frame_stats exists, unwired to Pulse)", why: "the player-felt outcome; every tweak needs it as ground truth", blocked_by: "no capture integration" },
    Planned { name: "cpu_temp_c / cpu_clock_mhz / throttle_flag", scope: "device", proposed_source: "LibreHardwareMonitor (optional, read-only)", why: "separates thermal limits from software contention", blocked_by: "external dependency, user opt-in" },
    Planned { name: "gpu_total_util_pct / vram_used_bytes / gpu_temp_c", scope: "device", proposed_source: "PDH GPU Engine/GPU Adapter Memory counters", why: "VRAM pressure and non-3D engines are invisible today", blocked_by: "per-adapter LUID mapping" },
    Planned { name: "vol_busy_pct", scope: "volume", proposed_source: "PDH LogicalDisk % Disk Time", why: "saturation of the game volume (read/write latency are collected since V12.1)", blocked_by: "none" },
    Planned { name: "physical_disk_latency_ms", scope: "device", proposed_source: "PDH PhysicalDisk(*)", why: "volumes can share one device; device vs volume must stay separate", blocked_by: "volume-to-disk mapping" },
    Planned { name: "power_source / battery_pct / timer_resolution_ms", scope: "system", proposed_source: "GetSystemPowerStatus, NtQueryTimerResolution", why: "laptop and timer behaviour change results", blocked_by: "none" },
    Planned { name: "net_latency_ms / net_bytes_per_sec", scope: "device", proposed_source: "PDH Network Interface", why: "online-game lag is not a PC-tweak problem", blocked_by: "none" },
    Planned { name: "memory_compression_bytes / pagefile_used_bytes", scope: "system", proposed_source: "PDH Paging File, Memory", why: "commit pressure detail", blocked_by: "none" },
];

#[cfg(test)]
mod tests {
    use super::*;
    fn s() -> Sample { Sample { t_ms: 10_000, cpu: Some(20.0), max_core: Some(70.0), game_cpu: Some(40.0), avail_mb: Some(4000), commit_pct: Some(55.0), dpc_pct: Some(1.0), int_pct: Some(0.5), disk_write_ms: Some(3.0), vol: Some('D'), game_ws_mb: Some(3000), game_priv_mb: Some(2800),
        page_reads: Some(5.0), disk_lat_ms: Some(2.0), disk_queue: Some(0.1), gpu_util: Some(60.0), game_io_kbs: Some(100.0), top_other_cpu: Some(3.0), fg: true, mark: false } }
    fn find(v: &[Metric], id: MetricId) -> &Metric { v.iter().find(|m| m.id == id).unwrap() }
    fn put(id: MetricId, x: f64, t: u64) -> Metric { Metric::present(id, x, Scope::System, Source::Win32("t"), t) }

    #[test] fn adapter_maps_scopes_correctly() {
        let v = from_sample(&s(), Some((77, 5)));
        assert_eq!(find(&v, ProcGpu3dPct).scope, Scope::Process { pid: 77, created: 5 });
        assert!(matches!(find(&v, VolReadLatencyMs).scope, Scope::Volume { .. }));
        assert_eq!(find(&v, PageReadsPerSec).scope, Scope::System);
        for m in &v { assert_eq!(m.unit, m.id.unit()); }
    }
    #[test] fn adapter_missing_optionals_stay_missing() {
        let mut x = s(); x.gpu_util = None; x.disk_lat_ms = None; x.max_core = None;
        let v = from_sample(&x, Some((1, 1)));
        for id in [ProcGpu3dPct, VolReadLatencyMs, CpuMaxCorePct] { assert_eq!(find(&v, id).value, None); assert_eq!(find(&v, id).quality(10_000), Quality::Missing); }
    }
    #[test] fn system_metric_provenance_keeps_sensor_failure_distinct_from_priming() {
        let mut sample = s();
        sample.cpu = None;
        let mut why = Provenance::default();
        why.set(CpuTotalPct, MissingReason::SensorFailed);
        let metrics = from_sample_with(&sample, None, &why);
        assert_eq!(find(&metrics, CpuTotalPct).avail, Availability::Missing(MissingReason::SensorFailed));
        let priming = from_sample(&sample, None);
        assert_eq!(find(&priming, CpuTotalPct).avail, Availability::Missing(MissingReason::NotYetSampled));
    }

    #[test] fn extras_publish_process_and_thread_counts_with_win32_provenance() {
        let extras = Extras { process_count: Some(123), thread_count: Some(456), ..Default::default() };
        let metrics = extras_metrics(&extras, 10_000);
        assert_eq!(find(&metrics, ProcessCount).value, Some(123.0));
        assert_eq!(find(&metrics, ThreadCount).value, Some(456.0));
        assert_eq!(find(&metrics, ProcessCount).source, Source::Win32("GetPerformanceInfo"));
        assert_eq!(find(&metrics, ThreadCount).source, Source::Win32("GetPerformanceInfo"));
    }

    #[test] fn real_zero_stays_a_value_and_failed_reads_stay_missing() {
        let mut x = s(); x.avail_mb = Some(0); x.cpu = Some(0.0); x.commit_pct = None;
        let v = from_sample(&x, None);
        assert_eq!((find(&v, MemAvailBytes).value, find(&v, CpuTotalPct).value), (Some(0.0), Some(0.0)));
        assert_eq!(find(&v, CpuTotalPct).quality(10_000), Quality::Good);
        assert_eq!(find(&v, CommitPct).avail, Availability::Missing(MissingReason::SensorFailed)); assert_eq!(find(&v, CommitPct).usable(10_000), None);
        x.cpu = None; x.avail_mb = None;
        let v = from_sample(&x, None);
        for id in [CpuTotalPct, MemAvailBytes] { assert_eq!(find(&v, id).value, None); assert_eq!(find(&v, id).quality(10_000), Quality::Missing); }
    }
    #[test] fn no_game_means_process_metrics_not_applicable() {
        let v = from_sample(&s(), None);
        assert_eq!(find(&v, ProcCpuPct).avail, Availability::Missing(MissingReason::NotApplicable));
        assert!(v.iter().all(|m| !matches!(m.scope, Scope::Process { .. })), "no pid-0 placeholder process scope");
        assert_eq!(find(&v, ProcIsForeground).scope, Scope::NotApplicable);
        for m in &v { assert!(m.issues(10_000).is_empty(), "{:?} {:?}", m.id, m.issues(10_000)); }
    }
    #[test] fn contradiction_avail_exceeds_total_marks_suspect() {
        let ms = vec![put(MemTotalBytes, 8e9, 1000), put(MemAvailBytes, 9e9, 1000)];
        let ctx = PulseContext::new(1500, HardwareFacts::default(), ms);
        assert!(ctx.contradictions().contains(&Contradiction::AvailExceedsTotal));
        assert_eq!(ctx.quality(&ctx.metrics[1]), Quality::Suspect);
    }
    #[test] fn contradiction_commit_and_load_mismatch() {
        let ms = vec![put(CommitUsedBytes, 5e9, 1), put(CommitLimitBytes, 10e9, 1), put(CommitPct, 90.0, 1), put(MemTotalBytes, 16e9, 1), put(MemAvailBytes, 8e9, 1), put(MemLoadPct, 10.0, 1)];
        let c = find_contradictions(&ms, 2);
        assert!(c.iter().any(|x| matches!(x, Contradiction::CommitPctMismatch { .. })));
        assert!(c.iter().any(|x| matches!(x, Contradiction::LoadMismatch { .. })));
    }
    #[test] fn consistent_data_has_no_contradictions() {
        let ms = vec![put(MemTotalBytes, 16e9, 1), put(MemAvailBytes, 8e9, 1), put(MemLoadPct, 50.0, 1), put(CommitUsedBytes, 5e9, 1), put(CommitLimitBytes, 10e9, 1), put(CommitPct, 50.0, 1)];
        assert!(find_contradictions(&ms, 2).is_empty());
    }
    #[test] fn two_sources_disagree() {
        let a = put(CpuTotalPct, 20.0, 1);
        let mut b = put(CpuTotalPct, 80.0, 1); b.source = Source::Pdh("other");
        assert!(find_contradictions(&[a, b], 2).contains(&Contradiction::SourcesDisagree(CpuTotalPct)));
    }
    #[test] fn stale_inputs_never_create_contradictions_or_values() {
        let ms = vec![put(MemTotalBytes, 8e9, 1), put(MemAvailBytes, 9e9, 1)];
        assert!(find_contradictions(&ms, 100_000).is_empty());
        let ctx = PulseContext::new(100_000, HardwareFacts::default(), ms); assert_eq!(ctx.get(MemAvailBytes, &Scope::System), None);
    }
    #[test] fn volume_proof_exactly_one_letter_guid_match() {
        let g = |x: &str| Some(format!("\\\\?\\Volume{{{}}}\\", x));
        let letters = vec![('C', g("aaaa")), ('D', g("BBBB")), ('E', None)];
        assert_eq!(prove_volume_letter(g("bbbb").as_deref(), &letters), Some('D'));            // case-insensitive GUID match
        assert_eq!(prove_volume_letter(Some("\\\\?\\Volume{bbbb}"), &letters), Some('D'));   // trailing backslash tolerated
        assert_eq!(prove_volume_letter(g("cccc").as_deref(), &letters), None);               // mount-point-only volume: no letter proves it
        assert_eq!(prove_volume_letter(None, &letters), None);
        assert_eq!(prove_volume_letter(Some("C:\\"), &letters), None);                          // not a GUID path -> unknown, never C:
        let dup = vec![('C', g("aaaa")), ('F', g("aaaa"))];
        assert_eq!(prove_volume_letter(g("aaaa").as_deref(), &dup), None);                   // ambiguous -> unknown
    }
    #[test] fn invalid_value_is_not_returned() {
        let ctx = PulseContext::new(5, HardwareFacts::default(), vec![put(CpuTotalPct, 250.0, 1)]);
        assert_eq!(ctx.get(CpuTotalPct, &Scope::System), None);
    }
    #[test] fn association_never_claims_cause() {
        let t = Association { a: PageReadsPerSec, b: ProcCpuPct, samples: 30 }.describe();
        assert!(t.contains("co-occurred") && !t.to_lowercase().contains("caused by") && !t.contains("because"));
    }
    #[test] fn missing_catalog_is_unique_and_documented() {
        for (i, a) in MISSING.iter().enumerate() { assert!(!a.why.is_empty() && !a.proposed_source.is_empty()); assert!(MISSING[i + 1..].iter().all(|b| b.name != a.name)); }
        assert!(MISSING.iter().any(|p| p.scope == "volume") && MISSING.iter().any(|p| p.scope == "device"));
    }
    #[test] fn hardware_facts_default_is_all_unknown() { let h = HardwareFacts::default(); assert!(h.ram_total_bytes.is_none() && h.logical_cores.is_none() && h.elevated.is_none() && h.volumes.is_empty()); }

    #[test] fn get_never_hides_a_contradiction_and_decision_rejects_suspect() {
        let ctx = PulseContext::new(1500, HardwareFacts::default(), vec![put(MemTotalBytes, 8e9, 1000), put(MemAvailBytes, 9e9, 1000), put(CpuTotalPct, 30.0, 1000)]);
        let r = ctx.get(MemAvailBytes, &Scope::System).unwrap();
        assert_eq!(r.quality, Quality::Suspect);
        assert_eq!(ctx.decision(MemAvailBytes, &Scope::System), None);
        assert_eq!(ctx.decision_min(MemAvailBytes, &Scope::System, Quality::Suspect), Some(9e9));
        assert_eq!(ctx.decision(CpuTotalPct, &Scope::System), Some(30.0)); // uninvolved metric is unaffected
    }
    #[test] fn conflicting_sources_are_never_resolved_by_order() {
        let a = put(CpuTotalPct, 20.0, 1); let mut b = put(CpuTotalPct, 80.0, 1); b.source = Source::Pdh("other");
        for order in [vec![a.clone(), b.clone()], vec![b.clone(), a.clone()]] {
            let ctx = PulseContext::new(2, HardwareFacts::default(), order);
            assert_eq!(ctx.get(CpuTotalPct, &Scope::System), None); assert_eq!(ctx.decision(CpuTotalPct, &Scope::System), None);
        }
        let mut c = put(CpuTotalPct, 20.5, 1); c.source = Source::Pdh("other");
        assert!(PulseContext::new(2, HardwareFacts::default(), vec![a, c]).decision(CpuTotalPct, &Scope::System).is_some()); // agreeing sources are fine
    }
    #[test] fn missing_duplicate_does_not_hide_a_present_reading() {
        let miss = Metric::missing(CpuTotalPct, MissingReason::SensorFailed, Scope::System, Source::Pdh("x"), Some(1));
        let ctx = PulseContext::new(2, HardwareFacts::default(), vec![miss, put(CpuTotalPct, 12.0, 1)]);
        assert_eq!(ctx.decision(CpuTotalPct, &Scope::System), Some(12.0));
    }
    #[test] fn unit_or_scope_mismatch_never_reaches_decisions() {
        let mut bad_unit = put(CpuTotalPct, 10.0, 1); bad_unit.unit = Unit::Bytes;
        let bad_scope = Metric::present(VolReadLatencyMs, 5.0, Scope::System, Source::Derived("t"), 1);
        let ctx = PulseContext::new(2, HardwareFacts::default(), vec![bad_unit, bad_scope]);
        assert_eq!(ctx.get(CpuTotalPct, &Scope::System), None); assert_eq!(ctx.get(VolReadLatencyMs, &Scope::System), None);
    }
    #[test] fn drive_identity_is_kept_and_unknown_stays_unknown() {
        let v = from_sample(&s(), Some((9, 1)));
        for id in [VolReadLatencyMs, VolWriteLatencyMs, VolQueueLength] { assert_eq!(find(&v, id).scope, Scope::Volume { letter: 'D' }); assert!(find(&v, id).value.is_some()); }
        let mut x = s(); x.vol = None;
        let v = from_sample(&x, Some((9, 1)));
        for id in [VolReadLatencyMs, VolWriteLatencyMs, VolQueueLength] {
            assert_eq!(find(&v, id).scope, Scope::UnknownVolume); assert_eq!(find(&v, id).avail, Availability::Missing(MissingReason::UnknownVolume)); assert_eq!(find(&v, id).value, None);
        }
        assert!(v.iter().all(|m| m.scope != Scope::Volume { letter: '?' } && m.scope != Scope::Volume { letter: 'C' }));
    }
    #[test] fn live_context_new_counters_and_consistency() {
        let x = Extras { mem_total: Some(16_000_000_000), mem_load_pct: Some(75), commit_used: Some(5_000_000_000), commit_limit: Some(10_000_000_000), process_count: Some(123), thread_count: Some(456), lists: Some((9_500, 1_000_000_000, 2_000_000_000, 100_000_000)) };
        let mut smp = s(); smp.avail_mb = Some(3815); smp.commit_pct = Some(50.0);
        let ctx = from_live(&smp, Some((9, 1)), &x, Arc::new(HardwareFacts::default()));
        assert!(ctx.contradictions().is_empty(), "{:?}", ctx.contradictions());
        assert_eq!(ctx.decision(DpcTimePct, &Scope::System), Some(1.0)); assert_eq!(ctx.decision(InterruptTimePct, &Scope::System), Some(0.5));
        assert_eq!(ctx.decision(VolWriteLatencyMs, &Scope::Volume { letter: 'D' }), Some(3.0));
        for m in &ctx.metrics { assert!(m.issues(ctx.captured_ms).is_empty(), "{:?}", m.id); }
    }
    #[test] fn failed_extras_are_missing_and_lists_unread_is_not_collected() {
        let ctx = from_live(&s(), None, &Extras::default(), Arc::new(HardwareFacts::default()));
        for id in [MemTotalBytes, MemLoadPct, CommitUsedBytes, CommitLimitBytes] { let m = find(&ctx.metrics, id); assert_eq!((m.value, m.avail), (None, Availability::Missing(MissingReason::SensorFailed))); }
        assert_eq!(find(&ctx.metrics, StandbyBytes).avail, Availability::Missing(MissingReason::NotCollected));
        assert_eq!(ctx.decision(MemTotalBytes, &Scope::System), None);
    }
    // ---- V12.1.5 provenance ----
    use crate::core::collect::ReadStatus as RS;
    fn empty(t: u64) -> Sample { Sample { t_ms: t, ..Default::default() } }
    fn reason(v: &[Metric], id: MetricId) -> MissingReason { match find(v, id).avail { Availability::Missing(r) => r, a => panic!("{:?} is {:?}", id, a) } }
    #[test] fn collector_causes_survive_into_pulse_metrics() {
        let mut why = Provenance::default();
        why.note::<f64>(CpuMaxCorePct, &Err(RS::Priming)); why.note::<f64>(PageReadsPerSec, &Err(RS::NotOpened));
        why.note::<f64>(DpcTimePct, &Err(RS::CollectFailed(7))); why.note::<f64>(InterruptTimePct, &Err(RS::AccessDenied(5)));
        why.note::<f64>(ProcGpu3dPct, &Err(RS::InvalidCStatus(2)));
        why.note::<f64>(VolReadLatencyMs, &Err(RS::InstanceUnverified)); why.note::<f64>(VolQueueLength, &Err(RS::UnknownVolume));
        let v = from_sample_with(&empty(10_000), Some((1, 1)), &why);
        assert_eq!(reason(&v, CpuMaxCorePct), MissingReason::NotYetSampled);
        assert_eq!(reason(&v, PageReadsPerSec), MissingReason::CounterNotOpened);
        assert_eq!(reason(&v, DpcTimePct), MissingReason::CollectFailed);
        assert_eq!(reason(&v, InterruptTimePct), MissingReason::AccessDenied);
        assert_eq!(reason(&v, ProcGpu3dPct), MissingReason::InvalidStatus);
        assert_eq!(reason(&v, VolReadLatencyMs), MissingReason::InstanceUnverified);
        assert_eq!(reason(&v, VolQueueLength), MissingReason::UnknownVolume);
        assert_eq!(reason(&v, VolWriteLatencyMs), MissingReason::UnknownVolume); // no cause recorded: legacy default, not a guess
        for id in [CpuMaxCorePct, PageReadsPerSec, DpcTimePct, InterruptTimePct, ProcGpu3dPct, VolReadLatencyMs] { assert_eq!((find(&v, id).value, find(&v, id).usable(10_000)), (None, None)); } // never zero
        // No cause recorded for a non-volume metric: the documented default stays NotYetSampled.
        assert_eq!(reason(&from_sample_with(&empty(1), None, &Provenance::default()), PageReadsPerSec), MissingReason::NotYetSampled);
    }
    #[test] fn genuine_zero_stays_valid_even_if_a_reason_was_recorded() {
        let mut why = Provenance::default(); why.note::<f64>(PageReadsPerSec, &Err(RS::CollectFailed(1)));
        let smp = Sample { page_reads: Some(0.0), dpc_pct: Some(0.0), vol: Some('D'), disk_lat_ms: Some(0.0), ..empty(10_000) };
        let v = from_sample_with(&smp, None, &why);
        for (id, sc) in [(PageReadsPerSec, Scope::System), (DpcTimePct, Scope::System), (VolReadLatencyMs, Scope::Volume { letter: 'D' })] {
            let m = find(&v, id); assert_eq!((m.avail, m.value, m.usable(10_000), &m.scope), (Availability::Present, Some(0.0), Some(0.0), &sc));
        }
    }
    #[test] fn unverified_volume_gives_no_disk_measurement_at_all() {
        // vol None = the drive was never verified (also: legacy CSV rows). Even if a latency number is present it is NOT promoted to a volume reading.
        let mut why = Provenance::default(); why.note::<f64>(VolReadLatencyMs, &Err(RS::InstanceUnverified));
        let smp = Sample { disk_lat_ms: Some(90.0), disk_queue: Some(4.0), vol: None, ..empty(10_000) };
        let ctx = from_live_with(&smp, None, &Extras::default(), &why, Arc::new(HardwareFacts::default()));
        for l in ['C', 'D', 'E'] { assert_eq!(ctx.decision(VolReadLatencyMs, &Scope::Volume { letter: l }), None); }
        assert_eq!(ctx.decision(VolReadLatencyMs, &Scope::UnknownVolume), None);
        assert_eq!(ctx.why_unavailable(VolReadLatencyMs), Some(Unusable::Missing(MissingReason::InstanceUnverified)));
        assert_eq!(ctx.why_unavailable(VolQueueLength), Some(Unusable::Missing(MissingReason::UnknownVolume)));
    }
    #[test] fn stale_measurement_is_not_current_and_not_called_missing() {
        let old = Metric::present(DpcTimePct, 1.0, Scope::System, Source::Pdh("x"), 1_000);
        let ctx = PulseContext::new(1_000_000, Arc::new(HardwareFacts::default()), vec![old.clone()]);
        assert_eq!(old.freshness(1_000_000), Freshness::Stale);
        assert_eq!((old.usable(1_000_000), ctx.decision(DpcTimePct, &Scope::System), ctx.get(DpcTimePct, &Scope::System)), (None, None, None));
        assert_eq!(ctx.why_unavailable(DpcTimePct), Some(Unusable::Stale));
        let fresh = PulseContext::new(1_500, Arc::new(HardwareFacts::default()), vec![old]);
        assert_eq!(fresh.why_unavailable(DpcTimePct), None); // usable now
    }
}
