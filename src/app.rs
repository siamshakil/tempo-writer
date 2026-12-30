//! The app's state and what its commands do. How it looks is in `view`.

mod history;
mod image;
mod suggest;
mod view;
mod zipping;

#[cfg(test)]
mod tests;

use std::{
    borrow::Cow,
    collections::HashMap,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use chrono::Timelike as _;
use eframe::egui::{
    self, FontId, Id, Key, Modifiers, ViewportCommand,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    util::undoer::{Settings, Undoer},
};

use self::{
    history::{NamingVersion, VersionsPane},
    image::{Hovered, ImagePane, Pasted, Preview},
    suggest::Suggestions,
    zipping::Zipping,
};
use crate::{
    calc,
    cursor::Cursor,
    document::Document,
    file::{read_text, same_file},
    fonts::{self, SystemFonts},
    links::{self, Finder, LinkError},
    motion::Motion,
    picture::Pictures,
    recovery::{LeftBehind, Recovery},
    scroll::Glide,
    search::Search,
    sys,
    theme::Theme,
    timer::{Timer, format_gap},
    tree::Tree,
    versions,
};

const FONT_SIZES: RangeInclusive<f32> = 10.0..=72.0;
/// The smallest window, and the size of one that is pinned on top.
pub const MIN_SIZE: [f32; 2] = [770.0, 520.0];
const PINNED_SIZE: [f32; 2] = [500.0, 330.0];
const PINNED_MIN_SIZE: [f32; 2] = [480.0, 260.0];
/// Characters per line.
const TEXT_WIDTHS: RangeInclusive<u32> = 40..=140;
const MAX_GOAL: usize = 100_000;
/// How often unsaved text is copied to a safe place.
const RECOVERY_INTERVAL: Duration = Duration::from_secs(5);
/// Writing speed means little before this.
const SPEED_AFTER: Duration = Duration::from_secs(10);

/// Names of the saved settings.
mod key {
    pub const FONT: &str = "font";
    pub const FONT_FILE: &str = "font_file";
    pub const FONT_SIZE: &str = "font_size";
    pub const THEME: &str = "theme";
    pub const TEXT_WIDTH: &str = "text_width";
    pub const FULL_WIDTH: &str = "full_width";
    pub const LINE_NUMBERS: &str = "line_numbers";
    pub const WRAP: &str = "wrap";
    pub const MOTION: &str = "motion";
    pub const GOAL: &str = "goal";
    pub const SOUND: &str = "sound";
}

const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab(u64),
    NextTab,
    PreviousTab,
    ToggleTimer,
    ResetTimer,
    StartPomodoro,
    LogTime,
    /// Writes today's date at the cursor.
    InsertDate,
    /// Calculates the active document.
    Calc,
    /// Removes what Calc has written.
    ClearResults,
    /// Puts the note and the files it needs into a zip file.
    Zip,
    /// Edits the active tab's name.
    Rename,
    ToggleFullscreen,
    ToggleZen,
    /// Makes the window small and keeps it above all others, or puts it back.
    TogglePin,
    ToggleLineNumbers,
    ToggleWrap,
    /// Shows two documents at once, or goes back to one.
    ToggleSplit(Direction),
    /// Shows or hides the file tree.
    ToggleTree,
    /// Shows or hides the versions of the note.
    ToggleVersions,
    NextChange,
    PreviousChange,
    OpenSearch,
    CloseSearch,
    FindNext,
    FindPrevious,
    Replace,
    ReplaceAll,
    CopyMatches,
}

/// Checked in order, so shortcuts with Shift must come before those without.
const SHORTCUTS: [(Modifiers, Key, Command); 29] = [
    (CTRL_SHIFT, Key::S, Command::SaveAs),
    (Modifiers::COMMAND, Key::S, Command::Save),
    (Modifiers::COMMAND, Key::N, Command::New),
    (Modifiers::COMMAND, Key::T, Command::New),
    (Modifiers::COMMAND, Key::O, Command::Open),
    (CTRL_SHIFT, Key::Tab, Command::PreviousTab),
    (Modifiers::COMMAND, Key::Tab, Command::NextTab),
    (Modifiers::SHIFT, Key::F5, Command::ResetTimer),
    (Modifiers::NONE, Key::F5, Command::ToggleTimer),
    (Modifiers::NONE, Key::F11, Command::ToggleFullscreen),
    (Modifiers::NONE, Key::F12, Command::ToggleZen),
    // On some laptops, F12 does something else unless Fn is held.
    (CTRL_SHIFT, Key::Z, Command::ToggleZen),
    (Modifiers::COMMAND, Key::P, Command::LogTime),
    (Modifiers::ALT, Key::P, Command::TogglePin),
    (Modifiers::COMMAND, Key::Semicolon, Command::InsertDate),
    (Modifiers::NONE, Key::F6, Command::ToggleVersions),
    (Modifiers::SHIFT, Key::F8, Command::PreviousChange),
    (Modifiers::NONE, Key::F8, Command::NextChange),
    (Modifiers::NONE, Key::F9, Command::Calc),
    (CTRL_SHIFT, Key::C, Command::Calc),
    (
        Modifiers::ALT,
        Key::H,
        Command::ToggleSplit(Direction::Stacked),
    ),
    (
        Modifiers::ALT,
        Key::V,
        Command::ToggleSplit(Direction::SideBySide),
    ),
    (Modifiers::COMMAND, Key::E, Command::ToggleTree),
    (Modifiers::COMMAND, Key::L, Command::ToggleLineNumbers),
    (Modifiers::ALT, Key::Z, Command::ToggleWrap),
    (Modifiers::COMMAND, Key::F, Command::OpenSearch),
    (Modifiers::COMMAND, Key::H, Command::OpenSearch),
    (Modifiers::SHIFT, Key::F3, Command::FindPrevious),
    (Modifiers::NONE, Key::F3, Command::FindNext),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    SideBySide,
    Stacked,
}

