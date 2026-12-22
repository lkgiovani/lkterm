//! `lk ask` and `lk wait`: wait for a tab, and print what is new.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use answer::Seen;
use lkterm_ipc::{NodeId, NodeState, Request};

use crate::answer;
use crate::cli::{AskArgs, WaitArgs};
use crate::{Ask, read, status};

/// Exit code of `lk wait` and `lk ask` when the time limit ends first. Same
/// as `timeout(1)`.
pub const EXIT_TIMEOUT: u8 = 124;

/// Time between two looks at a tab.
pub const POLL: Duration = Duration::from_millis(200);

/// `lk ask`: type, wait until the tab is quiet, print what is new.
pub fn ask_tab(ask: Ask, seen_file: &std::path::Path, args: &AskArgs) -> Result<ExitCode, String> {
    let id = args.id;
    let text = args.text.join(" ");
    let typed = (!text.is_empty()).then_some(text.as_str());

    let seen = match typed {
        Some(text) => {
            let before = read(ask, id)?;
            ask(Request::Send {
                id,
                text: text.to_string(),
            })?;
            // A program that reads keys can take a text with Enter at its end
            // for a paste, and keep the Enter as a line break. So press
            // Enter a moment later.
            std::thread::sleep(Duration::from_millis(150));
            ask(Request::Send {
                id,
                text: "\r".to_string(),
            })?;
            Some(Seen::of(&before))
        }
        None => Seen::load(seen_file),
    };
    // Nobody looked at this tab yet. Its program may still be starting, so
    // an empty and quiet tab is not the end.
    let first_look = seen.is_none();
    let seen = seen.unwrap_or_default();

    let started = Instant::now();
    let (screen, timed_out) = loop {
        let node = status(ask, id)?;
        let ended = matches!(node.state, NodeState::Exited { .. });
        if ended || node.idle_ms as f64 >= args.idle * 1000.0 {
            let screen = read(ask, id)?;
            let has_news = !answer::new_lines(&seen, &screen, typed).is_empty();
            let waits_for_news = typed.is_some() || first_look;
            if ended || has_news || !waits_for_news {
                break (screen, false);
            }
        }
        if started.elapsed().as_secs_f64() >= args.timeout {
            break (read(ask, id)?, true);
        }

        std::thread::sleep(POLL);
    };

    let new = answer::new_lines(&seen, &screen, typed);
    let (skipped, shown) = answer::last(&new, args.lines);
    if skipped > 0 {
        println!("(+{skipped} lines above: lk read {id} --all)");
    }
    for line in shown {
        println!("{line}");
    }
    Seen::of(&screen).save(seen_file);

    if timed_out {
        eprintln!("lk: tab {id} is not quiet yet. Run `lk ask {id}` again for the rest.");
        return Ok(ExitCode::from(EXIT_TIMEOUT));
    }
    if new.is_empty() {
        eprintln!("lk: nothing new in tab {id}");
    }

    Ok(ExitCode::SUCCESS)
}

/// Where `lk ask` keeps what it saw in a tab of this window.
pub fn seen_path(socket: &str, id: NodeId) -> PathBuf {
    let window: String = socket
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();

    std::env::temp_dir().join(format!("{window}-tab-{id}.seen"))
}

pub fn wait(ask: Ask, args: &WaitArgs) -> Result<ExitCode, String> {
    let started = Instant::now();

    loop {
        let node = status(ask, args.id)?;

        if let NodeState::Exited { code } = node.state {
            match code {
                Some(code) => println!("exited {code}"),
                None => println!("exited"),
            }
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(idle) = args.idle
            && node.idle_ms as f64 >= idle * 1000.0
        {
            println!("idle {}s", node.idle_ms / 1000);
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(timeout) = args.timeout
            && started.elapsed().as_secs_f64() >= timeout
        {
            println!("timeout");
            return Ok(ExitCode::from(EXIT_TIMEOUT));
        }

        std::thread::sleep(POLL);
    }
}
