use rustix::process::setsid;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::process::Stdio;
use std::thread;

/// Starts only the explicitly selected executable, without a shell or inherited caller handles.
/// # Errors
/// Returns a fixed redacted error on invalid arguments or failed process creation.
pub fn spawn(executable: &Path, arguments: &[String]) -> eyre::Result<()> {
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: the callback only makes async-signal-safe system calls and allocates nothing.
    unsafe { command.pre_exec(detach) };
    let mut child = command
        .spawn()
        .map_err(|_redacted| eyre::eyre!("broker start failed"))?;
    // Reap the daemon if it exits before a long-lived caller does.
    thread::Builder::new()
        .name("teamy-broker-reaper".into())
        .spawn(move || child.wait())?;
    Ok(())
}

/// Leave the caller's session and close every handle other than the standard streams on exec.
fn detach() -> io::Result<()> {
    setsid()?;
    // SAFETY: marks this child's own descriptors close-on-exec; none is closed or reused here.
    let marked = unsafe {
        libc::close_range(
            3,
            libc::c_uint::MAX,
            libc::CLOSE_RANGE_CLOEXEC.cast_signed(),
        )
    };
    if marked != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
