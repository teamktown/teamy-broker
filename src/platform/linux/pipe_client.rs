use rustix::io::Errno;
use rustix::process::geteuid;
use std::io;
use tokio::net::UnixStream;

/// Connected client end of the current user's local broker endpoint.
pub type PipeClient = UnixStream;

pub const ACCESS_DENIED_CODE: i32 = Errno::ACCESS.raw_os_error();

/// Open one connection and verify that this same user owns the listening socket.
/// # Errors
/// Returns the operating system error; classify it with the predicates in this module.
pub async fn open(endpoint: &str) -> io::Result<PipeClient> {
    let stream = UnixStream::connect(endpoint).await?;
    if stream.peer_cred()?.uid() != geteuid().as_raw() {
        return Err(io::Error::from_raw_os_error(ACCESS_DENIED_CODE));
    }
    Ok(stream)
}

/// No broker owns the endpoint. A refused connection is a socket file left by a killed broker.
#[must_use]
pub fn is_absent(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

/// A live broker has not accepted this connection yet; retry within the caller's deadline.
#[must_use]
pub fn is_busy(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::WouldBlock
}

#[must_use]
pub fn is_access_denied(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ACCESS_DENIED_CODE)
}