/// Two documents on screen. The active one is as always `App::active`, so everything that
/// works on a document works on the pane being written in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Split {
    direction: Direction,
    /// The document in the other pane. Never the active one.
    other: u64,
    /// Whether the active document is in the second pane, on the right or below.
    second: bool,
    /// The first pane's part of the space.
    ratio: f32,
}

/// Something to say or ask before anything else.
#[derive(Clone, Debug, PartialEq)]
enum Dialog {
    CloseTab(u64),
    Quit,
    /// Another program changed the file that is being saved.
    Changed {
        id: u64,
        next: Next,
    },
    /// Text was brought back after a crash. Holds the number of documents.
    Recovered(usize),
    /// Asks for the name of `App::pasted`.
    NameImage,
    /// Asks for the name of `App::naming_version`.
    NameVersion,
    /// Asks what to put in with `App::zipping`.
    Zip,
    DeleteVersion(u32),
    /// The note's text is in no version, and another one is about to replace it.
    ContinueFrom(u32),
    Error(String),
}

/// What to do after saving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Stay,
    CloseTab,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Save,
    SaveAs,
    Discard,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// Asks for a name if there is none, and before losing another program's changes.
    Normal,
    ChoosePath,
    Overwrite,
}

/// The usual window, while a small one is pinned on top.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Unpinned {
    size: egui::Vec2,
    position: Option<egui::Pos2>,
    maximized: bool,
}

/// A tab's name while it is being edited.
struct Rename {
    id: u64,
    text: String,
    /// Set until the text box has been selected.
    focus: bool,
}

/// A time logged since the timer started.
struct Logged {
    doc: u64,
    seconds: u64,
    stamp: String,
}

pub struct App {
    docs: Vec<Document>,
    active: usize,
    split: Option<Split>,
    next_id: u64,
    next_untitled: usize,
    title: String,
    dialog: Option<Dialog>,
    rename: Option<Rename>,
    quitting: bool,
    unpinned: Option<Unpinned>,

    timer: Timer,
    /// Play a sound when a countdown ends.
    sound: bool,
    /// The document that gets a tomato when the pomodoro ends.
    pomodoro_doc: u64,
    /// Words added minus words deleted while the timer ran.
    written: i64,
    logged: Vec<Logged>,
    finder: Finder,
    /// Documents that were opened and not calculated yet.
    uncalculated: Vec<u64>,
    /// A link to follow, and the document it is in.
    clicked_link: Option<(u64, String)>,
    suggestions: Option<Suggestions>,
    pictures: Pictures,
    /// A pasted image that has no name yet.
    pasted: Option<Pasted>,
    /// Shown next to the active document. In split view, it covers the other one.
    image: Option<ImagePane>,
    /// The versions of the active note, in the same place as an image. Never both.
    versions: Option<VersionsPane>,
    naming_version: Option<NamingVersion>,
    zipping: Option<Zipping>,
    /// The image link under the mouse, while drawing.
    hovered: Option<Hovered>,
    preview: Option<Preview>,
    /// No preview until the mouse moves again.
    preview_waits: bool,
    tree: Tree,
    tree_open: bool,
    /// Moves the keyboard to the tree.
    focus_tree: bool,
    /// Words to write, or 0 for no goal.
    goal: usize,

    theme: Theme,
    applied_theme: Option<Theme>,
    font_size: f32,
    /// Name of the chosen font, or empty for the default one.
    font: String,
    /// Where that font is, to load it without reading all fonts.
    font_file: Option<PathBuf>,
    /// The font last handed to egui.
    installed_font: String,
    /// Loaded when first needed.
    system_fonts: Option<SystemFonts>,
    /// Characters per line.
    text_width: u32,
    full_width: bool,
    line_numbers: bool,
    /// Break long lines to fit, instead of scrolling sideways.
    wrap: bool,
    /// Only the text: the bars are hidden until the mouse reaches their edge.
    zen: bool,
    /// A short message on top of the text, and when it appeared.
    notice: Option<(Cow<'static, str>, Instant)>,
    appearance_open: bool,
    motion: Motion,
    motion_open: bool,
    font_filter: String,

    focus_editor: bool,
    scroll_to_end: bool,
    scroll_to_cursor: bool,
    /// Puts the cursor in the middle.
    scroll_to_change: bool,
    /// Movement of the text by the mouse wheel.
    glide: Glide,
    /// The same in the other pane.
    other_glide: Glide,
    cursor: Cursor,
    /// Whether the last scrolling came from a wheel with steps, not a touchpad.
    wheel_steps: bool,

    search: Search,
    search_open: bool,
    focus_search: bool,
    scroll_to_match: bool,
    /// When matches were last copied, to confirm it on the button.
    copied_at: Option<Instant>,

    recovery: Option<Recovery>,
    /// The unsaved documents in the recovery copy, with their revisions.
    recovery_holds: Vec<(u64, u64)>,
    recovery_written: Option<Instant>,
}

impl App {
    pub fn new(
        files: Vec<PathBuf>,
        storage: Option<&dyn eframe::Storage>,
        recovery_dir: Option<&Path>,
    ) -> Self {
        let stored = |key| storage.and_then(|s| s.get_string(key));
        let mut app = Self {
            docs: Vec::new(),
            active: 0,
            split: None,
            next_id: 0,
            next_untitled: 1,
            title: String::new(),
            dialog: None,
            rename: None,
            quitting: false,
            unpinned: None,

            timer: Timer::default(),
            sound: stored(key::SOUND).is_none_or(|s| s == "true"),
            pomodoro_doc: 0,
            written: 0,
            logged: Vec::new(),
            finder: Finder::default(),
            uncalculated: Vec::new(),
            clicked_link: None,
            suggestions: None,
            pictures: Pictures::default(),
            pasted: None,
            image: None,
            versions: None,
            naming_version: None,
            zipping: None,
            hovered: None,
            preview: None,
            preview_waits: false,
            tree: Tree::default(),
            tree_open: false,
            focus_tree: false,
            goal: stored(key::GOAL)
                .and_then(|s| s.parse().ok())
                .map_or(0, |goal: usize| goal.min(MAX_GOAL)),

            theme: stored(key::THEME)
                .and_then(|name| Theme::from_name(&name))
                .unwrap_or_default(),
            applied_theme: None,
            font_size: stored(key::FONT_SIZE)
                .and_then(|s| s.parse().ok())
                .filter(|size| FONT_SIZES.contains(size))
                .unwrap_or(18.0),
            font: stored(key::FONT).unwrap_or_default(),
            font_file: stored(key::FONT_FILE)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            installed_font: String::new(),
            system_fonts: None,
            text_width: stored(key::TEXT_WIDTH)
                .and_then(|s| s.parse().ok())
                .filter(|width| TEXT_WIDTHS.contains(width))
                .unwrap_or(75),
            full_width: stored(key::FULL_WIDTH).is_some_and(|s| s == "true"),
            line_numbers: stored(key::LINE_NUMBERS).is_some_and(|s| s == "true"),
            wrap: stored(key::WRAP).is_none_or(|s| s == "true"),
            zen: false,
            notice: None,
            appearance_open: false,
            motion: stored(key::MOTION).map_or_else(Motion::default, |s| Motion::load(&s)),
            motion_open: false,
            font_filter: String::new(),

            focus_editor: true,
            scroll_to_end: false,
            scroll_to_cursor: false,
            scroll_to_change: false,
            glide: Glide::default(),
            other_glide: Glide::default(),
            cursor: Cursor::default(),
            wheel_steps: false,

            search: Search::default(),
            search_open: false,
            focus_search: false,
            scroll_to_match: false,
            copied_at: None,

            recovery: None,
            recovery_holds: Vec::new(),
            recovery_written: None,
        };
        app.new_tab();
        for file in files {
            app.open_path(&file);
        }
        if let Some(dir) = recovery_dir {
            match Recovery::start(dir) {
                Ok((recovery, left_behind)) => {
                    app.recovery = Some(recovery);
                    app.bring_back(left_behind);
                }
                Err(e) => app.recovery_failed(&e),
            }
        }
        app
    }

