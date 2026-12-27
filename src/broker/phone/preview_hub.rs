#[cfg(all(test, windows))]
use crate::broker::shared_preview::SharedPreviewHub;
#[cfg(all(test, windows))]
use std::sync::Arc;

#[derive(Debug)]
pub(super) enum PreviewHub {
    Resident,
    #[cfg(all(test, windows))]
    Isolated(Arc<SharedPreviewHub>),
}
