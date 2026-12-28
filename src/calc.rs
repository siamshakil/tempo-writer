//! Variables and formulas in `table` blocks and in `{set name = value}`, and their values in the text. Knows nothing about
//! files: a function that is passed in finds the text of other notes.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, hash_map::Entry},
    f64::consts::PI,
    ops::Range,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use regex::Regex;

/// How deep brackets and signs can be nested, so that no text can exhaust the stack.
const MAX_DEPTH: usize = 100;
/// Comes before a result, at the end of its formula's line.
const ARROW: &str = "==>";
const USE_HASH: &str = "Use # for comments";
const NO_END: &str = "this table block has no end (```)";

/// Matches the start of a text.
fn pattern(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

/// `\w` includes the marks that Bangla and other scripts need within a word.
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\p{L}_]\w*"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?"));
/// A whole text that is a number, such as an earlier result.
static RESULT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^-?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$"));
static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\[\[([^\[\]\n]+)\]\]"));
/// `{name}`, `{[[note]].name}`, and both with `= value`.
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\{[ \t]*(?:\[\[([^\[\]\n]+)\]\]\.)?([\p{L}_]\w*)[ \t]*(?:=([^{}\n]*))?\}")
});

/// `{set name = expression}`. More words before the `=` make it ordinary text.
static SETTING: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\{[ \t]*set[ \t]+([^\s{}=]+[ \t]*=[^{}\n]*)\}"));
/// The same while it is being typed, up to the cursor.
static OPEN_SETTING: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\{[ \t]*set[ \t]+([^\s{}=]+)[ \t]*=[^{}\n]*$"));

/// Replaces a part of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// From start to end. Empty if everything is up to date.
    pub edits: Vec<Edit>,
    /// How many values are new. There can be more edits, as some only remove old results.
    pub values: usize,
    /// The number of `{names}` that are not defined, and may be ordinary text.
    pub warnings: usize,
    /// Names that formulas and values use, but that are not defined. They count as 0.
    pub undefined: Vec<String>,
}

/// Finds another note. Gets the note that has the link, and the text between `[[` and `]]`.
/// Returns a path that is always the same for the same note, and its text.
pub type Fetch<'a> = dyn FnMut(&Path, &str) -> Result<(PathBuf, String), String> + 'a;

/// Whether there is anything to calculate.
pub fn is_needed(text: &str) -> bool {
    has_syntax(text)
        && regions(text).iter().any(|region| match region {
            Region::Table { .. } => true,
            Region::Prose(range) => {
                references(text, range).any(|r| r.source.link.is_some())
                    || settings(text, range).next().is_some()
            }
        })
}

/// A quick check that rules out most texts.
fn has_syntax(text: &str) -> bool {
    text.contains('{') || text.contains("```")
}

/// Calculates a note. With any error, returns all of them instead of changes.
pub fn calculate(key: &Path, text: &str, fetch: &mut Fetch) -> Result<Outcome, Vec<String>> {
    let mut calc = Calc {
        notes: vec![Note::read(key, text)],
        links: HashMap::new(),
        states: HashMap::new(),
        problems: Vec::new(),
        fetch,
    };
    let mut outcome = Outcome::default();
    let mut edit = |range: Range<usize>, new: String| {
        if text[range.clone()] != new {
            outcome.edits.push(Edit { range, text: new });
        }
    };

    let main = &calc.notes[0];
    let bad_lines = main.bad_lines.iter().cloned();
    let unclosed = main.unclosed.map(|line| (line, NO_END.to_owned()));
    let found: Vec<_> = bad_lines.chain(unclosed).collect();
    for (line, message) in found {
        calc.problem(0, line, message);
    }
    let mut removals = calc.notes[0].stray.clone();
    for i in 0..calc.notes[0].variables.len() {
        let value = calc.evaluate((0, i));
        let variable = &calc.notes[0].variables[i];
        removals.extend(variable.old_results.iter().cloned());
        match (&variable.slot, value.map(format_number)) {
            (Some(Slot::New(at)), Some(value)) => {
                edit(*at..*at, format!("{} {ARROW} {value}", variable.space))
            }
            (Some(Slot::Result(range)), Some(value)) => {
                let empty = text[range.clone()].trim().is_empty();
                let space = if empty { " " } else { "" };
                edit(range.clone(), format!("{space}{value}"));
            }
            _ => {}
        }
    }
    let mut warnings = 0;
    for region in regions(text) {
        let Region::Prose(range) = region else {
            continue;
        };
        for reference in references(text, &range) {
            let source = &reference.source;
            // The constant works in the text too. No variable can have its name.
            let is_pi = source.link.is_none() && source.name == "pi";
            let known = is_pi || calc.notes[0].names.contains_key(&source.name);
            if source.link.is_none() && reference.value.is_none() && !known {
                warnings += 1;
                continue;
            }
            let line = line_at(text, reference.range.start);
            let value = if is_pi {
                Some(PI)
            } else {
                match calc.look_up(0, source, line) {
                    Found::Variable(id) => calc.evaluate(id),
                    Found::Nothing => Some(0.0),
                    Found::Problem => None,
                }
            };
            let Some(value) = value.map(format_number) else {
                continue;
            };
            match reference.value {
                // Before the closing bracket.
                None => {
                    let end = reference.name_end;
                    edit(end..reference.range.end - 1, format!(" = {value}"));
                }
                Some(old) if text[old.clone()].trim().is_empty() => edit(old, format!(" {value}")),
                Some(old) => edit(old, value),
            }
        }
    }
    if calc.problems.iter().all(|p| p.undefined.is_some()) {
        for name in calc.problems.into_iter().filter_map(|p| p.undefined) {
            if !outcome.undefined.contains(&name) {
                outcome.undefined.push(name);
            }
        }
        outcome.warnings = warnings;
        outcome.values = outcome.edits.len();
        let removals = removals.into_iter().map(|range| Edit {
            range,
            text: String::new(),
        });
        outcome.edits.extend(removals);
        outcome.edits.sort_by_key(|e| e.range.start);
        Ok(outcome)
    } else {
        Err(calc.messages())
    }
}

