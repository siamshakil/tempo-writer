# TempoWriter - Product Requirements Document

| | |
|---|---|
| Version | 0.9.12 |
| Date | 2026-12-28 |
| Platform | Windows 10/11, 64-bit (tested on Windows 11) |
| Program file | `TempoWriter.exe` (single file, no installer) |
| Internet | Not required |
| License | MIT |
| Status | All features below are built, unless listed under "Not included" |

## 1. Purpose

A simple text editor with a live word count, writing timer, split view and zen mode, with robust find and replace options.

Numbers in notes stay correct with Calc: a note defines a value once, calculates with it, and shows the result anywhere in the text or in other notes.

A note can be worked on with what belongs to it: images are shown next to the text, versions keep different directions of a draft, and Zip it packs the note with its images and linked notes.

## 2. Goals

- Keep the word count and timer in view while writing.
- Start, pause, reset and log the timer without leaving the keyboard.
- Work without an internet connection, an account or an installation.
- Start fast.
- Never lose text without asking first, even after a crash.
- Leave mistakes to the writer: no spelling, grammar or autocorrect functions.

## 3. Features

### 3.1 Timer
- Start, Pause, Resume and Reset, in the status bar.
- **Count down** from a set time. When it is over, the app shows "Time's up!", flashes the taskbar button and plays a sound. The sound can be turned off.
- **Count up** from zero, until stopped or until a set time. A set time ends the same way as a countdown.
- Set times go up to 10 hours, with presets of 20, 40 and 60 minutes. The length can be typed, such as `27s`, `5m`, `1m 30s` or `1:30`. A number on its own is in minutes.
- **Date** (Ctrl+;) writes today's date at the cursor as `yyyy-mm-dd`, or over what is selected.
- **Log time** (Ctrl+P) adds the timer's current time, such as `[00:12:34]`, on a new line at the end of the text. It is one undo step, and logged times are not counted as words.
  - From the second log on, it adds the time since the last one in that document: `[00:02:00] +1m 30s`. Pauses don't count. Each start of the timer from zero begins afresh.
  - If the timer is not in use, it adds the time of day instead, such as `[9:41 PM]`. A paused or finished timer is still in use until it is reset.
- **Pomodoro**, kept to the bare minimum: the tomato button starts a 25-minute countdown. When it ends, a tomato 🍅 is added below the text it was started in, next to any tomatoes already there. The cursor stays where it is. Stopping early adds nothing. The usual timer settings come back afterwards. There are no break timers or statistics.
- Keeps correct time while the window is minimized.
- The status bar also shows the clock.

### 3.2 Word count
- Shown in the status bar and updated while typing.
- Words are separated by spaces or line breaks.
- Standalone punctuation and logged times are not counted.
- `table` blocks count as no words, and each `{name = value}` counts as one.
- With text selected, shows its word count too ("12 of 180 words").
- **Word goal:** shows "180 / 250 words" and a progress line. Click the word count to set it, or to see details.
- **Speed:** words per minute while the timer runs, after the first ten seconds. Deleted words are subtracted, and words pasted while the timer runs count too. In a narrow window, it is only in the details.

### 3.3 Split view
- Shows two documents at once, such as an outline next to a draft, side by side or stacked. Turned on in the menu under View or with a shortcut, and off the same way.
- The other pane shows the next tab. If there is only one tab, it gets a new document.
- Click a pane to write in it. Word count, search, Log time and saving belong to that pane, which has a dot before its name.
- Clicking a tab shows it in the active pane. If it is already in the other pane, that pane becomes the active one, so a document is never shown twice.
- Drag the line between the panes to resize them, or double-click it to make them equal.
- Side by side, the sheets fill their panes. The text keeps its line length, in the middle of the sheet.
- Each pane scrolls on its own. Zen mode shows only the active one.
- Always off at start.

### 3.4 Find and replace
- Opens as a bar docked below the title bar, filled in with the selected text. Pressing Ctrl+F again closes it, or searches for other text if that is selected.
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

