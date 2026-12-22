//! How this copy of lkterm got on the machine.
//!
//! The installer (`installer/lkterm.iss`) registers the program in Windows.
//! Only a copy that the installer put in place can update itself and remove
//! itself. A copy from the .zip file, or a build of a developer, is a loose
//! copy.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The `AppId` of the installer. Windows keeps the data of the installed
/// program under it.
#[cfg(any(windows, test))]
const APP_ID: &str = "{AB3AC631-8506-403B-A614-C6A0C32C82B7}";
/// Each window of an installed lkterm holds a mutex with this name. The
/// uninstaller waits until no window holds it: Windows cannot delete a
/// program that runs.
#[cfg(any(windows, test))]
const RUNNING_MUTEX: &str = "lkterm-running";

/// The copy that the installer put in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The directory of the program.
    pub directory: PathBuf,
    uninstaller: PathBuf,
}

impl Install {
    /// `Some`: the installer put this program where it runs from.
    pub fn current() -> Option<Self> {
        let install = registered()?;
        let program = std::env::current_exe().ok()?;

        is_same_directory(program.parent()?, &install.directory).then_some(install)
    }

    /// Does what an installed copy does when its window opens.
    pub fn start(&self) {
        mark_running();
        remove_old_copies(&self.directory);
    }

    /// Starts the uninstaller. It waits until this window is closed, so the
    /// caller must close it.
    pub fn uninstall(&self) -> io::Result<()> {
        // The window asked the user already. The uninstaller does not ask
        // again: it shows the progress and the last page.
        Command::new(&self.uninstaller)
            .args(["/SILENT", "/PAGES=end"])
            .spawn()
            .map(drop)
    }
}

/// This program came from a package of the Linux distribution. The package
/// manager updates it and removes it.
pub fn from_package() -> bool {
    cfg!(target_os = "linux")
        && std::env::current_exe().is_ok_and(|program| program.starts_with("/usr/bin"))
}

/// What the installer wrote in the registry of the user.
#[cfg(windows)]
fn registered() -> Option<Install> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_ID}_is1"
        ))
        .ok()?;
    let directory: String = key.get_value("Inno Setup: App Path").ok()?;
    let uninstaller: String = key.get_value("UninstallString").ok()?;

    Some(Install {
        directory: PathBuf::from(directory),
        uninstaller: PathBuf::from(program_of(&uninstaller)),
    })
}

/// The program of a command such as `"C:\lkterm\unins000.exe" /SILENT`.
/// A path without quotes has no arguments.
#[cfg(any(windows, test))]
fn program_of(command: &str) -> &str {
    command
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
        .map_or(command, |(program, _)| program)
}

#[cfg(not(windows))]
fn registered() -> Option<Install> {
    None
}

/// Windows writes the same directory in more than one way: with other
/// letter case, or with a short name.
fn is_same_directory(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

#[cfg(windows)]
fn mark_running() {
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = RUNNING_MUTEX.encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a UTF-16 string that ends with zero, and it lives
    // until the call returns. A null pointer is valid for the attributes.
    // The handle stays open on purpose: Windows closes it when the process
    // ends, and that is the moment the mark must go away.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
    }
}

#[cfg(not(windows))]
fn mark_running() {}

/// An update does not write over a program that runs. It gives the old
/// file another name, and a window that is open goes on with it. Delete
/// these files here. Windows refuses to delete one that still runs, and
/// that one waits for the next time.
fn remove_old_copies(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(is_old_copy) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The installer names an old program `<name>.old-<time>.exe`.
fn is_old_copy(file_name: &str) -> bool {
    ["lkterm", "lk"].iter().any(|program| {
        file_name
            .strip_prefix(program)
            .and_then(|rest| rest.strip_prefix(".old-"))
            .and_then(|rest| rest.strip_suffix(".exe"))
            .is_some_and(|time| !time.is_empty() && time.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_that_an_update_left_are_old_copies() {
        for old in ["lkterm.old-20261216201500.exe", "lk.old-1.exe"] {
            assert!(is_old_copy(old), "{old}");
        }
        for kept in [
            "lkterm.exe",
            "lk.exe",
            "unins000.exe",
            "lkterm.old-.exe",
            "lkterm.old-abc.exe",
            "lkterm.old-123.txt",
            "other.old-123.exe",
        ] {
            assert!(!is_old_copy(kept), "{kept}");
        }
    }

    #[test]
    fn old_copies_are_deleted_and_the_program_stays() {
        let directory = std::env::temp_dir().join(format!("lkterm-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        for name in [
            "lkterm.exe",
            "lk.exe",
            "lkterm.old-123.exe",
            "lk.old-123.exe",
        ] {
            std::fs::write(directory.join(name), "").unwrap();
        }

        remove_old_copies(&directory);

        let mut left: Vec<String> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        std::fs::remove_dir_all(&directory).unwrap();
        assert_eq!(left, ["lk.exe", "lkterm.exe"]);
    }

    #[test]
    fn the_uninstaller_is_the_program_of_its_command() {
        let program = r"C:\Program Files\lkterm\unins000.exe";

        for command in [
            format!("\"{program}\" /SILENT /PAGES=all"),
            format!("\"{program}\""),
            program.to_string(),
        ] {
            assert_eq!(program_of(&command), program);
        }
    }

    #[test]
    fn a_directory_is_the_same_under_another_spelling() {
        let directory = std::env::temp_dir();

        assert!(is_same_directory(&directory, &directory.join(".")));
        assert!(!is_same_directory(&directory, &directory.join("missing")));
    }

    /// The window and the installer must use the same names. The installer
    /// is not Rust, so the compiler cannot check it.
    #[test]
    fn the_installer_uses_the_same_names() {
        let installer = include_str!("../../../installer/lkterm.iss");

        // The installer writes "{{" for one "{".
        assert!(installer.contains(&format!("AppId={{{APP_ID}")));
        assert!(installer.contains(&format!("'{RUNNING_MUTEX}'")));
        assert!(installer.contains("{param:PAGES|}"));
        for program in ["lkterm", "lk"] {
            assert!(installer.contains(&format!("MoveAside('{program}')")));
        }
    }
}
