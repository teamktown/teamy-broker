use super::autostart_report::AutostartReport;
use super::unsupported::unsupported;

const NOT_REGISTERED: AutostartReport = AutostartReport {
    enabled: false,
    matches_current_executable: false,
};

/// # Errors
///
/// Never fails on Linux; the signature matches the other platforms.
pub fn status_for_current_exe() -> eyre::Result<AutostartReport> {
    Ok(NOT_REGISTERED)
}

/// # Errors
///
/// Always returns an error: sign-in auto-start is not implemented on Linux yet.
pub fn enable_for_current_exe() -> eyre::Result<AutostartReport> {
    unsupported("sign-in auto-start is not supported on Linux")
}

/// # Errors
///
/// Never fails on Linux, where nothing can be registered.
pub fn disable() -> eyre::Result<AutostartReport> {
    Ok(NOT_REGISTERED)
}
