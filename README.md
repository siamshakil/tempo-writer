# TempoWriter

Text editor with only essential features, written in Rust and egui.

**[How to use](HOW_TO_USE.md)** explains every feature step by step.

New features are listed by date under [What was added, and when](#what-was-added-and-when).

![An outline on the left and a story draft on the right, with a regex search flipping the dialogue tags](docs/split-view-regex.png)

## What problem it solves

Something between Obsidian and a humble notepad, with only the essential features. It has the potential to replace most existing note apps.

It will help if you are preparing for competency exams like IELTS or GRE. It also helps greatly if you are preparing specification-heavy prompts or `.md` files for AI agents.

**Log time** (Ctrl+P) adds the timer's time, such as `[00:18:42]`, at the end of your text. Log it after the plan, the draft and the review, and you can track where your time goes. From the second log on, it also shows the time since the last one, such as `[00:20:12] +1m 30s`. With no timer in use, it adds the time of day instead. Logged times don't count as words.

**Pomodoro**, kept to the bare minimum: click the tomato for 25 minutes of writing. When the time is up, a 🍅 is added below your text.

## Work on two notes at once

Split view shows two notes side by side (Alt+V, or the button in the title bar) or stacked (Alt+H), so you can keep an outline open next to the draft. Drag the line between them to resize. Word count, search and logged times follow the note you are writing in.

## Find and replace, three ways

Press Ctrl+F. Matches are highlighted as you type.

| Mode | What it does | Example |
|---|---|---|
| **Plain** | Finds exactly what you type | `however` |
| **Wildcard** | `?` is any one character, `*` is any number of them | `gr?y` finds gray and grey |
| **Regex** | Regular expressions, with groups you can reuse in the replacement | See below |

Replace one match at a time, or all at once as a single undo step. You can also copy all matches to the clipboard.

The screenshot shows a regex that flips the dialogue tags in a story:

| | |
|---|---|
| Find | `"([^"]+)," said (\w+)\.` |
| Replace with | `$2 said, "$1."` |
| Before | "You're the only one tonight," said Tomas. |
| After | Tomas said, "You're the only one tonight." |

## Values that stay correct

Define a value once in a `table` block, calculate with it, and use the result anywhere in your text. Press F9, and this:

````markdown
```table
# plate
var = 10
var2 = var * 5
thk = [[motor-plate]].thickness
```

We need {var2} hours. The plate is {thk} mm.
````

becomes this, if `thickness` is 6 in `motor-plate.md`:

````markdown
```table
# plate
var = 10
var2 = var * 5  ==> 50
thk = [[motor-plate]].thickness  ==> 6
```

We need {var2 = 50} hours. The plate is {thk = 6} mm.
````

![A bracket note on the left calculates with values from a motor note on the right](docs/calc-linked-notes.png)

TempoWriter shows the results in the table at the right edge of the text. You can also set a variable in the text itself, with `{set thk = 8}`. **Clear results** in the menu removes everything that was calculated. Notes are also calculated when they open. While you type, a box suggests variables and links. Ctrl+click on a `[[link]]` opens that note, and Ctrl+E shows the files around it. The [product document](PRD.md#38-calc-and-wikilinks) has all functions and rules.

## Images next to your text

Rest the mouse on a link such as `![[photo.png]]` for a preview, and click the preview to keep the image open next to your text, where you can zoom and move it. Paste a screenshot with Ctrl+V, give it a name, and it is saved in a folder next to the note.

## Try different directions

Press F6 and choose **Save version** to keep the note as it is now. Then rewrite it, go back with **Continue from here**, and try another way. Choose a version to compare it with your text word by word while you write. F8 goes to the next change.

## Hand over a note with everything it needs

**Zip it** in the menu puts a note into one zip file with its images, its linked notes and, if you want, its versions. The links still work after unzipping.

## More features

- **No internet connection required:** nothing to sign in to, and your text stays on your computer.
- **Timer:** count up or count down, with or without a set time when counting up.
- **Word goal:** set a target, such as 250 words, and see your progress and words per minute.
- **Rename:** double-click a tab to rename the note and its file.
- **Zen mode:** nothing on screen but your text.
- **Pin on top:** a small window that stays above all others (Alt+P).
- **Six themes:** Sky, Sunset, Jade, Sanguine, Dark and White, with any installed font.
- **Crash recovery:** unsaved text is back at the next start.
- **No installer:** one program file.

It opens and saves `.txt` and `.md` files. Markdown is shown as plain text.

## What was added, and when

Oldest first. The [version history](PRD.md#9-version-history) in the product document has the details.

| Date | Version | Added |
|---|---|---|
| 2026-12-22 | 0.2.0 | Tabs, word count and word goal, timer, find and replace, themes, font picker, crash recovery |
| | 0.3.0 | Zen mode, line numbers, line wrapping on or off, smooth scrolling |
| | 0.4.0 | Pomodoro, and countdowns you can type, such as `1m 30s` |
| | 0.5.0 | Gliding cursor, and a Motion window to set it and the scrolling |
| | 0.8.0 | Split view, Jade theme, Ctrl+P for Log time |
| | 0.9.0 | Renaming tabs and their files, and the time since the last log |
| 2026-12-26 | 0.9.1 | Calc: variables and formulas in notes, and links between notes |
| | 0.9.2 | File tree, suggestions while typing, more Calc functions |
| | 0.9.3 | Split view button in the title bar |
| 2026-12-27 | 0.9.4 | Calc's results at the right edge of the text |
| | 0.9.5 | Variables in the text with `{set name = value}` |
| | 0.9.6 | Today's date with Ctrl+;, and Clear results for Calc |
| 2026-12-28 | 0.9.7 | Image preview and image pane |
| | 0.9.8 | Pasting images, and suggestions for image links |
| | 0.9.9 | Choosing the name of a pasted image |
| | 0.9.10 | Versions of a note, compared word by word |
| | 0.9.12 | Zip it, and a menu grouped into View and Settings |
| 2026-12-29 | 0.9.12 | Pin on top, the Sanguine theme, and closing the search with Ctrl+F |

## Install

1. Download the zip file from the [latest release](https://github.com/siamshakil/tempo-writer/releases/latest).
2. Unzip it anywhere and run `TempoWriter.exe`.

The program is not digitally signed, so Windows may show a warning the first time. To start it anyway, choose **More info**, then **Run anyway**.

It needs 64-bit Windows 10 or 11, and has been tested on Windows 11.

## Shortcuts

| Shortcut | Action |
|---|---|
| F5 / Shift+F5 | Start or pause / reset the timer |
| Ctrl+P | Log time |
| Ctrl+; | Today's date, such as 2026-12-27 |
| F6 | Versions of the note |
| F8 / Shift+F8 | Next / previous change |
| F9 or Ctrl+Shift+C | Calculate the note |
| Ctrl+click | Open a linked note or image |
| Alt+V / Alt+H | Split view side by side / stacked |
| Ctrl+Tab | Go to the other pane, or the next tab |
| Ctrl+E | File tree |
| F12 or Ctrl+Shift+Z | Zen mode |
| F11 | Full screen |
| Alt+P | Pin on top, in a small window |
| Ctrl+F | Open or close find and replace |
| Ctrl+scroll | Text size |

All shortcuts are in the [product document](PRD.md#4-keyboard-shortcuts), along with every feature and the known limits.

## Build from source

You need [Rust](https://rustup.rs) (stable, MSVC) and the Microsoft C++ Build Tools.

```powershell
git clone https://github.com/siamshakil/tempo-writer.git
cd tempo-writer
cargo build --release
```

The program is then at `target\release\TempoWriter.exe`. Run the tests with `cargo test`.

Built with [egui](https://github.com/emilk/egui).

## License

[MIT](LICENSE)
