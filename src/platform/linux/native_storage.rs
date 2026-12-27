use super::unsupported::PERSISTENT_STORAGE;
use super::unsupported::unsupported;
use crate::protocol::Backend;
use uuid::Uuid;

fn require_memory(backend: &Backend) -> eyre::Result<()> {
    match backend {
        Backend::Memory => Ok(()),
        Backend::WindowsCredentialManager(_) | Backend::WellKnownFile(_) => {
            unsupported(PERSISTENT_STORAGE)
        }
    }
}

/// # Errors
///
/// Returns an error for every persistent backend, which Linux does not support yet.
pub fn write(backend: &Backend, _data: &[u8], _generation: Uuid) -> eyre::Result<()> {
    require_memory(backend)
}

pub(crate) fn require_staging_available(backend: &Backend, _generation: Uuid) -> eyre::Result<()> {
    require_memory(backend)
}

pub(crate) fn remove_staging(backend: &Backend, _generation: Uuid) -> eyre::Result<()> {
    require_memory(backend)
}

/// # Errors
///
/// Returns an error for every persistent backend, which Linux does not support yet.
pub fn delete(backend: &Backend) -> eyre::Result<()> {
    require_memory(backend)
}