    /// Opens unsaved text from an app that did not close properly.
    fn bring_back(&mut self, left_behind: Vec<LeftBehind>) {
        let mut count = 0;
        for unsaved in left_behind.iter().flat_map(|left| &left.unsaved) {
            let id = self.take_id();
            let doc = Document::recovered(id, self.next_untitled, unsaved.clone());
            if !doc.is_dirty() {
                continue; // It was saved after all.
            }
            if doc.path.is_none() {
                self.next_untitled += 1;
            }
            self.uncalculated.push(id);
            self.add(doc);
            count += 1;
        }
        // The old copies may only go once there is a new one.
        if self.write_recovery() {
            for left in left_behind {
                left.remove();
            }
        }
        if count > 0 {
            self.dialog = Some(Dialog::Recovered(count));
        }
    }

    fn write_recovery(&mut self) -> bool {
        let Some(recovery) = &self.recovery else {
            return false;
        };
        let dirty = || self.docs.iter().filter(|d| d.is_dirty());
        let unsaved: Vec<_> = dirty().map(Document::to_unsaved).collect();
        let holds = dirty().map(|d| (d.id, d.revision())).collect();
        match recovery.write(&unsaved) {
            Ok(()) => {
                self.recovery_holds = holds;
                true
            }
            Err(e) => {
                self.recovery_failed(&e);
                false
            }
        }
    }

    fn recovery_failed(&mut self, e: &std::io::Error) {
        self.recovery = None;
        self.dialog = Some(Dialog::Error(format!(
            "Unsaved text can't be protected against a crash this time, so save often.\n{e}"
        )));
    }

