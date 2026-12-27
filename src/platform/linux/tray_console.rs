/// A Linux process always keeps the terminal it was started from.
pub(crate) const fn is_inheriting_console() -> bool {
    true
}

/// Nothing to detach: Linux never allocates a console window for the broker.
pub(crate) const fn detach_default_console_if_uninherited() {}
