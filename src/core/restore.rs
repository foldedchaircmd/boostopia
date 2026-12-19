//! Pure policy for suppressing automatic re-boost after a user presses Restore.
//! Holds are keyed by process identity (PID + creation time), never just an executable name.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreHold {
    pub pid: u32,
    pub created: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldObservation {
    SameProcess,
    PidReused,
    Exited,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessLiveness {
    Running,
    Exited,
    Unknown,
}

impl RestoreHold {
    pub const fn new(pid: u32, created: u64) -> Self {
        Self { pid, created }
    }

    /// Only the exact process that was restored is held back from automatic re-boost.
    pub const fn blocks(self, pid: u32, created: u64) -> bool {
        self.pid == pid && self.created == created
    }

    /// Keep the hold while the same process exists or its state cannot be verified.
    /// Release it only when exit or PID reuse is positively established.
    pub const fn after_observation(self, observation: HoldObservation) -> Option<Self> {
        match observation {
            HoldObservation::SameProcess | HoldObservation::Unknown => Some(self),
            HoldObservation::PidReused | HoldObservation::Exited => None,
        }
    }
}

/// An explicit liveness result takes precedence over a readable creation time.
/// This handles exited processes whose process object is still queryable.
pub const fn observe(
    expected_created: u64,
    liveness: ProcessLiveness,
    actual_created: Option<u64>,
) -> HoldObservation {
    match liveness {
        ProcessLiveness::Exited => HoldObservation::Exited,
        ProcessLiveness::Running | ProcessLiveness::Unknown => match actual_created {
            Some(created) if created == expected_created => HoldObservation::SameProcess,
            Some(_) => HoldObservation::PidReused,
            None => HoldObservation::Unknown,
        },
    }
}

/// Blocks an exact PID + creation-time match. If creation time cannot be queried,
/// fail closed for a PID that has a hold rather than risking an automatic re-boost.
pub fn blocks_pid(holds: &[RestoreHold], pid: u32, created: Option<u64>) -> bool {
    holds.iter().any(|hold| {
        hold.pid == pid && created.map_or(true, |created| hold.created == created)
    })
}

/// Adds a process hold without replacing holds for other restored games.
pub fn add_hold(holds: &mut Vec<RestoreHold>, hold: RestoreHold) -> bool {
    if hold.pid == 0 || hold.created == 0 || holds.contains(&hold) {
        return false;
    }
    holds.push(hold);
    true
}

/// Removes only the exact process identity after an explicit manual boost succeeds.
pub fn remove_hold(holds: &mut Vec<RestoreHold>, hold: RestoreHold) -> bool {
    let before = holds.len();
    holds.retain(|item| *item != hold);
    holds.len() != before
}

/// Compact, numeric-only representation stored in the local settings file.
pub fn encode_holds(holds: &[RestoreHold]) -> String {
    holds.iter()
        .map(|hold| format!("{}:{}", hold.pid, hold.created))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse persisted holds defensively. Invalid, zero-valued and duplicate records are ignored.
pub fn decode_holds(value: &str) -> Vec<RestoreHold> {
    let mut holds = Vec::new();
    for record in value.split(';') {
        let Some((pid, created)) = record.split_once(':') else { continue; };
        let (Ok(pid), Ok(created)) = (pid.parse::<u32>(), created.parse::<u64>()) else { continue; };
        add_hold(&mut holds, RestoreHold::new(pid, created));
    }
    holds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_blocks_only_the_exact_process_identity() {
        let hold = RestoreHold::new(4200, 123_456);
        assert!(hold.blocks(4200, 123_456));
        assert!(!hold.blocks(4201, 123_456));
        assert!(!hold.blocks(4200, 123_457));
    }

    #[test]
    fn same_process_and_unknown_observation_keep_the_hold() {
        let hold = RestoreHold::new(4200, 123_456);
        assert_eq!(hold.after_observation(HoldObservation::SameProcess), Some(hold));
        assert_eq!(hold.after_observation(HoldObservation::Unknown), Some(hold));
    }

    #[test]
    fn confirmed_exit_releases_the_hold() {
        let hold = RestoreHold::new(4200, 123_456);
        assert_eq!(hold.after_observation(HoldObservation::Exited), None);
    }

    #[test]
    fn pid_reuse_releases_the_old_process_hold() {
        let hold = RestoreHold::new(4200, 123_456);
        assert!(!hold.blocks(4200, 987_654));
        assert_eq!(hold.after_observation(HoldObservation::PidReused), None);
    }

    #[test]
    fn multiple_holds_coexist_and_remove_independently() {
        let a = RestoreHold::new(4200, 123_456);
        let b = RestoreHold::new(4201, 123_457);
        let mut holds = Vec::new();
        assert!(add_hold(&mut holds, a));
        assert!(add_hold(&mut holds, b));
        assert!(!add_hold(&mut holds, a));
        assert!(remove_hold(&mut holds, a));
        assert_eq!(holds, vec![b]);
        assert!(!remove_hold(&mut holds, a));
    }

    #[test]
    fn unreadable_creation_time_fails_closed_for_a_held_pid() {
        let holds = vec![RestoreHold::new(4200, 123_456)];
        assert!(blocks_pid(&holds, 4200, None));
        assert!(blocks_pid(&holds, 4200, Some(123_456)));
        assert!(!blocks_pid(&holds, 4200, Some(123_457)));
        assert!(!blocks_pid(&holds, 4201, None));
    }

    #[test]
    fn process_exit_takes_precedence_and_pid_reuse_is_detected() {
        assert_eq!(
            observe(123_456, ProcessLiveness::Exited, Some(123_456)),
            HoldObservation::Exited
        );
        assert_eq!(
            observe(123_456, ProcessLiveness::Running, Some(987_654)),
            HoldObservation::PidReused
        );
        assert_eq!(
            observe(123_456, ProcessLiveness::Unknown, None),
            HoldObservation::Unknown
        );
    }

    #[test]
    fn persisted_holds_round_trip_and_invalid_records_are_ignored() {
        let a = RestoreHold::new(4200, 123_456);
        let b = RestoreHold::new(4201, 987_654);
        let encoded = encode_holds(&[a, b]);
        assert_eq!(encoded, "4200:123456;4201:987654");
        assert_eq!(decode_holds(&encoded), vec![a, b]);
        assert_eq!(
            decode_holds("4200:123456;bad;0:44;12:0;4200:123456"),
            vec![a]
        );
        assert!(decode_holds("").is_empty());
    }
}
