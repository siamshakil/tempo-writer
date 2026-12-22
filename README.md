# TempoWriter

Simple text editor with a live word count, writing timer, split view and zen mode. Built with Rust and egui.

![An outline on the left and a story draft on the right, with a regex search flipping the dialogue tags](docs/split-view-regex.png)

## Why I made it

I developed this to practice writing for qualification exams (IELTS, GRE etc.). Those are written against the clock, so the timer and word count are always in view, and the app never checks or corrects your spelling or grammar.

- **Count down** to practice under exam conditions. 20, 40 and 60 minutes are one click away, or type any time you like.
- **Count up** to see how long a piece really takes. It can also stop at a set time.
- **Log time** (Ctrl+P) adds the timer's time, such as `[00:18:42]`, at the end of your text. Log it after the plan, the draft and the review, and you can track where your time goes. Logged times don't count as words.
- **Pomodoro**, kept to the bare minimum: click the tomato for 25 minutes of writing. When the time is up, a 🍅 is added below your text.

## Work on two notes at once

Split view shows two notes side by side (Alt+V) or stacked (Alt+H), so you can keep an outline open next to the draft. Drag the line between them to resize. Word count, search and logged times follow the note you are writing in.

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

## More features

- **No internet connection required:** nothing to sign in to, and your text stays on your computer.
- **Word goal:** set a target, such as 250 words, and see your progress and words per minute.
- **Zen mode:** nothing on screen but your text.
- **Five themes:** Sky, Sunset, Jade, Dark and White, with any installed font.
- **Crash recovery:** unsaved text is back at the next start.
- **No installer:** one program file.

It opens and saves `.txt` and `.md` files. Markdown is shown as plain text.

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
| Alt+V / Alt+H | Split view side by side / stacked |
| Ctrl+E | Go to the other pane |
| F12 or Ctrl+Shift+F | Zen mode |
| F11 | Full screen |
| Ctrl+F | Find and replace |
| Ctrl+scroll | Text size |

All shortcuts are in the [product document](PRD.md#5-keyboard-shortcuts), along with every feature and the known limits.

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
