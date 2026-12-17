//! The directory of the shell, from OSC 7.
//!
//! A shell can tell the terminal its directory after each command:
//! `ESC ] 7 ; file://host/path BEL`. The terminal of alacritty ignores that
//! sequence, so this scanner looks for it in the output of the program.

/// The longest sequence that the scanner keeps. A longer one is not a path.
const LIMIT: usize = 4096;

#[derive(Debug, Default)]
pub struct Scanner {
    state: State,
    payload: Vec<u8>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    #[default]
    Ground,
    /// After ESC.
    Escape,
    /// After ESC ].
    Osc,
    /// After ESC ] 7.
    Seven,
    /// After ESC ] 7 ;, in the payload.
    Payload,
    /// ESC in the payload: the start of ESC \.
    PayloadEscape,
}

impl Scanner {
    /// Reads the next bytes of the output. Returns the last directory that
    /// these bytes end, if any.
    pub fn feed(&mut self, bytes: &[u8]) -> Option<String> {
        let mut found = None;

        for &byte in bytes {
            self.state = match (self.state, byte) {
                (State::Payload, 0x07) | (State::PayloadEscape, b'\\') => {
                    found = path(&self.payload).or(found);
                    self.payload.clear();
                    State::Ground
                },
                (State::Payload, 0x1b) => State::PayloadEscape,
                (State::Payload, _) if self.payload.len() >= LIMIT => {
                    self.payload.clear();
                    State::Ground
                },
                (State::Payload, byte) => {
                    self.payload.push(byte);
                    State::Payload
                },
                (State::PayloadEscape, _) => {
                    self.payload.clear();
                    State::Escape
                },
                (_, 0x1b) => State::Escape,
                (State::Escape, b']') => State::Osc,
                (State::Osc, b'7') => State::Seven,
                (State::Seven, b';') => State::Payload,
                _ => State::Ground,
            };
        }

        found
    }
}

/// The path of a `file://host/path` URL. The path is percent-encoded. A
/// Windows path comes as `/C:/dir`: it loses the first slash.
fn path(payload: &[u8]) -> Option<String> {
    let url = std::str::from_utf8(payload).ok()?;
    let rest = url.strip_prefix("file://")?;
    let start = rest.find('/')?;
    let decoded = decode(&rest[start..])?;

    let bytes = decoded.as_bytes();
    let windows =
        bytes.len() >= 3 && bytes[2] == b':' && bytes[1].is_ascii_alphabetic();
    Some(if windows {
        decoded[1..].to_string()
    } else {
        decoded
    })
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' && tail.len() >= 2 {
            let hex = std::str::from_utf8(&tail[..2]).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }

    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_with_bel_or_st_gives_the_path() {
        let mut scanner = Scanner::default();
        assert_eq!(
            scanner.feed(b"$ ls\r\n\x1b]7;file://pc/home/me/code\x07$ "),
            Some("/home/me/code".to_string())
        );
        assert_eq!(
            scanner.feed(b"\x1b]7;file://pc/tmp\x1b\\"),
            Some("/tmp".to_string())
        );
    }

    #[test]
    fn a_sequence_can_come_in_pieces() {
        let mut scanner = Scanner::default();
        assert_eq!(scanner.feed(b"text\x1b]"), None);
        assert_eq!(scanner.feed(b"7;file://pc/ho"), None);
        assert_eq!(scanner.feed(b"me\x07"), Some("/home".to_string()));
    }

    #[test]
    fn spaces_and_windows_drives_are_decoded() {
        let mut scanner = Scanner::default();
        assert_eq!(
            scanner.feed(b"\x1b]7;file://PC/C:/Users/me/My%20Code\x07"),
            Some("C:/Users/me/My Code".to_string())
        );
    }

    #[test]
    fn other_sequences_give_nothing() {
        let mut scanner = Scanner::default();
        assert_eq!(scanner.feed(b"\x1b]0;title\x07\x1b]70;x\x07"), None);
        assert_eq!(scanner.feed(b"\x1b]7;http://pc/x\x07"), None);
        assert_eq!(scanner.feed(b"\x1b[31mred\x1b[0m"), None);
    }
}
