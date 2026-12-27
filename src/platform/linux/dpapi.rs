use super::unsupported::PERSISTENT_STORAGE;
use super::unsupported::unsupported;
use zeroize::Zeroizing;

/// Linux has no protected storage backend yet, so nothing is ever written unprotected.
pub(crate) fn protect(_data: &[u8], _decrypt: bool) -> eyre::Result<Zeroizing<Vec<u8>>> {
    unsupported(PERSISTENT_STORAGE)
}
