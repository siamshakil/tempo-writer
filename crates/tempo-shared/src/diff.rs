//! What is different between two texts, word by word.

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

/// Very different long texts are compared less precisely after this.
const MAX_TIME: Duration = Duration::from_millis(150);
/// If less than this part of two passages is the same, one replaces the other as a whole.
/// Otherwise, a few common words in between would only make it hard to read.
const LEAST_COMMON: f32 = 0.3;

/// A place where the texts differ. One of the ranges is empty if something was only added or
/// only removed.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    /// In their order.
    pub changes: Vec<Change>,
    pub removed_words: usize,
    pub added_words: usize,
}

impl Diff {
    pub fn new(old: &str, new: &str) -> Self {
        let deadline = Some(Instant::now() + MAX_TIME);
        let [old_lines, new_lines] =
            [old, new].map(|text| text.split_inclusive('\n').collect::<Vec<_>>());
        let ops =
            capture_diff_slices_deadline(Algorithm::Patience, &old_lines, &new_lines, deadline);
        let [old_starts, new_starts] = [&old_lines, &new_lines].map(|lines| starts(lines));
        let mut changes = Vec::new();
        for op in ops {
            if matches!(op, DiffOp::Equal { .. }) {
                continue;
            }
            let (a, b) = (op.old_range(), op.new_range());
            let block = Change {
                old: old_starts[a.start]..old_starts[a.end],
                new: new_starts[b.start]..new_starts[b.end],
            };
            compare_words(old, new, block, deadline, &mut changes);
        }
        let words = |text: &str, range: fn(&Change) -> &Range<usize>| {
            let words = changes.iter().map(|c| &text[range(c).clone()]);
            words.map(count_words).sum()
        };
        Self {
            removed_words: words(old, |c| &c.old),
            added_words: words(new, |c| &c.new),
            changes,
        }
    }

    /// Moves the changes along with an edit of the new text, without comparing again.
    fn shift(&mut self, before: &str, after: &str) {
        let same = |a: &mut dyn Iterator<Item = (char, char)>| -> usize {
            a.take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len_utf8())
                .sum()
        };
        let start = same(&mut before.chars().zip(after.chars()));
        let (a, b) = (&before[start..], &after[start..]);
        let end = same(&mut a.chars().rev().zip(b.chars().rev()));
        let (old_end, new_end) = (before.len() - end, after.len() - end);
        let moved = |at: usize| {
            if at <= start {
                at
            } else if at >= old_end {
                at - old_end + new_end
            } else {
                new_end
            }
        };
        for change in &mut self.changes {
            change.new = moved(change.new.start)..moved(change.new.end);
        }
    }

    /// The place in the other text for one in this text, in bytes. Inside a change, it moves
    /// evenly from its start to its end. It may be in the middle of a character.
    pub fn map(&self, at: usize, to_old: bool) -> usize {
        let sides = |c: &Change| {
            if to_old {
                (c.new.clone(), c.old.clone())
            } else {
                (c.old.clone(), c.new.clone())
            }
        };
        let after = self.changes.partition_point(|c| sides(c).0.start <= at);
        let Some(change) = after.checked_sub(1).map(|i| &self.changes[i]) else {
            return at;
        };
        let (from, to) = sides(change);
        if at >= from.end {
            to.end + (at - from.end)
        } else {
            to.start + (at - from.start) * to.len() / from.len()
        }
    }
}

/// A text that is compared with one that is being written.
pub struct Comparison {
    old: String,
    new: String,
    pub diff: Diff,
    took: Duration,
    /// When the text last changed, if the comparison is older than that.
    changed: Option<f64>,
}

impl Comparison {
    /// If comparing takes longer than this, it waits for a pause in the typing.
    const FAST: Duration = Duration::from_millis(6);
    const PAUSE: f64 = 0.3;

    pub fn new(old: String, new: &str) -> Self {
        let mut comparison = Self {
            old,
            new: new.to_owned(),
            diff: Diff::default(),
            took: Duration::ZERO,
            changed: None,
        };
        comparison.compare();
        comparison
    }

    pub fn old(&self) -> &str {
        &self.old
    }

    fn compare(&mut self) {
        let start = Instant::now();
        self.diff = Diff::new(&self.old, &self.new);
        self.took = start.elapsed();
        self.changed = None;
    }