/// What to remove so that only the formulas and names are left, without results.
pub fn clear(text: &str) -> Vec<Edit> {
    let mut ranges = Vec::new();
    if !is_needed(text) {
        return Vec::new();
    }
    // The results of a line or a `{set ...}`, which starts at `offset`.
    let mut clear_line = |line: &str, offset: usize| {
        if let Some(result) = read_result(line) {
            ranges.extend(result.map(|r| r.start + offset..r.end + offset));
        } else if let Ok(Some(variable)) = read_line(line, offset) {
            ranges.extend(variable.old_results);
            if let Some(Slot::Result(number)) = variable.slot {
                let before = &line[..number.start - offset];
                let before = before.trim_end().trim_end_matches(ARROW).trim_end();
                ranges.push(offset + before.len()..number.end);
            }
        }
    };
    let mut values = Vec::new();
    for region in regions(text) {
        match region {
            Region::Table { body, .. } => {
                let mut start = body.start;
                for line in text[body].split_inclusive('\n') {
                    clear_line(line, start);
                    start += line.len();
                }
            }
            Region::Prose(range) => {
                for (_, setting) in settings(text, &range) {
                    clear_line(&text[setting.clone()], setting.start);
                }
                let shown = references(text, &range).filter(|r| r.value.is_some());
                values.extend(shown.map(|r| r.name_end..r.range.end - 1));
            }
        }
    }
    ranges.extend(values);
    ranges.sort_by_key(|range| range.start);
    let edits = ranges.into_iter().map(|range| Edit {
        range,
        text: String::new(),
    });
    edits.collect()
}

/// Makes the changes, which must be in order.
pub fn apply(text: &str, edits: &[Edit]) -> String {
    let mut out = String::with_capacity(text.len() + edits.len() * 12);
    let mut done = 0;
    for edit in edits {
        out.push_str(&text[done..edit.range.start]);
        out.push_str(&edit.text);
        done = edit.range.end;
    }
    out.push_str(&text[done..]);
    out
}

/// Where a place in the text is after the changes.
pub fn moved(at: usize, edits: &[Edit]) -> usize {
    let mut to = at;
    for edit in edits {
        if at <= edit.range.start {
            break;
        }
        // Within a number that gets shorter, the place moves to its end.
        let inside = at.min(edit.range.end) - edit.range.start;
        let inside = if at < edit.range.end {
            inside.min(edit.text.len())
        } else {
            edit.text.len()
        };
        to = to - (at.min(edit.range.end) - edit.range.start) + inside;
    }
    to
}

/// A part of the text for counting words, without tables and with each value as one word.
pub fn for_counting(text: &str, part: Range<usize>) -> Cow<'_, str> {
    if !has_syntax(text) {
        return Cow::Borrowed(&text[part]);
    }
    let mut out = String::new();
    let mut done = part.start;
    let mut replace = |range: Range<usize>, with: &str| {
        if range.start < part.end && range.end > part.start {
            out.push_str(&text[done..range.start.max(done)]);
            out.push_str(with);
            done = range.end.min(part.end);
        }
    };
    for region in regions(text) {
        match region {
            Region::Table { whole, .. } => replace(whole, "\n"),
            Region::Prose(range) => {
                let values = references(text, &range).map(|r| r.range);
                let mut words: Vec<_> = values
                    .chain(settings(text, &range).map(|(whole, _)| whole))
                    .collect();
                words.sort_by_key(|range| range.start);
                for range in words {
                    replace(range, "x");
                }
            }
        }
    }
    out.push_str(&text[done..part.end]);
    Cow::Owned(out)
}

/// Three decimals at most, without zeros at the end.
pub fn format_number(value: f64) -> String {
    let rounded: f64 = format!("{value:.3}").parse().unwrap_or(value);
    // Adding zero turns -0 into 0.
    format!("{}", rounded + 0.0)
}

fn line_at(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

// ---- Suggestions ----

/// Something that is being typed, and could be completed.
#[derive(Debug, PartialEq)]
pub struct Typing {
    pub wanted: Wanted,
    /// What has been typed so far, and the rest of the word after the cursor.
    pub range: Range<usize>,
    /// What still has to come after it, such as `}`.
    pub ending: &'static str,
    /// The variable that this line defines, which can't be used in it.
    pub defines: Option<String>,
    /// In a formula or after `{`, so only what has a value makes sense.
    pub is_formula: bool,
}

#[derive(Debug, PartialEq)]
pub enum Wanted {
    Note,
    /// In this note, or in the one with this link.
    Variable(Option<String>),
}

static LAST_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?:\[\[([^\[\]\n]+)\]\]\.)?((?:[\p{L}_]\w*)?)$"));
static REST_OF_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\w*"));
/// What follows the name in `{name = value}`.
static REST_OF_REFERENCE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[ \t]*(?:=[^{}\n]*)?\}"));

