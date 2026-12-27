pub(crate) mod approval_dialog_model;
mod approval_dialog_state;
mod approval_preview_identity;
pub mod autostart_report;
pub mod native_approval;
pub mod user_setup;

#[cfg(windows)]
pub(crate) mod app_icon;
#[cfg(windows)]
mod approval_dialog;
#[cfg(windows)]
mod approval_dialog_context;
#[cfg(windows)]
mod approval_input_desktop;
#[cfg(windows)]
pub(crate) mod approval_presentation;
#[cfg(windows)]
pub(crate) mod approval_preview_capture;
#[cfg(windows)]
mod approval_secret_input;
#[cfg(windows)]
mod approval_window_layout;
#[cfg(windows)]
mod approval_window_paint;
#[cfg(windows)]
mod approval_window_theme;
#[cfg(windows)]
pub(crate) mod atomic_file;
#[cfg(windows)]
pub mod autostart;
#[cfg(windows)]
pub(crate) mod broker_tray;
#[cfg(windows)]
pub mod cache_reader;
#[cfg(windows)]
pub(crate) mod dpapi;
#[cfg(windows)]
pub mod identity;
#[cfg(windows)]
pub mod interactive_desktop;
#[cfg(windows)]
pub mod native_storage;
#[cfg(windows)]
pub mod pipe_client;
#[cfg(windows)]
pub mod pipe_security;
#[cfg(windows)]
pub mod scheduler;
#[cfg(windows)]
pub(crate) mod tray_console;

#[cfg(windows)]
pub mod detached_process;

#[cfg(windows)]
pub mod approval_attention;
