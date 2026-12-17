//! What `lk ask` prints: the new text of a tab, without the parts that say
//! nothing.
//!
//! The text of a tab is its whole scrollback. A program like Claude Code
//! draws a box for the input and a status line at the bottom, and draws them
//! again after each answer. The caller is often another program that pays
//! for each word it reads. So print only the lines that are new, and leave
//! out the drawing.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// What `lk ask` saw in a tab the last time: one number for each line. The
/// text itself is not kept.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen(Vec<u64>);

impl Seen {
    pub fn of(text: &str) -> Self {
        Self(body(text).into_iter().map(line_number).collect())
    }

    /// `None`: nothing was saved for this tab.
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let (chunks, _rest) = bytes.as_chunks::<8>();
        let numbers = chunks
            .iter()
            .map(|chunk| u64::from_le_bytes(*chunk))
            .collect();

        Some(Self(numbers))
    }

    pub fn save(&self, path: &Path) {
        let bytes: Vec<u8> = self.0.iter().flat_map(|n| n.to_le_bytes()).collect();
        // Without the file, the next call prints more. That is all.
        let _ = std::fs::write(path, bytes);
    }
}

fn line_number(line: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    line.trim_end().hash(&mut hasher);
    hasher.finish()
}

/// The lines of a tab, without the box that a program like Claude Code
/// draws at the bottom: a rule, the input, a rule, and a few status lines.
/// These lines change between two looks and say nothing new.
fn body(text: &str) -> Vec<&str> {
    /// The most lines that a status area has below the lower rule.
    const STATUS_LINES: usize = 5;

    let mut lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let rules: Vec<usize> = (0..lines.len()).filter(|&at| is_rule(lines[at])).collect();
    if let [.., upper, lower] = rules[..]
        && lines.len() - lower <= STATUS_LINES + 1
    {
        lines.truncate(upper);
    }

    lines
}

/// The lines of `text` from the first one that `seen` does not have at the
/// same place. Blank lines, the echo of `sent` and the box at the bottom are
/// left out.
pub fn new_lines<'a>(seen: &Seen, text: &'a str, sent: Option<&str>) -> Vec<&'a str> {
    let lines = body(text);
    let same = lines
        .iter()
        .zip(&seen.0)
        .take_while(|(line, number)| line_number(line) == **number)
        .count();
    let mut new: Vec<&str> = lines[same..]
        .iter()
        .copied()
        .filter(|line| !line.trim().is_empty())
        .collect();

    // The program shows the text that was typed. The caller knows it.
    if let Some(sent) = sent.map(str::trim).filter(|sent| !sent.is_empty())
        && new.first().is_some_and(|first| first.ends_with(sent))
    {
        new.remove(0);
    }

    new
}

/// A line that starts with a horizontal rule.
///
/// A rule as wide as the terminal has no line break after it: the text of
/// the next line follows on the same line. So text after the rule is fine.
fn is_rule(line: &str) -> bool {
    let rule = line
        .chars()
        .take_while(|c| matches!(c, '─' | '━' | '═'))
        .count();

    rule >= 20
}

