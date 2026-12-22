# TempoWriter - Product Requirements Document

| | |
|---|---|
| Version | 0.8.0 |
| Date | 2026-12-22 |
| Platform | Windows 10/11, 64-bit (tested on Windows 11) |
| Program file | `TempoWriter.exe` (single file, no installer) |
| Internet | Not required |
| License | MIT |
| Status | All features below are built, unless listed under "Not included" |

## 1. Purpose

A simple text editor with a live word count, writing timer, split view and zen mode.

It was made to practice writing for qualification exams such as IELTS and GRE. These tests give a fixed time, and IELTS also sets a minimum number of words. Ordinary editors show neither the time nor the count while you write, and they correct mistakes that the exam won't. TempoWriter keeps both in view and never checks spelling or grammar.

## 2. Who it is for

Mainly people practicing for a timed writing exam. It also suits anyone who writes in timed sessions, or drafts from an outline.

| Situation | How the app helps |
|---|---|
| Practice under exam conditions | Count down from the task's time, with a word goal. For example, IELTS Task 2 suggests 40 minutes and asks for at least 250 words |
| Find out how long a piece takes | Count up, with or without a set end |
| Track progress | Log the time after the plan, the draft and the review. The times stay in the text |
| Draft from an outline | Split view, with the outline beside the draft |
| Revise a draft | Find and replace with plain text, wildcards or regular expressions |
| Stay focused | Zen mode, or a 25-minute pomodoro |

## 3. Goals

- Keep the word count and timer in view while writing.
- Start, pause, reset and log the timer without leaving the keyboard.
- Work without an internet connection, an account or an installation.
- Start fast.
- Never lose text without asking first, even after a crash.
- Leave mistakes to the writer: no spelling, grammar or autocorrect functions.

## 4. Features

### 4.1 Timer
- Start, Pause, Resume and Reset, in the status bar.
- **Count down** from a set time. When it is over, the app shows "Time's up!", flashes the taskbar button and plays a sound. The sound can be turned off.
- **Count up** from zero, until stopped or until a set time. A set time ends the same way as a countdown.
- Set times go up to 10 hours, with presets of 20, 40 and 60 minutes. The length can be typed, such as `27s`, `5m`, `1m 30s` or `1:30`. A number on its own is in minutes.
- **Log time** (Ctrl+P) adds the timer's current time, such as `[00:12:34]`, on a new line at the end of the text. It is one undo step, and logged times are not counted as words.
- **Pomodoro**, kept to the bare minimum: the tomato button starts a 25-minute countdown. When it ends, a tomato 🍅 is added below the text it was started in, next to any tomatoes already there. The cursor stays where it is. Stopping early adds nothing. The usual timer settings come back afterwards. There are no break timers or statistics.
- Keeps correct time while the window is minimized.
- The status bar also shows the clock.

### 4.2 Word count
- Shown in the status bar and updated while typing.
- Words are separated by spaces or line breaks.
- Standalone punctuation and logged times are not counted.
- With text selected, shows its word count too ("12 of 180 words").
- **Word goal:** shows "180 / 250 words" and a progress line. Click the word count to set it, or to see details.
- **Speed:** words per minute while the timer runs, after the first ten seconds. Deleted words are subtracted, and words pasted while the timer runs count too. In a narrow window, it is only in the details.

### 4.3 Split view
- Shows two documents at once, such as an outline next to a draft, side by side or stacked. Turned on in the menu or with a shortcut, and off the same way.
- The other pane shows the next tab. If there is only one tab, it gets a new document.
- Click a pane to write in it. Word count, search, Log time and saving belong to that pane, which has a dot before its name.
- Clicking a tab shows it in the active pane. If it is already in the other pane, that pane becomes the active one, so a document is never shown twice.
- Drag the line between the panes to resize them, or double-click it to make them equal.
- Side by side, the sheets fill their panes. The text keeps its line length, in the middle of the sheet.
- Each pane scrolls on its own. Zen mode shows only the active one.
- Always off at start.