### 3.5 Editor
- Plain text editing with undo and redo. One undo takes back about two seconds of typing, not everything.
- Text sits in a centred column. Its width is set in characters per line (40 to 140, normally 75), or it uses the full window.
- **Line wrapping** can be turned off. Long lines then run past the edge, with a scroll bar below, and the text uses the full window width.
- **Line numbers** can be turned on. They count lines, not rows, so a wrapped line has one number. The number of the current line is brighter.
- **Smooth scrolling:** each step of the mouse wheel glides three lines in 0.35 seconds, speeding up softly and slowing down softly. Touchpads follow the fingers directly.
- **Gliding cursor:** moves smoothly to its new place and stretches into a trail on the way, like in Neovide. Short steps are quicker, so it keeps up with typing.
- Page Up and Page Down move the cursor and the text by one screen, less one line. With Shift, they select.
- A file opens with the cursor at the start.
- Characters missing from the chosen font, such as Bangla, are shown with a Windows font.

### 3.6 Files and tabs
- Opens and saves `.txt` and `.md` files. Markdown is shown as plain text, not rendered.
- New documents are called `doc 01.md`, `doc 02.md` and so on until they are saved.
- **Renaming:** double-click a tab, or use Rename in the menu. Enter or a click elsewhere takes the new name, Esc keeps the old one. The file on disk is renamed too, without saving other changes. The ending stays if none is typed, and another file is never replaced.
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

### 3.7 Appearance
- Modern look: floating rounded bars, icons, soft shadows and the Windows interface font.
- Six themes, switched with the sun button in the title bar, or in the Appearance window:

  | Theme | Background | Text |
  |---|---|---|
  | Sky | Light blue gradient | Near black |
  | Sunset | Night violet through rose and orange to gold | Warm white |
  | Jade | Charcoal green through emerald and jade to mint, with gold accents | Near white |
  | Sanguine | Blood red from clotted to arterial, with a blue accent, golden Calc results and an outline around the sheet | Warm white |
  | Dark | Pure black | White |
  | White | Pure white | Black |

- Font picker with search, listing every installed font. Applies to all tabs.
- Text size from 10 to 72, in the Appearance window or with Ctrl+scroll.
- **Menu:** files and tools are in the menu itself. The file tree, split view, full screen and zen mode are under View, and Appearance and Motion are under Settings.
- **Motion window**, in the menu under Settings: distance, duration, soft start and soft stop of scrolling, with a curve of the speed, and the cursor's glide time (0 turns it off). The text can be scrolled while it is open, to try the settings.
- Theme, text size, line length, wrapping, line numbers and font are together in the Appearance window, in the menu under Settings.
- Full screen, which hides the title bar.
- **Pin on top** (Alt+P, or the button left of minimize) makes the window small and keeps it above all others. Its top right corner stays where it is. While it is narrow, the clock is hidden, and Log time and the timer's options are icons. The same again puts the window back, and so does closing the app. Not possible in full screen.
- **Zen mode** hides the title bar, status bar and tabs, and the text area fills the window from edge to edge. They slide in while the mouse is at the top or bottom edge. When a countdown ends, "Time's up!" shows briefly over the text. Works in a window or together with full screen, and is always off at start.
- Own title bar and app icon. The title bar has buttons for Calc, the theme, split view and pinning. The split view button opens two panes side by side, and closes split view in either direction.

### 3.8 Calc and wikilinks

**Calc** calculates variables in `table` blocks and writes the results into the note as plain text:

````markdown
```table
# plate
var = 10
var2 = var * 5  ==> 50
thk = [[motor-plate]].thickness  ==> 6
```

We need {var2 = 50} hours. The plate is {thk = 6} mm, the motor side {[[motor-plate]].thickness = 6} mm.
````

- **Tables:** each line is empty, a comment starting with `#`, or `name = expression`. A `#` after an expression starts a comment too. A note can have several tables, and the order of the lines does not matter.
- **Names** have letters of any script, digits and `_`, and don't start with a digit. Upper and lower case differ. There are no units, so put them in the name, such as `thk_mm`.
- **Expressions:**

  | Item | Detail |
  |---|---|
  | Operators | `+ - * / ^` and brackets. `2^3^2` is 512, and `-2^2` is -4 |
  | Percent | After a value: `5%` is 0.05, so `10 + 5%` is 10.05, not 10.5 |
  | Functions | `sqrt abs round floor ceil sin cos tan rad`. Angles are in radians: `sin(rad(30))` |
  | With several values | `sum multi avg min max`, such as `avg(a, b, 12)`. `diff(a, b)` is a - b, and `div(a, b)` is a / b |
  | Constant | `pi`, also as `{pi}` in the text. It can't be redefined |
  | Other notes | `[[note]].name` |

