//! Pulse canonical metric model (V12.0). Pure and platform-independent.
//! Rules: a missing reading is NEVER a number (no zero fill, no Default), every reading carries
//! unit/scope/source/timestamp/freshness, and quality is derived, not assumed.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit { Percent, Bytes, KbPerSec, PerSec, Milliseconds, Count, Flag }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind { Cpu, Gpu, PhysicalDisk, Network, Display }

/// What a reading describes. Process, System, Volume and Device values must never be mixed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Process { pid: u32, created: u64 },
    System,
    /// A known logical volume (drive letter). A volume is not a physical device.
    Volume { letter: char },
    /// The volume could not be determined. Only Missing readings may carry this scope.
    UnknownVolume,
    /// Process/volume metric that does not apply right now (e.g. no game session). Only Missing readings may carry this scope.
    NotApplicable,
    Device { kind: DeviceKind, id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { Win32(&'static str), Pdh(&'static str), Registry(&'static str), Derived(&'static str), Legacy(&'static str) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MissingReason { NotSupported, AccessDenied, SensorFailed, NotYetSampled, NotApplicable, NotCollected, LegacySentinel, UnknownVolume,
    /// V12.1.5 provenance: the counter could not be opened / collection or formatted read failed / CStatus not usable / drive instance not confirmed / wildcard counter empty.
    CounterNotOpened, CollectFailed, InvalidStatus, InstanceUnverified, NoInstances }

/// Why a metric cannot be used for a decision right now: absent (with the recorded cause), expired, or failed validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable { Missing(MissingReason), Stale, Invalid }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability { Present, Missing(MissingReason) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness { Fresh, Aging, Stale, FutureDated, Untimed }

/// Trust ordering: Good > Estimated > Suspect > Stale > Invalid > Missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quality { Missing, Invalid, Stale, Suspect, Estimated, Good }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Issue { NonFinite, OutOfRange, ValueWithoutPresent, PresentWithoutValue, NoTimestamp, FutureTimestamp, UnitMismatch, ScopeMismatch }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricId {
    // system
    CpuTotalPct, CpuMaxCorePct, MemTotalBytes, MemAvailBytes, MemLoadPct, CommitUsedBytes, CommitLimitBytes, CommitPct,
    PageReadsPerSec, FreeListBytes, StandbyBytes, StandbyLowBytes, ModifiedBytes, KernelPagedBytes, KernelNonpagedBytes,
    SystemCacheBytes, ProcessCount, ThreadCount, HandleCount, TopOtherProcCpuPct,
    DpcTimePct, InterruptTimePct,
    // process
    ProcCpuPct, ProcWorkingSetBytes, ProcPrivateBytes, ProcIoKbPerSec, ProcGpu3dPct, ProcIsForeground,
    // logical volume
    VolFreeBytes, VolTotalBytes, VolReadLatencyMs, VolQueueLength, VolIsRotational, VolHostsPagefile,
    VolWriteLatencyMs,
}

impl MetricId {
    pub fn unit(self) -> Unit {
        use MetricId::*;
        match self {
            CpuTotalPct | CpuMaxCorePct | MemLoadPct | CommitPct | TopOtherProcCpuPct | ProcCpuPct | ProcGpu3dPct | DpcTimePct | InterruptTimePct => Unit::Percent,
            MemTotalBytes | MemAvailBytes | CommitUsedBytes | CommitLimitBytes | FreeListBytes | StandbyBytes | StandbyLowBytes
            | ModifiedBytes | KernelPagedBytes | KernelNonpagedBytes | SystemCacheBytes | ProcWorkingSetBytes | ProcPrivateBytes
            | VolFreeBytes | VolTotalBytes => Unit::Bytes,
            PageReadsPerSec => Unit::PerSec,
            ProcIoKbPerSec => Unit::KbPerSec,
            VolReadLatencyMs | VolWriteLatencyMs => Unit::Milliseconds,
            ProcessCount | ThreadCount | HandleCount => Unit::Count,
            // average queue length: a fractional request count (PDH Current Disk Queue Length), not an integer.
            VolQueueLength => Unit::Count,
            ProcIsForeground | VolIsRotational | VolHostsPagefile => Unit::Flag,
        }
    }
    /// Natural scope class (used by tests to prove scopes are not mixed).
    pub fn scope_class(self) -> &'static str {
        use MetricId::*;
        match self {
            ProcCpuPct | ProcWorkingSetBytes | ProcPrivateBytes | ProcIoKbPerSec | ProcGpu3dPct | ProcIsForeground => "process",
            VolFreeBytes | VolTotalBytes | VolReadLatencyMs | VolWriteLatencyMs | VolQueueLength | VolIsRotational | VolHostsPagefile => "volume",
            _ => "system",
        }
    }
    /// Fail-closed scope compatibility. Placeholder scopes (NotApplicable, UnknownVolume) are legal only for
    /// readings with no value; pid 0 is never a real game process; no current id is a Device metric.
    pub fn scope_allows(self, sc: &Scope, has_value: bool) -> bool {
        match (self.scope_class(), sc) {
            ("system", Scope::System) => true,
            ("process", Scope::Process { pid, .. }) => *pid != 0,
            ("process", Scope::NotApplicable) => !has_value,
            ("volume", Scope::Volume { .. }) => true,
            ("volume", Scope::UnknownVolume) => !has_value,
            _ => false,
        }
    }
    /// Plausible inclusive range for a valid reading. Out of range = Invalid, never clamped.
    pub fn range(self) -> (f64, f64) {
        match self.unit() {
            Unit::Percent => (0.0, 100.0),
            Unit::Flag => (0.0, 1.0),
            _ => (0.0, 1e18),
        }
    }
    /// Longest age (ms) at which a reading is still Fresh; Stale after 3x.
    pub fn max_age_ms(self) -> u64 {
        match self.scope_class() { "volume" if matches!(self, MetricId::VolFreeBytes | MetricId::VolTotalBytes | MetricId::VolIsRotational | MetricId::VolHostsPagefile) => 600_000, _ => 3_000 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Metric {
    pub id: MetricId,
    pub value: Option<f64>,
    pub unit: Unit,
    pub scope: Scope,
    pub source: Source,
    pub observed_ms: Option<u64>,
    pub max_age_ms: u64,
    pub avail: Availability,
    /// Sensor-declared ceiling on quality (e.g. Estimated). Derivation can only lower it.
    pub hint: Quality,
}

impl Metric {
    pub fn present(id: MetricId, value: f64, scope: Scope, source: Source, observed_ms: u64) -> Metric {
        Metric { id, value: Some(value), unit: id.unit(), scope, source, observed_ms: Some(observed_ms), max_age_ms: id.max_age_ms(), avail: Availability::Present, hint: Quality::Good }
    }
    pub fn missing(id: MetricId, reason: MissingReason, scope: Scope, source: Source, observed_ms: Option<u64>) -> Metric {
        Metric { id, value: None, unit: id.unit(), scope, source, observed_ms, max_age_ms: id.max_age_ms(), avail: Availability::Missing(reason), hint: Quality::Missing }
    }
    pub fn with_hint(mut self, q: Quality) -> Metric { if q < self.hint { self.hint = q; } self }

    pub fn issues(&self, now_ms: u64) -> Vec<Issue> {
        let mut v = Vec::new();
        match (self.avail, self.value) {
            (Availability::Present, None) => v.push(Issue::PresentWithoutValue),
            (Availability::Missing(_), Some(_)) => v.push(Issue::ValueWithoutPresent),
            _ => {}
        }
        if let Some(x) = self.value {
            if !x.is_finite() { v.push(Issue::NonFinite); }
            else { let (lo, hi) = self.id.range(); if x < lo || x > hi { v.push(Issue::OutOfRange); } }
        }
        if self.unit != self.id.unit() { v.push(Issue::UnitMismatch); }
        if !self.id.scope_allows(&self.scope, self.value.is_some()) { v.push(Issue::ScopeMismatch); }
        if self.avail == Availability::Present {
            match self.observed_ms { None => v.push(Issue::NoTimestamp), Some(t) if t > now_ms => v.push(Issue::FutureTimestamp), _ => {} }
        }
        v
    }
    pub fn freshness(&self, now_ms: u64) -> Freshness {
        match self.observed_ms {
            None => Freshness::Untimed,
            Some(t) if t > now_ms => Freshness::FutureDated,
            Some(t) => { let age = now_ms - t; if age <= self.max_age_ms { Freshness::Fresh } else if age <= self.max_age_ms.saturating_mul(3) { Freshness::Aging } else { Freshness::Stale } }
        }
    }
    pub fn quality(&self, now_ms: u64) -> Quality {
        if matches!(self.avail, Availability::Missing(_)) && self.value.is_none() { return Quality::Missing; }
        if !self.issues(now_ms).is_empty() { return Quality::Invalid; }
        match self.freshness(now_ms) {
            Freshness::Stale => Quality::Stale,
            Freshness::Aging | Freshness::Untimed | Freshness::FutureDated => self.hint.min(Quality::Suspect),
            Freshness::Fresh => self.hint,
        }
    }
    /// None if the metric is usable now; otherwise the specific reason. Stale and Invalid are NOT folded into Missing.
    pub fn why_unusable(&self, now_ms: u64) -> Option<Unusable> {
        match (self.quality(now_ms), self.avail) {
            (Quality::Missing, Availability::Missing(r)) => Some(Unusable::Missing(r)),
            (Quality::Missing, _) => Some(Unusable::Invalid),
            (Quality::Invalid, _) => Some(Unusable::Invalid), (Quality::Stale, _) => Some(Unusable::Stale), _ => None,
        }
    }
    /// The only way to read a number for decisions: None unless present, valid and not stale.
    pub fn usable(&self, now_ms: u64) -> Option<f64> {
        if self.quality(now_ms) >= Quality::Suspect { self.value } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(v: f64, t: u64) -> Metric { Metric::present(MetricId::CpuTotalPct, v, Scope::System, Source::Win32("GetSystemTimes"), t) }
    #[test] fn good_fresh() { let x = m(42.0, 1000); assert_eq!(x.quality(1500), Quality::Good); assert_eq!(x.usable(1500), Some(42.0)); }
    #[test] fn missing_is_not_zero() {
        let x = Metric::missing(MetricId::ProcGpu3dPct, MissingReason::NotSupported, Scope::Process { pid: 1, created: 2 }, Source::Pdh("GPU Engine"), Some(10));
        assert_eq!(x.quality(20), Quality::Missing); assert_eq!(x.usable(20), None); assert_eq!(x.value, None);
    }
    #[test] fn invalid_nan_inf_and_range() {
        for bad in [f64::NAN, f64::INFINITY, -1.0, 100.5] { let x = m(bad, 1); assert_eq!(x.quality(2), Quality::Invalid, "{bad}"); assert_eq!(x.usable(2), None); }
    }
    #[test] fn invalid_inconsistent_state() {
        let mut x = m(1.0, 1); x.value = None; assert!(x.issues(2).contains(&Issue::PresentWithoutValue)); assert_eq!(x.quality(2), Quality::Invalid);
        let mut y = Metric::missing(MetricId::CpuTotalPct, MissingReason::SensorFailed, Scope::System, Source::Win32("x"), None); y.value = Some(5.0);
        assert!(y.issues(2).contains(&Issue::ValueWithoutPresent)); assert_eq!(y.usable(2), None);
    }
    #[test] fn stale_ageing_and_future() {
        let x = m(10.0, 1000);
        assert_eq!(x.freshness(1000 + 3000), Freshness::Fresh);
        assert_eq!(x.freshness(1000 + 3001), Freshness::Aging);
        assert_eq!(x.freshness(1000 + 9001), Freshness::Stale);
        assert_eq!(x.quality(1000 + 9001), Quality::Stale); assert_eq!(x.usable(1000 + 9001), None);
        assert_eq!(x.quality(1000 + 5000), Quality::Suspect);
        let f = m(10.0, 5000); assert_eq!(f.freshness(1000), Freshness::FutureDated); assert_eq!(f.quality(1000), Quality::Invalid);
    }
    #[test] fn untimed_present_is_invalid() {
        let mut x = m(10.0, 1); x.observed_ms = None; assert_eq!(x.quality(5), Quality::Invalid); assert_eq!(x.freshness(5), Freshness::Untimed);
    }
    #[test] fn hint_only_lowers() {
        let x = m(10.0, 1).with_hint(Quality::Estimated); assert_eq!(x.quality(2), Quality::Estimated);
        assert_eq!(x.clone().with_hint(Quality::Good).hint, Quality::Estimated);
    }
    #[test] fn every_id_has_consistent_unit_and_range() {
        use MetricId::*;
        for id in [CpuTotalPct, MemAvailBytes, PageReadsPerSec, ProcIoKbPerSec, VolReadLatencyMs, VolQueueLength, ProcIsForeground] {
            let (lo, hi) = id.range(); assert!(lo <= hi); assert_eq!(Metric::present(id, lo, Scope::System, Source::Derived("t"), 0).unit, id.unit());
        }
    }
    #[test] fn unit_mismatch_fails_closed() {
        let mut x = m(10.0, 1); x.unit = Unit::Bytes;
        assert!(x.issues(2).contains(&Issue::UnitMismatch)); assert_eq!(x.quality(2), Quality::Invalid); assert_eq!(x.usable(2), None);
    }
    #[test] fn scope_mismatch_fails_closed_for_every_class() {
        use MetricId::*;
        let (sys, pr, vol) = (Scope::System, Scope::Process { pid: 7, created: 1 }, Scope::Volume { letter: 'D' });
        let dev = Scope::Device { kind: DeviceKind::PhysicalDisk, id: "0".into() };
        let bad = [(CpuTotalPct, &pr), (CpuTotalPct, &vol), (CpuTotalPct, &dev), (DpcTimePct, &vol), (ProcCpuPct, &sys), (ProcCpuPct, &vol), (ProcCpuPct, &dev),
                   (VolReadLatencyMs, &sys), (VolReadLatencyMs, &pr), (VolReadLatencyMs, &dev), (VolWriteLatencyMs, &sys)];
        for (id, sc) in bad { let x = Metric::present(id, 1.0, sc.clone(), Source::Derived("t"), 1); assert!(x.issues(2).contains(&Issue::ScopeMismatch), "{id:?} {sc:?}"); assert_eq!(x.usable(2), None); }
        for (id, sc) in [(CpuTotalPct, &sys), (ProcCpuPct, &pr), (VolReadLatencyMs, &vol), (VolWriteLatencyMs, &vol)] { assert!(Metric::present(id, 1.0, sc.clone(), Source::Derived("t"), 1).issues(2).is_empty()); }
    }
    #[test] fn placeholder_scopes_never_carry_values_and_pid0_is_not_a_process() {
        let d = Source::Derived("t");
        for (id, sc) in [(MetricId::ProcCpuPct, Scope::NotApplicable), (MetricId::VolReadLatencyMs, Scope::UnknownVolume), (MetricId::ProcCpuPct, Scope::Process { pid: 0, created: 0 })] {
            assert!(Metric::present(id, 1.0, sc, d, 1).issues(2).contains(&Issue::ScopeMismatch));
        }
        assert_eq!(Metric::missing(MetricId::ProcCpuPct, MissingReason::NotApplicable, Scope::NotApplicable, d, Some(1)).quality(2), Quality::Missing);
    }
    #[test] fn v12_1_counters_have_correct_unit_scope_range() {
        use MetricId::*;
        for id in [DpcTimePct, InterruptTimePct] { assert_eq!((id.unit(), id.scope_class(), id.range()), (Unit::Percent, "system", (0.0, 100.0))); }
        assert_eq!((VolWriteLatencyMs.unit(), VolWriteLatencyMs.scope_class()), (Unit::Milliseconds, "volume"));
    }
    #[test] fn why_unusable_keeps_missing_stale_and_invalid_apart() {
        let d = Source::Win32("x");
        let miss = Metric::missing(MetricId::CpuTotalPct, MissingReason::AccessDenied, Scope::System, d, Some(1));
        assert_eq!(miss.why_unusable(2), Some(Unusable::Missing(MissingReason::AccessDenied)));
        let bad = Metric::present(MetricId::CpuTotalPct, 250.0, Scope::System, d, 1); // out of range
        assert_eq!(bad.why_unusable(2), Some(Unusable::Invalid));
        let old = Metric::present(MetricId::CpuTotalPct, 5.0, Scope::System, d, 1);
        assert_eq!(old.why_unusable(10_000_000), Some(Unusable::Stale));
        let zero = Metric::present(MetricId::CpuTotalPct, 0.0, Scope::System, d, 1);
        assert_eq!((zero.why_unusable(2), zero.usable(2)), (None, Some(0.0))); // a genuine zero is usable
    }
}