### 4.4 Find and replace
- Opens as a bar docked below the title bar, filled in with the selected text. Pressing Ctrl+F again with other text selected searches for that.
- Matches are highlighted while typing, with the current one in a different colour, and counted ("2 of 12").
- Three modes:

  | Mode | Finds | Example |
  |---|---|---|
  | **Plain** | Exactly the typed text | `however` |
  | **Wildcard** | `?` is any one character, `*` any number of characters, within one line. At the start or end of the search, `*` stands for the rest of the word | `gr?y` finds gray and grey |
  | **Regex** | Regular expressions. The replacement can use `$1`, `${name}`, `\n` and `\t` | See below |

- Regex example: finding `"([^"]+)," said (\w+)\.` and replacing it with `$2 said, "$1."` turns `"The river remembers," said Tomas.` into `Tomas said, "The river remembers."`
- Optional Match case.
- **Replace** replaces the current match and moves to the next. **Replace all** is one undo step.
- **Copy matches** copies the text of all matches to the clipboard, one per line.
- An incomplete regex shows a short message instead of failing.
- In split view, searches the active pane.

### 4.5 Editor
- Plain text editing with undo and redo. One undo takes back about two seconds of typing, not everything.
- Text sits in a centred column. Its width is set in characters per line (40 to 140, normally 75), or it uses the full window.
- **Line wrapping** can be turned off. Long lines then run past the edge, with a scroll bar below, and the text uses the full window width.
- **Line numbers** can be turned on. They count lines, not rows, so a wrapped line has one number. The number of the current line is brighter.
- **Smooth scrolling:** each step of the mouse wheel glides three lines in 0.35 seconds, speeding up softly and slowing down softly. Touchpads follow the fingers directly.
- **Gliding cursor:** moves smoothly to its new place and stretches into a trail on the way, like in Neovide. Short steps are quicker, so it keeps up with typing.
- Page Up and Page Down move the cursor and the text by one screen, less one line. With Shift, they select.
- A file opens with the cursor at the start.
- Characters missing from the chosen font, such as Bangla, are shown with a Windows font.

### 4.6 Files and tabs
- Opens and saves `.txt` and `.md` files. Markdown is shown as plain text, not rendered.
- New documents are called `doc 01.md`, `doc 02.md` and so on until they are saved.
- Several files can be open at once, as tabs at the bottom. Each tab has its own undo history.
- A dot on the tab, and `*` in the title, mark unsaved changes.
- Asks before closing a tab or the app with unsaved changes: Save, Don't save, Cancel.
- **Crash recovery:** unsaved text is copied to a safe place about every five seconds. After a crash or power cut, it is back at the next start, marked as unsaved. Closing normally removes the copy.
- **Safe saving:** writes a new file and then swaps it in, so a crash while saving leaves the old or the new text, never half of one.
- **Changes by other programs:** if the file was changed since it was opened, saving asks first: Save as, Overwrite, Cancel.
- A file can only be open in one tab.
- Keeps a file's line endings (Windows or Unix) and byte order mark.
- Refuses files that are not UTF-8 text, so they cannot be damaged by saving.
- Files can be passed on the command line, so "Open with" works.

### 4.7 Appearance
- Modern look: floating rounded bars, icons, soft shadows and the Windows interface font.
- Five themes, switched with the sun button left of minimize, or in the Appearance window:

  | Theme | Background | Text |
  |---|---|---|
  | Sky | Light blue gradient | Near black |
  | Sunset | Night violet through rose and orange to gold | Warm white |
  | Jade | Charcoal green through emerald and jade to mint, with gold accents | Near white |
  | Dark | Pure black | White |
  | White | Pure white | Black |

- Font picker with search, listing every installed font. Applies to all tabs.
- Text size from 10 to 72, in the Appearance window or with Ctrl+scroll.
- **Motion window**, in the menu: distance, duration, soft start and soft stop of scrolling, with a curve of the speed, and the cursor's glide time (0 turns it off). The text can be scrolled while it is open, to try the settings.
- Theme, text size, line length, wrapping, line numbers and font are together in the Appearance window, in the menu.
- Full screen, which hides the title bar.
- **Zen mode** hides the title bar, status bar and tabs, and the text area fills the window from edge to edge. They slide in while the mouse is at the top or bottom edge. When a countdown ends, "Time's up!" shows briefly over the text. Works in a window or together with full screen, and is always off at start.
- Own title bar and app icon.

### 4.8 Remembered between runs
Theme, font, text size, line length, wrapping, line numbers, motion, word goal, sound, and window position and size. Stored in `%APPDATA%\Tempo Write`.