- **Results:** a formula gets its result at the end of its line, after `==>` and any comment. A plain number gets none, and one that is left there is removed. Other text after `==>` is an error, so it is never overwritten.
  - Results are shown at the right edge of the text. That is only on screen: in the file there are two spaces before `==>`. A line that is too long wraps as usual.
  - The cursor stays out of results. End goes to the end of the formula, Enter there starts a line below, and Delete there removes the result.
  - Version 0.9.1 wrote `//50` after the formula, and 0.9.3 wrote `==> 50` on the line below. These results are moved when the note is calculated.
- **Variables in the text:** `{set thk = 8}` defines a variable without a table. It works like one in a table, also for other notes. A formula gets its result before the bracket: `{set area = thk * 20 ==> 160}`. It has to be on one line, and a name can only be defined once in a note.
- **In the text**, `{name}` becomes `{name = value}`, and `{[[note]].name}` works the same way. Later, only the value changes. Code and math (`$...$` and `$$...$$`) are left alone.
- **Values from other notes** are calculated from the formulas there, also through several notes. The old results are not used, and the other note is never changed. If it is open in a tab, its unsaved text counts.
- **When:** with F9 or Ctrl+Shift+C, the button left of the theme button, or in the menu, and once when a note opens. If values change on opening, the note is marked as unsaved. Nothing is saved by itself. Notes without a `table` block or a value from another note are not touched.
- One Calc is one undo step, and the cursor stays where it is.
- **Errors:** with any error, nothing is written. All errors are listed with their line numbers. On opening, there is only a short notice.
- **Not defined is 0:** this goes for a name in a formula, for `{name = 5}` and `{[[note]].name}` in the text, and for a variable without a value (`x =`). A message names those that are not defined, also when a note opens, so that a typing mistake doesn't stay hidden. A note that can't be found is still an error.
- An unknown `{name}` may be ordinary text, so it is left alone and only counted as a warning.
- **Clear results** in the menu removes all results and values, and leaves the formulas and names: `{x = 6}` becomes `{x}`. It is one undo step. They come back when the note is calculated, also when it opens again.
- **Numbers** are calculated in full precision and shown with up to 3 decimals, such as 15.123, without zeros at the end. A value closer to zero than 0.0005 is shown as 0, but is still used in full in other formulas.

**Suggestions** appear in a box while typing:
- After `{` or in a formula: the variables of the note, and those of other notes that are open, with their link. In a formula, they start with the first letter.
- After `[[`: open notes first, then the rest of the vault, and up to three images. In formulas, only notes.
- After `![[`: images.
- After `[[note]].`: the variables of that note.
- The up and down keys choose, Tab, Enter or a click accepts, and Esc closes the box. Missing brackets are added. If the name is already complete, Enter is a new line.
- Up to 8 are shown. Typing more narrows them down.

**Wikilinks:** `[[note]]`, `[[note|label]]` and `[[note#heading]]` are shown in the accent colour. Ctrl+click opens the note, or goes to its tab. The heading is ignored. A missing note is not created.

**Finding notes**, for both:
- `[[name]]` is `name.md` in the note's own folder, or else anywhere in the vault. The vault is the nearest folder above with a `.obsidian` folder in it. Without one, only the note's own folder is searched.
- `[[folder/name]]` is a path from the vault folder, and `[[./folder/name]]` one from the note's own folder.
- If several notes elsewhere in the vault have the name, that is an error that lists them.
- A note has to be saved before its links work.

### 3.9 File tree
- Ctrl+E shows or hides the folders and notes (`.md` and `.txt`) on the left. The top is the vault of the active note, or else its folder. Hidden folders are left out.
- It goes to the active note, which is in the accent colour. A click opens a note in a tab.
- With the keyboard: the arrow keys move, open and close folders, Enter opens, and Esc goes back to the text.
- Its edge can be dragged to resize it. It is hidden in zen mode, and always off at start.

