//! Find and replace. Every mode is turned into a regular expression.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Plain,
    Wildcard,
    Regex,
}

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub replacement: String,
    pub mode: Mode,
    pub match_case: bool,
    /// Byte ranges in the searched text, in order.
    matches: Vec<Range<usize>>,
    current: usize,
    /// The match at or after this byte offset is the current one.
    anchor: usize,
    regex: Option<Regex>,
    error: Option<String>,
    /// What `regex` was made from.
    pattern: Option<(String, Mode, bool)>,
    /// What `matches` was made from.
    searched_text: Option<String>,
}

impl Search {
    /// The text of every match, one per line.
    pub fn matched_text(&mut self, text: &str) -> String {
        self.refresh(text);
        let found: Vec<&str> = self.matches.iter().map(|m| &text[m.clone()]).collect();
        found.join("\n")
    }

    /// Brings the matches up to date. Cheap if nothing changed.
    pub fn refresh(&mut self, text: &str) {
        let pattern_changed = !self.pattern.as_ref().is_some_and(|(query, mode, case)| {
            (query, *mode, *case) == (&self.query, self.mode, self.match_case)
        });
        if pattern_changed {
            self.pattern = Some((self.query.clone(), self.mode, self.match_case));
            self.compile();
        } else if self.searched_text.as_deref() == Some(text) {
            return;
        }
        self.searched_text = Some(text.to_owned());
        self.matches = self.regex.as_ref().map_or_else(Vec::new, |regex| {
            regex
                .find_iter(text)
                .map(|m| m.range())
                // Empty matches, as from `a*`, can be neither seen nor sensibly replaced.
                .filter(|range| !range.is_empty())
                .collect()
        });
        self.go_to_anchor();
    }

