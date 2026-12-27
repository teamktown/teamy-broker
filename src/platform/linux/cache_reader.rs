use super::unsupported::PERSISTENT_STORAGE;
use super::unsupported::unsupported;
use crate::protocol::Backend;
use zeroize::Zeroizing;

/// Read the explicitly selected provider; never select a fallback.
/// # Errors
///
/// Returns an error for every persistent backend, which Linux does not support yet.
pub fn read(backend: &Backend) -> eyre::Result<Option<Zeroizing<Vec<u8>>>> {
    match backend {
        Backend::Memory => Ok(None),
        Backend::WindowsCredentialManager(_) | Backend::WellKnownFile(_) => {
            unsupported(PERSISTENT_STORAGE)
        }
    }
}
