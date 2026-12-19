//! PDH collection-state logic (pure, testable). V12.1.3.
//! Rate counters are valid only between two SUCCESSFUL consecutive collections that are at least `MIN_INTERVAL_MS` apart.
//! A failed collection breaks the chain: nothing is valid again until the query has been re-primed by a new success.

/// Provisional minimum interval between the last two successful collections (not yet validated by native measurements).
pub const MIN_INTERVAL_MS: u64 = 500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CollectState { ok_run: u32, last_ok_ms: u64, prev_ok_ms: u64, failures: u32, last_err: Option<u32> }

impl CollectState {
    /// Records one PdhCollectQueryData outcome at `now_ms` (monotonic ms since the query was opened).
    pub fn record(&mut self, now_ms: u64, ok: bool) { self.record_code(now_ms, if ok { None } else { Some(0) }); }
    /// Same as `record`, but keeps the raw PDH/Win32 status of a failed collection (`Some(code)`), so the CAUSE can be reported later.
    pub fn record_code(&mut self, now_ms: u64, err: Option<u32>) {
        if err.is_none() {
            self.prev_ok_ms = self.last_ok_ms; self.last_ok_ms = now_ms; self.ok_run = self.ok_run.saturating_add(1); self.last_err = None;
        } else {
            self.last_err = err;
            // Failure: previous counter samples must never look fresh. Re-prime from scratch.
            self.ok_run = 0; self.last_ok_ms = 0; self.prev_ok_ms = 0; self.failures = self.failures.saturating_add(1);
        }
    }
    /// True only if the two most recent collections both succeeded, with no failure since, and are >= MIN_INTERVAL_MS apart.
    pub fn interval_ok(&self) -> bool { self.ok_run >= 2 && self.last_ok_ms.saturating_sub(self.prev_ok_ms) >= MIN_INTERVAL_MS }
    /// Actual interval between the last two successful collections, when a valid pair exists.
    pub fn last_interval_ms(&self) -> Option<u64> { if self.ok_run >= 2 { Some(self.last_ok_ms.saturating_sub(self.prev_ok_ms)) } else { None } }
    pub fn failures(&self) -> u32 { self.failures }
    /// Why rate counters cannot be read right now. `Ok` = a valid, long-enough pair of successful collections exists.
    /// The most recent collection failing is CollectFailed/AccessDenied; anything else short of a valid pair is Priming (never a failure).
    pub fn gate(&self) -> Result<(), ReadStatus> {
        if self.interval_ok() { return Ok(()); }
        match self.last_err { Some(code) => Err(classify_collect_error(code)), None => Err(ReadStatus::Priming) }
    }
}

