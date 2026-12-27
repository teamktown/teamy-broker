//! Operating system adapters. Files in this directory are shared or Windows-only; Linux
//! counterparts with the same interface live in `linux/`.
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

#[cfg(target_os = "linux")]
#[path = "linux/approval_dialog.rs"]
mod approval_dialog;
#[cfg(target_os = "linux")]
#[path = "linux/approval_text.rs"]
mod approval_text;
#[cfg(target_os = "linux")]
#[path = "linux/approval_window.rs"]
mod approval_window;
#[cfg(target_os = "linux")]
#[path = "linux/approval_window_layout.rs"]
mod approval_window_layout;
#[cfg(target_os = "linux")]
#[path = "linux/atomic_file.rs"]
pub(crate) mod atomic_file;
#[cfg(target_os = "linux")]
#[path = "linux/autostart.rs"]
pub mod autostart;
#[cfg(target_os = "linux")]
#[path = "linux/broker_tray.rs"]
pub(crate) mod broker_tray;
#[cfg(target_os = "linux")]
#[path = "linux/cache_reader.rs"]
pub mod cache_reader;
#[cfg(target_os = "linux")]
#[path = "linux/detached_process.rs"]
pub mod detached_process;
#[cfg(target_os = "linux")]
#[path = "linux/dpapi.rs"]
pub(crate) mod dpapi;
#[cfg(target_os = "linux")]
#[path = "linux/identity.rs"]
pub mod identity;
#[cfg(target_os = "linux")]
#[path = "linux/interactive_desktop.rs"]
pub mod interactive_desktop;
#[cfg(target_os = "linux")]
#[path = "linux/native_storage.rs"]
pub mod native_storage;
#[cfg(target_os = "linux")]
#[path = "linux/pipe_client.rs"]
pub mod pipe_client;
#[cfg(target_os = "linux")]
#[path = "linux/pipe_security.rs"]
pub mod pipe_security;
#[cfg(target_os = "linux")]
#[path = "linux/process_hardening.rs"]
pub(crate) mod process_hardening;
#[cfg(target_os = "linux")]
#[path = "linux/scheduler.rs"]
pub mod scheduler;
#[cfg(target_os = "linux")]
#[path = "linux/tray_console.rs"]
pub(crate) mod tray_console;
#[cfg(target_os = "linux")]
#[path = "linux/unsupported.rs"]
mod unsupported;