/// What is being typed at this place, if it is a link, or a variable in a formula or after `{`.
pub fn typing_at(text: &str, at: usize) -> Option<Typing> {
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line..at];
    let after = &text[at..];
    // First what is quick to see, as this happens while typing.
    let link = before.rfind("[[").map(|i| i + 2);
    let link = link.filter(|start| !before[*start..].contains(['[', ']', '|', '#']));
    let last = LAST_NAME.captures(before)?;
    let name_start = last.get(2)?.start();
    let formula_start = link.map_or(last.get(0)?.start(), |start| start - 2);
    let lead = &before[..formula_start];
    let after_bracket = lead.trim_end_matches([' ', '\t']).ends_with('{');
    let setting = OPEN_SETTING.captures(before).and_then(|found| found.get(1));
    if link.is_none() && !after_bracket && !lead.contains('=') {
        return None;
    }

    let region = regions(text).into_iter().find_map(|region| match region {
        Region::Prose(range) if range.start < at && at <= range.end => Some(false),
        Region::Table { body, .. } if body.start <= at && at <= body.end => Some(true),
        _ => None,
    });
    let in_table = region?;
    let mut defines = None;
    // After the "=" of a definition.
    let in_formula = in_table || setting.is_some();
    if let Some(name) = setting.filter(|_| !in_table) {
        if before[name.end()..].contains(ARROW) {
            return None;
        }
        defines = Some(name.as_str().to_owned());
    } else if in_table {
        let (slashes, comment) = split_line(before);
        let is_comment = slashes.is_some() || comment < before.len();
        let (name, _) = lead.split_once('=')?;
        if is_comment || before.contains(ARROW) {
            return None;
        }
        defines = Some(name.trim().to_owned());
    }
    let is_formula = in_formula || after_bracket;
    if let Some(start) = link {
        let ending = match (after.starts_with("]]"), is_formula) {
            (true, _) => "",
            (false, true) => "]].",
            (false, false) => "]]",
        };
        return Some(Typing {
            wanted: Wanted::Note,
            range: line + start..at,
            ending,
            defines,
            is_formula,
        });
    }
    let other = last.get(1).map(|link| link.as_str().to_owned());
    if in_formula {
        // Not after every operator, and not in numbers such as "2e5".
        let in_word = lead.ends_with(|c: char| c.is_alphanumeric() || c == '.' || c == '_');
        if in_word || (other.is_none() && name_start == before.len()) {
            return None;
        }
    } else if !after_bracket {
        return None;
    }
    let end = at + REST_OF_NAME.find(after).map_or(0, |rest| rest.len());
    let closed = in_formula || REST_OF_REFERENCE.is_match(&text[end..]);
    Some(Typing {
        wanted: Wanted::Variable(other),
        range: line + name_start..end,
        ending: if closed { "" } else { "}" },
        defines,
        is_formula,
    })
}

/// The variables of a note, also in a table that is still being written.
pub fn variable_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    if !has_syntax(text) {
        return names;
    }
    for region in regions(text) {
        let lines: Vec<&str> = match region {
            Region::Table { body, .. } => text[body].lines().collect(),
            Region::Prose(range) => settings(text, &range).map(|(_, r)| &text[r]).collect(),
        };
        for line in lines {
            if read_result(line).is_none()
                && let Ok(Some(variable)) = read_line(line, 0)
                && !names.contains(&variable.name)
            {
                names.push(variable.name);
            }
        }
    }
    names
}

// ---- The parts of a note ----

#[derive(Debug, PartialEq)]
enum Region {
    /// Ordinary text, without code and math.
    Prose(Range<usize>),
    Table {
        whole: Range<usize>,
        /// Without the first and last line.
        body: Range<usize>,
        closed: bool,
    },
}

/// The start of a code block.
struct Fence {
    mark: char,
    length: usize,
    /// Inside a quote with `>`.
    quoted: bool,
    table: bool,
    start: usize,
    body: usize,
}

/// Leaves out code and math, except for tables.
fn regions(text: &str) -> Vec<Region> {
    let mut regions = Vec::new();
    let mut open: Option<Fence> = None;
    let mut prose = 0;
    let mut next = 0;
    for line in text.split_inclusive('\n') {
        let start = next;
        next += line.len();
        let unquoted = line.trim_start_matches([' ', '\t', '>']);
        let quoted = line.trim_start().starts_with('>');
        if let Some(fence) = &open {
            if quoted || !fence.quoted {
                let line = if fence.quoted { unquoted } else { line };
                let line = line.trim();
                if line.len() >= fence.length && line.chars().all(|c| c == fence.mark) {
                    if fence.table {
                        regions.push(Region::Table {
                            whole: fence.start..next,
                            body: fence.body..start,
                            closed: true,
                        });
                    }
                    open = None;
                    prose = next;
                }
                continue;
            }
            // The quote is over, and the code block with it.
            open = None;
            prose = start;
        }
        let Some(mark) = unquoted.chars().next().filter(|c| "`~".contains(*c)) else {
            continue;
        };
        let info = unquoted.trim_start_matches(mark);
        let length = unquoted.len() - info.len();
        // With another backtick, it is code within a line.
        if length >= 3 && !(mark == '`' && info.contains('`')) {
            add_prose(text, prose..start, &mut regions);
            open = Some(Fence {
                mark,
                length,
                quoted,
                table: mark == '`' && !quoted && info.trim() == "table",
                start,
                body: next,
            });
        }
    }
    match open {
        None => add_prose(text, prose..text.len(), &mut regions),
        Some(fence) if fence.table => regions.push(Region::Table {
            whole: fence.start..text.len(),
            body: fence.body..text.len(),
            closed: false,
        }),
        Some(_) => {}
    }
    regions
}