    /// Copies unsaved text to a safe place if it changed, but not too often.
    fn update_recovery(&mut self, ctx: &egui::Context, now: Instant) {
        if self.recovery.is_none() {
            return;
        }
        let dirty = self.docs.iter().filter(|d| d.is_dirty());
        if dirty
            .map(|d| (d.id, d.revision()))
            .eq(self.recovery_holds.iter().copied())
        {
            return;
        }
        let wait = self.recovery_written.map_or(Duration::ZERO, |last| {
            (last + RECOVERY_INTERVAL).saturating_duration_since(now)
        });
        if wait.is_zero() {
            self.recovery_written = Some(now);
            self.write_recovery();
        } else {
            ctx.request_repaint_after(wait);
        }
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Makes a document the active one. If it is in the other pane, that pane becomes the
    /// active one. If not, it takes the place of the document that was active.
    fn select(&mut self, index: usize) {
        if let Some(split) = &mut self.split
            && split.other == self.docs[index].id
        {
            split.other = self.docs[self.active].id;
            // A side pane stays where it is, and the documents change places behind it.
            if self.image.is_none() && self.versions.is_none() {
                split.second = !split.second;
                std::mem::swap(&mut self.glide, &mut self.other_glide);
            }
        }
        self.active = index;
        self.glide.stop();
        self.focus_editor = true;
    }

    fn new_tab(&mut self) {
        let id = self.take_id();
        self.docs.push(Document::untitled(id, self.next_untitled));
        self.next_untitled += 1;
        self.select(self.docs.len() - 1);
    }

    /// Adds a tab, or uses the current one if it is still empty and unused.
    fn add(&mut self, doc: Document) {
        if self.docs[self.active].is_pristine() {
            self.docs[self.active] = doc;
            self.focus_editor = true;
        } else {
            self.docs.push(doc);
            self.select(self.docs.len() - 1);
        }
    }

    /// The tab that has this file open.
    fn tab_of(&self, path: &Path) -> Option<usize> {
        tab_with(&self.docs, path)
    }

    fn open_path(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        if let Some(i) = self.tab_of(&path) {
            self.select(i);
            return;
        }
        let id = self.take_id();
        match Document::open(id, &path) {
            Ok(doc) => {
                self.uncalculated.push(id);
                self.add(doc);
            }
            Err(e) => {
                self.dialog = Some(Dialog::Error(format!(
                    "Could not open {}:\n{e}",
                    path.display()
                )));
            }
        }
    }

    /// Returns false if the document was not saved: cancelled, failed, or first has to ask.
    /// `next` is what the caller does afterwards, in case the user says yes.
    fn save(&mut self, index: usize, how: How, next: Next, frame: Option<&eframe::Frame>) -> bool {
        let doc = &self.docs[index];
        let path = match &doc.path {
            Some(path) if how != How::ChoosePath => {
                if how == How::Normal && doc.changed_on_disk() {
                    self.dialog = Some(Dialog::Changed { id: doc.id, next });
                    return false;
                }
                path.clone()
            }
            current => {
                let mut dialog = file_dialog(frame).set_file_name(doc.name());
                if let Some(dir) = current.as_deref().and_then(Path::parent) {
                    dialog = dialog.set_directory(dir);
                }
                match dialog.save_file() {
                    Some(path) => path,
                    None => return false,
                }
            }
        };
        self.save_to(index, &path)
    }

    fn save_to(&mut self, index: usize, path: &Path) -> bool {
        if self.tab_of(path).is_some_and(|i| i != index) {
            self.dialog = Some(Dialog::Error(format!(
                "{} is open in another tab. Close that tab first, or choose another name.",
                path.display()
            )));
            return false;
        }
        if let Err(e) = self.docs[index].save_to(path) {
            self.dialog = Some(Dialog::Error(format!(
                "Could not save {}:\n{e}",
                path.display()
            )));
            return false;
        }
        self.tree.refresh();
        true
    }

    fn close_tab(&mut self, id: u64) {
        let Some(index) = self.docs.iter().position(|d| d.id == id) else {
            return;
        };
        let was_active = index == self.active;
        self.docs.remove(index);
        if self.docs.is_empty() {
            self.split = None;
            self.new_tab();
            return;
        }
        if index < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.docs.len() - 1);
        if let Some(split) = &mut self.split {
            // Another document takes the place of the closed one, if there is one that is
            // not on screen yet.
            if was_active && self.docs[self.active].id == split.other {
                match neighbour(&self.docs, self.active) {
                    Some(next) => self.active = next,
                    None => self.split = None,
                }
            } else if split.other == id {
                match neighbour(&self.docs, self.active) {
                    Some(next) => {
                        split.other = self.docs[next].id;
                        self.other_glide.stop();
                    }
                    None => self.split = None,
                }
            }
        }
        self.glide.stop();
        self.focus_editor = true;
    }

    fn toggle_split(&mut self, direction: Direction) {
        if self.has_side_pane()
            && let Some(layout) = self.layout_mut()
        {
            // The same for a side pane: it moves, or closes.
            if layout.direction == direction {
                self.close_side_pane();
            } else {
                layout.direction = direction;
            }
            return;
        }
        match &mut self.split {
            Some(split) if split.direction == direction => self.split = None,
            Some(split) => split.direction = direction,
            None => {
                let other = match neighbour(&self.docs, self.active) {
                    Some(index) => self.docs[index].id,
                    None => {
                        let id = self.take_id();
                        self.docs.push(Document::untitled(id, self.next_untitled));
                        self.next_untitled += 1;
                        id
                    }
                };
                self.other_glide.stop();
                self.split = Some(Split {
                    direction,
                    other,
                    second: false,
                    ratio: 0.5,
                });
            }
        }
        self.focus_editor = true;
    }

    /// Where the document of the other pane is, if there are two panes.
    fn other_index(&self) -> Option<usize> {
        let other = self.split?.other;
        self.docs.iter().position(|d| d.id == other)
    }

