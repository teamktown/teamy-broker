use super::unsupported::unsupported;
use crate::broker::engine::Engine;
use std::sync::Arc;
use tokio::runtime::Handle;

/// Linux has no tray icon yet, so this guard is never constructed.
#[derive(Debug)]
pub(crate) enum TrayGuard {}

impl TrayGuard {
    pub(crate) fn start(
        _engine: Arc<Engine>,
        _runtime: Handle,
        _inherited_console: bool,
    ) -> eyre::Result<Self> {
        unsupported("system tray is not supported on Linux")
    }
}