/// Adds the text between inline code and math.
fn add_prose(text: &str, range: Range<usize>, regions: &mut Vec<Region>) {
    let bytes = &text.as_bytes()[..range.end];
    let mut add = |range: Range<usize>| {
        if !range.is_empty() {
            regions.push(Region::Prose(range));
        }
    };
    let mut from = range.start;
    let mut at = range.start;
    let mut paragraph_end = range.start;
    // What is known to have no end before a certain place, so nothing is searched twice.
    let mut no_code: HashMap<usize, usize> = HashMap::new();
    let (mut no_math, mut no_block) = (0, false);
    while at < range.end {
        if at >= paragraph_end {
            paragraph_end = end_of_paragraph(bytes, at);
        }
        let mut length = 1;
        let end = match bytes[at] {
            b'\\' => {
                // The next character is only itself.
                length = if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) {
                    2
                } else {
                    1
                };
                None
            }
            b'`' => {
                length = run_length(bytes, at);
                if no_code.get(&length) == Some(&paragraph_end) {
                    None
                } else {
                    let end = end_of_code(&bytes[..paragraph_end], at + length, length);
                    if end.is_none() {
                        no_code.insert(length, paragraph_end);
                    }
                    end
                }
            }
            b'$' if bytes.get(at + 1) == Some(&b'$') => {
                length = 2;
                let end = if no_block {
                    None
                } else {
                    text[at + 2..range.end].find("$$").map(|i| at + i + 4)
                };
                no_block = end.is_none();
                end
            }
            b'$' if bytes.get(at + 1).is_some_and(|b| !b.is_ascii_whitespace())
                && no_math != paragraph_end =>
            {
                let end = end_of_math(&bytes[..paragraph_end], at + 1);
                if end.is_none() {
                    no_math = paragraph_end;
                }
                end
            }
            _ => None,
        };
        if let Some(end) = end {
            add(from..at);
            from = end;
            at = end;
        } else {
            at += length;
        }
    }
    add(from..range.end);
}

/// The next empty line, or the end.
fn end_of_paragraph(bytes: &[u8], from: usize) -> usize {
    let mut empty = false;
    for (i, byte) in bytes.iter().enumerate().skip(from) {
        match byte {
            b'\n' if empty => return i + 1,
            b'\n' => empty = true,
            b' ' | b'\t' => {}
            _ => empty = false,
        }
    }
    bytes.len()
}

fn run_length(bytes: &[u8], at: usize) -> usize {
    bytes[at..].iter().take_while(|b| **b == b'`').count()
}

/// Inline code ends with as many backticks as it starts with.
fn end_of_code(bytes: &[u8], mut at: usize, length: usize) -> Option<usize> {
    while at < bytes.len() {
        if bytes[at] == b'`' {
            let run = run_length(bytes, at);
            at += run;
            if run == length {
                return Some(at);
            }
        } else {
            at += 1;
        }
    }
    None
}

/// Tells math from prices: there is no space before the last `$`, and no digit after it.
fn end_of_math(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'$' if at > start
                && !bytes[at - 1].is_ascii_whitespace()
                && !bytes.get(at + 1).is_some_and(u8::is_ascii_digit) =>
            {
                return Some(at + 1);
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// A variable, in this note or another one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Source {
    link: Option<String>,
    name: String,
}

/// `{name}` or `{name = value}` in the text.
struct Reference {
    range: Range<usize>,
    source: Source,
    name_end: usize,
    /// Where the old value is, or where it goes, if there is a `=`.
    value: Option<Range<usize>>,
}

fn references<'a>(text: &'a str, range: &Range<usize>) -> impl Iterator<Item = Reference> + 'a {
    let offset = range.start;
    REFERENCE
        .captures_iter(&text[range.clone()])
        .filter_map(move |found| {
            let whole = found.get(0)?.range();
            let name = found.get(2)?;
            let value = found.get(3).map(|value| {
                let trimmed = value.as_str().trim();
                if trimmed.is_empty() {
                    return Some(value.range());
                }
                let start = value.start() + value.as_str().find(trimmed)?;
                RESULT
                    .is_match(trimmed)
                    .then(|| start..start + trimmed.len())
            });
            let value = match value {
                Some(None) => return None, // Other text after the "=".
                Some(Some(value)) => Some(value.start + offset..value.end + offset),
                None => None,
            };
            Some(Reference {
                range: whole.start + offset..whole.end + offset,
                source: Source {
                    link: found.get(1).map(|link| link.as_str().to_owned()),
                    name: name.as_str().to_owned(),
                },
                name_end: name.end() + offset,
                value,
            })
        })
}

/// Each `{set name = expression}`: all of it, and the part after `set`.
fn settings<'a>(
    text: &'a str,
    range: &Range<usize>,
) -> impl Iterator<Item = (Range<usize>, Range<usize>)> + 'a {
    let offset = range.start;
    let found = SETTING.captures_iter(&text[range.clone()]);
    found.filter_map(move |found| {
        let place = |i| {
            let range = found.get(i)?.range();
            Some(range.start + offset..range.end + offset)
        };
        Some((place(0)?, place(1)?))
    })
}

// ---- Tables ----

struct Note {
    key: PathBuf,
    variables: Vec<Variable>,
    /// The first variable of each name.
    names: HashMap<String, usize>,
    /// Lines that don't even have a name.
    bad_lines: Vec<(usize, String)>,
    /// Results on their own line, as version 0.9.3 wrote them. They are removed.
    stray: Vec<Range<usize>>,
    /// The line of a table block without an end.
    unclosed: Option<usize>,
}

struct Variable {
    name: String,
    line: usize,
    formula: Result<Formula, String>,
    /// Other lines that define the same name.
    again: Vec<usize>,
    /// Nowhere for a plain number, or after an error.
    slot: Option<Slot>,
    /// What comes before the space and the arrow of a new result.
    space: &'static str,
    /// Results in other places, such as `//50` from version 0.9.1.
    old_results: Vec<Range<usize>>,
}

/// Where the result goes.
enum Slot {
    /// At this place, with an arrow.
    New(usize),
    Result(Range<usize>),
}

impl Note {
    fn read(key: &Path, text: &str) -> Self {
        let mut note = Self {
            key: key.to_owned(),
            variables: Vec::new(),
            names: HashMap::new(),
            bad_lines: Vec::new(),
            stray: Vec::new(),
            unclosed: None,
        };
        for region in regions(text) {
            let Region::Table {
                whole,
                body,
                closed,
            } = region
            else {
                note.read_settings(text, &region);
                continue;
            };
            let mut line = line_at(text, whole.start);
            if !closed {
                note.unclosed = Some(line);
                break;
            }
            let mut start = body.start;
            for content in text[body].split_inclusive('\n') {
                line += 1;
                if let Some(result) = read_result(content) {
                    match result {
                        Err(message) => note.bad_lines.push((line, message)),
                        Ok(range) => note.stray.push(range.start + start..range.end + start),
                    }
                } else {
                    match read_line(content, start) {
                        Ok(None) => {}
                        Ok(Some(mut variable)) => {
                            variable.line = line;
                            note.add(variable);
                        }
                        Err(message) => note.bad_lines.push((line, message)),
                    }
                }
                start += content.len();
            }
        }
        note
    }

