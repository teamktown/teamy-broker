//! Current-user Unix socket with the listener contract of the Windows named pipe.
//!
//! The first instance owns the endpoint exclusively through a lock file and later instances
//! share it. The socket disappears when the last instance is dropped.
use super::identity;
use fs2::FileExt;
use rustix::process::geteuid;
use std::collections::HashMap;
use std::fs;
use std::fs::DirBuilder;
use std::fs::File;
use std::fs::OpenOptions;
use std::fs::Permissions;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::Weak;
use std::task::Context;
use std::task::Poll;
use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
use tokio::io::ReadBuf;
use tokio::net::UnixListener;
use tokio::net::UnixStream;

static LISTENERS: LazyLock<Mutex<HashMap<String, Weak<Endpoint>>>> = LazyLock::new(Mutex::default);

#[derive(Debug)]
struct Endpoint {
    path: PathBuf,
    listener: UnixListener,
    // Declared last: exclusive ownership is released only after the socket file is gone.
    _exclusive: File,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// One server instance of the current user's local broker endpoint.
#[derive(Debug)]
pub struct PipeServer {
    endpoint: Arc<Endpoint>,
    client: OnceLock<UnixStream>,
}

/// Create the first instance, or another instance of an endpoint this process already owns.
/// # Errors
///
/// Returns an error if the endpoint is owned elsewhere or its directory is not private.
pub fn create(endpoint: &str, first: bool) -> eyre::Result<PipeServer> {
    let mut listeners = LISTENERS
        .lock()
        .map_err(|_redacted| eyre::eyre!("endpoint registry unavailable"))?;
    listeners.retain(|_, listener| listener.strong_count() > 0);
    let shared = if first {
        let bound = Arc::new(bind(Path::new(endpoint))?);
        listeners.insert(endpoint.to_owned(), Arc::downgrade(&bound));
        bound
    } else {
        listeners
            .get(endpoint)
            .and_then(Weak::upgrade)
            .ok_or_else(|| eyre::eyre!("endpoint has no first instance"))?
    };
    drop(listeners);
    Ok(PipeServer {
        endpoint: shared,
        client: OnceLock::new(),
    })
}

fn bind(path: &Path) -> eyre::Result<Endpoint> {
    let directory = path
        .parent()
        .ok_or_else(|| eyre::eyre!("invalid endpoint"))?;
    match DirBuilder::new().mode(0o700).create(directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_redacted) => {
            return Err(eyre::eyre!("private runtime directory unavailable"));
        }
    }
    identity::require_private_directory(directory)?;
    let exclusive = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path.with_added_extension("lock"))?;
    exclusive
        .try_lock_exclusive()
        .map_err(|_redacted| eyre::eyre!("endpoint already in use"))?;
    // The held lock proves that no live broker owns a socket file still found here.
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let listener = UnixListener::bind(path)?;
    let endpoint = Endpoint {
        path: path.to_owned(),
        listener,
        _exclusive: exclusive,
    };
    fs::set_permissions(path, Permissions::from_mode(0o600))?;
    Ok(endpoint)
}

impl PipeServer {
    /// Wait for one client of the same user. Other users are disconnected without a reply.
    /// # Errors
    ///
    /// Returns an error if the listener fails or this instance is already connected.
    pub async fn connect(&self) -> io::Result<()> {
        loop {
            let (stream, _address) = self.endpoint.listener.accept().await?;
            if stream
                .peer_cred()
                .is_ok_and(|peer| peer.uid() == geteuid().as_raw())
            {
                return self
                    .client
                    .set(stream)
                    .map_err(|_connected| io::ErrorKind::AlreadyExists.into());
            }
            tracing::warn!("Rejected a broker connection from another user");
        }
    }

    fn stream(self: Pin<&mut Self>) -> io::Result<Pin<&mut UnixStream>> {
        self.get_mut()
            .client
            .get_mut()
            .map(Pin::new)
            .ok_or_else(|| io::ErrorKind::NotConnected.into())
    }
}

/// Process ID of the connected client, reported by the kernel when it connected.
/// # Errors
///
/// Returns an error when no client is connected or its process is not visible here.
pub fn client_process_id(pipe: &PipeServer) -> eyre::Result<u32> {
    pipe.client
        .get()
        .and_then(|stream| stream.peer_cred().ok())
        .and_then(|peer| peer.pid())
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid != 0)
        .ok_or_else(|| eyre::eyre!("peer identity unavailable"))
}

impl AsyncRead for PipeServer {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.stream() {
            Ok(stream) => stream.poll_read(cx, buf),
            Err(error) => Poll::Ready(Err(error)),
        }
    }
}

impl AsyncWrite for PipeServer {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.stream() {
            Ok(stream) => stream.poll_write(cx, buf),
            Err(error) => Poll::Ready(Err(error)),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.stream() {
            Ok(stream) => stream.poll_flush(cx),
            Err(error) => Poll::Ready(Err(error)),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.stream() {
            Ok(stream) => stream.poll_shutdown(cx),
            Err(error) => Poll::Ready(Err(error)),
        }
    }
}

#[cfg(test)]
#[path = "pipe_security_tests.rs"]
mod tests;
