//! Workspaces: named sets of tabs. The window saves the tabs of its
//! workspace after each change, and opens them again with the workspace.
//!
//! Each workspace is a file in `%APPDATA%\lkterm\workspaces` on Windows,
//! `~/.config/lkterm/workspaces` on Linux. A `.lock` file beside it names
//! the process of the window that has the workspace open.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::data::tabs::split::Layout;
use crate::data::tabs::tree::NodeId;

/// The longest name of a workspace.
const NAME_LIMIT: usize = 40;

/// What a workspace keeps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// The Claude account of the tabs: a name of the accounts in the
    /// configuration file. `None`: no account of its own.
    pub account: Option<String>,
    /// The tabs in the order of the tree. A parent comes before its
    /// children.
    pub tabs: Vec<SavedTab>,
    /// The tabs that share the screen.
    pub splits: Vec<Layout>,
    /// The tab on screen.
    pub active: Option<NodeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    /// The id of the tab in the window that saved it. A new window gives
    /// new ids.
    pub id: NodeId,
    #[serde(default)]
    pub parent: Option<NodeId>,
    /// The title that the user or `lk` gave. `None`: the program sets it.
    #[serde(default)]
    pub title: Option<String>,
    /// The name of the profile.
    pub profile: String,
    /// The directory of the shell.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The Claude conversation of the tab. The tab comes back asleep with
    /// it.
    #[serde(default)]
    pub claude: Option<SavedClaude>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedClaude {
    pub session: String,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Claude was the program of the tab, as with `lk claude`. Otherwise
    /// it ran in the shell of the tab.
    #[serde(default)]
    pub alone: bool,
}

/// A name is safe as a file name on every system: letters, digits,
/// spaces, `-` and `_`. Gives the name without the spaces around it.
pub fn valid_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let safe = name
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_');

    (!name.is_empty() && name.chars().count() <= NAME_LIMIT && safe).then_some(name)
}

/// The folder of the workspaces.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The folder of this user. `None`: the system has no place for it.
    pub fn of_user() -> Option<Self> {
        Some(Self {
            dir: crate::data::config_dir()?.join("workspaces"),
        })
    }

    #[cfg(test)]
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The names of the workspaces, sorted without regard to case.
    pub fn names(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let stem = name.strip_suffix(".json")?;
                valid_name(stem).map(str::to_string)
            })
            .collect();
        names.sort_by_key(|name| name.to_lowercase());

        names
    }

    /// The name of an existing workspace that differs from `name` only in
    /// case. Windows sees the two as one file.
    pub fn existing(&self, name: &str) -> Option<String> {
        self.names()
            .into_iter()
            .find(|other| other.to_lowercase() == name.to_lowercase())
    }

    /// The saved tabs. A missing or damaged file gives an empty workspace.
    pub fn load(&self, name: &str) -> Saved {
        std::fs::read_to_string(self.file(name, "json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the workspace. A temporary file and a rename keep the old
    /// file whole if the write fails halfway.
    pub fn save(&self, name: &str, saved: &Saved) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let text = serde_json::to_string_pretty(saved)?;
        let temporary = self.file(name, "json.tmp");
        std::fs::write(&temporary, text)?;

        std::fs::rename(temporary, self.file(name, "json"))
    }

    pub fn delete(&self, name: &str) -> io::Result<()> {
        let _ = std::fs::remove_file(self.file(name, "lock"));
        std::fs::remove_file(self.file(name, "json"))
    }

    /// The process that has the workspace open, as its lock file says. The
    /// process can be gone: ask it before you trust this.
    pub fn owner(&self, name: &str) -> Option<u32> {
        std::fs::read_to_string(self.file(name, "lock"))
            .ok()?
            .trim()
            .parse()
            .ok()
    }

    /// Marks the workspace as open in process `pid`.
    pub fn claim(&self, name: &str, pid: u32) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.file(name, "lock"), pid.to_string())
    }

    fn file(&self, name: &str, extension: &str) -> PathBuf {
        self.dir.join(format!("{name}.{extension}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(test: &str) -> Store {
        let dir =
            std::env::temp_dir().join(format!("lkterm-workspaces-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        Store::at(dir)
    }

    fn sample() -> Saved {
        Saved {
            account: Some("work".to_string()),
            tabs: vec![
                SavedTab {
                    id: 1,
                    parent: None,
                    title: Some("api".to_string()),
                    profile: "Ubuntu".to_string(),
                    cwd: Some("/home/me/api".to_string()),
                    claude: None,
                },
                SavedTab {
                    id: 4,
                    parent: Some(1),
                    title: None,
                    profile: "Ubuntu".to_string(),
                    cwd: None,
                    claude: Some(SavedClaude {
                        session: "s-1".to_string(),
                        cwd: Some("/home/me/api".to_string()),
                        env: BTreeMap::new(),
                        alone: true,
                    }),
                },
            ],
            splits: vec![Layout::Split {
                vertical: true,
                ratio: 0.5,
                a: Box::new(Layout::Tab(1)),
                b: Box::new(Layout::Tab(4)),
            }],
            active: Some(4),
        }
    }

    #[test]
    fn a_workspace_round_trips_through_its_file() {
        let store = store("round");
        store.save("trabalho", &sample()).unwrap();

        assert_eq!(store.load("trabalho"), sample());
        assert_eq!(store.names(), ["trabalho"]);
        assert_eq!(store.load("outro"), Saved::default());
    }

    #[test]
    fn names_are_sorted_and_found_without_case() {
        let store = store("names");
        for name in ["casa", "Estudos", "pessoal"] {
            store.save(name, &Saved::default()).unwrap();
        }

        assert_eq!(store.names(), ["casa", "Estudos", "pessoal"]);
        assert_eq!(store.existing("estudos").as_deref(), Some("Estudos"));
        assert_eq!(store.existing("novo"), None);

        store.delete("casa").unwrap();
        assert_eq!(store.names(), ["Estudos", "pessoal"]);
    }

    #[test]
    fn the_lock_names_the_process() {
        let store = store("lock");
        assert_eq!(store.owner("a"), None);

        store.claim("a", 4321).unwrap();
        assert_eq!(store.owner("a"), Some(4321));
    }

    #[test]
    fn a_name_is_safe_as_a_file_name() {
        assert_eq!(valid_name("  meu trabalho "), Some("meu trabalho"));
        assert_eq!(valid_name("casa_2-b"), Some("casa_2-b"));
        assert_eq!(valid_name("ção"), Some("ção"));
        for bad in ["", "   ", "a/b", r"a\b", "..", "a:b", "x.json"] {
            assert_eq!(valid_name(bad), None, "{bad}");
        }
        assert_eq!(valid_name(&"a".repeat(41)), None);
    }

    #[test]
    fn an_old_or_partial_file_still_opens() {
        let saved: Saved =
            serde_json::from_str(r#"{"tabs":[{"id":1,"profile":"PowerShell"}]}"#).unwrap();

        assert_eq!(saved.tabs[0].claude, None);
        assert_eq!(saved.account, None);
    }
}
