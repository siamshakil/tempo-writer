# How to use TempoWriter

Everything TempoWriter can do, and how to do it. For a short overview, see the [README](README.md).

- [First steps](#first-steps)
- [Files and tabs](#files-and-tabs)
- [Writing](#writing)
- [Word count and goal](#word-count-and-goal)
- [Timer, Log time and Pomodoro](#timer-log-time-and-pomodoro)
- [Two notes at once](#two-notes-at-once)
- [Pin on top](#pin-on-top)
- [Find and replace](#find-and-replace)
- [Calc](#calc)
- [Links and the file tree](#links-and-the-file-tree)
- [Images](#images)
- [Versions](#versions)
- [Zip it](#zip-it)
- [Zen mode and full screen](#zen-mode-and-full-screen)
- [Themes, fonts and other settings](#themes-fonts-and-other-settings)
- [Example: an IELTS or GRE essay](#example-an-ielts-or-gre-essay)
- [All shortcuts](#all-shortcuts)
- [Questions](#questions)

## First steps

1. Start `TempoWriter.exe` and write. A new note is called `doc 01.md`.
2. Press Ctrl+S to save it, preferably in the folder where you keep your notes. Links, images, versions and Zip it only work in saved notes.
3. Everything else is in the menu, at the left end of the status bar at the bottom. Rest the mouse on a button to see what it does.

The buttons for Calc, the theme, split view and pinning are in the title bar.

## Files and tabs

| To do this | Do that |
|---|---|
| New note | Ctrl+N |
| Open one or more files | Ctrl+O, or "Open with" in Windows |
| Save / save as | Ctrl+S / Ctrl+Shift+S |
| Rename the note and its file | Double-click its tab, or **Rename** in the menu. Enter confirms, Esc cancels |
| Next / previous tab | Ctrl+Tab / Ctrl+Shift+Tab |
| Close the tab | Ctrl+W |

- `.txt` and `.md` files can be opened. Markdown is shown as plain text.
- A dot on the tab means there are unsaved changes. You are asked before they are lost.
- If another program changed the file in the meantime, you are asked before it is overwritten.
- After a crash or power cut, unsaved text is back at the next start. Save it then, as it isn't in the file yet.

## Writing

- **Undo and redo:** Ctrl+Z and Ctrl+Y.
- **Text size:** Ctrl+scroll.
- **Line wrapping:** Alt+Z turns it on or off.
- **Line numbers:** Ctrl+L.
- **Today's date:** Ctrl+; writes it at the cursor, such as `2026-12-29`.

## Word count and goal

The word count is at the bottom left. Select text to see how many words are in it. Logged times and `table` blocks don't count.

Click the word count to set a goal, such as 250. It then shows `180 / 250 words` with a progress line. While the timer runs, you also see your words per minute.

## Timer, Log time and Pomodoro

**Timer**

1. Choose **Count up** or **Count down** at the bottom.
2. For a countdown, take a preset or type a length: `5m`, `1m 30s` or `1:30`. A number alone is in minutes. Counting up can also have an end.
3. Press F5 or **Start**. F5 again pauses, and Shift+F5 resets.

When the time is up, you see "Time's up!", hear a sound, and the taskbar button flashes. The sound can be turned off where you set the length.

**Log time**

Ctrl+P writes the timer's time on a new line at the end of the note. From the second time on, it also writes the time since the last one:

```text
[00:18:42]
[00:20:12] +1m 30s
```

If the timer isn't in use, it writes the time of day instead.

**Pomodoro**

Click the tomato for 25 minutes of writing. When they are over, a 🍅 is added below your text. Stopping early adds nothing.

## Two notes at once

- Alt+V puts two notes side by side, Alt+H one below the other. The same key closes the split view.
- Click a pane to write in it. Word count, search, saving and Log time follow that pane.
- Click a tab to show that note in the active pane.
- Drag the line between the panes to resize them, or double-click it to make them equal.

## Pin on top

Alt+P, or the pin button, makes the window small and keeps it above all other windows. Use it to take notes while you read or watch something. You can move and resize it. Alt+P again gives you your usual window back.

## Find and replace

Ctrl+F opens the search and closes it again. If text is selected, it searches for that. Enter or F3 goes to the next match, Shift+F3 to the previous one.

| Mode | Finds | Example |
|---|---|---|
| **Plain** | Exactly what you type | `however` |
| **Wildcard** | `?` is any one character, `*` any number of them | `gr?y` finds gray and grey |
| **Regex** | Regular expressions. Use groups in the replacement with `$1`, `$2` | See below |

- **Match case** makes a difference between `The` and `the`.
- **Replace** changes the current match and goes to the next. **Replace all** can be undone in one step.
- **Copy matches** copies all matches, one per line.

Regex example, which flips the dialogue tags in a story:

| | |
|---|---|
| Find | `"([^"]+)," said (\w+)\.` |
| Replace with | `$2 said, "$1."` |
| Before | "The river remembers," said Tomas. |
| After | Tomas said, "The river remembers." |

## Calc

Calc keeps values in your text correct. Define each value once, and use it wherever you need it.

**1. Write a table.** Each line is `name = value` or `name = formula`. A line starting with `#` is a comment.

````markdown
```table
# plate
width = 120
length = width * 2
area = width * length
```

The plate is {width} x {length} mm, so {area} mm2.
````

**2. Press F9.** Formulas get their result after `==>`, shown at the right edge, and the names in the text get their values:

````markdown
```table
# plate
width = 120
length = width * 2  ==> 240
area = width * length  ==> 28800
```

The plate is {width = 120} x {length = 240} mm, so {area = 28800} mm2.
````

**3. Change a value and press F9 again.** Everything is updated.

| You can use | Examples |
|---|---|
| Operators | `+ - * / ^` and brackets |
| Percent | `5%` is 0.05, so 10 plus 5% is `10 * (1 + 5%)` |
| Functions | `sqrt abs round floor ceil sin cos tan rad`. Angles are in radians: `sin(rad(30))` |
| Several values | `sum(a, b, c)`, also `multi avg min max diff div` |
| Constant | `pi` |

- **Without a table:** `{set thk = 8}` defines a value in the middle of your text. Formulas work too: `{set area = thk * 20}`.
- **From another note:** `[[motor-plate]].thickness` in a formula, or `{[[motor-plate]].thickness}` in the text.
- **Units** aren't calculated. Put them in the name, such as `thk_mm`.
- **Names that aren't defined** count as 0, and a message tells you which ones they are.
- **Errors** are listed with their line numbers, and nothing is changed until they are fixed.
- **Clear results** in the menu removes all results and keeps the formulas.

Notes are also calculated when you open them.

## Links and the file tree

- Type `[[` and choose a note from the box: up and down to choose, Tab or Enter to accept, Esc to close.
- Ctrl+click on a link opens the note.
- `[[note|other text]]` and `[[note#heading]]` work too. The heading is ignored.
- Ctrl+E shows the folders and notes on the left. Click a note to open it.

Notes are found in the same folder, or anywhere in your Obsidian vault if the note is in one. Outside a vault, `[[folder/name]]` starts at the note's own folder.

## Images

**Paste a screenshot:** press Ctrl+V, give it a name and confirm. The image is saved as a JPG in the folder `<note name>-assets` next to the note, and the link is written for you.

**Use an existing image:** type `![[` and choose one, or write `![label](path/photo.png)`.

**Look at it:** rest the mouse on the link for a preview. Click the preview, or Ctrl+click the link, to open the image next to your text. There you can:

- zoom with the mouse wheel and move the image by dragging it
- double-click to fit it again
- open it in the image viewer of Windows
- close it with Esc

## Versions

Versions let you try a direction without losing the text you had. Something like Git, but in its simplest form.

1. Press F6, then **Save version**, and give it a name, such as `base`.
2. Rewrite the note. Choose `base` in the list to compare: new words are green in your note, and words that are gone are red in the version. It follows your typing.
3. F8 and Shift+F8 go to the next and previous change.
4. To go back, choose a version and then **Continue from here**. Your note's file only changes when you save.
5. Save another version, and it becomes a new branch in the tree.

**Compare with…** compares two saved versions with each other. Versions are plain text files in the folder `.versions` next to the note.

## Zip it

**Zip it…** in the menu puts a note into one zip file, to hand it over or keep it. Choose what goes in: images, linked notes and versions. Versions are off at first, so that you don't give old drafts away by accident. The zip is saved next to the note, and the links still work after unzipping.

## Zen mode and full screen

- **Zen mode (F12):** nothing on screen but your text. Move the mouse to the top or bottom edge to see the bars. F12 or Esc leaves it.
- **Full screen (F11):** the window without its title bar. You can use both together.

## Themes, fonts and other settings

- **Theme:** the theme button goes to the next one. There are six: Sky, Sunset, Jade, Sanguine, Dark and White.
- **Appearance**, in the menu under Settings: theme, font, text size, line length, wrapping and line numbers.
- **Motion**, in the same place: how the text scrolls and the cursor glides. Set the cursor's glide time to 0 to turn it off.

Your settings are remembered. They are in `%APPDATA%\Tempo Write`.

## Example: an IELTS or GRE essay

1. Set the word goal to 250 and a countdown of 40 minutes.
2. Press Alt+V, write your outline in one pane and the essay in the other.
3. Press F5 to start.
4. Press Ctrl+P after the plan, the draft and the review, to see how long each of them took.
5. Save a version with F6 before you correct the essay, and compare the two afterwards.

## All shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+N or Ctrl+T | New note |
| Ctrl+O | Open |
| Ctrl+S / Ctrl+Shift+S | Save / save as |
| Ctrl+W | Close the tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab. In split view, the other pane |
| F5 / Shift+F5 | Start or pause / reset the timer |
| Ctrl+P | Log time |
| Ctrl+; | Today's date |
| Ctrl+F or Ctrl+H | Find and replace |
| F3 / Shift+F3 | Next / previous match |
| F9 or Ctrl+Shift+C | Calculate the note |
| Ctrl+click | Open a linked note or image |
| Ctrl+E | File tree |
| F6 | Versions |
| F8 / Shift+F8 | Next / previous change |
| Alt+V / Alt+H | Split view side by side / stacked |
| Alt+P | Pin on top |
| Alt+Z | Line wrapping |
| Ctrl+L | Line numbers |
| Ctrl+scroll | Text size |
| F12 or Ctrl+Shift+Z | Zen mode |
| F11 | Full screen |
| Esc | Close what is open, or leave zen mode |

## Questions

**Windows warns me about the program.** It isn't digitally signed. Choose **More info**, then **Run anyway**.

**A link, pasted image or version doesn't work.** Save the note first.

**A result is 0.** A name in the formula isn't defined. Check its spelling, also upper and lower case.

**A file doesn't open.** Only UTF-8 text files can be opened, so that others can't be damaged.

**Does my text go online?** No. It stays on your computer.