    /// Reads what is defined in the text.
    fn read_settings(&mut self, text: &str, region: &Region) {
        let Region::Prose(range) = region else {
            return;
        };
        for (whole, setting) in settings(text, range) {
            let line = line_at(text, whole.start);
            match read_line(&text[setting.clone()], setting.start) {
                Ok(None) => {}
                Ok(Some(mut variable)) => {
                    variable.line = line;
                    variable.space = "";
                    self.add(variable);
                }
                Err(message) => self.bad_lines.push((line, message)),
            }
        }
    }

    fn add(&mut self, variable: Variable) {
        if let Some(first) = self.names.get(&variable.name) {
            self.variables[*first].again.push(variable.line);
        } else {
            let name = variable.name.clone();
            self.names.insert(name, self.variables.len());
        }
        self.variables.push(variable);
    }

    fn file_name(&self) -> String {
        let name = self.key.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

/// Reads `name = expression  # comment  ==> result`. `offset` is where the line is in the text.
fn read_line(line: &str, offset: usize) -> Result<Option<Variable>, String> {
    let line = line.trim_end();
    if line.is_empty() || line.trim_start().starts_with('#') {
        return Ok(None);
    }
    let arrow = find_arrow(line);
    // Without the result, if that is the last part.
    let body = match &arrow {
        Some(arrow) if arrow.whole.end == line.len() => line[..arrow.whole.start].trim_end(),
        _ => line,
    };
    let (slashes, comment) = split_line(body);
    let content = &body[..slashes.unwrap_or(comment)];
    let content = match &arrow {
        Some(arrow) if arrow.whole.start < content.len() => &content[..arrow.whole.start],
        _ => content,
    };
    let Some((name, expression)) = content.split_once('=') else {
        return Err("expected \"name = expression\"".to_owned());
    };
    let name = name.trim();
    if NAME
        .find(name)
        .is_none_or(|found| found.end() != name.len())
    {
        return Err(format!("\"{name}\" can't be used as a name"));
    }
    let end = content.trim_end().len();
    let expression = expression.trim();
    let is_number = RESULT.is_match(expression);
    // Without a value, it is 0.
    let mut formula = Formula::parse(if expression.is_empty() {
        "0"
    } else {
        expression
    });
    let mut old_results = Vec::new();
    let mut slot = Slot::New(offset + line.len());
    if let Some(arrow) = &arrow {
        let whole = &arrow.whole;
        match &arrow.number {
            None => formula = formula.and(Err(USE_HASH.to_owned())),
            Some(number) if whole.end == line.len() && !is_number => {
                slot = Slot::Result(offset + number.start..offset + number.end);
            }
            // Before a comment, or after a plain number.
            Some(_) => {
                let start = line[..whole.start].trim_end().len();
                old_results.push(offset + start..offset + whole.end);
            }
        }
    }
    if let Some(at) = slashes.filter(|at| arrow.as_ref().is_none_or(|a| *at < a.whole.start)) {
        // What is between "//" and the comment.
        let result = body[at + 2..comment].trim_end();
        if result.is_empty() || RESULT.is_match(result.trim_start()) {
            old_results.push(offset + end..offset + at + 2 + result.len());
        } else if !is_number {
            formula = formula.and(Err(USE_HASH.to_owned()));
        }
    }
    if name == "pi" {
        formula = Err("\"pi\" already has a value".to_owned());
    }
    Ok(Some(Variable {
        name: name.to_owned(),
        line: 0,
        formula,
        again: Vec::new(),
        slot: (!is_number).then_some(slot),
        space: " ",
        old_results,
    }))
}

struct Arrow {
    /// With the number.
    whole: Range<usize>,
    /// `None` if there is other text after the arrow.
    number: Option<Range<usize>>,
}

/// Finds `==> 50` in a line without space at its end. It can be before or after a comment.
fn find_arrow(line: &str) -> Option<Arrow> {
    let (_, comment) = split_line(line);
    let (start, end) = match line[..comment].find(ARROW) {
        Some(start) => (start, line[..comment].trim_end().len()),
        // A comment can have arrows of its own, so only a number at the end counts.
        None => (line.rfind(ARROW)?, line.len()),
    };
    let after = &line[start + ARROW.len()..end];
    let number = after.trim();
    let number = (number.is_empty() && start < comment || RESULT.is_match(number))
        .then(|| end - after.trim_start().len()..end);
    if number.is_none() && start >= comment {
        return None;
    }
    // Any space after an arrow without a number belongs to the place for the number.
    let number = number.map(|n| {
        if n.is_empty() {
            start + ARROW.len()..end
        } else {
            n
        }
    });
    Some(Arrow {
        whole: start..end,
        number,
    })
}

/// A result at the end of a line in a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The start of the line.
    pub line: usize,
    /// Where the part before the result ends, and the cursor stays.
    pub formula_end: usize,
    pub arrow: usize,
    /// The end of the line.
    pub end: usize,
}

/// The results that are shown at the right edge, from start to end.
pub fn results(text: &str) -> Vec<Shown> {
    let mut results = Vec::new();
    // This happens at every redraw, so it first rules out most texts.
    if !text.contains(ARROW) || !text.contains("```") {
        return results;
    }
    for region in regions(text) {
        let Region::Table { body, .. } = region else {
            continue;
        };
        let mut line = body.start;
        for content in text[body].split_inclusive('\n') {
            let trimmed = content.trim_end();
            if content.contains(ARROW)
                && !trimmed.trim_start().starts_with(['#', '='])
                && let Some(arrow) = find_arrow(trimmed)
                && arrow.whole.end == trimmed.len()
                && arrow
                    .number
                    .is_some_and(|number| !trimmed[number].trim().is_empty())
            {
                let before = &trimmed[..arrow.whole.start];
                // Only the space that comes with the arrow, not what is being typed.
                let space = before.len() - before.trim_end_matches(' ').len();
                results.push(Shown {
                    line,
                    formula_end: line + before.len() - space.min(2),
                    arrow: line + before.len(),
                    end: line + content.trim_end_matches(['\r', '\n']).len(),
                });
            }
            line += content.len();
        }
    }
    results
}

/// What to remove from a line that only has a result, `==> 50  # comment`.
fn read_result(line: &str) -> Option<Result<Range<usize>, String>> {
    let content = line.trim_start().strip_prefix(ARROW)?;
    let comment = content.find('#').unwrap_or(content.len());
    let result = content[..comment].trim();
    // The comment stays.
    Some(if result.is_empty() || RESULT.is_match(result) {
        Ok(0..line.len() - (content.len() - comment))
    } else {
        Err(USE_HASH.to_owned())
    })
}

/// Where the first `//` is, and where the comment starts. Links can have a `#` themselves.
fn split_line(line: &str) -> (Option<usize>, usize) {
    let mut slashes = None;
    let mut at = 0;
    while let Some(i) = line[at..].find(['[', '/', '#']) {
        at += i;
        let rest = &line[at..];
        if let (None, Some(link)) = (slashes, LINK.find(rest)) {
            at += link.end();
        } else if rest.starts_with('#') {
            return (slashes, at);
        } else {
            if slashes.is_none() && rest.starts_with("//") {
                slashes = Some(at);
            }
            at += 1;
        }
    }
    (slashes, line.len())
}

// ---- Formulas ----

/// Steps that work on a stack of numbers. Unlike a tree, they need no recursion.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    Number(f64),
    /// One of the formula's sources.
    Source(usize),
    Negate,
    Percent,
    Operator(char),
    Call(Function, usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Function {
    Sqrt,
    Abs,
    Min,
    Max,
    Round,
    Floor,
    Ceil,
    Sin,
    Cos,
    Tan,
    Rad,
    Sum,
    Diff,
    Multi,
    Div,
    Avg,
}

impl Function {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "sqrt" => Self::Sqrt,
            "abs" => Self::Abs,
            "min" => Self::Min,
            "max" => Self::Max,
            "round" => Self::Round,
            "floor" => Self::Floor,
            "ceil" => Self::Ceil,
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            "rad" => Self::Rad,
            "sum" => Self::Sum,
            "diff" => Self::Diff,
            "multi" => Self::Multi,
            "div" => Self::Div,
            "avg" => Self::Avg,
            _ => return None,
        })
    }

    /// There is always at least one value.
    fn call(self, values: &[f64]) -> f64 {
        let x = values[0];
        // pi can't be exact, so sin(pi) would be a tiny number instead of 0.
        let exact = |result: f64| {
            if result.abs() < f64::EPSILON * x.abs() {
                0.0
            } else {
                result
            }
        };
        match self {
            Self::Sqrt => x.sqrt(),
            Self::Abs => x.abs(),
            Self::Min => values.iter().copied().fold(x, f64::min),
            Self::Max => values.iter().copied().fold(x, f64::max),
            Self::Round => x.round(),
            Self::Floor => x.floor(),
            Self::Ceil => x.ceil(),
            Self::Sin => exact(x.sin()),
            Self::Cos => exact(x.cos()),
            Self::Tan if exact(x.cos()) == 0.0 => f64::INFINITY,
            Self::Tan => exact(x.tan()),
            Self::Rad => x.to_radians(),
            Self::Sum => values.iter().sum(),
            Self::Diff => x - values[1],
            Self::Multi => values.iter().product(),
            Self::Div => x / values[1],
            Self::Avg => values.iter().sum::<f64>() / values.len() as f64,
        }
    }

    /// How many values it takes, or `None` for any number from one.
    fn takes(self) -> Option<usize> {
        match self {
            Self::Min | Self::Max | Self::Sum | Self::Multi | Self::Avg => None,
            Self::Diff | Self::Div => Some(2),
            _ => Some(1),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Formula {
    steps: Vec<Step>,
    sources: Vec<Source>,
}

impl Formula {
    fn parse(text: &str) -> Result<Self, String> {
        let mut parser = Parser {
            rest: text,
            last: "=",
            depth: 0,
            formula: Self::default(),
        };
        parser.sum()?;
        match parser.token()? {
            "" => Ok(parser.formula),
            token if is_value(token) => Err(format!("expected an operator before \"{token}\"")),
            token => Err(format!("unexpected \"{token}\"")),
        }
    }

    /// `values` are those of the sources.
    fn compute(&self, values: &[f64]) -> Result<f64, String> {
        let mut stack: Vec<f64> = Vec::new();
        let broken = || "this can't be calculated".to_owned();
        for step in &self.steps {
            let result = match step {
                Step::Number(number) => *number,
                Step::Source(i) => values[*i],
                Step::Negate => -stack.pop().ok_or_else(broken)?,
                Step::Percent => stack.pop().ok_or_else(broken)? / 100.0,
                Step::Operator(operator) => {
                    let right = stack.pop().ok_or_else(broken)?;
                    let left = stack.pop().ok_or_else(broken)?;
                    match operator {
                        '+' => left + right,
                        '-' => left - right,
                        '*' => left * right,
                        '/' if right == 0.0 => return Err("division by zero".to_owned()),
                        '/' => left / right,
                        _ => left.powf(right),
                    }
                }
                Step::Call(function, count) => {
                    let first = stack.len().checked_sub(*count).ok_or_else(broken)?;
                    if *function == Function::Div && stack[first + 1] == 0.0 {
                        return Err("division by zero".to_owned());
                    }
                    let result = function.call(&stack[first..]);
                    stack.truncate(first);
                    result
                }
            };
            if !result.is_finite() {
                return Err("the result is not a finite number".to_owned());
            }
            stack.push(result);
        }
        stack.pop().ok_or_else(broken)
    }
}

fn is_value(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphanumeric() || "_.[(".contains(c))
}

struct Parser<'a> {
    rest: &'a str,
    /// The last token, for messages.
    last: &'a str,
    depth: usize,
    formula: Formula,
}

