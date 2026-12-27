use rustix::process::DumpableBehavior;
use rustix::process::set_dumpable_behavior;

/// Keep lease memory out of core dumps and away from debuggers run by the same user.
/// # Errors
///
/// Returns an error if the kernel refuses the setting.
pub(crate) fn apply() -> eyre::Result<()> {
    set_dumpable_behavior(DumpableBehavior::NotDumpable)
        .map_err(|_redacted| eyre::eyre!("process hardening unavailable"))
}