    fn run(
        &mut self,
        command: Command,
        ctx: &egui::Context,
        now: Instant,
        frame: Option<&eframe::Frame>,
    ) {
        let count = self.docs.len();
        match command {
            Command::New => self.new_tab(),
            Command::Open => {
                for path in file_dialog(frame).pick_files().unwrap_or_default() {
                    self.open_path(&path);
                }
            }
            Command::Save => {
                self.save(self.active, How::Normal, Next::Stay, frame);
            }
            Command::SaveAs => {
                self.save(self.active, How::ChoosePath, Next::Stay, frame);
            }
            Command::CloseTab(id) => {
                if self.docs.iter().any(|d| d.id == id && d.is_dirty()) {
                    self.dialog = Some(Dialog::CloseTab(id));
                } else {
                    self.close_tab(id);
                }
            }
            // With two panes, this switches between them. Ctrl+Shift+Tab still goes through all
            // tabs.
            Command::NextTab => {
                let next = (self.active + 1) % count;
                self.select(self.other_index().unwrap_or(next));
            }
            Command::PreviousTab => self.select((self.active + count - 1) % count),
            Command::ToggleTimer => {
                if !self.timer.is_running() && !self.timer.is_paused() {
                    self.written = 0;
                    self.logged.clear();
                }
                self.timer.toggle(now);
            }
            Command::ResetTimer => {
                self.written = 0;
                self.timer.reset();
            }
            Command::StartPomodoro => {
                self.written = 0;
                self.logged.clear();
                self.timer.start_pomodoro(now);
                self.pomodoro_doc = self.docs[self.active].id;
                self.focus_editor = true;
            }
            Command::LogTime => self.log_time(ctx, now),
            Command::InsertDate => self.insert(ctx, &today()),
            Command::Calc => self.calculate_active(ctx, now),
            Command::ClearResults => {
                let edits = calc::clear(&self.docs[self.active].text);
                self.apply_edits(ctx, self.active, &edits);
                self.focus_editor = true;
                let notice = match edits.len() {
                    0 => "Calc: no results to clear".to_owned(),
                    count => format!("Calc: {} cleared", counted(count, "result")),
                };
                self.notice = Some((notice.into(), now));
            }
            Command::Zip => self.ask_to_zip(now),
            Command::Rename => {
                let doc = &self.docs[self.active];
                self.rename = Some(Rename {
                    id: doc.id,
                    text: doc.name(),
                    focus: true,
                });
            }
            Command::ToggleFullscreen => {
                let on = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!on));
            }
            Command::ToggleZen => {
                self.zen = !self.zen;
                self.notice = self
                    .zen
                    .then_some(("Press F12 or Esc to leave".into(), now));
                self.focus_editor = true;
            }
            Command::TogglePin => self.toggle_pin(ctx, now),
            Command::ToggleLineNumbers => self.line_numbers = !self.line_numbers,
            Command::ToggleWrap => {
                self.wrap = !self.wrap;
                self.scroll_to_cursor = true;
            }
            Command::ToggleSplit(direction) => self.toggle_split(direction),
            Command::ToggleTree if self.zen => {
                self.notice = Some(("There is no file tree in zen mode".into(), now));
            }
            Command::ToggleTree => {
                self.tree_open = !self.tree_open;
                self.focus_tree = self.tree_open;
                self.focus_editor = !self.tree_open;
                self.tree.forget();
            }
            Command::ToggleVersions => self.toggle_versions(now),
            Command::NextChange => self.go_to_change(ctx, true, now),
            Command::PreviousChange => self.go_to_change(ctx, false, now),
            Command::OpenSearch if self.search_open && !self.other_text_selected(ctx) => {
                self.search_open = false;
                self.focus_editor = true;
            }
            Command::OpenSearch => self.open_search(ctx),
            Command::CloseSearch => {
                self.search_open = false;
                self.focus_editor = true;
            }
            Command::FindNext | Command::FindPrevious => {
                if self.search_open {
                    self.find(ctx, command == Command::FindNext);
                } else {
                    self.open_search(ctx);
                }
            }
            Command::CopyMatches => {
                let text = self.search.matched_text(&self.docs[self.active].text);
                if !text.is_empty() {
                    ctx.copy_text(text);
                    self.copied_at = Some(now);
                }
            }
            Command::Replace => self.replace(ctx),
            Command::ReplaceAll => {
                let doc = &mut self.docs[self.active];
                if let Some(text) = self.search.replace_all(&doc.text) {
                    edit(ctx, doc, |doc, cursor| {
                        doc.text = text;
                        cursor
                    });
                }
            }
        }
    }

    /// What to log: the timer's time and how long it is since the last log in this document,
    /// or the clock's time if the timer is not in use.
    fn time_to_log(&mut self, now: Instant) -> String {
        if !self.timer.is_running() && !self.timer.is_paused() && !self.timer.is_finished() {
            return format!("[{}]", clock());
        }
        let doc = &self.docs[self.active];
        let stamp = format!("[{}]", self.timer.display(now));
        let seconds = self.timer.elapsed(now).as_secs();
        // Skips logs that were undone or deleted.
        let last = self.logged.iter().rev();
        let last = last
            .filter(|log| log.doc == doc.id)
            .find(|log| doc.text.contains(&log.stamp));
        let gap = last.map_or(0, |log| seconds.saturating_sub(log.seconds));
        let line = if gap > 0 {
            format!("{stamp} {}", format_gap(gap))
        } else {
            stamp.clone()
        };
        self.logged.push(Logged {
            doc: doc.id,
            seconds,
            stamp,
        });
        line
    }

    /// Gives the document the name that was typed.
    fn finish_rename(&mut self) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        self.tree.refresh();
        let Some(doc) = self.docs.iter_mut().find(|d| d.id == rename.id) else {
            return;
        };
        let old = doc.path.clone();
        if let Err(e) = doc.rename(&rename.text) {
            self.dialog = Some(Dialog::Error(format!(
                "Could not rename {}:\n{e}",
                doc.name()
            )));
        } else if let (Some(old), Some(new)) = (old, &doc.path)
            && let Err(e) = versions::note_renamed(&old, new)
        {
            self.dialog = Some(Dialog::Error(format!(
                "The note was renamed, but its versions still have the old name:\n{e}"
            )));
        }
    }

    /// Writes the time on a new line at the end of the text.
    fn log_time(&mut self, ctx: &egui::Context, now: Instant) {
        let line = self.time_to_log(now);
        edit(ctx, &mut self.docs[self.active], |doc, cursor| {
            let was_at_end = cursor.primary == cursor_at(&doc.text, doc.text.len());
            doc.append_line(&line);
            // Keep writing below the new line, but don't move someone editing further up.
            if was_at_end {
                self.scroll_to_end = true;
                CCursorRange::one(cursor_at(&doc.text, doc.text.len()))
            } else {
                cursor
            }
        });
        self.focus_editor = true;
    }

    /// Writes at the cursor of the active document, or over what is selected.
    fn insert(&mut self, ctx: &egui::Context, new: &str) {
        edit(ctx, &mut self.docs[self.active], |doc, cursor| {
            let [a, b] = [cursor.primary, cursor.secondary].map(|c| byte_offset(&doc.text, c));
            let start = a.min(b);
            doc.text.replace_range(start..a.max(b), new);
            CCursorRange::one(cursor_at(&doc.text, start + new.len()))
        });
        self.scroll_to_cursor = true;
        self.focus_editor = true;
    }

    /// Makes changes as one undo step. The cursor stays at the same place in the text.
    fn apply_edits(&mut self, ctx: &egui::Context, index: usize, edits: &[calc::Edit]) {
        if edits.is_empty() {
            return;
        }
        let doc = &mut self.docs[index];
        // It may not have been on screen yet.
        prepare_editor(ctx, editor_id(doc));
        edit(ctx, doc, |doc, mut cursor| {
            let text = calc::apply(&doc.text, edits);
            for end in [&mut cursor.primary, &mut cursor.secondary] {
                let at = calc::moved(byte_offset(&doc.text, *end), edits);
                end.index = cursor_at(&text, at).index;
            }
            doc.text = text;
            cursor
        });
    }

    /// The notes whose values a document needs, directly or through others.
    fn notes_for_calc(&mut self, index: usize) -> Vec<PathBuf> {
        let own = self.docs[index].path.clone();
        let (_, paths) = self.outcome_of(index);
        paths
            .into_iter()
            .filter(|p| Some(p) != own.as_ref())
            .collect()
    }

    /// Calculates a document and writes the results into it. Returns what was done and whether
    /// anything changed, or all errors, in which case nothing is written.
    fn calculate(
        &mut self,
        ctx: &egui::Context,
        index: usize,
    ) -> Result<(calc::Outcome, bool), Vec<String>> {
        let outcome = self.outcome_of(index).0?;
        self.apply_edits(ctx, index, &outcome.edits);
        let changed = !outcome.edits.is_empty();
        Ok((outcome, changed))
    }

    /// Calculates a document without changing it. Also returns all files that were used.
    fn outcome_of(&mut self, index: usize) -> (Result<calc::Outcome, Vec<String>>, Vec<PathBuf>) {
        let doc = &self.docs[index];
        if !calc::is_needed(&doc.text) {
            return (Ok(calc::Outcome::default()), Vec::new());
        }
        // The same note always gets the same key, however it is linked to.
        let key_of = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let key = match &doc.path {
            Some(path) => key_of(path),
            None => PathBuf::from(doc.name()),
        };
        let mut paths = HashMap::from([(key.clone(), doc.path.clone())]);
        let (docs, finder) = (&self.docs, &mut self.finder);
        let mut fetch = |from: &Path, link: &str| {
            let from = paths.get(from).and_then(Option::as_deref);
            let path = finder.find(from, link).map_err(|e| e.to_string())?;
            let text = match tab_with(docs, &path) {
                Some(tab) => docs[tab].text.clone(),
                None => read_text(&path)
                    .map_err(|e| format!("could not read note \"{}\": {e}", links::target(link)))?,
            };
            let key = key_of(&path);
            paths.insert(key.clone(), Some(path));
            Ok((key, text))
        };
        let outcome = calc::calculate(&key, &doc.text, &mut fetch);
        (outcome, paths.into_values().flatten().collect())
    }

    fn calculate_active(&mut self, ctx: &egui::Context, now: Instant) {
        self.focus_editor = true;
        self.finder.begin();
        match self.calculate(ctx, self.active) {
            Ok((outcome, changed)) => {
                let mut notice = match outcome.values {
                    _ if !changed => "Calc: up to date".to_owned(),
                    0 => "Calc: old results removed".to_owned(),
                    values => format!("Calc: {} updated", counted(values, "value")),
                };
                if outcome.warnings > 0 {
                    notice += &format!(", {}", counted(outcome.warnings, "warning"));
                }
                if !outcome.undefined.is_empty() {
                    notice += &format!(". {}", not_defined(&outcome.undefined));
                }
                self.notice = Some((notice.into(), now));
            }
            Err(errors) => self.dialog = Some(Dialog::Error(errors.join("\n"))),
        }
    }

    /// Calculates the documents that were just opened. This has to wait until there is a
    /// context, which there isn't yet when the app starts.
    fn calculate_opened(&mut self, ctx: &egui::Context, now: Instant) {
        if self.uncalculated.is_empty() {
            return;
        }
        self.finder.begin();
        for id in std::mem::take(&mut self.uncalculated) {
            let Some(index) = self.docs.iter().position(|d| d.id == id) else {
                continue;
            };
            let result = self.calculate(ctx, index);
            if let Ok((outcome, _)) = &result
                && !outcome.undefined.is_empty()
            {
                let (name, names) = (self.docs[index].name(), not_defined(&outcome.undefined));
                self.notice = Some((format!("Calc in {name}: {names}").into(), now));
            }
            if let Err(errors) = result {
                let errors = counted(errors.len(), "error");
                let notice = if index == self.active {
                    format!("Calc: {errors}. Press F9 for details.")
                } else {
                    // F9 works on the active document.
                    let name = self.docs[index].name();
                    format!("Calc: {errors} in {name}. Press F9 there for details.")
                };
                self.notice = Some((notice.into(), now));
            }
        }
    }

    /// Opens the note a link leads to, or goes to its tab.
    fn follow(&mut self, id: u64, link: &str, now: Instant) {
        if image::is_image(link) {
            self.open_image(id, link, now);
            return;
        }
        // Without a name, it is a heading in the same note.
        let doc = self.docs.iter().find(|d| d.id == id);
        let Some(doc) = doc.filter(|_| !links::target(link).is_empty()) else {
            return;
        };
        self.finder.begin();
        match self.finder.find(doc.path.as_deref(), link) {
            Ok(path) => self.open_path(&path),
            Err(e @ LinkError::Several(..)) => {
                self.dialog = Some(Dialog::Error(capitalized(&e.to_string())));
            }
            Err(e) => self.notice = Some((capitalized(&e.to_string()).into(), now)),
        }
    }

    /// Marks a finished pomodoro in the document it was started in.
    fn add_tomato(&mut self, ctx: &egui::Context) {
        let doc = self.docs.iter().position(|d| d.id == self.pomodoro_doc);
        let doc = &mut self.docs[doc.unwrap_or(self.active)];
        // The cursor stays, as this can happen in the middle of a word.
        edit(ctx, doc, |doc, cursor| {
            doc.append_tomato();
            cursor
        });
    }

    /// Byte range of the text selected in the editor. Empty if nothing is.
    fn selection(&self, ctx: &egui::Context) -> Option<std::ops::Range<usize>> {
        let doc = &self.docs[self.active];
        let range = TextEditState::load(ctx, editor_id(doc))?
            .cursor
            .char_range()?;
        let [start, end] = range.sorted_cursors().map(|c| byte_offset(&doc.text, c));
        Some(start..end)
    }

    fn selected_words(&self, ctx: &egui::Context) -> usize {
        self.selection(ctx)
            .filter(|range| !range.is_empty())
            .map_or(0, |range| self.docs[self.active].words_in(range))
    }

    /// Words per minute since the timer started, once there is something to measure.
    fn speed(&self, now: Instant) -> Option<u64> {
        let elapsed = self.timer.elapsed(now);
        (elapsed >= SPEED_AFTER).then(|| {
            let words = self.written.max(0) as f64;
            (words * 60.0 / elapsed.as_secs_f64()).round() as u64
        })
    }

    /// Pins the window: small, and above all other windows. Or puts it back as it was.
    fn toggle_pin(&mut self, ctx: &egui::Context, now: Instant) {
        let send = |command| ctx.send_viewport_cmd(command);
        if let Some(usual) = self.unpinned.take() {
            send(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            send(ViewportCommand::InnerSize(usual.size));
            send(ViewportCommand::MinInnerSize(MIN_SIZE.into()));
            if let Some(position) = usual.position {
                send(ViewportCommand::OuterPosition(position));
            }
            if usual.maximized {
                send(ViewportCommand::Maximized(true));
            }
            return;
        }
        let window = ctx.input(|i| i.viewport().clone());
        if window.fullscreen == Some(true) {
            self.notice = Some(("Leave full screen to pin the window".into(), now));
            return;
        }
        let usual = Unpinned {
            size: ctx.content_rect().size(),
            position: window.outer_rect.map(|r| r.min),
            maximized: window.maximized == Some(true),
        };
        self.unpinned = Some(usual);
        if usual.maximized {
            send(ViewportCommand::Maximized(false));
        }
        send(ViewportCommand::MinInnerSize(PINNED_MIN_SIZE.into()));
        send(ViewportCommand::InnerSize(PINNED_SIZE.into()));
        if let Some(position) = usual.position {
            // The top right corner stays where it is.
            let right = egui::vec2((usual.size.x - PINNED_SIZE[0]).max(0.0), 0.0);
            send(ViewportCommand::OuterPosition(position + right));
        }
        send(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
    }

    /// Whether text other than the current match is selected in the note being written in.
    fn other_text_selected(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.has_focus(editor_id(&self.docs[self.active])))
            && self.selection(ctx).is_some_and(|range| {
                !range.is_empty() && self.search.current_match() != Some(range)
            })
    }

    /// Opens the search bar, looking for the selected text if there is any.
    fn open_search(&mut self, ctx: &egui::Context) {
        let editing = ctx.memory(|m| m.has_focus(editor_id(&self.docs[self.active])));
        if (editing || !self.search_open)
            && let Some(range) = self.selection(ctx)
        {
            let text = &self.docs[self.active].text;
            let selected = &text[range.clone()];
            if !selected.is_empty() && !selected.contains('\n') {
                selected.clone_into(&mut self.search.query);
            }
            self.search.refresh(text);
            self.search.set_anchor(range.start);
        }
        self.search_open = true;
        self.focus_search = true;
        self.scroll_to_match = true;
    }

    fn find(&mut self, ctx: &egui::Context, forward: bool) {
        self.search.refresh(&self.docs[self.active].text);
        self.search.step(forward);
        self.select_match(ctx);
    }

    /// Selects the current match, so closing the search bar leaves the cursor there.
    fn select_match(&mut self, ctx: &egui::Context) {
        let doc = &self.docs[self.active];
        let id = editor_id(doc);
        if let Some(found) = self.search.current_match() {
            let mut state = TextEditState::load(ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                cursor_at(&doc.text, found.start),
                cursor_at(&doc.text, found.end),
            )));
            state.store(ctx, id);
            self.scroll_to_match = true;
        }
    }

    /// Replaces the current match and moves on to the next.
    fn replace(&mut self, ctx: &egui::Context) {
        let doc = &mut self.docs[self.active];
        let Some((text, end)) = self.search.replace_current(&doc.text) else {
            return;
        };
        edit(ctx, doc, |doc, _| {
            doc.text = text;
            CCursorRange::one(cursor_at(&doc.text, end))
        });
        self.search.refresh(&doc.text);
        self.search.set_anchor(end);
        self.select_match(ctx);
    }

    fn answer(
        &mut self,
        dialog: Dialog,
        answer: Answer,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        self.dialog = None;
        self.focus_editor = true;
        if answer == Answer::Cancel {
            return;
        }
        let index_of = |app: &Self, id| app.docs.iter().position(|d| d.id == id);
        match dialog {
            Dialog::Error(_) | Dialog::Recovered(_) => {}
            Dialog::NameImage | Dialog::NameVersion | Dialog::Zip => {}
            Dialog::DeleteVersion(id) => self.delete_version(id),
            Dialog::ContinueFrom(id) => self.answer_continue(ctx, id, answer == Answer::Save),
            Dialog::CloseTab(id) => {
                let done = answer == Answer::Discard
                    || index_of(self, id)
                        .is_some_and(|i| self.save(i, How::Normal, Next::CloseTab, frame));
                if done {
                    self.close_tab(id);
                }
            }
            Dialog::Changed { id, next } => {
                let how = if answer == Answer::SaveAs {
                    How::ChoosePath
                } else {
                    How::Overwrite
                };
                if index_of(self, id).is_some_and(|i| self.save(i, how, next, frame)) {
                    match next {
                        Next::Stay => {}
                        Next::CloseTab => self.close_tab(id),
                        // Goes on with the other documents.
                        Next::Quit => self.answer(Dialog::Quit, Answer::Save, ctx, frame),
                    }
                }
            }
            Dialog::Quit => {
                let done = answer == Answer::Discard
                    || (0..self.docs.len()).all(|i| {
                        !self.docs[i].is_dirty() || self.save(i, How::Normal, Next::Quit, frame)
                    });
                if done {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    /// Runs even when the window is minimized.
    fn update(&mut self, ctx: &egui::Context, now: Instant) {
        if self.applied_theme != Some(self.theme) {
            if self.applied_theme.is_none() {
                fonts::install_base(ctx);
            }
            self.theme.apply(ctx);
            self.applied_theme = Some(self.theme);
        }
        self.calculate_opened(ctx, now);
        if self.timer.tick(now) {
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Critical,
            ));
            if self.timer.is_pomodoro() {
                self.add_tomato(ctx);
            }
            if self.zen {
                // The timer is hidden.
                self.notice = Some(("Time's up!".into(), now));
            }
            if self.sound {
                sys::beep();
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && self.docs.iter().any(Document::is_dirty)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Quit);
        } else if ctx.input(|i| i.viewport().close_requested()) && self.unpinned.is_some() {
            // The window's size is remembered when it closes, so it gets its usual one first.
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.toggle_pin(ctx, now);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        let title = format!("{} - Tempo Write", tab_label(&self.docs[self.active]));
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }

        // Wake up often enough for the timer, or else once a minute for the clock.
        ctx.request_repaint_after(if self.timer.is_running() {
            Duration::from_millis(200)
        } else {
            Duration::from_secs(u64::from(60 - chrono::Local::now().second().min(59)))
        });
        self.update_recovery(ctx, now);
    }

    /// The chosen font, or the default one if it is not available.
    fn editor_font(&mut self, ctx: &egui::Context) -> FontId {
        if self.font != self.installed_font {
            if self.font.is_empty() {
                fonts::install_base(ctx);
                self.font_file = None;
            } else {
                let known = self.font_file.take();
                self.font_file = known
                    .and_then(|file| SystemFonts::load_file(&file).install(ctx, &self.font))
                    .or_else(|| {
                        self.system_fonts
                            .get_or_insert_with(SystemFonts::load)
                            .install(ctx, &self.font)
                    });
                if self.font_file.is_none() {
                    self.font.clear();
                }
            }
            self.installed_font.clone_from(&self.font);
            ctx.request_repaint();
        }
        fonts::editor(ctx, &self.font, self.font_size.round())
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let font_file = self.font_file.as_deref().and_then(Path::to_str);
        storage.set_string(key::FONT, self.font.clone());
        storage.set_string(key::FONT_FILE, font_file.unwrap_or_default().to_owned());
        storage.set_string(key::FONT_SIZE, self.font_size.to_string());
        storage.set_string(key::THEME, self.theme.name().to_owned());
        storage.set_string(key::TEXT_WIDTH, self.text_width.to_string());
        storage.set_string(key::FULL_WIDTH, self.full_width.to_string());
        storage.set_string(key::LINE_NUMBERS, self.line_numbers.to_string());
        storage.set_string(key::WRAP, self.wrap.to_string());
        storage.set_string(key::MOTION, self.motion.save());
        storage.set_string(key::GOAL, self.goal.to_string());
        storage.set_string(key::SOUND, self.sound.to_string());
    }

    /// Only our own settings and the window position are kept between runs.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(recovery) = self.recovery.take() {
            recovery.finish();
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update(ctx, Instant::now());
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.show(ui, Instant::now(), Some(frame));
    }
}