    /// Call with the text before using `diff`, which then always fits it.
    pub fn follow(&mut self, new: &str, now: f64) {
        if self.new == new {
            return;
        }
        if self.took < Self::FAST {
            new.clone_into(&mut self.new);
            self.compare();
        } else {
            self.diff.shift(&self.new, new);
            new.clone_into(&mut self.new);
            self.changed = Some(now);
        }
    }

    /// Compares again after a pause. Returns how long to wait for it.
    pub fn settle(&mut self, now: f64) -> Option<f64> {
        let left = self.changed? + Self::PAUSE - now;
        if left > 0.0 {
            return Some(left);
        }
        self.compare();
        None
    }
}

/// Where each part starts, and where the last one ends.
fn starts(parts: &[&str]) -> Vec<usize> {
    let mut at = 0;
    let ends = parts.iter().map(|part| {
        at += part.len();
        at
    });
    std::iter::once(0).chain(ends).collect()
}

fn has_word(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| has_word(word))
        .count()
}

/// Splits a text into words, spaces and signs. Line breaks are always on their own.
fn tokens(text: &str) -> Vec<&str> {
    #[derive(PartialEq)]
    enum Kind {
        Word,
        Space,
        Sign,
    }
    let kind = |c: char| match c {
        '\n' => Kind::Sign,
        '\'' | '’' | '-' | '_' => Kind::Word,
        c if c.is_whitespace() => Kind::Space,
        '।' | '…' | '“' | '”' | '‘' | '—' | '–' => Kind::Sign,
        c if c.is_ascii_punctuation() => Kind::Sign,
        _ => Kind::Word,
    };
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut last: Option<Kind> = None;
    for (i, c) in text.char_indices() {
        let kind = kind(c);
        if last.is_some_and(|last| last != kind || kind == Kind::Sign) {
            tokens.push(&text[start..i]);
            start = i;
        }
        last = Some(kind);
    }
    if start < text.len() {
        tokens.push(&text[start..]);
    }
    tokens
}