## 5. Keyboard shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+N or Ctrl+T | New tab |
| Ctrl+O | Open |
| Ctrl+S / Ctrl+Shift+S | Save / Save as |
| Ctrl+W | Close tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Ctrl+F or Ctrl+H | Find and replace |
| Enter or F3 / Shift+Enter or Shift+F3 | Next / previous match |
| Esc | Close the search bar, or else leave zen mode |
| F5 / Shift+F5 | Start or pause / reset the timer |
| F11 | Full screen on or off |
| Page Up / Page Down | Move by one screen (with Shift: select) |
| F12 or Ctrl+Shift+F | Zen mode on or off (on some laptops, F12 needs Fn) |
| Ctrl+P | Log time |
| Alt+V | Split view side by side, on or off |
| Alt+H | Split view stacked, on or off |
| Ctrl+E | Go to the other pane |
| Alt+Z | Line wrapping on or off |
| Ctrl+L | Line numbers on or off |
| Ctrl+scroll | Text size |
| Shift+scroll | Move sideways, with wrapping off |

## 6. Known limits

- A crash can lose the last five seconds or so of typing.
- Changes by other programs are noticed when saving, not at the moment they happen.
- **Very large files are slow:** typing is smooth up to about 500 KB (some 80,000 words), but lags noticeably at 2 MB (some 330,000 words). The app goes through the whole text at every redraw, not just the visible part, mostly because of how the GUI library's text box works. Accepted for now: a real fix needs a custom text box, which is a lot of work and risk for a rare case. With split view, both documents count.
- Letters are smoothed in shades of grey, not with ClearType, so they look slightly rougher than in some Windows apps on low-resolution screens. This comes from the GUI library.
- Hovering over maximize does not show the Windows 11 snap layouts, because the app draws its own title bar.
- Regex has no lookahead, lookbehind or backreferences in the search pattern. In return, no pattern can freeze the app.
- Only about 5,000 matches around the current one are highlighted. Counting, copying and replacing cover all matches.
- The program is not digitally signed, so Windows may show a warning on other computers.

## 7. Not included

- Spelling or grammar checking, by design.
- Anything online: accounts, sync or updates. New versions are downloaded from GitHub.
- Scoring or feedback on the writing.
- Pomodoro breaks and statistics.
- Markdown rendering.
- Rich text, images, printing or PDF export.

## 8. Technical overview

Written in Rust with the egui/eframe GUI library, drawn with OpenGL. It opens in about a quarter of a second and uses about 125 MB of memory.

| File | Purpose |
|---|---|
| `src/main.rs` | Starts the app |
| `src/app.rs` | Commands, saving, settings |
| `src/app/view.rs` | Everything on screen |
| `src/app/tests.rs` | Interface tests |
| `src/widgets.rs` | Buttons and other controls in the app's style |
| `src/recovery.rs` | Recovery after a crash |
| `src/sys.rs` | Windows functions: sound and swapping files |
| `src/title_bar.rs` | Title bar and window resizing |
| `src/document.rs` | Opening, saving and word count |
| `src/timer.rs` | Timer |
| `src/search.rs` | Find and replace |
| `src/scroll.rs` | Smooth scrolling |
| `src/cursor.rs` | Gliding cursor |
| `src/motion.rs` | Settings for scrolling and the cursor |
| `src/fonts.rs` | Interface, icon and installed fonts |
| `src/theme.rs` | Theme colours |
| `.cargo/config.toml` | Builds the C++ runtime into the program, so it starts on any computer |
| `build.rs` | Puts the icon into the program file |
| `assets/` | Icon files and the script that draws them (needs Python with Pillow) |

### Build and test

Needs Rust (stable, MSVC) and the Microsoft C++ Build Tools. Run in the project folder:

```powershell
cargo build --release
```

The result is `target\release\TempoWriter.exe`. To put build files somewhere else, set `target-dir` in `.cargo/local.toml`, which is not in Git.

```powershell
cargo test
```

A slower test that tries every installed font:

```powershell
cargo test -- --ignored
```

## 9. Future ideas

Nothing is planned at the moment. These are not agreed or started:

- Faster typing in very large files (several hundred kilobytes and more).
- A digital signature, so Windows shows no warning on other computers.
