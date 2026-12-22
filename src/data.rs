//! Plain data and rules. Nothing here draws.

pub mod agent;
pub mod file_link;
pub mod find;
pub mod install;
pub mod launch;
pub mod prefs;
pub mod profile;
pub mod split;
pub mod tree;
pub mod update;
pub mod workspace;

use std::path::PathBuf;

/// The folder of lkterm in the settings of the user: `%APPDATA%\lkterm` on
/// Windows, `~/.config/lkterm` on Linux.
pub fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".config")));

    Some(base?.join("lkterm"))
}
