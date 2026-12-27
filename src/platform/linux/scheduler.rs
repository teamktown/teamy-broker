use super::unsupported::unsupported;

const SCHEDULED_CLEANUP: &str = "scheduled lease cleanup is not supported on Linux";

/// # Errors
///
/// Always returns an error: only persistent leases need a scheduled cleanup.
pub fn register(_id: &str, _expires: u64) -> eyre::Result<()> {
    unsupported(SCHEDULED_CLEANUP)
}

/// # Errors
///
/// Always returns an error: no scheduled cleanup can exist.
pub fn remove(_id: &str) -> eyre::Result<()> {
    unsupported(SCHEDULED_CLEANUP)
}