impl<'a> Parser<'a> {
    /// The next token, without taking it. Empty at the end.
    fn token(&mut self) -> Result<&'a str, String> {
        self.rest = self.rest.trim_start();
        let rest = self.rest;
        let Some(first) = rest.chars().next() else {
            return Ok("");
        };
        let found = [&NUMBER, &NAME, &LINK]
            .into_iter()
            .find_map(|p| p.find(rest));
        if let Some(found) = found {
            Ok(found.as_str())
        } else if "+-*/^%(),.".contains(first) {
            Ok(&rest[..1])
        } else {
            Err(format!("unexpected \"{first}\""))
        }
    }

    fn take(&mut self, token: &'a str) {
        self.rest = &self.rest[token.len()..];
        self.last = token;
    }

    /// Takes the next token if it is one of these.
    fn take_if(&mut self, tokens: &[&str]) -> Result<Option<char>, String> {
        let token = self.token()?;
        if !tokens.contains(&token) {
            return Ok(None);
        }
        self.take(token);
        Ok(token.chars().next())
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        match self.take_if(&[token])? {
            Some(_) => Ok(()),
            None => Err(format!("expected \"{token}\" after \"{}\"", self.last)),
        }
    }

    fn add(&mut self, step: Step) {
        self.formula.steps.push(step);
    }

    fn sum(&mut self) -> Result<(), String> {
        self.product()?;
        while let Some(operator) = self.take_if(&["+", "-"])? {
            self.product()?;
            self.add(Step::Operator(operator));
        }
        Ok(())
    }

    fn product(&mut self) -> Result<(), String> {
        self.signed()?;
        while let Some(operator) = self.take_if(&["*", "/"])? {
            self.signed()?;
            self.add(Step::Operator(operator));
        }
        Ok(())
    }

    /// `-2^2` is -4, and `2^-1` is possible.
    fn signed(&mut self) -> Result<(), String> {
        // Everything that is nested comes through here.
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("too many brackets or signs within each other".to_owned());
        }
        if self.take_if(&["-"])?.is_some() {
            self.signed()?;
            self.add(Step::Negate);
        } else {
            self.value()?;
            while self.take_if(&["%"])?.is_some() {
                self.add(Step::Percent);
            }
            if self.take_if(&["^"])?.is_some() {
                self.signed()?;
                self.add(Step::Operator('^'));
            }
        }
        self.depth -= 1;
        Ok(())
    }

    fn value(&mut self) -> Result<(), String> {
        let token = self.token()?;
        if token == "(" {
            self.take(token);
            self.sum()?;
            return self.expect(")");
        }
        if !is_value(token) || token == "." {
            return Err(format!("expected a value after \"{}\"", self.last));
        }
        self.take(token);
        if let Some(link) = LINK.captures(token) {
            self.expect(".")?;
            let name = self.token()?;
            if !NAME.is_match(name) {
                return Err(format!("expected a name after \"{token}.\""));
            }
            self.take(name);
            self.source(Some(link[1].to_owned()), name);
        } else if let Ok(number) = token.parse() {
            // Rust also reads "inf" and "nan" as numbers.
            if NAME.is_match(token) {
                self.name(token)?;
            } else {
                self.add(Step::Number(number));
            }
        } else {
            self.name(token)?;
        }
        Ok(())
    }

    fn name(&mut self, name: &str) -> Result<(), String> {
        if self.take_if(&["("])?.is_some() {
            let Some(function) = Function::from_name(name) else {
                return Err(format!("there is no function \"{name}\""));
            };
            let mut count = 1;
            self.sum()?;
            while self.take_if(&[","])?.is_some() {
                self.sum()?;
                count += 1;
            }
            self.expect(")")?;
            if function.takes().is_some_and(|takes| takes != count) {
                let takes = match function.takes() {
                    Some(1) => "one value",
                    _ => "two values",
                };
                return Err(format!("\"{name}\" takes {takes}"));
            }
            self.add(Step::Call(function, count));
        } else if name == "pi" {
            self.add(Step::Number(PI));
        } else {
            self.source(None, name);
        }
        Ok(())
    }

    fn source(&mut self, link: Option<String>, name: &str) {
        self.add(Step::Source(self.formula.sources.len()));
        self.formula.sources.push(Source {
            link,
            name: name.to_owned(),
        });
    }
}