fn tab_with(docs: &[Document], path: &Path) -> Option<usize> {
    docs.iter()
        .position(|d| d.path.as_deref().is_some_and(|p| same_file(p, path)))
}

/// "1 error" or "2 errors".
fn counted(count: usize, name: &str) -> String {
    format!("{count} {name}{}", if count == 1 { "" } else { "s" })
}

/// For the start of a sentence.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(chars).collect()
}

/// Changes a document from outside the editor, as an undo step of its own.
/// `change` gets the cursor and returns where it should go.
fn edit(
    ctx: &egui::Context,
    doc: &mut Document,
    change: impl FnOnce(&mut Document, CCursorRange) -> CCursorRange,
) {
    let id = editor_id(doc);
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let cursor = state
        .cursor
        .char_range()
        .unwrap_or_else(|| CCursorRange::one(cursor_at(&doc.text, doc.text.len())));
    let mut undoer = state.undoer();
    undoer.add_undo(&(cursor, doc.text.clone()));
    let cursor = change(doc, cursor);
    doc.text_changed();
    undoer.add_undo(&(cursor, doc.text.clone()));
    state.set_undoer(undoer);
    state.cursor.set_char_range(Some(cursor));
    state.store(ctx, id);
}

/// Prepares the editor of a new tab. By default, egui starts at the end of the text, and undoes
/// up to 30 seconds of steady typing at once. This makes it the start, and a few words.
fn prepare_editor(ctx: &egui::Context, id: Id) {
    if TextEditState::load(ctx, id).is_none() {
        let mut state = TextEditState::default();
        state.set_undoer(Undoer::with_settings(Settings {
            max_undos: 300,
            stable_time: 0.5,
            auto_save_interval: 2.0,
        }));
        let start = CCursorRange::one(CCursor::default());
        state.cursor.set_char_range(Some(start));
        state.store(ctx, id);
    }
}

