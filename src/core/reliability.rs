//! Conservative interpretation helpers for Windows reliability events.
 //! Event records are observations; ambiguous data must remain ambiguous.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelPower41 {
    /// Windows recorded a non-zero stop error / bugcheck code.
    Bugcheck { code: u32 },
    /// Windows recorded the non-zero PowerButtonTimestamp pattern documented for a long press.
    PowerButtonHoldRecorded,
    /// Both fields are available and zero. This does not identify the cause.
    UnclassifiedAbruptRestart,
    /// The event omitted or malformed both useful fields.
    IncompleteEventData,
}

/// Classify Event ID 41 without converting missing/zero values into a guessed cause.
///
/// A zero PowerButtonTimestamp does NOT prove that the power button was not held:
/// Microsoft documents cases where a forced shutdown of an unresponsive PC also
/// produces zero, for example when disk writes are blocked.
pub fn classify_kernel_power_41(
    bugcheck_code: Option<u32>,
    power_button_timestamp: Option<u64>,
) -> KernelPower41 {
    if let Some(code) = bugcheck_code.filter(|code| *code != 0) {
        return KernelPower41::Bugcheck { code };
    }
    if power_button_timestamp.is_some_and(|timestamp| timestamp != 0) {
        return KernelPower41::PowerButtonHoldRecorded;
    }
    match (bugcheck_code, power_button_timestamp) {
        (Some(0), Some(0)) => KernelPower41::UnclassifiedAbruptRestart,
        _ => KernelPower41::IncompleteEventData,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonzero_bugcheck_is_reported_as_bugcheck() {
        assert_eq!(
            classify_kernel_power_41(Some(159), Some(0)),
            KernelPower41::Bugcheck { code: 159 }
        );
    }

    #[test]
    fn nonzero_power_button_timestamp_is_specific_evidence() {
        assert_eq!(
            classify_kernel_power_41(Some(0), Some(123456)),
            KernelPower41::PowerButtonHoldRecorded
        );
    }

    #[test]
    fn zero_values_remain_unclassified() {
        assert_eq!(
            classify_kernel_power_41(Some(0), Some(0)),
            KernelPower41::UnclassifiedAbruptRestart
        );
    }

    #[test]
    fn absent_or_malformed_fields_are_not_guessed() {
        assert_eq!(
            classify_kernel_power_41(None, Some(0)),
            KernelPower41::IncompleteEventData
        );
        assert_eq!(
            classify_kernel_power_41(Some(0), None),
            KernelPower41::IncompleteEventData
        );
        assert_eq!(
            classify_kernel_power_41(None, None),
            KernelPower41::IncompleteEventData
        );
    }
}