// ---- Calculating ----

/// The note and the variable in it. The note being calculated is the first.
type VariableId = (usize, usize);

#[derive(Clone, Copy)]
enum State {
    Busy,
    Done(f64),
    /// The reason is among the problems.
    Failed,
}

/// Where the value of a source comes from.
enum Found {
    Variable(VariableId),
    /// It is not defined, so it is 0.
    Nothing,
    /// The reason is among the problems.
    Problem,
}

struct Problem {
    /// The name, if this is only about a variable that is not defined. That counts as 0, but is
    /// listed if there are other problems.
    undefined: Option<String>,
    note: usize,
    line: usize,
    message: String,
}

struct Calc<'a, 'b> {
    notes: Vec<Note>,
    /// Which note a link leads to, for each note that has it.
    links: HashMap<(usize, String), Result<usize, String>>,
    states: HashMap<VariableId, State>,
    problems: Vec<Problem>,
    fetch: &'a mut Fetch<'b>,
}

/// A variable that waits for its sources.
struct Waiting {
    id: VariableId,
    values: Vec<f64>,
    /// How many sources have been looked at.
    seen: usize,
    failed: bool,
}

impl Calc<'_, '_> {
    fn problem(&mut self, note: usize, line: usize, message: String) {
        self.problems.push(Problem {
            undefined: None,
            note,
            line,
            message,
        });
    }