### 3.10 Images
- Links to images are shown in the accent colour: `![[photo.png]]`, `[[photo.png]]` and `![label](photo.png)`. PNG, JPG, WebP, BMP and the first picture of a GIF can be shown.
- **Preview:** resting the mouse on a link for 0.3 seconds shows a small preview with the name and size. It goes away when the mouse leaves, and on typing, scrolling or Esc.
- **Image pane:** a click on the preview, or Ctrl+click on the link, opens the image next to the text. A normal click on the link only places the cursor.
  - There is one image pane, so the next image takes the place of the last one. The keyboard stays in the note.
  - The image fits the pane. The wheel zooms, dragging moves it, and a double-click fits it again. A button opens it in the image viewer of Windows.
  - Esc, the close button or the split view button closes it. Alt+H and Alt+V place it below or beside the text, and the same key again closes it.
  - In split view, it covers the note that is not being written in, until it is closed. Zen mode has previews but no image pane.
- **Pasting:** Ctrl+V with an image on the clipboard asks for a name, saves the image and writes `![[name]]` at the cursor.
  - The name starts as `<note name>-`, with the cursor after it. **Confirm** or Enter uses what was typed, or the default name if nothing was added. **Default** uses the default name, and **Cancel** or Esc saves nothing.
  - The default name is `<note name>-<yyyy-mm-dd>-<hhmmss>`. If it is taken, it gets a number.
  - A name that is taken or not possible is shown in the prompt, and can be corrected.
  - It goes into the folder `<note name>-assets` next to the note, always as a JPG file. An existing file is never replaced.
  - The link has only the file's name, or its folders too if that is needed to find it.
  - Transparent parts become white. If the clipboard has text as well, the text is pasted.
  - A note has to be saved before images can be pasted into it.
  - Undo removes the link, but not the file. Renaming the note doesn't rename the folder or its images, so the links still work.
- **Finding images:** like notes (see 3.8). In `![label](path)`, the path is first taken from the note's own folder, and may start with `../`.
- Images are read in the background. Those larger than 4096 pixels are made smaller in memory. Files are never changed.

### 3.11 Versions
- **What for:** save the note as a base, try a direction, go back to the base and try another, and compare them.
- **Open:** with F6 or in the menu. The versions are next to the text, in the same place as an image. Esc or F6 closes them.
- **Save version:** keeps the text as it is now, with a name. A new version follows from the one the note was last saved as or continued from, so versions form a tree. A filled circle marks that one.
- **Compare:** choosing a version, also with the arrow keys, shows it next to the note. New words are green in the note, and words that are gone are red in the version. A red line in the note marks where something was removed. This follows the typing. In long or very different texts, it follows after a short pause.
- **Two versions:** "Compare with…" keeps the chosen version, and the next one chosen is compared with it, both in one text.
- **Changes:** F8 and Shift+F8 go to the next and previous change. The number of changes, new words and removed words is shown. A passage that is mostly different counts as one change. A moved passage shows as removed and added.
- **Scrolling:** the note and the version stay at the same place in the text.
- **Continue from here:** makes a version the text of the note, as one undo step. If the text now is in no version, it asks whether to save it as one first. The file changes only when the note is saved.
- **Rename and delete:** deleting asks first. Versions made from a deleted one then follow from the one before it.
- **Files:** plain text in `.versions/<note>/` next to the note, with the list in `versions.json`. The file tree, search for links and Obsidian leave this folder out. Renaming the note in TempoWriter takes its versions along.

### 3.12 Zip it
- **What for:** hand over or keep a note together with the files it needs. "Zip it…" is in the menu, and first shows what will be put in, with the number of files and their size.
- **Images:** those in the note, and in the linked notes if these are put in.
- **Linked notes:** the notes it links to, but not the ones those link to, as that could be the whole vault. Notes with values for Calc are followed all the way.
- **Versions:** off at first, so that old drafts are not given away by accident.
- Files that are not found are listed. An unsaved note is saved first. Other open notes are not, and are named if they have changes.
- **Result:** `<note>-<yyyy-mm-dd>-<hhmmss>.zip` next to the note, shown in its folder. An existing file is never replaced.
- Folders are kept, so the links still work after unzipping. For a note in a vault, there is an empty `.obsidian` folder in it, which marks where links start.

### 3.13 Remembered between runs
Theme, font, text size, line length, wrapping, line numbers, motion, word goal, sound, and window position and size. Stored in `%APPDATA%\Tempo Write`.

