//! PDH collection-state logic (pure, testable). V12.1.3.
//! Rate counters are valid only between two SUCCESSFUL consecutive collections that are at least `MIN_INTERVAL_MS` apart.
//! A failed collection breaks the chain: nothing is valid again until the query has been re-primed by a new success.

/// Provisional minimum interval between the last two successful collections (not yet validated by native measurements).
pub const MIN_INTERVAL_MS: u64 = 500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CollectState { ok_run: u32, last_ok_ms: u64, prev_ok_ms: u64, failures: u32 }

impl CollectState {
    /// Records one PdhCollectQueryData outcome at `now_ms` (monotonic ms since the query was opened).
    pub fn record(&mut self, now_ms: u64, ok: bool) {
        if ok {
            self.prev_ok_ms = self.last_ok_ms; self.last_ok_ms = now_ms; self.ok_run = self.ok_run.saturating_add(1);
        } else {
            // Failure: previous counter samples must never look fresh. Re-prime from scratch.
            self.ok_run = 0; self.last_ok_ms = 0; self.prev_ok_ms = 0; self.failures = self.failures.saturating_add(1);
        }
    }
    /// True only if the two most recent collections both succeeded, with no failure since, and are >= MIN_INTERVAL_MS apart.
    pub fn interval_ok(&self) -> bool { self.ok_run >= 2 && self.last_ok_ms.saturating_sub(self.prev_ok_ms) >= MIN_INTERVAL_MS }
    /// Actual interval between the last two successful collections, when a valid pair exists.
    pub fn last_interval_ms(&self) -> Option<u64> { if self.ok_run >= 2 { Some(self.last_ok_ms.saturating_sub(self.prev_ok_ms)) } else { None } }
    pub fn failures(&self) -> u32 { self.failures }
}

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
}