/// The last `max` lines, and the number of lines that were left out.
pub fn last<'a>(lines: &[&'a str], max: usize) -> (usize, Vec<&'a str>) {
    let skipped = lines.len().saturating_sub(max);

    (skipped, lines[skipped..].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = "────────────────────────────────────────────────────────────";

    /// The screen of Claude Code, as `lk read` gives it.
    fn claude(conversation: &[&str]) -> String {
        let mut lines = vec![
            " ▐▛███▜▌   Claude Code v2.1.351",
            "▝▜█████▛▘  Mythos 5.2 · Claude Max",
            "  ▘▘ ▝▝    ~/work",
            "",
        ];
        lines.extend(conversation);
        // The upper rule is as wide as the terminal. The prompt of the next
        // line comes right after it.
        let upper = format!("{RULE}❯");
        lines.extend(["", &upper, RULE, "  Mythos 5.2 │ work", "  ⏵⏵ auto mode on"]);

        lines.join("\n")
    }

    #[test]
    fn a_new_status_line_is_not_news() {
        let before = claude(&["❯ one", "● 1"]);
        let after = before.replace("auto mode on", "auto mode on · ← for agents");

        assert_ne!(before, after);
        assert!(new_lines(&Seen::of(&before), &after, None).is_empty());
    }

    #[test]
    fn a_narrow_box_with_the_prompt_on_its_own_line_is_cut_too() {
        let before = format!("hello\n{RULE}\n❯ \n{RULE}\n  status");
        let after = format!("hello\n● hi\n{RULE}\n❯ \n{RULE}\n  status");

        assert_eq!(new_lines(&Seen::of(&before), &after, None), ["● hi"]);
    }

    #[test]
    fn two_rules_far_from_the_end_are_text() {
        let report = format!("a\n{RULE}\nb\n{RULE}\n1\n2\n3\n4\n5\n6\n7");

        assert_eq!(new_lines(&Seen::default(), &report, None).len(), 11);
    }

    #[test]
    fn only_the_answer_is_new() {
        let before = claude(&[]);
        let after = claude(&[
            "❯ salve",
            "",
            "● Salve! No que posso ajudar?",
            "",
            "✻ Crunched for 1s",
        ]);

        assert_eq!(
            new_lines(&Seen::of(&before), &after, Some("salve")),
            ["● Salve! No que posso ajudar?", "✻ Crunched for 1s"]
        );
    }

    #[test]
    fn a_second_answer_does_not_repeat_the_first() {
        let first = claude(&["❯ one", "● 1"]);
        let second = claude(&["❯ one", "● 1", "❯ two", "● 2"]);

        assert_eq!(new_lines(&Seen::of(&first), &second, Some("two")), ["● 2"]);
        // Without a text that was typed, the line with the question stays.
        assert_eq!(
            new_lines(&Seen::of(&first), &second, None),
            ["❯ two", "● 2"]
        );
    }

    #[test]
    fn a_tab_that_nobody_saw_is_all_new() {
        let screen = claude(&["❯ do it", "● Done."]);
        let new = new_lines(&Seen::default(), &screen, None);

        assert_eq!(new.first(), Some(&" ▐▛███▜▌   Claude Code v2.1.351"));
        assert_eq!(new.last(), Some(&"● Done."));
    }

    #[test]
    fn the_same_screen_has_nothing_new() {
        let screen = claude(&["❯ one", "● 1"]);

        assert!(new_lines(&Seen::of(&screen), &screen, None).is_empty());
    }

    #[test]
    fn a_shell_has_no_box_to_cut() {
        let before = "$ ";
        let after = "$ make test\nrunning 3 tests\nok\n$ ";

        assert_eq!(
            new_lines(&Seen::of(before), after, Some("make test")),
            ["running 3 tests", "ok", "$"]
        );
    }

    #[test]
    fn one_rule_in_the_answer_is_not_a_box() {
        let before = "$ ";
        let after = format!("$ report\ntitle\n{RULE}\nbody\n$ ");

        assert_eq!(
            new_lines(&Seen::of(before), &after, Some("report")),
            ["title", RULE, "body", "$"]
        );
    }

    #[test]
    fn last_keeps_the_end_and_counts_the_rest() {
        let lines = ["a", "b", "c"];

        assert_eq!(last(&lines, 2), (1, vec!["b", "c"]));
        assert_eq!(last(&lines, 5), (0, vec!["a", "b", "c"]));
    }

    #[test]
    fn seen_goes_to_a_file_and_back() {
        let seen = Seen::of("one\ntwo  \nthree");
        let path = std::env::temp_dir().join(format!("lk-seen-test-{}", std::process::id()));
        seen.save(&path);
        let loaded = Seen::load(&path);
        let _ = std::fs::remove_file(&path);

        assert_eq!(loaded, Some(seen));
        assert_eq!(Seen::of("two"), Seen::of("two   "));
    }
}
