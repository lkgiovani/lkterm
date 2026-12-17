//! The configuration file of `lk` and of the window.
//!
//! `%APPDATA%\lkterm\config.json` on Windows, `~/.config/lkterm/config.json`
//! on Linux. The user writes it. Without the file, the defaults apply.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub claude: Claude,
}

/// How `lk claude` starts Claude Code.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    /// The program and its first arguments.
    pub command: Vec<String>,
    /// The accounts, by name. An account is a set of environment variables
    /// for the program, for example `CLAUDE_CONFIG_DIR`.
    pub accounts: BTreeMap<String, BTreeMap<String, String>>,
}

impl Default for Claude {
    fn default() -> Self {
        Self {
            command: vec!["claude".to_string()],
            accounts: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let Some(path) = path() else {
            return Ok(Self::default());
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };

        Self::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let config: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if config.claude.command.is_empty() {
            return Err("claude.command is empty".to_string());
        }

        Ok(config)
    }
}

/// The file is beside the preferences of the window.
fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".config")));

    Some(base?.join("lkterm").join("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_gives_the_defaults() {
        let config = Config::parse("{}").unwrap();

        assert_eq!(config.claude.command, ["claude"]);
        assert!(config.claude.accounts.is_empty());
    }

    #[test]
    fn accounts_are_sets_of_variables() {
        let config = Config::parse(
            r#"{ "claude": { "accounts": {
                "home": {},
                "work": { "CLAUDE_CONFIG_DIR": "/home/me/.claude-work" }
            } } }"#,
        )
        .unwrap();

        assert_eq!(config.claude.command, ["claude"]);
        assert!(config.claude.accounts["home"].is_empty());
        assert_eq!(
            config.claude.accounts["work"]["CLAUDE_CONFIG_DIR"],
            "/home/me/.claude-work"
        );
    }

    #[test]
    fn the_command_can_have_arguments() {
        let config =
            Config::parse(r#"{ "claude": { "command": ["claude", "--model", "opus"] } }"#).unwrap();

        assert_eq!(config.claude.command, ["claude", "--model", "opus"]);
    }

    #[test]
    fn a_wrong_name_in_the_claude_part_is_an_error() {
        assert!(Config::parse(r#"{ "claude": { "acounts": {} } }"#).is_err());
        assert!(Config::parse(r#"{ "claude": { "command": [] } }"#).is_err());
    }

    #[test]
    fn other_parts_of_the_file_are_left_alone() {
        assert_eq!(
            Config::parse(r#"{ "window": {} }"#).unwrap(),
            Config::default()
        );
    }
}
