//! The path of a file, as a shell reads it.

use crate::data::shell::launch::program_name;

/// The path of a Windows file inside WSL: `C:\a\b` is `/mnt/c/a/b`, and
/// `\\wsl.localhost\Ubuntu\home` is `/home`. Another path stays as it is.
pub(super) fn linux_path(path: &str) -> String {
    if let [drive, b':', rest @ ..] = path.as_bytes()
        && drive.is_ascii_alphabetic()
    {
        let drive = drive.to_ascii_lowercase() as char;
        let rest = String::from_utf8_lossy(rest).replace('\\', "/");

        return match rest.trim_start_matches('/') {
            "" => format!("/mnt/{drive}"),
            rest => format!("/mnt/{drive}/{rest}"),
        };
    }
    for share in [r"\\wsl.localhost\", r"\\wsl$\"] {
        let inside = path
            .get(..share.len())
            .filter(|start| start.eq_ignore_ascii_case(share))
            .map(|_| &path[share.len()..]);
        if let Some(inside) = inside {
            // The first part is the name of the distribution.
            let inside = inside.split_once('\\').map_or("", |(_, inside)| inside);
            return format!("/{}", inside.replace('\\', "/"));
        }
    }

    path.to_string()
}

/// `text` as one word of `sh`. Quotes go around it when it has a character
/// that the shell reads, such as a space. A `~` at the start is one too.
pub(super) fn sh_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%=".contains(c));
    if plain {
        return text.to_string();
    }

    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `text` as one word of PowerShell. In single quotes, PowerShell reads
/// nothing but the quote itself, which it takes twice. It also takes the
/// typographic single quotes as quotes.
pub(super) fn powershell_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "\\/._-:".contains(c));
    if plain {
        return text.to_string();
    }
    let mut word = String::from("'");
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            word.push(c);
        }
        word.push(c);
    }
    word.push('\'');

    word
}

pub(super) fn is_powershell(program: &str) -> bool {
    let name = program_name(program);
    name.eq_ignore_ascii_case("pwsh") || name.eq_ignore_ascii_case("powershell")
}