## 4. Keyboard shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+N or Ctrl+T | New tab |
| Ctrl+O | Open |
| Ctrl+S / Ctrl+Shift+S | Save / Save as |
| Ctrl+W | Close tab |
| Ctrl+Tab | Next tab, or the other pane in split view |
| Ctrl+Shift+Tab | Previous tab |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Ctrl+F or Ctrl+H | Find and replace, on or off |
| Enter or F3 / Shift+Enter or Shift+F3 | Next / previous match |
| Esc | Close the search bar, or else leave zen mode |
| F5 / Shift+F5 | Start or pause / reset the timer |
| F11 | Full screen on or off |
| Page Up / Page Down | Move by one screen (with Shift: select) |
| F12 or Ctrl+Shift+Z | Zen mode on or off (on some laptops, F12 needs Fn) |
| Ctrl+P | Log time |
| Ctrl+V | Paste text or an image |
| Ctrl+; | Today's date at the cursor |
| F6 | Versions of the note, on or off |
| F8 / Shift+F8 | Next / previous change compared with a version |
| F9 or Ctrl+Shift+C | Calculate the note |
| Ctrl+click | Open the note or image a link leads to |
| Alt+V | Split view side by side, on or off |
| Alt+H | Split view stacked, on or off |
| Alt+P | Pin on top, on or off |
| Ctrl+E | File tree on or off |
| Alt+Z | Line wrapping on or off |
| Ctrl+L | Line numbers on or off |
| Ctrl+scroll | Text size |
| Shift+scroll | Move sideways, with wrapping off |

## 5. Known limits

- A crash can lose the last five seconds or so of typing.
- Changes by other programs are noticed when saving, not at the moment they happen.
- **Very large files are slow:** typing is smooth up to about 500 KB (some 80,000 words), but lags noticeably at 2 MB (some 330,000 words). The app goes through the whole text at every redraw, not just the visible part, mostly because of how the GUI library's text box works. Accepted for now: a real fix needs a custom text box, which is a lot of work and risk for a rare case. With split view, both documents count.
- Letters are smoothed in shades of grey, not with ClearType, so they look slightly rougher than in some Windows apps on low-resolution screens. This comes from the GUI library.
- Hovering over maximize does not show the Windows 11 snap layouts, because the app draws its own title bar.
- Regex has no lookahead, lookbehind or backreferences in the search pattern. In return, no pattern can freeze the app.
- Only about 5,000 matches around the current one are highlighted. Counting, copying and replacing cover all matches.
- If a value changes in one note, another note that uses it shows the old value until it is opened or calculated in TempoWriter. Obsidian and other programs see the last saved result.
- Obsidian may not treat `[[links]]` in `table` blocks as links, so its backlinks and renaming may miss them.
- Links in code blocks are coloured and can be opened too.
- The list of notes in the vault is kept until a name is not found or a file is gone. A second note with the same name, added in the meantime, is not noticed before that.
- Versions stay behind if a note is renamed or moved outside TempoWriter, or saved under another name. Moving its folder in `.versions` too, under the note's new name, brings them back.
- Undo after "Continue from here" brings the text back, but the next version still follows from the one that was continued from.
- The program is not digitally signed, so Windows may show a warning on other computers.

## 6. Not included

- Spelling or grammar checking, by design.
- Anything online: accounts, sync or updates. New versions are downloaded from GitHub.
- Scoring or feedback on the writing.
- Pomodoro breaks and statistics.
- Markdown rendering and backlinks. Images are shown next to the text, not in it.
- Images from the web, and SVG images.
- Units, live recalculation and grid editing in Calc.
- Rich text, printing or PDF export.

## 7. Technical overview

Written in Rust with the egui/eframe GUI library, drawn with OpenGL. It opens in about a quarter of a second and uses about 125 MB of memory.

| File | Purpose |
|---|---|
| `src/main.rs` | Starts the app |
| `src/app.rs` | Commands, saving, settings |
| `src/app/view.rs` | Everything on screen |
| `src/app/suggest.rs` | Suggestions while typing |
| `src/app/image.rs` | Image preview and image pane |
| `src/app/history.rs` | Versions pane and comparison |
| `src/app/zipping.rs` | Dialog for zipping a note |
| `src/app/tests.rs` | Interface tests |
| `src/document.rs` | A note: its text, name and word count |
| `src/search.rs` | Find and replace |
| `src/bundle.rs` | Finding what a note needs and zipping it |
| `src/tree.rs` | The contents of the file tree |
| `src/cursor.rs` | Gliding cursor |
| `.cargo/config.toml` | Builds the C++ runtime into the program, so it starts on any computer |
| `build.rs` | Puts the icon into the program file |
| `assets/` | Icon files and the script that draws them (needs Python with Pillow) |