    /// All problems, first those of the note itself.
    fn messages(mut self) -> Vec<String> {
        self.problems.sort_by_key(|p| (p.note, p.line));
        let mut messages: Vec<_> = self
            .problems
            .iter()
            .map(|p| match p.note {
                0 => format!("Line {}: {}", p.line, p.message),
                note => {
                    let name = self.notes[note].file_name();
                    format!("{name}, line {}: {}", p.line, p.message)
                }
            })
            .collect();
        let mut seen = HashSet::new();
        messages.retain(|message| seen.insert(message.clone()));
        messages
    }

    /// Reads another note when it is first needed.
    fn note(&mut self, from: usize, link: &str) -> Result<usize, String> {
        let place = (from, link.to_owned());
        if let Some(known) = self.links.get(&place) {
            return known.clone();
        }
        let note = (self.fetch)(&self.notes[from].key, link).map(|(key, text)| {
            let known = self.notes.iter().position(|note| note.key == key);
            known.unwrap_or_else(|| {
                self.notes.push(Note::read(&key, &text));
                self.notes.len() - 1
            })
        });
        self.links.insert(place, note.clone());
        note
    }

    fn look_up(&mut self, from: usize, source: &Source, line: usize) -> Found {
        let note = match &source.link {
            None => from,
            Some(link) => match self.note(from, link) {
                Ok(note) => note,
                Err(message) => {
                    self.problem(from, line, message);
                    return Found::Problem;
                }
            },
        };
        let name = &source.name;
        if let Some(variable) = self.notes[note].names.get(name) {
            return Found::Variable((note, *variable));
        }
        if let Some(line) = self.notes[note].unclosed {
            // It is probably in there.
            self.problem(note, line, NO_END.to_owned());
            Found::Problem
        } else {
            let mut message = format!("\"{name}\" is not defined");
            if source.link.is_some() {
                message += &format!(" in {}", self.notes[note].file_name());
                if note == from {
                    message += " (this note)";
                }
            }
            self.problems.push(Problem {
                undefined: Some(name.clone()),
                note: from,
                line,
                message,
            });
            Found::Nothing
        }
    }

    /// The value of a variable, after those it needs. Without recursion, as there can be
    /// thousands in a row.
    fn evaluate(&mut self, id: VariableId) -> Option<f64> {
        let waiting = |id| Waiting {
            id,
            values: Vec::new(),
            seen: 0,
            failed: false,
        };
        let mut stack = Vec::new();
        if let Entry::Vacant(state) = self.states.entry(id) {
            state.insert(State::Busy);
            stack.push(waiting(id));
        }
        while let Some(top) = stack.last_mut() {
            let (note, index) = top.id;
            let variable = &self.notes[note].variables[index];
            let line = variable.line;
            let source = match &variable.formula {
                Ok(formula) => formula.sources.get(top.seen).cloned(),
                Err(_) => None,
            };
            if let Some(source) = source {
                match self.look_up(note, &source, line) {
                    Found::Nothing => top.values.push(0.0),
                    Found::Problem => top.failed = true,
                    Found::Variable(id) => match self.states.get(&id).copied() {
                        None => {
                            self.states.insert(id, State::Busy);
                            stack.push(waiting(id));
                            continue; // Comes back to this source later.
                        }
                        Some(State::Done(value)) => top.values.push(value),
                        Some(State::Busy) => {
                            top.failed = true;
                            self.report_circle(&stack, id);
                        }
                        Some(State::Failed) => top.failed = true,
                    },
                }
                if let Some(top) = stack.last_mut() {
                    top.seen += 1;
                }
                continue;
            }
            let result = match &variable.formula {
                Ok(_) if top.failed => None,
                Ok(formula) => Some(formula.compute(&top.values)),
                Err(message) => Some(Err(message.clone())),
            };
            let twice: Vec<_> = variable
                .again
                .iter()
                .map(|again| {
                    let name = &variable.name;
                    let message = format!("\"{name}\" is already defined on line {line}");
                    (*again, message)
                })
                .collect();
            let state = match result {
                Some(Ok(value)) if twice.is_empty() => State::Done(value),
                Some(Err(message)) => {
                    self.problem(note, line, message);
                    State::Failed
                }
                _ => State::Failed,
            };
            for (line, message) in twice {
                self.problem(note, line, message);
            }
            self.states.insert((note, index), state);
            stack.pop();
        }
        match self.states.get(&id) {
            Some(State::Done(value)) => Some(*value),
            _ => None,
        }
    }

    fn report_circle(&mut self, stack: &[Waiting], first: VariableId) {
        let start = stack.iter().position(|w| w.id == first).unwrap_or(0);
        let ids = stack[start..].iter().map(|w| w.id).chain([first]);
        let names: Vec<_> = ids
            .map(|(note, variable)| {
                let name = &self.notes[note].variables[variable].name;
                if note == 0 {
                    name.clone()
                } else {
                    let file = self.notes[note].file_name();
                    let file = file.strip_suffix(".md").unwrap_or(&file);
                    format!("[[{file}]].{name}")
                }
            })
            .collect();
        let line = self.notes[first.0].variables[first.1].line;
        let message = format!("circular: {}", names.join(" > "));
        self.problem(first.0, line, message);
    }
}

#[cfg(test)]
mod tests;
