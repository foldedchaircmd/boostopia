//! Pure policy for suppressing automatic re-boost after a user presses Restore.
//! The hold is tied to a process identity (PID + creation time), never just an executable name.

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
}