/// Why one PDH-backed measurement has no usable value. Every variant is backed by an observed outcome of the collection path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadStatus {
    /// Fewer than two successful collections (or the interval is shorter than MIN_INTERVAL_MS): a rate counter has no value yet. Not a failure.
    Priming,
    /// The counter handle is 0 (PdhAddEnglishCounterW failed) or the whole PDH query could not be opened. The open-time error code is not retained.
    NotOpened,
    /// PdhCollectQueryData failed with this code; nothing is valid until two new successes.
    CollectFailed(u32),
    /// PdhCollectQueryData or PdhGetFormattedCounter* returned an access-denied code (PDH_ACCESS_DENIED or Win32 5).
    AccessDenied(u32),
    /// The value was read but its CStatus is neither VALID_DATA nor NEW_DATA.
    InvalidCStatus(u32),
    /// PdhGetFormattedCounter* itself returned this non-success code.
    ReadFailed(u32),
    /// The game's drive letter is known, but its LogicalDisk instance is not (yet) confirmed in the live PDH instance list.
    InstanceUnverified,
    /// No game drive could be resolved, so no LogicalDisk counter was opened.
    UnknownVolume,
    /// A wildcard counter returned zero instances.
    NoInstances,
}
pub const PDH_ACCESS_DENIED: u32 = 0xC000_0BDB; // pdhmsg.h
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub fn is_access_denied(code: u32) -> bool { code == PDH_ACCESS_DENIED || code == ERROR_ACCESS_DENIED }
/// Classifies the non-success code of PdhCollectQueryData. 0 is the "failed, code not captured" placeholder of `record`.
pub fn classify_collect_error(code: u32) -> ReadStatus { if is_access_denied(code) { ReadStatus::AccessDenied(code) } else { ReadStatus::CollectFailed(code) } }
/// A non-success return of a PdhGetFormattedCounter* call.
pub fn classify_ret(ret: u32) -> ReadStatus { if is_access_denied(ret) { ReadStatus::AccessDenied(ret) } else { ReadStatus::ReadFailed(ret) } }
/// Classifies one PdhGetFormattedCounterValue outcome: `ret` = function result, `cstatus` = FmtVal.status.
pub fn classify_read(ret: u32, cstatus: u32) -> Result<(), ReadStatus> {
    if ret != 0 { return Err(classify_ret(ret)); }
    if !cstatus_usable(cstatus) { return Err(ReadStatus::InvalidCStatus(cstatus)); }
    Ok(())
}
impl ReadStatus {
    /// The Pulse reason this status maps to (one-to-one; nothing is merged into NotYetSampled except true priming).
    pub fn reason(self) -> MissingReason {
        match self {
            ReadStatus::Priming => MissingReason::NotYetSampled, ReadStatus::NotOpened => MissingReason::CounterNotOpened,
            ReadStatus::CollectFailed(_) | ReadStatus::ReadFailed(_) => MissingReason::CollectFailed, ReadStatus::AccessDenied(_) => MissingReason::AccessDenied,
            ReadStatus::InvalidCStatus(_) => MissingReason::InvalidStatus, ReadStatus::InstanceUnverified => MissingReason::InstanceUnverified,
            ReadStatus::UnknownVolume => MissingReason::UnknownVolume, ReadStatus::NoInstances => MissingReason::NoInstances,
        }
    }
}
use super::metric::MissingReason;

/// Per-counter PDH CStatus: only PDH_CSTATUS_VALID_DATA (0) and PDH_CSTATUS_NEW_DATA (1) carry usable data.
pub fn cstatus_usable(status: u32) -> bool { status <= 1 }

