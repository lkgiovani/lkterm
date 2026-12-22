//! `lk claude`: the program and the account of a new Claude.

use std::collections::BTreeMap;

use lkterm_ipc::ENV_CLAUDE_ACCOUNT;
use lkterm_ipc::config::{self};

/// The program and the variables for `lk claude`.
///
/// `--account` takes the variables of that account from the configuration
/// file. Without it, the new Claude gets the account of the caller:
/// `caller_account` is the `CLAUDE_CONFIG_DIR` of the caller, if it has one.
pub fn claude_command(
    config: &config::Claude,
    account: Option<&str>,
    caller_account: Option<String>,
    prompt: &[String],
    args: &[String],
) -> Result<(Vec<String>, BTreeMap<String, String>), String> {
    let env = match account {
        Some(name) => config.accounts.get(name).cloned().ok_or_else(|| {
            let names: Vec<&str> = config.accounts.keys().map(String::as_str).collect();
            if names.is_empty() {
                format!("account '{name}' does not exist: the configuration file has no accounts")
            } else {
                format!(
                    "account '{name}' does not exist. Accounts: {}",
                    names.join(", ")
                )
            }
        })?,
        None => caller_account
            .map(|directory| BTreeMap::from([(ENV_CLAUDE_ACCOUNT.to_string(), directory)]))
            .unwrap_or_default(),
    };

    let mut command = config.command.clone();
    command.extend(args.iter().cloned());
    if !prompt.is_empty() {
        command.push(prompt.join(" "));
    }

    Ok((command, env))
}
