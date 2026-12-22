# TempoWriter

A distraction-free text editor for Windows with a live word count and a writing timer. Made for timed writing, so it never checks or corrects your spelling or grammar.

![TempoWriter with two notes side by side in the Jade theme](docs/screenshot.png)

## Features

- **Timer:** count up, count down or run a 25-minute Pomodoro. Log the time into your text with one shortcut.
- **Word count:** live, with a word goal and words per minute.
- **Split view:** two notes side by side or stacked.
- **Zen mode:** nothing on screen but your text.
- **Find and replace:** plain text, wildcards or regular expressions.
- **Five themes:** Sky, Sunset, Jade, Dark and White, with any installed font.
- **Crash recovery:** unsaved text is back at the next start.
- **Works offline:** one program file, no installer.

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