#[cfg(test)]
mod tests {
    use super::*;
    fn run(steps: &[(u64, bool)]) -> CollectState { let mut s = CollectState::default(); for &(t, ok) in steps { s.record(t, ok); } s }
    #[test] fn fresh_state_is_not_ready() { assert!(!CollectState::default().interval_ok()); assert_eq!(CollectState::default().last_interval_ms(), None); }
    #[test] fn priming_collection_alone_is_not_ready() { let s = run(&[(0, true)]); assert!(!s.interval_ok()); assert_eq!(s.last_interval_ms(), None); }
    #[test] fn second_success_after_interval_is_ready() { let s = run(&[(0, true), (1_000, true)]); assert!(s.interval_ok()); assert_eq!(s.last_interval_ms(), Some(1_000)); }
    #[test] fn interval_boundary_is_inclusive_at_minimum() {
        assert!(!run(&[(0, true), (MIN_INTERVAL_MS - 1, true)]).interval_ok());
        assert!(run(&[(0, true), (MIN_INTERVAL_MS, true)]).interval_ok());
        assert!(!run(&[(100, true), (100, true)]).interval_ok()); // identical timestamps
    }
    #[test] fn failure_after_valid_pair_invalidates_immediately() {
        let s = run(&[(0, true), (1_000, true), (2_000, false)]);
        assert!(!s.interval_ok()); assert_eq!(s.last_interval_ms(), None); assert_eq!(s.failures(), 1);
    }
    #[test] fn failed_priming_stays_unready_then_retry_needs_two_successes() {
        let mut s = run(&[(0, false)]); assert!(!s.interval_ok());
        s.record(1_000, true); assert!(!s.interval_ok()); // priming only
        s.record(2_000, true); assert!(s.interval_ok());
    }
    #[test] fn retry_after_failure_reprimes_and_never_spans_the_gap() {
        let mut s = run(&[(0, true), (1_000, true), (2_000, false)]);
        s.record(3_000, true); assert!(!s.interval_ok()); // one success after failure: still priming
        s.record(4_000, true); assert!(s.interval_ok()); assert_eq!(s.last_interval_ms(), Some(1_000)); // interval is 3000->4000, not across the failure
    }
    #[test] fn repeated_failures_never_become_ready() { let s = run(&[(0, true), (1_000, true), (1_100, false), (1_200, false), (1_300, false)]); assert!(!s.interval_ok()); assert_eq!(s.failures(), 3); }
    #[test] fn too_short_interval_after_retry_is_rejected() { let s = run(&[(0, false), (10, true), (20, true)]); assert!(!s.interval_ok()); assert_eq!(s.last_interval_ms(), Some(10)); }
    #[test] fn cstatus_only_valid_or_new_data() { assert!(cstatus_usable(0)); assert!(cstatus_usable(1)); assert!(!cstatus_usable(2)); assert!(!cstatus_usable(0x8000_07D2)); }
    // ---- V12.1.5 provenance: why a PDH measurement is unavailable ----
    #[test] fn priming_is_never_reported_as_a_failure() {
        let mut s = CollectState::default();
        assert_eq!(s.gate(), Err(ReadStatus::Priming)); // nothing collected yet
        s.record_code(0, None); assert_eq!(s.gate(), Err(ReadStatus::Priming)); // first success only primes
        s.record_code(100, None); assert_eq!(s.gate(), Err(ReadStatus::Priming)); // 100 ms < MIN_INTERVAL_MS: still not a valid pair
        s.record_code(1_000, None); assert_eq!(s.gate(), Ok(()));
        assert_eq!(ReadStatus::Priming.reason(), MissingReason::NotYetSampled);
    }
    #[test] fn collection_failure_is_distinct_from_priming_and_from_unopened() {
        let mut s = CollectState::default(); s.record_code(0, None); s.record_code(1_000, None);
        s.record_code(2_000, Some(0xC000_0BB8)); // some non-access PDH error
        assert_eq!(s.gate(), Err(ReadStatus::CollectFailed(0xC000_0BB8)));
        s.record_code(3_000, None); assert_eq!(s.gate(), Err(ReadStatus::Priming)); // re-priming after the failure, the failure is over
        assert_ne!(ReadStatus::CollectFailed(1).reason(), ReadStatus::NotOpened.reason());
        assert_eq!(ReadStatus::NotOpened.reason(), MissingReason::CounterNotOpened);
        assert_eq!(ReadStatus::CollectFailed(1).reason(), MissingReason::CollectFailed);
        assert_ne!(ReadStatus::CollectFailed(1).reason(), ReadStatus::Priming.reason());
    }
    #[test] fn access_denied_is_its_own_state_never_a_value() {
        for code in [ERROR_ACCESS_DENIED, PDH_ACCESS_DENIED] {
            let mut s = CollectState::default(); s.record_code(0, None); s.record_code(1_000, None); s.record_code(2_000, Some(code));
            assert_eq!(s.gate(), Err(ReadStatus::AccessDenied(code)));
            assert_eq!(classify_read(code, 0), Err(ReadStatus::AccessDenied(code))); // read path too
        }
        assert_eq!(ReadStatus::AccessDenied(5).reason(), MissingReason::AccessDenied);
        assert!(matches!(classify_collect_error(0xC000_0BB8), ReadStatus::CollectFailed(_)));
    }
    #[test] fn invalid_cstatus_is_rejected_and_valid_or_new_data_is_accepted() {
        assert_eq!(classify_read(0, 0), Ok(())); assert_eq!(classify_read(0, 1), Ok(()));
        assert_eq!(classify_read(0, 2), Err(ReadStatus::InvalidCStatus(2)));
        assert_eq!(classify_read(0, 0x8000_07D2), Err(ReadStatus::InvalidCStatus(0x8000_07D2)));
        assert_eq!(classify_read(0xC000_0BC6, 0), Err(ReadStatus::ReadFailed(0xC000_0BC6))); // a failed call is checked before CStatus
        assert_eq!(ReadStatus::InvalidCStatus(2).reason(), MissingReason::InvalidStatus);
    }
    #[test] fn volume_states_map_to_distinct_reasons() {
        assert_eq!(ReadStatus::UnknownVolume.reason(), MissingReason::UnknownVolume);
        assert_eq!(ReadStatus::InstanceUnverified.reason(), MissingReason::InstanceUnverified);
        assert_ne!(ReadStatus::UnknownVolume.reason(), ReadStatus::InstanceUnverified.reason());
        assert_eq!(ReadStatus::NoInstances.reason(), MissingReason::NoInstances);
    }
}