    fn compile(&mut self) {
        self.regex = None;
        self.error = None;
        if self.query.is_empty() {
            return;
        }
        let pattern = match self.mode {
            Mode::Plain => regex::escape(&self.query),
            Mode::Wildcard => wildcard_to_regex(&self.query),
            Mode::Regex => self.query.clone(),
        };
        match RegexBuilder::new(&pattern)
            .case_insensitive(!self.match_case)
            .multi_line(true)
            .build()
        {
            Ok(regex) => self.regex = Some(regex),
            Err(e) => {
                // The last line of the message says what is wrong.
                let message = e.to_string();
                let last = message.lines().last().unwrap_or_default();
                self.error = Some(last.trim_start_matches("error: ").to_owned());
            }
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// Index of the current match in [`Self::matches`].
    pub fn current(&self) -> usize {
        self.current
    }

    pub fn current_match(&self) -> Option<Range<usize>> {
        self.matches.get(self.current).cloned()
    }

    /// Makes the first match at or after `offset` the current one.
    pub fn set_anchor(&mut self, offset: usize) {
        self.anchor = offset;
        self.go_to_anchor();
    }

    fn go_to_anchor(&mut self) {
        let index = self.matches.partition_point(|m| m.start < self.anchor);
        self.current = if index < self.matches.len() { index } else { 0 };
    }

    /// Moves to the next or previous match, going around at the ends.
    pub fn step(&mut self, forward: bool) {
        let count = self.matches.len();
        if count > 0 {
            let step = if forward { 1 } else { count - 1 };
            self.current = (self.current + step) % count;
            self.anchor = self.matches[self.current].start;
        }
    }

    /// Replaces the current match. Returns the new text and the offset after the replacement.
    pub fn replace_current(&mut self, text: &str) -> Option<(String, usize)> {
        self.refresh(text);
        let range = self.current_match()?;
        let new = self.expand(text, &range);
        let end = range.start + new.len();
        Some((
            [&text[..range.start], &new, &text[range.end..]].concat(),
            end,
        ))
    }

    /// Replaces every match. Returns nothing if there are none.
    pub fn replace_all(&mut self, text: &str) -> Option<String> {
        self.refresh(text);
        if self.matches.is_empty() {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        for range in &self.matches {
            out.push_str(&text[done..range.start]);
            out.push_str(&self.expand(text, range));
            done = range.end;
        }
        out.push_str(&text[done..]);
        Some(out)
    }

    /// In regex mode, fills in `$1` or `${name}` and understands `\n` and `\t`.
    fn expand(&self, text: &str, range: &Range<usize>) -> String {
        let captures = match (&self.regex, self.mode) {
            (Some(regex), Mode::Regex) => regex.captures_at(text, range.start),
            _ => None,
        };
        let Some(captures) = captures else {
            return self.replacement.clone();
        };
        let template = self.replacement.replace("\\n", "\n").replace("\\t", "\t");
        let mut out = String::new();
        captures.expand(&template, &mut out);
        out
    }
}

/// `?` is any one character and `*` any characters, never crossing a line end.
/// At the start or end of the pattern, `*` stands for the rest of the word.
fn wildcard_to_regex(pattern: &str) -> String {
    let last = pattern.chars().count().saturating_sub(1);
    let mut out = String::new();
    for (i, c) in pattern.chars().enumerate() {
        match c {
            '*' if i == 0 || i == last => out.push_str(r"\S*"),
            '*' => out.push_str(r"[^\n]*?"),
            '?' => out.push_str(r"[^\n]"),
            _ => out.push_str(&regex::escape(c.encode_utf8(&mut [0; 4]))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(mode: Mode, query: &str, text: &str) -> Search {
        let mut s = Search {
            query: query.to_owned(),
            mode,
            ..Default::default()
        };
        s.refresh(text);
        s
    }

    fn found<'a>(mode: Mode, query: &str, text: &'a str) -> Vec<&'a str> {
        let s = search(mode, query, text);
        s.matches().iter().map(|r| &text[r.clone()]).collect()
    }

    #[test]
    fn plain_takes_symbols_literally() {
        assert_eq!(
            found(Mode::Plain, "a.b?", "axb a.b? A.B?"),
            ["a.b?", "A.B?"]
        );
        assert!(found(Mode::Plain, "", "text").is_empty());
    }

    #[test]
    fn match_case() {
        let mut s = search(Mode::Plain, "one", "One one");
        assert_eq!(s.matches().len(), 2);
        s.match_case = true;
        s.refresh("One one");
        assert_eq!(s.matches(), std::slice::from_ref(&(4..7)));
    }

    #[test]
    fn wildcards() {
        let text = "write writing (written)\nwrote a note";
        assert_eq!(
            found(Mode::Wildcard, "wri*", text),
            ["write", "writing", "written)"]
        );
        assert_eq!(found(Mode::Wildcard, "wr?te", text), ["write", "wrote"]);
        assert_eq!(found(Mode::Wildcard, "*ing", text), ["writing"]);
        assert_eq!(found(Mode::Wildcard, "(*)", text), ["(written)"]);
        // Never crosses a line end.
        assert!(found(Mode::Wildcard, "writing*note", text).is_empty());
    }

    #[test]
    fn regex_errors_are_reported_not_fatal() {
        let mut s = search(Mode::Regex, "(abc", "abc");
        assert_eq!(s.error(), Some("unclosed group"));
        assert!(s.matches().is_empty() && s.replace_all("abc").is_none());
        s.query.push(')');
        s.refresh("abc");
        assert!(s.error().is_none());
        assert_eq!(s.matches().len(), 1);
    }

    #[test]
    fn empty_matches_are_skipped() {
        assert_eq!(found(Mode::Regex, "a*", "baab"), ["aa"]);
    }

    #[test]
    fn regex_replacement_uses_groups_but_plain_does_not() {
        let text = "2026-12 x 2025-01";
        let mut s = search(Mode::Regex, r"(\d+)-(\d+)", text);
        s.replacement = r"$2/$1\n".to_owned();
        assert_eq!(s.replace_all(text).unwrap(), "12/2026\n x 01/2025\n");
        let mut s = search(Mode::Plain, "x", text);
        s.replacement = r"$1\n".to_owned();
        assert_eq!(s.replace_all(text).unwrap(), r"2026-12 $1\n 2025-01");
    }

    #[test]
    fn stepping_wraps_and_replace_moves_on() {
        let text = "a b a";
        let mut s = search(Mode::Plain, "a", text);
        s.step(false);
        assert_eq!(s.current(), 1);
        s.step(true);
        assert_eq!(s.current(), 0);
        // The replacement contains the query, but must not be found again next.
        s.replacement = "aa".to_owned();
        let (text, end) = s.replace_current(text).unwrap();
        assert_eq!((text.as_str(), end), ("aa b a", 2));
        s.refresh(&text);
        s.set_anchor(end);
        assert_eq!(s.current_match(), Some(5..6));
    }

    #[test]
    fn matched_text_has_one_match_per_line() {
        let text = "call 0171 or 0182 now";
        let mut s = search(Mode::Regex, r"\d+", text);
        assert_eq!(s.matched_text(text), "0171\n0182");
        s.query = "zzz".to_owned();
        assert_eq!(s.matched_text(text), "");
    }

    #[test]
    fn works_with_bangla() {
        let text = "আমি বাংলায় লিখছি";
        assert_eq!(found(Mode::Plain, "বাংলায়", text), ["বাংলায়"]);
        assert_eq!(found(Mode::Wildcard, "লিখ*", text), ["লিখছি"]);
    }
}