/// egui counts characters, but strings are indexed by bytes.
fn cursor_at(text: &str, byte: usize) -> CCursor {
    CCursor::new(text[..byte].chars().count())
}

fn byte_offset(text: &str, cursor: CCursor) -> usize {
    text.char_indices()
        .nth(cursor.index.0)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The next tab, or else the previous one.
fn neighbour(docs: &[Document], index: usize) -> Option<usize> {
    if index + 1 < docs.len() {
        Some(index + 1)
    } else {
        index.checked_sub(1)
    }
}

fn editor_id(doc: &Document) -> Id {
    Id::unique(("editor", doc.id))
}

/// The time of day, as shown in the status bar.
fn clock() -> String {
    chrono::Local::now().format("%-I:%M %p").to_string()
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Says which names Calc took as 0, so that a typing mistake doesn't stay hidden.
fn not_defined(names: &[String]) -> String {
    const MAX_NAMES: usize = 3;
    let shown = names[..names.len().min(MAX_NAMES)].join(", ");
    match names.len().saturating_sub(MAX_NAMES) {
        0 => format!("Not defined, so 0: {shown}"),
        more => format!("Not defined, so 0: {shown} and {more} more"),
    }
}

fn tab_label(doc: &Document) -> String {
    format!("{}{}", doc.name(), if doc.is_dirty() { "*" } else { "" })
}

fn file_dialog(frame: Option<&eframe::Frame>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new()
        .add_filter("Text files", &["md", "txt"])
        .add_filter("All files", &["*"]);
    match frame {
        Some(frame) => dialog.set_parent(frame),
        None => dialog,
    }
}