/// Finds what is different in two passages.
fn compare_words(
    old: &str,
    new: &str,
    block: Change,
    deadline: Option<Instant>,
    changes: &mut Vec<Change>,
) {
    if block.old.is_empty() || block.new.is_empty() {
        changes.push(block);
        return;
    }
    let [a, b] = [&old[block.old.clone()], &new[block.new.clone()]].map(tokens);
    let ops = capture_diff_slices_deadline(Algorithm::Myers, &a, &b, deadline);
    let words = |tokens: &[&str]| tokens.iter().filter(|t| has_word(t)).count();
    let common: usize = ops
        .iter()
        .filter(|op| matches!(op, DiffOp::Equal { .. }))
        .map(|op| words(&a[op.old_range()]))
        .sum();
    let all = words(&a) + words(&b);
    if all > 0 && ((2 * common) as f32) < LEAST_COMMON * all as f32 {
        changes.push(block);
        return;
    }
    let [a_starts, b_starts] = [&a, &b].map(|tokens| starts(tokens));
    let first = changes.len();
    // Only spaces or signs since the last change, so both are one.
    let mut joins = false;
    for op in ops {
        let (from, to) = (op.old_range(), op.new_range());
        if matches!(op, DiffOp::Equal { .. }) {
            joins = a[from].iter().all(|t| !has_word(t) && *t != "\n");
            continue;
        }
        let old = block.old.start + a_starts[from.start]..block.old.start + a_starts[from.end];
        let new = block.new.start + b_starts[to.start]..block.new.start + b_starts[to.end];
        let has_last = changes.len() > first;
        match changes.last_mut() {
            Some(last) if joins && has_last => {
                last.old.end = old.end;
                last.new.end = new.end;
            }
            _ => changes.push(Change { old, new }),
        }
        joins = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The changes as `[old|new]` in the rest of the text.
    fn shown(old: &str, new: &str) -> String {
        let diff = Diff::new(old, new);
        let (mut text, mut a, mut b) = (String::new(), 0, 0);
        for change in &diff.changes {
            assert_eq!(old[a..change.old.start], new[b..change.new.start]);
            text += &old[a..change.old.start];
            text += &format!(
                "[{}|{}]",
                &old[change.old.clone()],
                &new[change.new.clone()]
            );
            (a, b) = (change.old.end, change.new.end);
        }
        assert_eq!(old[a..], new[b..]);
        text + &old[a..]
    }

    #[test]
    fn finds_changed_words() {
        for (old, new, expected) in [
            ("same", "same", "same"),
            ("", "", ""),
            ("", "new", "[|new]"),
            ("gone\n", "", "[gone\n|]"),
            (
                "The harbour was very quiet that night.",
                "The old harbour was quiet that night.",
                "The [|old ]harbour was[ very|] quiet that night.",
            ),
            (
                "One line.\nTwo, with more words in it.\nThree.\n",
                "One line.\nTwo, with many words in it.\nThree.\n",
                "One line.\nTwo, with [more|many] words in it.\nThree.\n",
            ),
            (
                "a b c d e f g\n",
                "a X, Y d e f g\n",
                "a [b c|X, Y] d e f g\n",
            ),
            (
                "আমি বাংলায় লিখছি। ভালো লাগে।",
                "আমি বাংলায় গান গাই। ভালো লাগে।",
                "আমি বাংলায় [লিখছি|গান গাই]। ভালো লাগে।",
            ),
        ] {
            assert_eq!(shown(old, new), expected);
        }
    }

    #[test]
    fn a_rewritten_paragraph_is_one_change() {
        let old = "Start.\nThe ship left the harbour at dawn with the tide.\nEnd.\n";
        let new = "Start.\nNobody in town had slept, and the bells rang for hours.\nEnd.\n";
        let diff = Diff::new(old, new);
        assert_eq!(diff.changes.len(), 1);
        assert_eq!((diff.removed_words, diff.added_words), (10, 11));
        // Changes in different paragraphs stay apart.
        let old = "first one here now\n\nsecond one here now\n";
        let new = "first two here now\n\nsecond two here now\n";
        assert_eq!(Diff::new(old, new).changes.len(), 2);
    }

    #[test]
    fn places_match_on_both_sides() {
        let old = "same start\nremoved line\nsame end\n";
        let new = "same start\nsame end\nadded\n";
        let diff = Diff::new(old, new);
        let [old_end, new_end] = [old, new].map(|t| t.find("same end").unwrap());
        assert_eq!(diff.map(new_end + 3, true), old_end + 3);
        assert_eq!(diff.map(old_end + 3, false), new_end + 3);
        assert_eq!(diff.map(4, true), 4);
        // Inside the removed line, the new text stays where it is.
        assert_eq!(diff.map(old_end - 4, false), new_end);
        assert_eq!(diff.map(new.len(), true), old.len());
        assert_eq!(Diff::default().map(7, true), 7);
    }

    #[test]
    fn slow_comparisons_wait_for_a_pause() {
        let mut slow = Comparison::new("one two three".to_owned(), "one 2 three");
        slow.took = Duration::from_secs(1);
        for (text, expected) in [
            ("zero one 2 three", "2"),
            ("zero one ২২ three", "২২"),
            ("", ""),
        ] {
            slow.follow(text, 5.0);
            assert_eq!(&text[slow.diff.changes[0].new.clone()], expected);
        }
        slow.follow("one two", 5.0);
        assert!(slow.settle(5.1).is_some());
        assert_eq!(slow.settle(5.4), None);
        assert_eq!(slow.diff, Diff::new("one two three", "one two"));
        // Fast ones don't wait.
        let mut fast = Comparison::new("one".to_owned(), "one");
        fast.follow("one two", 1.0);
        assert_eq!((fast.diff.added_words, fast.settle(1.0)), (1, None));
    }

    #[test]
    fn long_texts_stay_fast() {
        let line = |i: usize| format!("Line {i} has a few words, number {}.\n", i * 7919 % 1000);
        let old: String = (0..5000).map(line).collect();
        let new = old
            .replace("Line 77 ", "Row 77 ")
            .replace("few words, number 5", "x");
        let other: String = (0..5000).map(|i| line(i * 31 + 7)).rev().collect();
        for new in [new, other] {
            let start = Instant::now();
            let diff = Diff::new(&old, &new);
            assert!(!diff.changes.is_empty());
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "{:?}",
                start.elapsed()
            );
        }
    }
}
