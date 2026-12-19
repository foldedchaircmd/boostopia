//! Display text for unavailable measurements (V12.1.5). Pure and testable; the UI only calls these.
//! Rule: a reason is shown ONLY when there is no usable value. A genuine 0 is formatted by the caller as a number and never reaches here.
use super::metric::{MissingReason, Unusable};

/// A displayed Live Session sample older than this (ms on the session clock) is "expired", not "current".
pub const DISPLAY_MAX_AGE_MS: u64 = 5_000;
pub fn is_expired(age_ms: u64) -> bool { age_ms > DISPLAY_MAX_AGE_MS }

/// Concise label (fits a graph status line). No error codes.
pub fn short(u: Unusable) -> &'static str {
    match u {
        Unusable::Stale => "Data expired",
        Unusable::Invalid => "Invalid reading",
        Unusable::Missing(r) => match r {
            MissingReason::NotYetSampled => "Waiting for first sample",
            MissingReason::CounterNotOpened => "Counter not available",
            MissingReason::CollectFailed => "Collection failed",
            MissingReason::InvalidStatus => "Invalid reading",
            MissingReason::AccessDenied => "Access denied",
            MissingReason::UnknownVolume => "Game drive not identified",
            MissingReason::InstanceUnverified => "Game drive not verified",
            MissingReason::NoInstances => "No instances available",
            MissingReason::SensorFailed => "Read failed",
            MissingReason::NotApplicable => "Not applicable now",
            MissingReason::NotCollected => "Not collected",
            MissingReason::NotSupported => "Not supported",
            MissingReason::LegacySentinel => "Not recorded",
        },
    }
}
/// One-sentence explanation (for the "why n/a" line / future tooltips). Says what is known, never guesses a cause.
pub fn tip(u: Unusable) -> &'static str {
    match u {
        Unusable::Stale => "The last reading is too old to count as current.",
        Unusable::Invalid => "A value arrived but failed range/unit checks, so it is not used.",
        Unusable::Missing(r) => match r {
            MissingReason::NotYetSampled => "Windows rate counters need two samples before they report; this is normal right after start.",
            MissingReason::CounterNotOpened => "Windows did not open this performance counter, so it cannot be read.",
            MissingReason::CollectFailed => "Windows returned an error while reading this counter; values resume after two good samples.",
            MissingReason::InvalidStatus => "Windows flagged the reading as not valid data.",
            MissingReason::AccessDenied => "Windows denied access to this counter.",
            MissingReason::UnknownVolume => "The drive the game is installed on could not be identified, so disk counters are not used.",
            MissingReason::InstanceUnverified => "The game's drive was not confirmed in Windows' disk counters, so disk numbers are not attributed to the game.",
            MissingReason::NoInstances => "Windows listed no instances for this counter (for example no GPU engines).",
            MissingReason::SensorFailed => "The Windows call that provides this value failed.",
            MissingReason::NotApplicable => "This does not apply right now (for example no game is running).",
            MissingReason::NotCollected => "Boostopia does not collect this during this session.",
            MissingReason::NotSupported => "This system does not support this measurement.",
            MissingReason::LegacySentinel => "Older recordings did not store this value.",
        },
    }
}
/// What to print for one metric: the formatted value when there is one (a real 0 stays "0%"), else the reason label, else plain "n/a".
pub fn shown(value: Option<String>, why: Option<Unusable>) -> String { match (value, why) { (Some(v), _) => v, (None, Some(u)) => short(u).to_string(), (None, None) => "n/a".into() } }

/// One short line explaining metrics that have NO usable value. Callers pass ONLY such metrics; an entry whose cause is unknown is skipped (never invented).
/// Shows at most 3 causes; returns "" when there is nothing to explain.
pub fn why_line(items: &[(&str, Option<Unusable>)]) -> String {
    let known: Vec<String> = items.iter().filter_map(|(n, w)| w.map(|u| format!("{}: {}", n, short(u)))).collect();
    if known.is_empty() { return String::new(); }
    let more = if known.len() > 3 { format!(" (+{} more)", known.len() - 3) } else { String::new() };
    format!("Why n/a - {}{}", known.iter().take(3).cloned().collect::<Vec<_>>().join(" | "), more)
}
/// Shown instead of old numbers when the newest sample is too old to be current.
pub fn expired_line(age_ms: u64) -> String { format!("{} - newest sample is {} s old", short(Unusable::Stale), age_ms / 1000) }

#[cfg(test)]
mod tests {
    use super::*;
    use MissingReason::*;
    const ALL: [MissingReason; 13] = [NotSupported, AccessDenied, SensorFailed, NotYetSampled, NotApplicable, NotCollected, LegacySentinel, UnknownVolume, CounterNotOpened, CollectFailed, InvalidStatus, InstanceUnverified, NoInstances];
    #[test] fn every_reason_has_a_label_and_a_tip_and_no_error_codes() {
        for r in ALL { let u = Unusable::Missing(r); assert!(!short(u).is_empty() && !tip(u).is_empty()); assert!(!short(u).contains("0x") && short(u).len() <= 26, "{:?}", r); }
    }
    #[test] fn labels_are_distinct_where_the_cause_is_distinct() {
        let l = |r| short(Unusable::Missing(r));
        assert_eq!(l(NotYetSampled), "Waiting for first sample"); assert_eq!(l(AccessDenied), "Access denied");
        assert_eq!(l(InstanceUnverified), "Game drive not verified"); assert_eq!(l(NoInstances), "No instances available");
        assert_ne!(l(CollectFailed), l(CounterNotOpened)); assert_ne!(l(CollectFailed), l(NotYetSampled)); assert_ne!(l(InstanceUnverified), l(UnknownVolume));
        assert_eq!(short(Unusable::Stale), "Data expired"); assert_ne!(short(Unusable::Stale), short(Unusable::Missing(NotYetSampled)));
    }
    #[test] fn genuine_zero_stays_numeric_and_reason_only_shows_without_a_value() {
        assert_eq!(shown(Some("0%".into()), Some(Unusable::Missing(AccessDenied))), "0%"); // value wins over any reason
        assert_eq!(shown(Some("0 MB".into()), None), "0 MB");
        assert_eq!(shown(None, Some(Unusable::Missing(AccessDenied))), "Access denied");
        assert_eq!(shown(None, None), "n/a"); // nothing known: never invented
    }
    #[test] fn old_samples_are_expired_not_current() { assert!(!is_expired(0) && !is_expired(DISPLAY_MAX_AGE_MS)); assert!(is_expired(DISPLAY_MAX_AGE_MS + 1)); }
    #[test] fn why_line_lists_only_known_causes_for_missing_metrics() {
        let m = |r| Some(Unusable::Missing(r));
        assert_eq!(why_line(&[]), ""); assert_eq!(why_line(&[("Disk", None)]), ""); // unknown cause: nothing invented
        assert_eq!(why_line(&[("Disk", m(InstanceUnverified)), ("GPU", None), ("Game CPU", m(NotYetSampled))]), "Why n/a - Disk: Game drive not verified | Game CPU: Waiting for first sample");
        let l = why_line(&[("A", m(AccessDenied)), ("B", m(AccessDenied)), ("C", m(CollectFailed)), ("D", m(NoInstances)), ("E", m(NoInstances))]);
        assert!(l.ends_with("(+2 more)") && l.matches('|').count() == 2, "{l}");
    }
    #[test] fn stale_line_says_expired_with_age() { assert_eq!(expired_line(12_400), "Data expired - newest sample is 12 s old"); }
}
