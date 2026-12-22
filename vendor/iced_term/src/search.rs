//! lkterm: the search for a text in a terminal, and the paths of files that
//! a terminal shows.

use alacritty_terminal::index::{Column, Direction, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::Term;

/// A path with a directory and an extension, a path with a directory and a
/// line, or a file name with a line. A plain word is not a path. The line
/// is `:12`, `:12:5`, `(12)` or `(12,5)`.
const FILE_REGEX: &str = concat!(
    r"([A-Za-z]:|~|\.{1,2})?[\\/]?([\w.@+\-]+[\\/])+[\w.@+\-]*\.[A-Za-z0-9_]+",
    r"(:[0-9]+(:[0-9]+)?|\([0-9]+(,[0-9]+)?\))?",
    r"|([A-Za-z]:|~|\.{1,2})?[\\/]?([\w.@+\-]+[\\/])+[\w.@+\-]+",
    r"(:[0-9]+(:[0-9]+)?|\([0-9]+(,[0-9]+)?\))",
    r"|[\w.@+\-]+\.[A-Za-z][A-Za-z0-9_]*",
    r"(:[0-9]+(:[0-9]+)?|\([0-9]+(,[0-9]+)?\))",
);

pub(crate) fn file_regex() -> RegexSearch {
    RegexSearch::new(FILE_REGEX).expect("invalid file regexp")
}

/// Which match a search goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The match that is selected, or the last one.
    Stay,
    /// The match above. The first one goes to the last one.
    Up,
    /// The match below. The last one goes to the first one.
    Down,
}

/// What a search found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Found {
    /// The number of the selected match, from 1. 0: there is none.
    pub current: usize,
    pub total: usize,
}

/// A regular expression for the text itself, without regard to case.
/// `None`: there is nothing to look for.
pub(crate) fn regex_of(text: &str) -> Option<RegexSearch> {
    if text.is_empty() {
        return None;
    }
    let mut pattern = String::new();
    // A search without an upper case letter finds both cases.
    for c in text.to_lowercase().chars() {
        if c.is_ascii_punctuation() {
            pattern.push('\\');
        }
        pattern.push(c);
    }

    RegexSearch::new(&pattern).ok()
}

/// Selects a match and shows it. The selection moves together with the
/// text when new output comes, so it is the place where the search goes on.
pub(crate) fn go<T: alacritty_terminal::event::EventListener>(
    term: &mut Term<T>,
    regex: &mut RegexSearch,
    step: Step,
) -> Found {
    use alacritty_terminal::grid::Dimensions;

    let first = Point::new(term.topmost_line(), Column(0));
    let last = Point::new(term.bottommost_line(), term.last_column());
    let matches: Vec<Match> =
        RegexIter::new(first, last, Direction::Right, term, regex).collect();
    if matches.is_empty() {
        term.selection = None;
        return Found::default();
    }

    let selected = term
        .selection
        .as_ref()
        .and_then(|selection| selection.to_range(term))
        .map(|range| range.start);
    let end = matches.len() - 1;
    let index = match selected {
        None => end,
        Some(from) => match step {
            Step::Stay => matches
                .iter()
                .position(|found| *found.start() == from)
                .unwrap_or(end),
            Step::Up => matches
                .iter()
                .rposition(|found| *found.start() < from)
                .unwrap_or(end),
            Step::Down => matches
                .iter()
                .position(|found| *found.start() > from)
                .unwrap_or(0),
        },
    };

    let found = &matches[index];
    let mut selection =
        Selection::new(SelectionType::Simple, *found.start(), Side::Left);
    selection.update(*found.end(), Side::Right);
    term.selection = Some(selection);
    term.scroll_to_point(*found.start());

    Found {
        current: index + 1,
        total: matches.len(),
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::term::test::mock_term;

    use super::*;

    fn paths(text: &str) -> Vec<String> {
        use alacritty_terminal::grid::Dimensions;

        let term = mock_term(text);
        let first = Point::new(term.topmost_line(), Column(0));
        let last = Point::new(term.bottommost_line(), term.last_column());
        RegexIter::new(first, last, Direction::Right, &term, &mut file_regex())
            .map(|found| term.bounds_to_string(*found.start(), *found.end()))
            .collect()
    }

    #[test]
    fn a_path_has_a_directory_or_a_line() {
        assert_eq!(paths("  --> src/app.rs:120:5"), ["src/app.rs:120:5"]);
        assert_eq!(paths("em src/app.rs."), ["src/app.rs"]);
        assert_eq!(paths("app.rs:12: erro"), ["app.rs:12"]);
        assert_eq!(paths("(./a/b-c.tsx)"), ["./a/b-c.tsx"]);
        assert_eq!(
            paths("/home/eu/a.rs ~/b/c.md"),
            ["/home/eu/a.rs", "~/b/c.md"]
        );
        assert_eq!(paths(r"C:\p\Main.cs(12,5): x"), [r"C:\p\Main.cs(12,5)"]);
        assert_eq!(paths("docker/Makefile:3"), ["docker/Makefile:3"]);
    }

    #[test]
    fn a_plain_word_is_not_a_path() {
        assert!(paths("versao 1.5 de app.rs e/ou 10:30").is_empty());
        assert!(paths("127.0.0.1:3000").is_empty());
    }

    #[test]
    fn the_search_goes_up_and_down_and_around() {
        let mut term = mock_term("Erro um\r\nnada\r\nerro dois ERRO");
        let mut regex = regex_of("Erro").unwrap();
        let mut at = |step| go(&mut term, &mut regex, step).current;

        assert_eq!(at(Step::Stay), 3);
        assert_eq!(at(Step::Stay), 3);
        assert_eq!(at(Step::Up), 2);
        assert_eq!(at(Step::Up), 1);
        assert_eq!(at(Step::Up), 3);
        assert_eq!(at(Step::Down), 1);
        assert_eq!(term.selection_to_string().as_deref(), Some("Erro"));
    }

    #[test]
    fn the_text_of_a_search_is_not_a_pattern() {
        let mut term = mock_term("a.b axb a(b");
        let total = |term: &mut _, text: &str| {
            go(term, &mut regex_of(text).unwrap(), Step::Stay).total
        };

        assert_eq!(total(&mut term, "a.b"), 1);
        assert_eq!(total(&mut term, "a(b"), 1);
        assert_eq!(total(&mut term, "zzz"), 0);
        assert!(regex_of("").is_none());
    }
}
