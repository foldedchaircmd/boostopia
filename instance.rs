//! Single-instance mutex result classification (pure, so it is testable on any host).
//! Win32 contract for CreateMutexW: NULL = failure (GetLastError says why); non-NULL with
//! ERROR_ALREADY_EXISTS = the named mutex already existed; non-NULL otherwise = we created it.
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_ALREADY_EXISTS: u32 = 183;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum MutexOutcome {
    /// We created the mutex: this is the only instance.
    Owner,
    /// Mutex existed and we got a handle: another instance is running.
    AlreadyRunning,
    /// NULL + ACCESS_DENIED: the name exists but we may not open it (typically an elevated instance).
    ExistsButDenied,
    /// NULL + any other error: NOT evidence of another instance; startup must report it.
    Failed(u32),
}

pub fn classify_mutex(handle_null: bool, last_error: u32) -> MutexOutcome {
    if handle_null {
        if last_error == ERROR_ACCESS_DENIED { MutexOutcome::ExistsButDenied } else { MutexOutcome::Failed(last_error) }
    } else if last_error == ERROR_ALREADY_EXISTS {
        MutexOutcome::AlreadyRunning
    } else {
        MutexOutcome::Owner
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn created_is_owner_even_with_other_stale_error() {
        assert_eq!(classify_mutex(false, 0), MutexOutcome::Owner);
        assert_eq!(classify_mutex(false, 2), MutexOutcome::Owner);
        assert_eq!(classify_mutex(false, ERROR_ACCESS_DENIED), MutexOutcome::Owner);
    }
    #[test]
    fn already_exists_needs_a_handle() {
        assert_eq!(classify_mutex(false, ERROR_ALREADY_EXISTS), MutexOutcome::AlreadyRunning);
        assert_eq!(classify_mutex(true, ERROR_ALREADY_EXISTS), MutexOutcome::Failed(ERROR_ALREADY_EXISTS));
    }
    #[test]
    fn null_access_denied_means_exists_but_unopenable() {
        assert_eq!(classify_mutex(true, ERROR_ACCESS_DENIED), MutexOutcome::ExistsButDenied);
    }
    #[test]
    fn arbitrary_null_errors_are_failures_not_duplicates() {
        for e in [0u32, 6, 8, 87, 1314] { assert_eq!(classify_mutex(true, e), MutexOutcome::Failed(e)); }
    }
}
