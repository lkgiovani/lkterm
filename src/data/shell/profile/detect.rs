//! Finds the profiles of this machine.

use super::{Kind, Profile};
#[cfg(not(windows))]
use crate::data::shell::launch::program_name;

/// The profiles of this machine. The first one is the default. The list is
/// never empty.
pub fn detect() -> Vec<Profile> {
    let mut profiles = vec![native()];
    profiles.extend(wsl_distros().into_iter().map(|distro| Profile {
        name: distro.clone(),
        kind: Kind::Wsl { distro },
    }));

    profiles
}

/// PowerShell 7 (`pwsh.exe`) when it is installed, Windows PowerShell otherwise.
#[cfg(windows)]
pub(super) fn native() -> Profile {
    let program = if on_path("pwsh.exe") {
        "pwsh.exe"
    } else {
        "powershell.exe"
    };

    Profile {
        name: "PowerShell".to_string(),
        kind: Kind::Native {
            program: program.to_string(),
            args: vec!["-NoLogo".to_string()],
        },
    }
}

/// The Store version of `pwsh.exe` is an app execution alias. Plain `metadata`
/// cannot open it, `symlink_metadata` can.
#[cfg(windows)]
pub(super) fn on_path(file: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };

    std::env::split_paths(&path).any(|dir| dir.join(file).symlink_metadata().is_ok())
}

/// The shell of the user.
#[cfg(not(windows))]
pub(super) fn native() -> Profile {
    let program = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());

    Profile {
        name: program_name(&program),
        kind: Kind::Native {
            program,
            args: Vec::new(),
        },
    }
}

/// The WSL distributions of the user, from the registry. Reading the registry
/// is instant. `wsl.exe --list` starts a process and can take seconds.
#[cfg(windows)]
pub(super) fn wsl_distros() -> Vec<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let lxss = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss");
    let Ok(lxss) = lxss else {
        // WSL is not installed.
        return Vec::new();
    };

    let default: Option<String> = lxss.get_value("DefaultDistribution").ok();
    let installed = lxss
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let name: String = lxss
                .open_subkey(&id)
                .ok()?
                .get_value("DistributionName")
                .ok()?;
            Some((id, name))
        })
        .collect();

    order_distros(installed, default.as_deref())
}

#[cfg(not(windows))]
pub(super) fn wsl_distros() -> Vec<String> {
    Vec::new()
}

/// Distributions that tools install for their own use. Nobody opens a shell
/// in them.
#[cfg(any(windows, test))]
pub(super) const INTERNAL_DISTROS: [&str; 2] = ["docker-desktop", "rancher-desktop"];

/// The names to show, from `(id, name)` pairs: the default distribution
/// first, then the others by name, without the internal ones.
#[cfg(any(windows, test))]
pub(super) fn order_distros(
    installed: Vec<(String, String)>,
    default: Option<&str>,
) -> Vec<String> {
    let mut shown: Vec<(bool, String)> = installed
        .into_iter()
        .filter(|(_, name)| {
            let name = name.to_ascii_lowercase();
            !INTERNAL_DISTROS
                .iter()
                .any(|internal| name.starts_with(internal))
        })
        .map(|(id, name)| (default != Some(id.as_str()), name))
        .collect();
    // `false` sorts first: the default distribution has `false` here.
    shown.sort_by_key(|(other, name)| (*other, name.to_ascii_lowercase()));

    shown.into_iter().map(|(_, name)| name).collect()
}
