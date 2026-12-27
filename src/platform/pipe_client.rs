use std::future::Ready;
use std::future::ready;
use std::io;
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::net::windows::named_pipe::NamedPipeClient;

/// Connected client end of the current user's local broker endpoint.
pub type PipeClient = NamedPipeClient;

/// Win32 `ERROR_ACCESS_DENIED`.
pub const ACCESS_DENIED_CODE: i32 = 5;
const FILE_NOT_FOUND_CODE: i32 = 2;
const PIPE_BUSY_CODE: i32 = 231;

/// Open one connection without waiting for a busy endpoint.
/// # Errors
/// Returns the operating system error; classify it with the predicates in this module.
pub fn open(endpoint: &str) -> Ready<io::Result<PipeClient>> {
    ready(ClientOptions::new().open(endpoint))
}

/// No broker owns the endpoint, so an explicitly configured autostart may proceed.
#[must_use]
pub fn is_absent(error: &io::Error) -> bool {
    error.raw_os_error() == Some(FILE_NOT_FOUND_CODE)
}

/// A live broker has not accepted this connection yet; retry within the caller's deadline.
#[must_use]
pub fn is_busy(error: &io::Error) -> bool {
    error.raw_os_error() == Some(PIPE_BUSY_CODE)
}

#[must_use]
pub fn is_access_denied(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ACCESS_DENIED_CODE)
}
