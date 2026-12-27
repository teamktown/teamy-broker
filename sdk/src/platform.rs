#[path = "../../src/platform/user_setup.rs"]
pub mod user_setup;

#[cfg(windows)]
#[path = "../../src/platform/cache_reader.rs"]
pub(crate) mod cache_reader;
#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/cache_reader.rs"]
pub(crate) mod cache_reader;

#[cfg(windows)]
#[path = "../../src/platform/detached_process.rs"]
pub(crate) mod detached_process;
#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/detached_process.rs"]
pub(crate) mod detached_process;

#[cfg(windows)]
#[path = "../../src/platform/dpapi.rs"]
pub(crate) mod dpapi;

#[cfg(windows)]
#[path = "../../src/platform/identity.rs"]
pub mod identity;
#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/identity.rs"]
pub mod identity;

#[cfg(windows)]
#[path = "../../src/platform/interactive_desktop.rs"]
pub mod interactive_desktop;
#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/interactive_desktop.rs"]
pub mod interactive_desktop;

#[cfg(windows)]
#[path = "../../src/platform/pipe_client.rs"]
pub(crate) mod pipe_client;
#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/pipe_client.rs"]
pub(crate) mod pipe_client;

#[cfg(target_os = "linux")]
#[path = "../../src/platform/linux/unsupported.rs"]
mod unsupported;
