//! The app's own housekeeping: files, update check, memory use, the MAGOAGENT_SCRIPT driver.

pub(crate) mod close_ask;
pub(crate) mod deb_update;
pub(crate) mod downgrade;
pub(crate) mod download;
pub(crate) mod files;
#[cfg(target_os = "linux")]
pub(crate) mod finish;
#[cfg(target_os = "linux")]
pub(crate) mod gtk;
#[cfg(target_os = "macos")]
pub(crate) mod login_path;
pub(crate) mod mac_update;
pub(crate) mod mcp_register;
pub(crate) mod memory;
pub(crate) mod run_at_login;
pub(crate) mod script;
pub(crate) mod tray;
pub(crate) mod update_flow;
pub(crate) mod updater;
pub(crate) mod updates;
pub(crate) mod wipe;
pub(crate) mod wsl;
