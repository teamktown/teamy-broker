/// Fail closed for a capability that has no Linux implementation yet.
pub(crate) fn unsupported<T>(message: &'static str) -> eyre::Result<T> {
    Err(eyre::Report::msg(message))
}

pub(crate) const PERSISTENT_STORAGE: &str = "persistent lease storage is not supported on Linux";
