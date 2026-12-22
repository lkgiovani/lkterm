//! The path of a file as a program prints it, with its line and column.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLink {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

impl FileLink {
    /// Reads `path`, `path:12`, `path:12:5`, `path(12)` or `path(12,5)`.
    pub fn parse(text: &str) -> Self {
        let (path, place) = match text
            .strip_suffix(')')
            .and_then(|text| text.rsplit_once('('))
        {
            Some((path, place)) => (path, place.replace(',', ":")),
            None => {
                // The `:` of a drive has no digit after it.
                let at = text
                    .match_indices(':')
                    .map(|(at, _)| at)
                    .find(|&at| text[at + 1..].starts_with(|c: char| c.is_ascii_digit()))
                    .unwrap_or(text.len());
                (&text[..at], text[at..].trim_start_matches(':').to_string())
            }
        };
        let mut numbers = place.split(':').map(|number| number.parse().ok());

        Self {
            path: path.to_string(),
            line: numbers.next().flatten(),
            column: numbers.next().flatten(),
        }
    }

    /// The places to look for the file, as paths with `/`: below each of
    /// `dirs`, or the path itself when it is a full one. Git prints a file
    /// as `a/<path>` and `b/<path>`, so the path without that comes last.
    pub fn candidates(&self, dirs: &[String], home: Option<&str>) -> Vec<String> {
        let path = self.path.replace('\\', "/");
        if let Some(rest) = path.strip_prefix("~/") {
            return home
                .map(|home| flat(&format!("{home}/{rest}")))
                .into_iter()
                .collect();
        }
        if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
            return vec![flat(&path)];
        }

        let short = path
            .strip_prefix("a/")
            .or_else(|| path.strip_prefix("b/"))
            .map(str::to_string);
        std::iter::once(path)
            .chain(short)
            .flat_map(|path| dirs.iter().map(move |dir| flat(&format!("{dir}/{path}"))))
            .collect()
    }

    /// The address that opens the file in VS Code. `place` is `file`, or
    /// the name of a WSL distribution.
    pub fn editor_url(&self, path: &str, distro: Option<&str>) -> String {
        let place = match distro {
            Some(distro) => format!("vscode-remote/wsl+{}", encode(distro)),
            None => "file".to_string(),
        };
        let mut url = format!(
            "vscode://{place}/{}",
            encode(path.strip_prefix('/').unwrap_or(path))
        );
        for number in [self.line, self.line.and(self.column)]
            .into_iter()
            .flatten()
        {
            url.push_str(&format!(":{number}"));
        }

        url
    }
}

/// The path with `/`, and without the `.` and `..` parts.
fn flat(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let root = if path.starts_with("//") {
        "//"
    } else if path.starts_with('/') {
        "/"
    } else {
        ""
    };

    format!("{root}{}", parts.join("/"))
}

/// Percent-encodes what is not plain in the path of an address.
fn encode(path: &str) -> String {
    let mut text = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            text.push(byte as char);
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }

    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_has_a_path_and_its_place() {
        let parts = |text: &str| {
            let link = FileLink::parse(text);
            (link.path, link.line, link.column)
        };

        assert_eq!(parts("a/b.rs"), ("a/b.rs".to_string(), None, None));
        assert_eq!(parts("b.rs:12"), ("b.rs".to_string(), Some(12), None));
        assert_eq!(
            parts(r"C:\p\b.cs:12:5"),
            (r"C:\p\b.cs".to_string(), Some(12), Some(5))
        );
        assert_eq!(
            parts(r"C:\p\b.cs(7,3)"),
            (r"C:\p\b.cs".to_string(), Some(7), Some(3))
        );
    }

    #[test]
    fn a_relative_path_is_looked_for_in_each_directory() {
        let dirs = ["/w/api".to_string(), "/home/eu".to_string()];
        let find = |text: &str| FileLink::parse(text).candidates(&dirs, Some("/home/eu"));

        assert_eq!(
            find("./src/a.rs:3"),
            ["/w/api/src/a.rs", "/home/eu/src/a.rs"]
        );
        assert_eq!(find("../b.rs:3")[0], "/w/b.rs");
        assert_eq!(find("/etc/x.conf"), ["/etc/x.conf"]);
        assert_eq!(find("~/n.md"), ["/home/eu/n.md"]);
        assert_eq!(find("b/src/a.rs")[2], "/w/api/src/a.rs");
        assert_eq!(find(r"C:\p\a.rs"), ["C:/p/a.rs"]);
    }

    #[test]
    fn the_address_names_the_system_of_the_file() {
        let link = FileLink::parse("a.rs:12:5");

        assert_eq!(
            link.editor_url("C:/meus arquivos/a.rs", None),
            "vscode://file/C:/meus%20arquivos/a.rs:12:5"
        );
        assert_eq!(
            link.editor_url("/home/eu/a.rs", Some("Ubuntu-24.04")),
            "vscode://vscode-remote/wsl+Ubuntu-24.04/home/eu/a.rs:12:5"
        );
        assert_eq!(
            FileLink::parse("a.rs").editor_url("/a.rs", None),
            "vscode://file/a.rs"
        );
    }
}