What Blood Sheet will use too is a library in `crates/tempo-shared`. It knows nothing about notes, tabs or this app. Its files, in `src` there:

| File | Purpose |
|---|---|
| `widgets.rs` | Buttons and other controls in the app's style |
| `recovery.rs` | Recovery after a crash |
| `sys.rs` | Windows functions: sound, opening, renaming and swapping files, and showing a file in its folder |
| `title_bar.rs` | Title bar and window resizing |
| `timer.rs` | Timer |
| `calc.rs` | Calc: reading, calculating and writing results |
| `calc/tests.rs` | Calc tests |
| `links.rs` | Wikilinks, image links and finding files |
| `picture.rs` | Reading images in the background |
| `versions.rs` | Saving versions and their tree |
| `diff.rs` | Finding what is different in two texts |
| `scroll.rs` | Smooth scrolling |
| `motion.rs` | Settings for scrolling and the cursor |
| `fonts.rs` | Interface, icon and installed fonts |
| `theme.rs` | Theme colours |
| `file.rs` | Reading, safely saving and renaming text files, and noticing changes by other programs |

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

## 8. Future ideas

Nothing is planned at the moment. These are not agreed or started:

- Taking back a single change from a version.
- Saving a version by itself when another program changes the file.
- Faster typing in very large files (several hundred kilobytes and more).
- A digital signature, so Windows shows no warning on other computers.

## 9. Version history

Newest first. Taken from the Git history and the product documents in the backups.

| Version | Date | What changed |
|---|---|---|
| 0.9.12 | 2026-12-28 | **Zip it:** a note with its images, linked notes and, if wanted, its versions in one zip file. The menu is grouped, with View and Settings as menus of their own. "Close tab" is no longer in it |
| 0.9.11 | 2026-12-28 | Outlines for the buttons in the versions pane, and a line between the tree and the text |
| 0.9.10 | 2026-12-28 | **Versions** (F6): named versions of a note as a tree, compared word by word with the note while writing, or with each other. "Continue from here", and F8 for the next change |
| 0.9.9 | 2026-12-28 | A pasted image asks for its name, with Confirm, Cancel and Default. The default name has the date and time |
| 0.9.8 | 2026-12-28 | Images can be pasted, and are saved in a folder next to the note. Links suggest images too |
| 0.9.7 | 2026-12-28 | **Images:** a preview when the mouse rests on a link, and a pane next to the text with zoom. New program files have their version in the name |
| 0.9.6 | 2026-12-27 | Today's date with Ctrl+;. "Clear results" for Calc. Variables that are not defined count as 0 |
| 0.9.5 | 2026-12-27 | Calc: variables in the text with `{set name = value}` |
| 0.9.4 | 2026-12-27 | Calc: results on the line of the formula, shown at the right edge |
| 0.9.3 | 2026-12-26 | Button for split view in the title bar |
| 0.9.2 | 2026-12-26 | Suggestions for variables and links while typing. File tree (Ctrl+E). Button for Calc. More Calc functions, such as `sum` and `avg`. Ctrl+Tab goes to the other pane |
| 0.9.1 | 2026-12-26 | **Calc:** variables and formulas in `table` blocks, with values from other notes. Wikilinks are coloured and open with Ctrl+click |
| 0.9.0 | 2026-12-22 | Tabs and their files can be renamed. "Log time" adds the time since the last log, or the time of day without a timer. Ctrl+Shift+Z for zen mode |
| 0.8.0 | 2026-12-22 | **Split view**, side by side or stacked. Jade theme. Ctrl+P for "Log time". The program starts on computers without the C++ runtime. Also has what was new in 0.6 and 0.7, which have no records of their own |
| 0.5.0 | 2026-12-22 | Gliding cursor, softer scrolling, and the Motion window to set both. Page Up and Page Down |
| 0.4.1 | 2026-12-22 | New documents are called `doc 01.md` instead of `document 01.txt` |
| 0.4.0 | 2026-12-22 | Pomodoro with a tomato. Countdowns can be typed, also in seconds. Zen mode fills the window |
| 0.3.0 | 2026-12-22 | Line numbers, line wrapping on or off, smooth scrolling and zen mode |
| 0.2.0 | 2026-12-22 | First version with a backup: tabs, word count and goal, timer, find and replace, four themes, font picker and crash recovery |
