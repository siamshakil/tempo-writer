//! Drives the real interface without a window.

use super::*;
use egui_kittest::{Harness, kittest::Queryable as _};

fn harness() -> Harness<'static, App> {
    harness_with_step(0.25)
}

/// `step` is the time between frames.
fn harness_with_step(step: f32) -> Harness<'static, App> {
    harness_with(step, Vec::new())
}

/// Starts the app with these files on the command line.
fn harness_with(step: f32, files: Vec<PathBuf>) -> Harness<'static, App> {
    let builder = Harness::builder().with_size([900.0, 700.0]);
    let mut h = builder.with_step_dt(step).build_ui_state(
        |ui, app: &mut App| {
            let now = Instant::now();
            app.update(ui.ctx(), now);
            app.show(ui, now, None);
        },
        App::new(files, None, None),
    );
    h.run_steps(3);
    h
}

fn type_text(h: &mut Harness<'static, App>, text: &str) {
    h.event(egui::Event::Text(text.to_owned()));
    h.run_steps(3);
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn typing_updates_word_count() {
    let mut h = harness();
    h.get_by_label("Words: 0");
    type_text(&mut h, "Editing area here");
    h.get_by_label("Words: 3");
    h.get_by_label("doc 01.md*");
}

#[test]
fn timer_buttons_work() {
    let mut h = harness();
    click(&mut h, "Start");
    assert!(h.state().timer.is_running());
    click(&mut h, "Pause");
    assert!(h.state().timer.is_paused());
    click(&mut h, "Resume");
    assert!(h.state().timer.is_running());
    click(&mut h, "Reset");
    assert!(!h.state().timer.is_running() && !h.state().timer.is_paused());
}

#[test]
fn tabs_keep_their_own_text() {
    let mut h = harness();
    type_text(&mut h, "first");
    click(&mut h, "New tab");
    type_text(&mut h, "second tab");
    h.get_by_label("Words: 2");
    click(&mut h, "doc 01.md*");
    h.get_by_label("Words: 1");
    assert_eq!(h.state().docs[1].text, "second tab");
}

#[test]
fn closing_unsaved_tab_asks_first() {
    let mut h = harness();
    type_text(&mut h, "keep me");
    click(&mut h, "Close doc 01.md*");
    click(&mut h, "Cancel");
    assert_eq!(h.state().docs[0].text, "keep me");
    // The editor takes typing again after the dialog closes.
    type_text(&mut h, " please");
    h.get_by_label("Words: 3");
    click(&mut h, "Close doc 01.md*");
    click(&mut h, "Don't save");
    assert!(h.state().docs[0].is_pristine());
}

#[test]
fn undo_restores_text() {
    let mut h = harness();
    type_text(&mut h, "hello");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().docs[0].text, "");
    assert!(!h.state().docs[0].is_dirty());
}

#[test]
fn saves_an_existing_file_with_shortcut() {
    let path = std::env::temp_dir().join(format!("tempo-write-ui-{}.txt", std::process::id()));
    std::fs::write(&path, "old").unwrap();
    let mut h = harness();
    h.state_mut().open_path(&path);
    h.run_steps(3);
    type_text(&mut h, "new ");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(3);
    assert!(!h.state().docs[0].is_dirty());
    let saved = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(saved.contains("new ") && saved.contains("old"), "{saved}");
}

#[test]
fn font_can_be_picked_and_cleared() {
    let mut h = harness();
    type_text(&mut h, "hello");
    click(&mut h, "Menu");
    click(&mut h, "Settings");
    click(&mut h, "Appearance…");
    let name = h.state().system_fonts.as_ref().unwrap().names()[0].clone();
    click(&mut h, &name);
    assert_eq!(h.state().installed_font, name);
    click(&mut h, "Default font");
    assert_eq!(h.state().installed_font, "");
    assert_eq!(h.state().docs[0].text, "hello");
}

#[test]
fn missing_saved_font_falls_back_to_default() {
    let mut h = harness();
    h.state_mut().font = "No Such Font 123".to_owned();
    h.run_steps(3);
    assert_eq!(h.state().font, "");
    type_text(&mut h, "still works");
    h.get_by_label("Words: 2");
}

/// Slow; checks every font on this computer. Run with `cargo test -- --ignored`.
#[test]
#[ignore = "slow, depends on the installed fonts"]
fn every_installed_font_works() {
    let mut h = harness();
    type_text(&mut h, "The quick brown fox 123");
    let names = SystemFonts::load().names().to_vec();
    for name in &names {
        println!("{name}");
        h.state_mut().font.clone_from(name);
        h.run_steps(2);
        assert_eq!(&h.state().installed_font, name);
    }
    println!("{} fonts", names.len());
}

#[test]
fn themes_change_with_the_button_and_in_the_window() {
    let mut h = harness();
    for expected in [
        Theme::Sunset,
        Theme::Jade,
        Theme::Sanguine,
        Theme::Dark,
        Theme::White,
        Theme::Sky,
    ] {
        click(&mut h, "Change theme");
        assert_eq!(h.state().theme, expected);
    }
    click(&mut h, "Menu");
    click(&mut h, "Settings");
    click(&mut h, "Appearance…");
    click(&mut h, "Sunset theme");
    assert_eq!(h.state().theme, Theme::Sunset);
}

#[test]
fn log_time_appends_and_typing_continues_below() {
    let mut h = harness();
    type_text(&mut h, "first");
    click(&mut h, "Start");
    click(&mut h, "Log time");
    type_text(&mut h, "second");
    assert_eq!(h.state().docs[0].text, "first\n[00:00:00]\nsecond");
    h.get_by_label("Words: 2");
}

#[test]
fn log_time_keeps_cursor_when_editing_above_and_can_be_undone() {
    let mut h = harness();
    click(&mut h, "Start");
    h.state_mut().focus_editor = true;
    h.run_steps(3);
    type_text(&mut h, "text");
    h.key_press(Key::Home);
    h.run_steps(3);
    click(&mut h, "Log time");
    assert_eq!(h.state().docs[0].text, "text\n[00:00:00]\n");
    type_text(&mut h, "My ");
    assert_eq!(h.state().docs[0].text, "My text\n[00:00:00]\n");
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(3);
    }
    assert_eq!(h.state().docs[0].text, "text");
}

#[test]
fn ctrl_scroll_changes_font_size_within_limits() {
    let mut h = harness();
    h.hover_at(egui::pos2(450.0, 300.0));
    h.run_steps(2);
    let start = h.state().font_size;
    h.event(egui::Event::Zoom(1.2));
    h.run_steps(3);
    assert!(h.state().font_size > start);
    for _ in 0..60 {
        h.event(egui::Event::Zoom(0.7));
        h.run_steps(1);
    }
    assert_eq!(h.state().font_size, *FONT_SIZES.start());
}

fn press(h: &mut Harness<'static, App>, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(3);
}

#[test]
fn search_finds_live_and_steps() {
    let mut h = harness();
    type_text(&mut h, "cat dog cat");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "ca");
    h.get_by_label("1 of 2");
    type_text(&mut h, "t");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label("2 of 2");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label("1 of 2");
    press(&mut h, Modifiers::SHIFT, Key::Enter);
    h.get_by_label("2 of 2");
    type_text(&mut h, "x");
    h.get_by_label("No matches");
    // Typing went to the search bar, not the document.
    assert_eq!(h.state().docs[0].text, "cat dog cat");
    // After closing, typing goes to the document again.
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().search_open);
    press(&mut h, Modifiers::NONE, Key::End);
    type_text(&mut h, "s");
    assert_eq!(h.state().docs[0].text, "cat dog cats");
}

#[test]
fn replace_all_is_one_undo_step() {
    let mut h = harness();
    type_text(&mut h, "cat dog cat");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "cat");
    h.state_mut().search.replacement = "bird".to_owned();
    click(&mut h, "Replace all");
    assert_eq!(h.state().docs[0].text, "bird dog bird");
    h.get_by_label("No matches");
    press(&mut h, Modifiers::NONE, Key::Escape);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(h.state().docs[0].text, "cat dog cat");
}

#[test]
fn replace_one_moves_to_the_next() {
    let mut h = harness();
    type_text(&mut h, "a b a b a");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "a");
    h.state_mut().search.set_anchor(0);
    h.state_mut().search.replacement = "aa".to_owned();
    h.run_steps(2);
    click(&mut h, "Replace");
    click(&mut h, "Replace");
    assert_eq!(h.state().docs[0].text, "aa b aa b a");
}

#[test]
fn editing_while_searching_keeps_highlights_valid() {
    let mut h = harness();
    type_text(&mut h, "Это cat это cat");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "cat");
    h.state_mut().focus_editor = true;
    h.run_steps(3);
    press(&mut h, Modifiers::COMMAND, Key::A);
    type_text(&mut h, "я");
    h.get_by_label("No matches");
    type_text(&mut h, " cat");
    h.get_by_label("1 of 1");
    click(&mut h, "New tab");
    h.get_by_label("No matches");
}

#[test]
fn half_typed_regex_shows_an_error() {
    let mut h = harness();
    type_text(&mut h, "one");
    press(&mut h, Modifiers::COMMAND, Key::F);
    click(&mut h, "Regex");
    h.state_mut().search.query = "(on".to_owned();
    h.run_steps(3);
    h.get_by_label("unclosed group");
    h.state_mut().search.query = "(on)e".to_owned();
    h.run_steps(3);
    h.get_by_label("1 of 1");
}

#[test]
fn copy_matches_puts_all_matches_on_the_clipboard() {
    let mut h = harness();
    type_text(&mut h, "cat dog Cat");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "cat");
    h.get_by_label("Copy matches").click();
    let mut copied = Vec::new();
    for _ in 0..4 {
        h.step();
        for command in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                copied.push(text.clone());
            }
        }
    }
    assert_eq!(copied, ["cat\nCat"]);
    h.get_by_label("Copied");
}

fn temp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("tempo-app-{}-{name}", std::process::id()))
}

#[test]
fn undo_goes_back_a_few_words_not_everything() {
    let mut h = harness();
    // Steady typing for about 15 seconds, without a pause.
    for _ in 0..60 {
        h.event(egui::Event::Text("word ".to_owned()));
        h.input_mut().time = Some(h.input().time.unwrap_or(0.0) + 0.25);
        h.step();
    }
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    let left = h.state().docs[0].words();
    assert!((45..60).contains(&left), "{left} words left");
}

#[test]
fn asks_before_overwriting_another_programs_changes() {
    let path = temp("changed.txt");
    std::fs::write(&path, "mine").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();
    let mut h = harness();
    h.state_mut().open_path(&path);
    h.run_steps(3);
    type_text(&mut h, "x");
    std::fs::write(&path, "theirs").unwrap();

    press(&mut h, Modifiers::COMMAND, Key::S);
    click(&mut h, "Cancel");
    assert_eq!(read(), "theirs");
    assert!(h.state().docs[0].is_dirty());

    // Closing the tab asks too, and then really closes it.
    press(&mut h, Modifiers::COMMAND, Key::W);
    click(&mut h, "Save");
    assert_eq!(read(), "theirs");
    click(&mut h, "Overwrite");
    assert!(read().contains('x') && read().contains("mine"));
    assert!(h.state().docs[0].is_pristine());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn quitting_with_a_changed_file_saves_everything_after_yes() {
    let (a, b) = (temp("quit-a.txt"), temp("quit-b.txt"));
    let mut h = harness();
    for path in [&a, &b] {
        std::fs::write(path, "old").unwrap();
        h.state_mut().open_path(path);
        h.run_steps(3);
        type_text(&mut h, "new");
    }
    std::fs::write(&a, "theirs").unwrap();
    h.state_mut().dialog = Some(Dialog::Quit);
    h.run_steps(2);
    click(&mut h, "Save");
    assert!(!h.state().quitting);
    click(&mut h, "Overwrite");
    assert!(h.state().quitting);
    for path in [&a, &b] {
        assert!(std::fs::read_to_string(path).unwrap().contains("new"));
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_file_cannot_end_up_in_two_tabs() {
    let (a, b) = (temp("two-a.txt"), temp("two-b.txt"));
    let mut h = harness();
    for path in [&a, &b] {
        std::fs::write(path, path.display().to_string()).unwrap();
        h.state_mut().open_path(path);
    }
    assert!(!h.state_mut().save_to(1, &a));
    assert!(matches!(h.state().dialog, Some(Dialog::Error(_))));
    assert_eq!(
        std::fs::read_to_string(&a).unwrap(),
        a.display().to_string()
    );
    h.state_mut().open_path(&a);
    assert_eq!((h.state().docs.len(), h.state().active), (2, 0));
    for path in [&a, &b] {
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn text_comes_back_after_a_crash_but_not_after_closing() {
    let dir = temp("recovery");
    let _ = std::fs::remove_dir_all(&dir);
    let start = || App::new(Vec::new(), None, Some(&dir));
    let ctx = egui::Context::default();

    let mut app = start();
    assert!(app.dialog.is_none());
    app.docs[0].text = "precious".to_owned();
    app.docs[0].text_changed();
    app.update(&ctx, Instant::now());
    drop(app); // A crash.

    let mut app = start();
    assert_eq!(app.dialog, Some(Dialog::Recovered(1)));
    assert_eq!(app.docs.len(), 1);
    assert_eq!(app.docs[0].text, "precious");
    assert!(app.docs[0].is_dirty());
    drop(app); // Another crash, right after the first.

    app = start();
    assert_eq!(app.docs[0].text, "precious");
    eframe::App::on_exit(&mut app, None);
    assert!(start().dialog.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn ctrl_f_takes_a_new_selection_while_open() {
    let mut h = harness();
    type_text(&mut h, "cat dog");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "cat");
    h.state_mut().focus_editor = true;
    h.run_steps(3);
    press(&mut h, Modifiers::NONE, Key::End);
    for _ in 0..3 {
        press(&mut h, Modifiers::SHIFT, Key::ArrowLeft);
    }
    press(&mut h, Modifiers::COMMAND, Key::F);
    assert_eq!(h.state().search.query, "dog");
    // From the search bar itself, it closes the search, and opens it again with the query.
    press(&mut h, Modifiers::COMMAND, Key::F);
    assert!(!h.state().search_open);
    press(&mut h, Modifiers::COMMAND, Key::F);
    assert!(h.state().search_open);
    assert_eq!(h.state().search.query, "dog");
}

#[test]
fn the_window_can_be_pinned_and_put_back() {
    let mut h = harness();
    type_text(&mut h, "text");
    click(&mut h, "Pin on top");
    assert!(h.state().unpinned.is_some());
    press(&mut h, Modifiers::ALT, Key::P);
    assert!(h.state().unpinned.is_none());
    assert_eq!(h.state().docs[0].text, "text");
}

#[test]
fn counts_selected_words_and_speed() {
    let mut h = harness();
    type_text(&mut h, "before ");
    let start = Instant::now();
    let ctx = h.ctx.clone();
    h.state_mut().run(Command::ToggleTimer, &ctx, start, None);
    type_text(&mut h, "one two three");
    let app = h.state();
    assert_eq!(app.speed(start + Duration::from_secs(5)), None);
    // Only the three words written since the start count.
    assert_eq!(app.speed(start + Duration::from_secs(30)), Some(6));
    press(&mut h, Modifiers::COMMAND, Key::A);
    assert_eq!(h.state().selected_words(&ctx), 4);
}

#[test]
fn line_length_follows_the_setting() {
    let mut h = harness();
    let widest = |h: &mut Harness<'static, App>| {
        h.run_steps(3);
        let id = editor_id(&h.state().docs[0]);
        h.ctx.read_response(id).unwrap().rect.width()
    };
    h.state_mut().text_width = 40;
    let narrow = widest(&mut h);
    h.state_mut().text_width = 60;
    let wide = widest(&mut h);
    assert!((wide / narrow - 1.5).abs() < 0.05, "{narrow} {wide}");
    h.state_mut().full_width = true;
    assert!(widest(&mut h) > 780.0);
}

#[test]
fn a_remembered_font_file_is_enough() {
    let mut h = harness();
    let fonts = SystemFonts::load();
    let name = fonts.names()[0].clone();
    let file = fonts.install(&h.ctx, &name).unwrap();
    h.state_mut().font.clone_from(&name);
    h.state_mut().font_file = Some(file.clone());
    h.run_steps(3);
    assert_eq!(h.state().installed_font, name);
    assert!(h.state().system_fonts.is_none(), "read all fonts");
    // A file that is gone: falls back to searching all fonts.
    h.state_mut().installed_font.clear();
    h.state_mut().font_file = Some(temp("no-such-font.ttf"));
    h.run_steps(3);
    assert_eq!(h.state().font_file, Some(file));
}

/// Position and size of the text box.
fn editor_rect(h: &mut Harness<'static, App>) -> egui::Rect {
    h.run_steps(3);
    let id = editor_id(&h.state().docs[0]);
    h.ctx.read_response(id).unwrap().rect
}

#[test]
fn wrapping_can_be_turned_off() {
    let mut h = harness();
    type_text(&mut h, &"many words in one line ".repeat(30));
    let wrapped = editor_rect(&mut h);
    press(&mut h, Modifiers::ALT, Key::Z);
    assert!(!h.state().wrap);
    let long = editor_rect(&mut h);
    assert!(long.width() > 2000.0 && wrapped.width() < 900.0);
    // The cursor is at the end of the line, so the view has moved there.
    assert!(long.left() < 0.0, "{long}");
    press(&mut h, Modifiers::ALT, Key::Z);
    h.run_steps(5);
    assert_eq!(editor_rect(&mut h), wrapped);
    assert!(!h.state().docs[0].text.contains('Z'));
}

#[test]
fn line_numbers_make_room_and_count_lines_not_rows() {
    let mut h = harness();
    type_text(&mut h, "one\n\nthree\n");
    let without = editor_rect(&mut h);
    press(&mut h, Modifiers::COMMAND, Key::L);
    assert!(h.state().line_numbers);
    assert!(editor_rect(&mut h).left() > without.left());

    let galley = h.ctx.fonts_mut(|f| {
        let long = "word ".repeat(50);
        let font = egui::FontId::proportional(18.0);
        f.layout(
            format!("{long}\n\nthird\n"),
            font,
            egui::Color32::BLACK,
            200.0,
        )
    });
    assert!(galley.rows.len() > 6);
    let lines: Vec<_> = view::numbered_rows(&galley.rows, 100.0).collect();
    assert_eq!(lines.iter().map(|l| l.0).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert_eq!(lines[0].1.min, 100.0);
    assert!(lines[0].1.span() > 5.0 * lines[1].1.span());
}

#[test]
fn zen_mode_hides_the_bars_until_the_mouse_reaches_them() {
    let mut h = harness();
    let bars = |h: &Harness<'static, App>| {
        let there = |name| h.query_by_label(name).is_some();
        (there("Change theme"), there("Menu"))
    };
    let mouse = |h: &mut Harness<'static, App>, y| {
        h.event(egui::Event::PointerMoved(egui::pos2(450.0, y)));
        h.run_steps(20);
    };
    assert_eq!(bars(&h), (true, true));
    press(&mut h, Modifiers::NONE, Key::F12);
    mouse(&mut h, 350.0);
    assert_eq!(bars(&h), (false, false));
    type_text(&mut h, "still writing");
    assert_eq!(h.state().docs[0].text, "still writing");
    mouse(&mut h, 3.0);
    assert_eq!(bars(&h), (true, false));
    mouse(&mut h, 695.0);
    assert_eq!(bars(&h), (false, true));
    // Moving within the bar keeps it, and it works.
    mouse(&mut h, 630.0);
    click(&mut h, "Start");
    assert!(h.state().timer.is_running());
    mouse(&mut h, 350.0);
    assert_eq!(bars(&h), (false, false));
    // Esc closes the search bar first.
    press(&mut h, Modifiers::COMMAND, Key::F);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().zen);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(bars(&h), (true, true));
}

#[test]
fn each_wheel_step_glides_three_lines() {
    for x in [450.0, 20.0] {
        for wrap in [true, false] {
            let mut h = harness_with_step(1.0 / 60.0);
            h.state_mut().wrap = wrap;
            h.state_mut().docs[0].text = "line\n".repeat(200);
            let top = editor_rect(&mut h).top();
            h.event(egui::Event::PointerMoved(egui::pos2(x, 300.0)));
            h.step();
            // Four quick steps, still moving when the next one comes.
            for _ in 0..4 {
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: Modifiers::NONE,
                });
                h.run_steps(5);
            }
            h.step();
            // The movement finishes, even without the mouse.
            h.event(egui::Event::PointerGone);
            let id = editor_id(&h.state().docs[0]);
            let mut moved = vec![];
            for _ in 0..80 {
                h.step();
                moved.push(top - h.ctx.read_response(id).unwrap().rect.top());
            }
            let font = fonts::editor(&h.ctx, "", 18.0);
            let lines = 4.0 * 3.0 * h.ctx.fonts_mut(|f| f.row_height(&font));
            let end = *moved.last().unwrap();
            assert!(
                (end - lines).abs() < 1.5,
                "x {x}, wrap {wrap}: {end}, not {lines}"
            );
            assert!(moved.is_sorted(), "went back: {moved:?}");
            assert!(
                moved
                    .iter()
                    .filter(|m| **m > 1.0 && **m < end - 1.0)
                    .count()
                    >= 3
            );
        }
    }
}

#[test]
fn pomodoro_ends_with_a_tomato_where_it_was_started() {
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut app = App::new(Vec::new(), None, None);
    app.docs[0].text = "half a wo".to_owned();
    app.docs[0].text_changed();
    let id = editor_id(&app.docs[0]);
    let mut state = TextEditState::default();
    let cursor = Some(CCursorRange::one(CCursor::new(9)));
    state.cursor.set_char_range(cursor);
    state.store(&ctx, id);

    app.run(Command::StartPomodoro, &ctx, start, None);
    app.new_tab();
    app.update(&ctx, start + Duration::from_secs(25 * 60 - 1));
    assert_eq!(app.docs[0].text, "half a wo");
    app.update(&ctx, start + Duration::from_secs(25 * 60));
    app.update(&ctx, start + Duration::from_secs(25 * 60 + 1));
    assert_eq!(app.docs[0].text, "half a wo\n🍅");
    assert_eq!(app.docs[1].text, "");
    // Typing goes on in the middle of the word.
    let state = TextEditState::load(&ctx, id).unwrap();
    assert_eq!(state.cursor.char_range(), cursor);
}

#[test]
fn pomodoro_button_does_not_interrupt_another_timer() {
    let mut h = harness();
    click(&mut h, "Start");
    click(&mut h, "Pomodoro");
    assert!(!h.state().timer.is_pomodoro());
    click(&mut h, "Reset");
    click(&mut h, "Pomodoro");
    assert!(h.state().timer.is_pomodoro() && h.state().timer.is_running());
}

#[test]
fn countdown_length_can_be_typed_in_seconds() {
    let mut h = harness();
    click(&mut h, "Count up");
    click(&mut h, "Count down");
    h.get_by_role(egui::accesskit::Role::SpinButton).click();
    h.run_steps(3);
    press(&mut h, Modifiers::COMMAND, Key::A);
    type_text(&mut h, "27s");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(h.state().timer.target_seconds(), 27);
}

#[test]
fn counting_up_can_have_a_fixed_time() {
    let mut h = harness();
    click(&mut h, "Count up");
    h.get_by_role(egui::accesskit::Role::SpinButton).click();
    h.run_steps(3);
    press(&mut h, Modifiers::COMMAND, Key::A);
    type_text(&mut h, "5m");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(h.state().timer.limit_seconds(), 300);
    assert_eq!(h.state().timer.mode(), crate::timer::Mode::CountUp);
    click(&mut h, "40");
    assert_eq!(h.state().timer.limit_seconds(), 2400);
    click(&mut h, "No end");
    assert_eq!(h.state().timer.limit_seconds(), 0);
}

#[test]
fn log_time_and_zen_mode_have_shortcuts() {
    let mut h = harness();
    type_text(&mut h, "first");
    press(&mut h, Modifiers::NONE, Key::F5);
    press(&mut h, Modifiers::COMMAND, Key::P);
    assert_eq!(h.state().docs[0].text, "first\n[00:00:00]\n");
    press(&mut h, CTRL_SHIFT, Key::Z);
    assert!(h.state().zen);
    // Not a redo or undo.
    assert_eq!(h.state().docs[0].text, "first\n[00:00:00]\n");
    press(&mut h, CTRL_SHIFT, Key::Z);
    assert!(!h.state().zen);
}

#[test]
fn logs_show_the_time_since_the_last_one() {
    let ctx = egui::Context::default();
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    let mut app = App::new(Vec::new(), None, None);
    let log = |app: &mut App, seconds| app.run(Command::LogTime, &ctx, at(seconds), None);
    app.run(Command::ToggleTimer, &ctx, start, None);
    for seconds in [0, 30, 120] {
        log(&mut app, seconds);
    }
    let text = "[00:00:00]\n[00:00:30] +30s\n[00:02:00] +1m 30s\n";
    assert_eq!(app.docs[0].text, text);
    assert_eq!(app.docs[0].words(), 0);

    // A deleted log doesn't count, and another document has its own.
    app.docs[0].text = "[00:00:00]\n[00:00:30] +30s\n".to_owned();
    log(&mut app, 150);
    assert!(app.docs[0].text.ends_with("\n[00:02:30] +2m\n"));
    app.new_tab();
    log(&mut app, 160);
    assert_eq!(app.docs[1].text, "[00:02:40]\n");

    // Still the timer's time while paused. A new run starts afresh.
    app.run(Command::ToggleTimer, &ctx, at(170), None);
    log(&mut app, 500);
    assert!(app.docs[1].text.ends_with("\n[00:02:50] +10s\n"));
    app.run(Command::ResetTimer, &ctx, at(500), None);
    app.run(Command::ToggleTimer, &ctx, at(500), None);
    log(&mut app, 505);
    assert!(app.docs[1].text.ends_with("\n[00:00:05]\n"));

    // Counting down: the time left, and the time that passed.
    app.run(Command::ResetTimer, &ctx, at(600), None);
    app.timer.set_mode(crate::timer::Mode::CountDown);
    app.timer.set_target_seconds(60);
    app.run(Command::ToggleTimer, &ctx, at(600), None);
    log(&mut app, 610);
    log(&mut app, 625);
    assert!(
        app.docs[1]
            .text
            .ends_with("\n[00:00:50]\n[00:00:35] +15s\n")
    );
}

#[test]
fn without_a_timer_the_clock_is_logged() {
    let mut h = harness();
    type_text(&mut h, "text");
    let before = clock();
    press(&mut h, Modifiers::COMMAND, Key::P);
    let options = [before, clock()].map(|time| format!("text\n[{time}]\n"));
    assert!(options.contains(&h.state().docs[0].text));
    h.get_by_label("Words: 1");
}

#[test]
fn the_menu_fits_in_the_smallest_window() {
    let mut h = harness();
    h.set_size(egui::vec2(770.0, 520.0));
    h.run_steps(3);
    click(&mut h, "Menu");
    // Both menus fit next to each other.
    click(&mut h, "View");
    for item in ["New", "Settings", "File tree", "Zen mode"] {
        let rect = h.get_by_label(item).rect();
        assert!(rect.top() >= 0.0 && rect.bottom() <= 520.0, "{item} {rect}");
        assert!(rect.left() >= 0.0 && rect.right() <= 770.0, "{item} {rect}");
    }
    click(&mut h, "Zen mode");
    assert!(h.state().zen && h.query_by_label("Settings").is_none());
}

fn double_click(h: &mut Harness<'static, App>, label: &str) {
    let pos = h.get_by_label(label).rect().center();
    h.event(egui::Event::PointerMoved(pos));
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
}

#[test]
fn tabs_can_be_renamed_with_a_double_click_or_from_the_menu() {
    // Fast enough for a double-click.
    let mut h = harness_with_step(0.05);
    type_text(&mut h, "text");
    click(&mut h, "New tab");
    double_click(&mut h, "doc 01.md*");
    assert_eq!(h.state().active, 0);
    type_text(&mut h, "essay");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label("essay.md*");
    // Typing goes on in the text.
    type_text(&mut h, " more");
    assert!(h.state().docs[0].text.contains(" more"));

    // Esc keeps the old name, and does nothing else.
    press(&mut h, Modifiers::COMMAND, Key::F);
    click(&mut h, "Menu");
    click(&mut h, "Rename…");
    type_text(&mut h, "wrong");
    press(&mut h, Modifiers::NONE, Key::Escape);
    h.get_by_label("essay.md*");
    assert!(h.state().rename.is_none() && h.state().search_open);

    // A shortcut takes the name first.
    click(&mut h, "Menu");
    click(&mut h, "Rename…");
    type_text(&mut h, "letter");
    press(&mut h, Modifiers::COMMAND, Key::N);
    assert_eq!(h.state().docs[0].name(), "letter.md");

    // A name that is not possible.
    click(&mut h, "Menu");
    click(&mut h, "Rename…");
    type_text(&mut h, "a/b");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(matches!(h.state().dialog, Some(Dialog::Error(_))));
    click(&mut h, "OK");
    assert_eq!(h.state().docs[2].name(), "doc 03.md");
    assert!(h.state().docs[2].text.is_empty());
}

fn text_box(h: &Harness<'static, App>, index: usize) -> egui::Rect {
    let id = editor_id(&h.state().docs[index]);
    h.ctx.read_response(id).unwrap().rect
}

fn click_at(h: &mut Harness<'static, App>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(3);
}

#[test]
fn split_view_writes_in_the_pane_that_was_clicked() {
    let mut h = harness();
    type_text(&mut h, "left");
    press(&mut h, Modifiers::ALT, Key::V);
    // With only one document, the other pane gets a new one.
    assert_eq!((h.state().docs.len(), h.state().active), (2, 0));
    let (left, right) = (text_box(&h, 0), text_box(&h, 1));
    assert!(left.right() < right.left() && left.top() == right.top());
    type_text(&mut h, " side");
    click_at(&mut h, right.center());
    type_text(&mut h, "one two three");
    h.get_by_label("Words: 3");
    press(&mut h, Modifiers::COMMAND, Key::Tab);
    type_text(&mut h, "s");
    h.get_by_label("Words: 2");
    let texts: Vec<_> = h.state().docs.iter().map(|d| d.text.clone()).collect();
    assert_eq!(texts, ["left sides", "one two three"]);
    press(&mut h, Modifiers::NONE, Key::F5);
    // The panes stayed where they were.
    assert_eq!((text_box(&h, 0), text_box(&h, 1)), (left, right));
    // Undo and Log time only change the active document.
    press(&mut h, Modifiers::COMMAND, Key::P);
    assert_eq!(h.state().docs[0].text, "left sides\n[00:00:00]\n");
    assert_eq!(h.state().docs[1].text, "one two three");

    press(&mut h, Modifiers::ALT, Key::H);
    assert!(text_box(&h, 0).bottom() < text_box(&h, 1).top());
    press(&mut h, Modifiers::ALT, Key::H);
    assert!(h.state().split.is_none());
    assert_eq!((h.state().docs.len(), h.state().active), (2, 0));
}

#[test]
fn shortcuts_with_alt_do_not_type_their_letter() {
    let mut h = harness();
    type_text(&mut h, "text");
    for (key, letter) in [(Key::V, "v"), (Key::H, "h"), (Key::Z, "z")] {
        // What really arrives from Windows, in one frame, unlike with `press`. The last letter was typed
        // right after the shortcut, and has to stay.
        let events = &mut h.input_mut().events;
        events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        });
        events.push(egui::Event::Text(letter.to_owned()));
        events.push(egui::Event::Text("!".to_owned()));
        h.run_steps(3);
    }
    assert_eq!(h.state().docs[0].text, "text!!!");
    assert!(!h.state().wrap);
    assert_eq!(h.state().split.unwrap().direction, Direction::Stacked);
}

#[test]
fn search_in_split_view_follows_the_active_pane() {
    let mut h = harness();
    type_text(&mut h, "cat cat");
    press(&mut h, Modifiers::ALT, Key::V);
    press(&mut h, Modifiers::COMMAND, Key::Tab);
    type_text(&mut h, "cat");
    press(&mut h, Modifiers::COMMAND, Key::F);
    type_text(&mut h, "cat");
    h.get_by_label("1 of 1");
    let left = text_box(&h, 0).center();
    click_at(&mut h, left);
    assert_eq!((h.state().active, h.state().search.matches().len()), (0, 2));
}

#[test]
fn tabs_and_split_view_never_show_a_document_twice() {
    let mut h = harness();
    for _ in 0..2 {
        press(&mut h, Modifiers::COMMAND, Key::N);
    }
    let shown = |h: &Harness<'static, App>| {
        let app = h.state();
        let split = app.split.unwrap();
        let active = app.docs[app.active].id;
        assert!(app.docs.iter().any(|d| d.id == split.other));
        assert_ne!(active, split.other);
        if split.second {
            (split.other, active)
        } else {
            (active, split.other)
        }
    };
    click(&mut h, "doc 01.md");
    press(&mut h, Modifiers::ALT, Key::V);
    assert_eq!(shown(&h), (1, 2));
    // The one in the other pane: goes there.
    press(&mut h, Modifiers::COMMAND, Key::Tab);
    assert_eq!((shown(&h), h.state().active), ((1, 2), 1));
    // One that is not on screen: replaces the active one.
    click(&mut h, "doc 03.md");
    assert_eq!((shown(&h), h.state().active), ((1, 3), 2));
    // Closing the active one, and then the other one.
    press(&mut h, Modifiers::COMMAND, Key::W);
    assert_eq!(shown(&h), (1, 2));
    press(&mut h, Modifiers::COMMAND, Key::N);
    assert_eq!(shown(&h), (1, 4));
    click(&mut h, "Close doc 01.md");
    assert_eq!((shown(&h), h.state().active), ((2, 4), 1));
    // Only one is left.
    click(&mut h, "Close doc 02.md");
    assert!(h.state().split.is_none());
    assert_eq!((h.state().docs.len(), h.state().active), (1, 0));
    // Closing the active one of two leaves the other.
    press(&mut h, Modifiers::ALT, Key::V);
    press(&mut h, Modifiers::COMMAND, Key::W);
    assert!(h.state().split.is_none());
    type_text(&mut h, "still works");
    assert_eq!(h.state().docs[0].text, "still works");
}

#[test]
fn panes_scroll_on_their_own_and_keep_their_place() {
    let mut h = harness_with_step(1.0 / 60.0);
    press(&mut h, Modifiers::COMMAND, Key::N);
    for doc in &mut h.state_mut().docs {
        doc.text = "line\n".repeat(200);
        doc.text_changed();
    }
    press(&mut h, Modifiers::ALT, Key::V);
    h.run_steps(3);
    // The second document is active, and so in the first pane.
    let start = (text_box(&h, 0), text_box(&h, 1));
    assert!(start.1.right() < start.0.left());
    h.event(egui::Event::PointerMoved(egui::pos2(
        start.0.center().x,
        300.0,
    )));
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, -4.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(60);
    let moved = start.0.top() - text_box(&h, 0).top();
    assert!(moved > 100.0, "{moved}");
    assert_eq!(text_box(&h, 1).top(), start.1.top());
    // Scrolling doesn't change the active pane, but Ctrl+E does. It scrolls nothing.
    assert_eq!(h.state().active, 1);
    press(&mut h, Modifiers::COMMAND, Key::Tab);
    h.run_steps(20);
    assert_eq!(h.state().active, 0);
    assert_eq!(start.0.top() - text_box(&h, 0).top(), moved);
    // Neither does closing the split view, apart from the space for the name.
    press(&mut h, Modifiers::ALT, Key::V);
    h.run_steps(20);
    let after = start.0.top() - text_box(&h, 0).top();
    assert!((after - moved).abs() < 15.0, "{after}, not {moved}");
}

#[test]
fn divider_resizes_the_panes_and_zen_mode_shows_one() {
    let mut h = harness();
    press(&mut h, Modifiers::ALT, Key::V);
    let before = text_box(&h, 0).width();
    let from = h.get_by_label("Resize panes").rect().center();
    h.event(egui::Event::PointerMoved(from));
    h.step();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(button(from, true));
    h.step();
    for x in [20.0, 60.0, 100.0] {
        h.event(egui::Event::PointerMoved(from + egui::vec2(x, 0.0)));
        h.step();
    }
    h.event(button(from + egui::vec2(100.0, 0.0), false));
    h.run_steps(3);
    let wider = text_box(&h, 0).width() - before;
    assert!((wider - 100.0).abs() < 3.0, "{wider}");
    // Never too small to use.
    h.state_mut().split.as_mut().unwrap().ratio = 0.0;
    h.state_mut().line_numbers = true;
    h.run_steps(3);
    assert!(text_box(&h, 0).width() > 80.0);

    press(&mut h, Modifiers::NONE, Key::F12);
    assert!(text_box(&h, 0).width() > 500.0);
    press(&mut h, Modifiers::NONE, Key::F12);
    assert!(h.state().split.is_some() && text_box(&h, 0).width() < 300.0);
}

#[test]
fn page_keys_move_the_cursor_and_the_view() {
    let mut h = harness();
    // Every third line is empty, which must not lose the column.
    let line = |i: usize| if i.is_multiple_of(3) { "" } else { "some text" };
    h.state_mut().docs[0].text = (0..200).map(|i| format!("{}\n", line(i))).collect();
    let top = editor_rect(&mut h).top();
    let id = editor_id(&h.state().docs[0]);
    let range = |h: &Harness<'static, App>| {
        let state = TextEditState::load(&h.ctx, id).unwrap();
        state.cursor.char_range().unwrap()
    };
    // The start of the second line, then five letters in.
    press(&mut h, Modifiers::COMMAND, Key::Home);
    press(&mut h, Modifiers::NONE, Key::ArrowDown);
    for _ in 0..5 {
        press(&mut h, Modifiers::NONE, Key::ArrowRight);
    }
    let start = range(&h).primary;
    let place = |h: &Harness<'static, App>| {
        let text = &h.state().docs[0].text;
        let before = &text[..byte_offset(text, range(h).primary)];
        let line = before.matches('\n').count();
        (line, before.len() - before.rfind('\n').map_or(0, |i| i + 1))
    };
    assert_eq!(place(&h), (1, 5));

    press(&mut h, Modifiers::NONE, Key::PageDown);
    h.run_steps(10);
    let (line, _) = place(&h);
    assert!((12..40).contains(&line), "{line}");
    let moved = top - editor_rect(&mut h).top();
    let font = fonts::editor(&h.ctx, "", 18.0);
    let row = h.ctx.fonts_mut(|f| f.row_height(&font));
    assert!((moved - (line - 1) as f32 * row).abs() < 2.0, "{moved}");

    press(&mut h, Modifiers::NONE, Key::PageUp);
    h.run_steps(10);
    assert_eq!(range(&h).primary, start);
    assert!((editor_rect(&mut h).top() - top).abs() < 2.0);

    press(&mut h, Modifiers::SHIFT, Key::PageDown);
    assert_eq!(range(&h).secondary, start);
    assert!(h.state().selected_words(&h.ctx) > 10);
    // Past the end is the end.
    for _ in 0..30 {
        press(&mut h, Modifiers::NONE, Key::PageDown);
    }
    assert_eq!(place(&h), (200, 0));
}

#[test]
fn motion_window_changes_scrolling_and_the_cursor() {
    let mut h = harness();
    click(&mut h, "Menu");
    click(&mut h, "Settings");
    click(&mut h, "Motion…");
    assert!(h.query_all_by_label("Soft stop").next().is_some());
    h.state_mut().motion.stop = 95.0;
    h.state_mut().motion.cursor_ms = 0.0;
    h.run_steps(3);
    click(&mut h, "Default motion");
    assert_eq!(h.state().motion, Motion::default());
}

#[test]
fn an_opened_file_starts_at_the_top() {
    let path = temp("start.txt");
    std::fs::write(&path, "text\n".repeat(200)).unwrap();
    let mut h = harness();
    h.state_mut().open_path(&path);
    let top = editor_rect(&mut h).top();
    type_text(&mut h, "x");
    assert!(h.state().docs[0].text.starts_with("xtext"));
    assert_eq!(editor_rect(&mut h).top(), top);
    std::fs::remove_file(&path).unwrap();
}

/// A vault in a folder of its own, with these notes. Removed at the end of the test.
struct Vault(PathBuf);

impl Vault {
    fn new(name: &str, notes: &[(&str, &str)]) -> Self {
        let vault = Self(temp(name));
        let _ = std::fs::remove_dir_all(&vault.0);
        std::fs::create_dir_all(vault.0.join(".obsidian")).unwrap();
        for (note, text) in notes {
            let path = vault.0.join(note);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        vault
    }

    fn open(&self, notes: &[&str]) -> Harness<'static, App> {
        harness_with(0.25, notes.iter().map(|note| self.0.join(note)).collect())
    }

    fn read(&self, note: &str) -> String {
        std::fs::read_to_string(self.0.join(note)).unwrap()
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn active_text(h: &Harness<'static, App>) -> String {
    let app = h.state();
    app.docs[app.active].text.clone()
}

fn notice<'a>(h: &'a Harness<'static, App>) -> &'a str {
    h.state().notice.as_ref().map_or("", |(text, _)| text)
}

fn error_message<'a>(h: &'a Harness<'static, App>) -> &'a str {
    match &h.state().dialog {
        Some(Dialog::Error(message)) => message,
        other => panic!("no error: {other:?}"),
    }
}

#[test]
fn t4_t16_calc_with_both_shortcuts_is_one_undo_step() {
    let text = "```table\na = 2\nb = a * 3\n```\n{b} {who} end";
    let done = "```table\na = 2\nb = a * 3  ==> 6\n```\n{b = 6} {who} end";
    for (modifiers, key) in [(Modifiers::NONE, Key::F9), (CTRL_SHIFT, Key::C)] {
        let mut h = harness();
        type_text(&mut h, text);
        // Before " end".
        for _ in 0..4 {
            press(&mut h, Modifiers::NONE, Key::ArrowLeft);
        }
        press(&mut h, modifiers, key);
        assert_eq!(active_text(&h), done);
        assert_eq!(notice(&h), "Calc: 2 values updated, 1 warning");
        press(&mut h, modifiers, key);
        assert_eq!(notice(&h), "Calc: up to date, 1 warning");
        press(&mut h, Modifiers::COMMAND, Key::Z);
        assert_eq!(active_text(&h), text);
        press(&mut h, Modifiers::COMMAND, Key::Y);
        assert_eq!(active_text(&h), done);
        // The cursor stayed at the same place in the text.
        press(&mut h, modifiers, key);
        type_text(&mut h, "!");
        assert!(active_text(&h).ends_with("{who}! end"));
    }
}

#[test]
fn t16_copying_still_works() {
    let mut h = harness();
    type_text(&mut h, "copy me");
    press(&mut h, Modifiers::COMMAND, Key::A);
    // What arrives from Windows for Ctrl+C, but not for Ctrl+Shift+C.
    h.event(egui::Event::Copy);
    h.step();
    let copied =
        h.output().platform_output.commands.iter().any(
            |command| matches!(command, egui::OutputCommand::CopyText(text) if text == "copy me"),
        );
    assert!(copied);
    assert_eq!(active_text(&h), "copy me");
}

#[test]
fn calc_errors_change_nothing_and_fit_on_the_screen() {
    let mut h = harness();
    let lines = "x = 1 +\n".repeat(60);
    let text = format!("```table\ngood = 1 + 1\n{lines}```\n{{good}}");
    type_text(&mut h, &text);
    click(&mut h, "Menu");
    click(&mut h, "Calculate");
    assert_eq!(active_text(&h), text);
    assert!(error_message(&h).starts_with("Line 3: expected a value after \"+\"\n"));
    assert!(h.get_by_label("OK").rect().bottom() < 700.0);
    click(&mut h, "OK");
    assert!(h.state().dialog.is_none());
}

const PART: &str = "```table\nthickness = 2 * 3  ==> 111\n```\n";
const PLATE: &str = "```table\nthk = [[part]].thickness  ==> 1\n```\nThe plate: {thk = 1}\n";

#[test]
fn t8_t14_notes_are_calculated_when_the_app_starts() {
    let vault = Vault::new("calc-open", &[("a/plate.md", PLATE), ("b/part.md", PART)]);
    let mut h = vault.open(&["a/plate.md"]);
    let done = PLATE.replace("==> 1\n", "==> 6\n").replace("= 1}", "= 6}");
    assert_eq!(active_text(&h), done);
    h.get_by_label("plate.md*");
    // Nothing is saved, and the other note is not touched.
    assert_eq!(vault.read("a/plate.md"), PLATE);
    assert_eq!(vault.read("b/part.md"), PART);
    // The cursor is at the start.
    type_text(&mut h, "x");
    assert_eq!(active_text(&h), format!("x{done}"));
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), done);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), PLATE);
    assert!(!h.state().docs[0].is_dirty());
}

#[test]
fn t15_notes_that_are_up_to_date_stay_unchanged() {
    let current = "```table\na = 1\nb = a + 1  ==> 2\n```\n{b = 2} {x}\n";
    let plain = "Only {text} and [[links]].\n";
    let vault = Vault::new("calc-same", &[("current.md", current), ("plain.md", plain)]);
    let mut h = vault.open(&["current.md", "plain.md"]);
    for (doc, text) in h.state().docs.iter().zip([current, plain]) {
        assert_eq!(
            (doc.text.as_str(), doc.is_dirty(), doc.revision()),
            (text, false, 0)
        );
    }
    assert_eq!(notice(&h), "");
    press(&mut h, Modifiers::NONE, Key::F9);
    assert_eq!(notice(&h), "Calc: up to date");
}

#[test]
fn t10_unsaved_text_of_open_notes_is_used() {
    let vault = Vault::new("calc-tabs", &[("plate.md", PLATE), ("part.md", PART)]);
    let mut h = vault.open(&["part.md", "plate.md"]);
    let part = h.state().docs[0].text.replace("2 * 3", "7 * 1");
    h.state_mut().docs[0].text.clone_from(&part);
    h.state_mut().docs[0].text_changed();
    press(&mut h, Modifiers::NONE, Key::F9);
    assert!(active_text(&h).ends_with("{thk = 7}\n"));
    assert_eq!(h.state().docs[0].text, part);
    assert_eq!(vault.read("part.md"), PART);
}

#[test]
fn errors_on_opening_are_only_a_notice() {
    let bad = "```table\nx = [[twice]].y\nz = 1 / 0\n```\n";
    let notes = [("bad.md", bad), ("a/twice.md", ""), ("b/twice.md", "")];
    let vault = Vault::new("calc-errors", &notes);
    let mut h = vault.open(&["bad.md"]);
    assert_eq!(notice(&h), "Calc: 2 errors. Press F9 for details.");
    assert!(h.state().dialog.is_none() && !h.state().docs[0].is_dirty());
    press(&mut h, Modifiers::NONE, Key::F9);
    let message = error_message(&h);
    assert!(
        message.contains("a\\twice.md, b\\twice.md\nLine 3: division"),
        "{message}"
    );

    let mut h = harness();
    type_text(&mut h, "{[[part]].thickness}");
    press(&mut h, Modifiers::NONE, Key::F9);
    assert_eq!(error_message(&h), "Line 1: Save this note first");
}

#[test]
fn t19_windows_line_endings_are_kept() {
    let text = PLATE
        .replace("[[part]].thickness", "2 * 2")
        .replace('\n', "\r\n");
    let vault = Vault::new("calc-crlf", &[("plate.md", &text)]);
    let mut h = vault.open(&["plate.md"]);
    press(&mut h, Modifiers::COMMAND, Key::S);
    let expected = text.replace("==> 1", "==> 4").replace("= 1}", "= 4}");
    assert_eq!(vault.read("plate.md"), expected);
}

/// Where a part of the active document's text is on screen.
fn place_of(h: &Harness<'static, App>, part: &str) -> egui::Pos2 {
    let app = h.state();
    let text = &app.docs[app.active].text;
    let font = fonts::editor(&h.ctx, "", 18.0);
    let galley = h
        .ctx
        .fonts_mut(|f| f.layout(text.clone(), font, egui::Color32::BLACK, f32::INFINITY));
    let start = text.find(part).unwrap();
    let [left, right] =
        [start, start + part.len()].map(|at| galley.pos_from_cursor(cursor_at(text, at)).center());
    text_box(h, app.active).min + left.lerp(right, 0.5).to_vec2()
}

fn ctrl_click(h: &mut Harness<'static, App>, pos: egui::Pos2) {
    h.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::COMMAND,
        });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(3);
}

#[test]
fn t17_t18_ctrl_click_opens_the_right_note() {
    let main = "দৈর্ঘ্য ক্ষেত্র [[one]] মোট [[two|label]] {x}\n[[gone]]\n[[#here]] [[twice]]\n";
    let notes = [
        ("main.md", main),
        ("one.md", "1"),
        ("sub/two.md", PART),
        ("a/twice.md", ""),
        ("b/twice.md", ""),
    ];
    let vault = Vault::new("links", &notes);
    let mut h = harness();
    // Bangla comes from a Windows font in the app, but is drawn as boxes here.
    h.ctx
        .set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
    h.state_mut().open_path(&vault.0.join("main.md"));
    h.run_steps(3);
    let two = place_of(&h, "[[two|label]]");

    // A normal click only places the cursor.
    click_at(&mut h, two);
    assert_eq!(h.state().docs.len(), 1);

    // The hand is only there with Ctrl, and only over a link.
    let icon = |h: &Harness<'static, App>| h.output().platform_output.cursor_icon;
    assert_eq!(icon(&h), egui::CursorIcon::Text);
    h.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
    h.run_steps(2);
    assert_eq!(icon(&h), egui::CursorIcon::PointingHand);
    let beside = place_of(&h, "[[gone]]") + egui::vec2(200.0, 0.0);
    h.event(egui::Event::PointerMoved(beside));
    h.run_steps(2);
    assert_eq!(icon(&h), egui::CursorIcon::Text);

    // Twice leads to the same tab, and notes are calculated when they open.
    for _ in 0..2 {
        ctrl_click(&mut h, two);
        assert_eq!((h.state().docs.len(), h.state().active), (2, 1));
        assert!(active_text(&h).contains("==> 6"));
        h.state_mut().select(0);
        h.run_steps(3);
    }
    let one = place_of(&h, "[[one]]");
    ctrl_click(&mut h, one);
    assert_eq!(h.state().docs[2].name(), "one.md");
    h.state_mut().select(0);
    h.run_steps(3);

    // Nothing is created for a missing note.
    ctrl_click(&mut h, beside);
    assert_eq!(notice(&h), "");
    let gone = place_of(&h, "[[gone]]");
    ctrl_click(&mut h, gone);
    assert_eq!(notice(&h), "Note \"gone\" not found");
    assert!(!vault.0.join("gone.md").exists());
    let here = place_of(&h, "[[#here]]");
    ctrl_click(&mut h, here);
    let twice = place_of(&h, "[[twice]]");
    ctrl_click(&mut h, twice);
    assert!(error_message(&h).starts_with("Several notes are called \"twice\""));
    assert_eq!(h.state().docs.len(), 3);
    assert_eq!(h.state().docs[0].text, main);
}

/// A vault with a note that has these lines, and two images.
fn image_vault(name: &str, text: &str) -> Vault {
    let vault = Vault::new(
        name,
        &[("main.md", text), ("two.md", "second"), ("bad.png", "?")],
    );
    let picture =
        |width, height| ::image::RgbImage::from_pixel(width, height, ::image::Rgb([9; 3]));
    std::fs::create_dir(vault.0.join("files")).unwrap();
    picture(1200, 600)
        .save(vault.0.join("files/wide.png"))
        .unwrap();
    picture(40, 80)
        .save(vault.0.join("small photo.jpg"))
        .unwrap();
    vault
}

/// Pictures are read in the background, so this waits for them.
fn wait_for(h: &mut Harness<'static, App>, label: &str) -> egui::Rect {
    for _ in 0..500 {
        h.step();
        if let Some(found) = h.query_by_label(label) {
            return found.rect();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{label} did not appear");
}

fn hover(h: &mut Harness<'static, App>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(4);
}

const WIDE: &str = "Preview: wide.png  1200 × 600";

#[test]
fn resting_on_an_image_link_shows_a_preview() {
    let text =
        "Some text\n![[wide.png]]\n\n![x](small%20photo.jpg)\n\n[[gone.png]] [[bad.png]] [[two]]\n";
    let vault = image_vault("image-preview", text);
    let mut h = vault.open(&["main.md"]);
    let wide = place_of(&h, "wide.png");
    h.event(egui::Event::PointerMoved(wide));
    h.step();
    assert!(h.query_by_label_contains("Preview").is_none()); // Not at once.
    let preview = wait_for(&mut h, WIDE);
    assert!(preview.top() > wide.y && preview.width() > 300.0 && preview.width() < 400.0);

    // The mouse can go onto it, but not elsewhere.
    hover(&mut h, preview.center());
    h.get_by_label(WIDE);
    hover(&mut h, preview.right_bottom() + egui::vec2(60.0, 60.0));
    assert!(h.query_by_label(WIDE).is_none());

    // A small one is not made larger.
    let small = place_of(&h, "small%20");
    hover(&mut h, small);
    let preview = wait_for(&mut h, "Preview: small photo.jpg  40 × 80");
    assert!(preview.height() < 130.0);
    // Typing and Esc hide it, until the mouse moves again.
    type_text(&mut h, "x");
    h.run_steps(5);
    assert!(h.query_by_label_contains("Preview").is_none());
    hover(&mut h, small + egui::vec2(2.0, 0.0));
    h.get_by_label_contains("Preview: small");
    press(&mut h, Modifiers::NONE, Key::Escape);
    h.run_steps(5);
    assert!(h.query_by_label_contains("Preview").is_none());
    type_text(&mut h, "y"); // The editor still has the keyboard.
    assert_eq!(active_text(&h).lines().next(), Some("xySome text"));

    let link = place_of(&h, "gone.png");
    hover(&mut h, link);
    h.get_by_label("Preview: Image \"gone.png\" not found");
    let link = place_of(&h, "bad.png");
    hover(&mut h, link);
    for _ in 0..500 {
        if h.query_by_label_contains("Could not show").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.get_by_label_contains("Could not show this image");
    let link = place_of(&h, "[[two]]");
    hover(&mut h, link);
    assert!(h.query_by_label_contains("Preview").is_none());
}

fn paste_image(h: &mut Harness<'static, App>, color: egui::Color32) {
    let picture = egui::ColorImage::filled([120, 60], color);
    h.event(egui::Event::PasteImage(std::sync::Arc::new(picture)));
    h.run_steps(3);
}

#[test]
fn pasted_images_get_a_name_and_a_link() {
    let vault = Vault::new("paste-image", &[("sub/my note.md", "Before  after\n")]);
    let folder = vault.0.join("sub/my note-assets");
    let mut h = vault.open(&["sub/my note.md"]);
    let before = place_of(&h, "Before ");
    click_at(&mut h, before + egui::vec2(200.0, 0.0)); // The end of the line.

    // Typing goes on after the note's name, and Enter confirms.
    paste_image(&mut h, egui::Color32::RED);
    assert_eq!(h.state().pasted.as_ref().unwrap().text, "my note-");
    assert!(!folder.exists());
    type_text(&mut h, "plan");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(notice(&h), "Image saved as my note-plan.jpg");
    assert_eq!(active_text(&h), "Before  after![[my note-plan.jpg]]\n");
    assert!(folder.join("my note-plan.jpg").is_file() && h.state().dialog.is_none());
    type_text(&mut h, " x");

    // A taken or impossible name can be corrected.
    paste_image(&mut h, egui::Color32::RED);
    type_text(&mut h, "plan.png");
    click(&mut h, "Confirm");
    h.get_by_label("There is already an image named my note-plan.jpg.");
    type_text(&mut h, "?");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label_contains("A file name can't contain");
    press(&mut h, Modifiers::NONE, Key::Backspace);
    for _ in 0..4 {
        press(&mut h, Modifiers::NONE, Key::Backspace);
    }
    type_text(&mut h, "[2]");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_label_contains("The name can't contain");
    // Cancel and Esc save nothing.
    click(&mut h, "Cancel");
    paste_image(&mut h, egui::Color32::RED);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().dialog.is_none() && h.state().pasted.is_none());
    let text = "Before  after![[my note-plan.jpg]] x\n";
    assert_eq!(active_text(&h), text);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    // The link works at once, and one undo takes it back. The file stays.
    let link = place_of(&h, "note-plan");
    hover(&mut h, link);
    wait_for(&mut h, "Preview: my note-plan.jpg  120 × 60");
    type_text(&mut h, "y");
    assert_eq!(active_text(&h), text.replace(" x", " xy"));
}

#[test]
fn pasted_images_have_a_default_name() {
    let vault = Vault::new("paste-default", &[("a.md", "")]);
    let folder = vault.0.join("a-assets");
    let mut h = vault.open(&["a.md"]);
    let mut text = String::new();
    // With the button, and without a name. The second one is in the same second.
    for (button, ending) in [("Default", ""), ("Confirm", "-2")] {
        paste_image(&mut h, egui::Color32::RED);
        let pasted = h.state_mut().pasted.as_mut().unwrap();
        let time = pasted.default.strip_prefix("a-20").unwrap();
        assert!(time.len() == 15 && time.matches('-').count() == 3, "{time}");
        pasted.default = "a-2026-12-28-101530".to_owned();
        click(&mut h, button);
        let name = format!("a-2026-12-28-101530{ending}.jpg");
        assert!(folder.join(&name).is_file(), "{name}");
        text += &format!("![[{name}]]");
        assert_eq!(active_text(&h), text);
    }
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), "![[a-2026-12-28-101530.jpg]]");

    // There is no question for an empty image, in the search box, or without a file.
    paste_image(&mut h, egui::Color32::TRANSPARENT);
    assert_eq!(notice(&h), "The copied image is empty");
    press(&mut h, Modifiers::COMMAND, Key::F);
    paste_image(&mut h, egui::Color32::RED);
    assert!(h.state().dialog.is_none());
    press(&mut h, Modifiers::NONE, Key::Escape);
    click(&mut h, "New tab");
    paste_image(&mut h, egui::Color32::RED);
    assert_eq!(notice(&h), "Save this note first to paste images");
    assert!(h.state().dialog.is_none());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn a_failed_paste_changes_nothing() {
    // A file is in the way of the folder.
    let vault = Vault::new("paste-fails", &[("a.md", "text"), ("a-assets", "")]);
    let mut h = vault.open(&["a.md"]);
    paste_image(&mut h, egui::Color32::RED);
    click(&mut h, "Default");
    h.get_by_label_contains("Could not save it");
    click(&mut h, "Cancel");
    assert_eq!(active_text(&h), "text");
}

#[test]
fn images_are_suggested_in_links() {
    let vault = image_vault("suggest-images", "");
    let mut h = vault.open(&["main.md"]);
    type_text(&mut h, "![[");
    let mut all = suggested(&h);
    all.sort();
    assert_eq!(all, ["bad.png", "small photo.jpg", "wide.png"]);
    type_text(&mut h, "wi");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(active_text(&h), "![[wide.png]]");
    // A plain link can lead to both. Formulas only use notes.
    type_text(&mut h, " [[");
    let all = suggested(&h);
    assert_eq!((all[0].as_str(), all.len()), ("two", 4));
    type_text(&mut h, "small");
    assert_eq!(suggested(&h), ["small photo.jpg"]);
    press(&mut h, Modifiers::NONE, Key::Tab);
    type_text(&mut h, " {[[");
    assert_eq!(suggested(&h), ["two"]);
}

#[test]
fn an_image_opens_next_to_the_text() {
    let text = "Some text\n![[wide.png]]\n\n![x](small%20photo.jpg)\n\n[[gone.png]]\n";
    let vault = image_vault("image-pane", text);
    let mut h = vault.open(&["main.md"]);
    let full = text_box(&h, 0).width();
    let wide = place_of(&h, "wide.png");

    // A normal click places the cursor.
    click_at(&mut h, wide);
    assert!(h.state().image.is_none());
    h.event(egui::Event::PointerMoved(wide + egui::vec2(3.0, 0.0)));
    let preview = wait_for(&mut h, WIDE);
    click_at(&mut h, preview.center());
    let pane = wait_for(&mut h, "Image: wide.png");
    assert!(h.query_by_label(WIDE).is_none());
    assert!(text_box(&h, 0).width() < full && pane.left() > text_box(&h, 0).right());
    type_text(&mut h, "Z"); // Where the click was.
    assert!(active_text(&h).contains("Z") && active_text(&h).starts_with("Some text\n![["));
    assert_eq!(h.state().docs.len(), 1);

    // The next one takes its place.
    let small = place_of(&h, "small%20");
    ctrl_click(&mut h, small);
    wait_for(&mut h, "Image: small photo.jpg");
    assert!(h.query_by_label("Image: wide.png").is_none());
    let gone = place_of(&h, "gone.png");
    ctrl_click(&mut h, gone);
    assert_eq!(notice(&h), "Image \"gone.png\" not found");
    assert!(h.state().image.is_some());

    // The search closes first.
    press(&mut h, Modifiers::COMMAND, Key::F);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().image.is_some() && !h.state().search_open);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().image.is_none());
    assert_eq!(text_box(&h, 0).width(), full);
    type_text(&mut h, "Q");
    assert!(active_text(&h).contains("Q"));

    // Zen mode has no panes.
    press(&mut h, Modifiers::NONE, Key::F12);
    let small = place_of(&h, "small%20");
    ctrl_click(&mut h, small);
    assert_eq!(notice(&h), "Leave zen mode to open images");
}

#[test]
fn an_image_covers_the_other_pane_and_gives_it_back() {
    let vault = image_vault("image-split", "![[wide.png]]\n");
    let mut h = vault.open(&["main.md", "two.md"]);
    h.state_mut().select(0);
    press(&mut h, Modifiers::ALT, Key::V);
    let split = h.state().split;
    let wide = place_of(&h, "wide.png");
    ctrl_click(&mut h, wide);
    let pane = wait_for(&mut h, "Image: wide.png");
    assert!(pane.left() > text_box(&h, 0).right());
    // The covered note opens on the side of the text, and the image stays.
    h.state_mut().select(1);
    h.run_steps(3);
    assert_eq!(h.get_by_label("Image: wide.png").rect(), pane);
    assert!(text_box(&h, 1).right() < pane.left());
    h.state_mut().select(0);
    // Stacked moves it below, and the same again closes it.
    press(&mut h, Modifiers::ALT, Key::H);
    let below = h.get_by_label("Image: wide.png").rect();
    assert!(below.top() > text_box(&h, 0).top() + 100.0 && below.width() > pane.width());
    press(&mut h, Modifiers::ALT, Key::V);
    click(&mut h, "Close image");
    assert!(h.state().image.is_none());
    assert_eq!(h.state().split, split);
    assert!(text_box(&h, 1).left() > text_box(&h, 0).right());

    // Closing tabs behind it does no harm.
    let wide = place_of(&h, "wide.png");
    ctrl_click(&mut h, wide);
    h.state_mut().close_tab(2);
    h.state_mut().close_tab(3);
    h.run_steps(3);
    h.get_by_label("Image: wide.png");
    press(&mut h, Modifiers::ALT, Key::V);
    assert!(h.state().image.is_none() && h.state().split.is_none());
}

#[test]
fn the_wheel_zooms_an_image_and_dragging_moves_it() {
    let vault = image_vault("image-zoom", "![[wide.png]]\n");
    let mut h = vault.open(&["main.md"]);
    let wide = place_of(&h, "wide.png");
    ctrl_click(&mut h, wide);
    let pane = wait_for(&mut h, "Image: wide.png");
    let zoom = |h: &Harness<'static, App>| h.state().image.as_ref().unwrap().zoom;
    // Waits until it is there.
    for _ in 0..500 {
        if h.query_by_label_contains("%").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    assert_eq!(zoom(&h), None);
    let wheel = |h: &mut Harness<'static, App>, steps: f32| {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, steps),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(8);
    };
    hover(&mut h, pane.center());
    wheel(&mut h, 5.0);
    let closer = zoom(&h).unwrap();
    assert!(closer > 0.5 && closer < 3.0, "{closer}");
    let font_size = h.state().font_size;

    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let start = pane.center();
    h.event(button(start, true));
    h.step();
    for x in [30.0, 60.0] {
        h.event(egui::Event::PointerMoved(start + egui::vec2(x, 0.0)));
        h.step();
    }
    h.event(button(start + egui::vec2(60.0, 0.0), false));
    h.run_steps(3);
    let moved = h.state().image.as_ref().unwrap().offset;
    assert!(moved.x > 20.0 && moved.y == 0.0, "{moved:?}");
    // Writing goes on at once.
    type_text(&mut h, "x");
    assert!(active_text(&h).contains('x'));

    hover(&mut h, pane.center());
    wheel(&mut h, -30.0);
    assert_eq!(zoom(&h), None);
    assert_eq!(h.state().image.as_ref().unwrap().offset, egui::Vec2::ZERO);
    assert_eq!(h.state().font_size, font_size);
}

#[test]
fn links_are_coloured_with_and_without_a_search() {
    let p = Theme::Sky.palette();
    let font = FontId::proportional(18.0);
    let text = "বাংলা [[note]] note";
    let parts = |search: Option<&Search>| {
        let job = view::highlight(text, search, &[], &[], &font, &p);
        assert_eq!(job.text, text);
        let parts = job.sections.iter().map(|s| {
            let range = s.byte_range.start.0..s.byte_range.end.0;
            (
                &text[range],
                s.format.color == p.accent,
                s.format.background != egui::Color32::TRANSPARENT,
            )
        });
        parts.collect::<Vec<_>>()
    };
    assert_eq!(
        parts(None),
        [
            ("বাংলা ", false, false),
            ("[[note]]", true, false),
            (" note", false, false)
        ]
    );
    let mut search = Search::default();
    search.query = "note".to_owned();
    search.refresh(text);
    assert_eq!(
        parts(Some(&search)),
        [
            ("বাংলা ", false, false),
            ("[[", true, false),
            ("note", true, true),
            ("]]", true, false),
            (" ", false, false),
            ("note", false, true),
        ]
    );
    // An empty text still has a line for the cursor.
    assert_eq!(
        view::highlight("", Some(&search), &[], &[], &font, &p)
            .sections
            .len(),
        1
    );
}

#[test]
fn the_title_bar_has_a_calc_button() {
    let mut h = harness();
    type_text(&mut h, "```table\na = sum(1, 2)\n```\n");
    let [calc, theme] = ["Calculate note", "Change theme"].map(|b| h.get_by_label(b).rect());
    assert!(calc.right() <= theme.left() + 1.0);
    click(&mut h, "Calculate note");
    assert!(active_text(&h).contains("==> 3\n"));
    type_text(&mut h, "more");
    assert!(active_text(&h).ends_with("more"));
}

#[test]
fn the_title_bar_has_a_split_view_button() {
    let mut h = harness();
    let places = ["Change theme", "Split view", "Minimize"].map(|b| h.get_by_label(b).rect());
    assert!(places.is_sorted_by(|a, b| a.right() <= b.left() + 1.0));
    click(&mut h, "Split view");
    let split = h.state().split.unwrap();
    assert!(split.direction == Direction::SideBySide);
    // It closes stacked panes too.
    press(&mut h, Modifiers::ALT, Key::H);
    assert!(h.state().split.unwrap().direction == Direction::Stacked);
    click(&mut h, "Split view");
    assert!(h.state().split.is_none());
    type_text(&mut h, "text");
    assert_eq!(active_text(&h), "text");
}

#[test]
fn old_results_are_converted_on_opening() {
    let old = "```table\na = 2 * 3    //6  # six\n```\n{a = 6}\n";
    let vault = Vault::new("calc-old", &[("old.md", old)]);
    let mut h = vault.open(&["old.md"]);
    let new = "```table\na = 2 * 3  # six  ==> 6\n```\n{a = 6}\n";
    assert_eq!(active_text(&h), new);
    assert!(h.state().docs[0].is_dirty());
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), old);
}

#[test]
fn file_tree_opens_notes_with_mouse_and_keyboard() {
    let notes = [("a/one.md", "1"), ("a/two.md", "2"), ("b/three.txt", "3")];
    let vault = Vault::new("tree", &notes);
    let mut h = vault.open(&["a/one.md"]);
    let wide = text_box(&h, 0).left();
    press(&mut h, Modifiers::COMMAND, Key::E);
    assert!(text_box(&h, 0).left() > wide);
    // The note is selected, and its folder is open.
    press(&mut h, Modifiers::NONE, Key::ArrowDown);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(active_text(&h), "2");
    // Typing goes to the note.
    type_text(&mut h, "x");
    assert_eq!(active_text(&h), "x2");

    click(&mut h, "b");
    click(&mut h, "three.txt");
    assert_eq!(active_text(&h), "3");
    // Esc goes back to the text, and the tree stays.
    click(&mut h, "b");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().tree_open);
    type_text(&mut h, "y");
    assert_eq!(active_text(&h), "y3");
    press(&mut h, Modifiers::COMMAND, Key::E);
    assert!(!h.state().tree_open);
    type_text(&mut h, "z");
    assert_eq!(active_text(&h), "yz3");

    // Two panes and the tree fit in the smallest window.
    press(&mut h, Modifiers::ALT, Key::V);
    press(&mut h, Modifiers::COMMAND, Key::E);
    h.set_size(egui::vec2(770.0, 520.0));
    h.run_steps(3);
    let app = h.state();
    let (active, other) = (app.active, app.other_index().unwrap());
    let (active, other) = (text_box(&h, active), text_box(&h, other));
    assert!(
        active.width() > 100.0 && other.width() > 100.0,
        "{active} {other}"
    );
    // Not in zen mode.
    press(&mut h, Modifiers::NONE, Key::F12);
    assert!(h.query_by_label("three.txt").is_none());
}

fn suggested(h: &Harness<'static, App>) -> Vec<String> {
    let suggestions = h.state().suggestions.as_ref();
    let items = suggestions.map(|s| s.items.iter().map(|item| item.label.clone()));
    items.into_iter().flatten().collect()
}

/// Letter by letter, as from the keyboard.
fn type_slowly(h: &mut Harness<'static, App>, text: &str) {
    for letter in text.chars() {
        h.event(egui::Event::Text(letter.to_string()));
        h.run_steps(2);
    }
}

#[test]
fn suggests_variables_of_this_note() {
    let mut h = harness();
    type_text(&mut h, "```table\nthk = 8\nthread = 2\nwidth = 3\nx = ");
    type_slowly(&mut h, "th");
    assert_eq!(suggested(&h), ["thk", "thread", "width"]);
    press(&mut h, Modifiers::NONE, Key::ArrowDown);
    press(&mut h, Modifiers::NONE, Key::Tab);
    assert!(active_text(&h).ends_with("x = thread"));
    assert!(suggested(&h).is_empty());
    // A name that is complete: Enter is only a new line.
    type_slowly(&mut h, " + thk");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(active_text(&h).ends_with("x = thread + thk\n"));
    type_text(&mut h, "```\n");

    // In the text, with the bracket that is missing.
    type_slowly(&mut h, "{wi");
    press(&mut h, Modifiers::NONE, Key::Enter);
    type_slowly(&mut h, " mm");
    assert!(active_text(&h).ends_with("```\n{width} mm"));
    // One undo takes it back to what was typed.
    type_slowly(&mut h, " {thr");
    press(&mut h, Modifiers::NONE, Key::Enter);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(active_text(&h).ends_with(" mm {thr"));
}

#[test]
fn suggestions_close_without_side_effects() {
    let mut h = harness();
    type_text(&mut h, "```table\nthk = 8\n```\n");
    press(&mut h, Modifiers::COMMAND, Key::F);
    h.state_mut().focus_editor = true;
    h.run_steps(3);
    type_slowly(&mut h, "{t");
    assert_eq!(suggested(&h), ["thk"]);
    // Esc closes them, but not the search bar.
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(suggested(&h).is_empty() && h.state().search_open);
    type_slowly(&mut h, "h");
    assert_eq!(suggested(&h), ["thk"]);
    // Moving the cursor closes them, and does not open them again.
    press(&mut h, Modifiers::NONE, Key::ArrowLeft);
    assert!(suggested(&h).is_empty());
    press(&mut h, Modifiers::NONE, Key::ArrowRight);
    assert!(suggested(&h).is_empty());
    type_slowly(&mut h, "k");
    press(&mut h, Modifiers::COMMAND, Key::N);
    assert!(suggested(&h).is_empty());
    assert!(h.state().docs[0].text.ends_with("{thk"));
}

#[test]
fn suggests_links_and_values_of_other_notes() {
    let notes = [("main.md", ""), ("part.md", PART), ("sub/party.md", "")];
    let vault = Vault::new("suggest", &notes);
    let mut h = vault.open(&["part.md", "main.md"]);
    type_slowly(&mut h, "see [[par");
    assert_eq!(suggested(&h), ["part", "party"]);
    // With the mouse.
    click(&mut h, "party sub");
    type_slowly(&mut h, ". ");
    assert_eq!(active_text(&h), "see [[party]]. ");

    // A variable of an open note, with its link.
    type_slowly(&mut h, "{thi");
    click(&mut h, "thickness part.md");
    assert!(active_text(&h).ends_with(". {[[part]].thickness}"));
    // First the note, and then its variable.
    type_slowly(&mut h, " {[[par");
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(suggested(&h), ["thickness"]);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(active_text(&h).ends_with("thickness} {[[part]].thickness}"));
    press(&mut h, Modifiers::NONE, Key::F9);
    assert!(active_text(&h).ends_with(" {[[part]].thickness = 6}"));
}

#[test]
fn results_are_at_the_right_edge_and_the_cursor_stays_out() {
    let text = "```table\nx = 2 * 3\nlong_name = x + 10\n```\n";
    let vault = Vault::new("calc-right", &[("a.md", text)]);
    let mut h = vault.open(&["a.md"]);
    let done = "```table\nx = 2 * 3  ==> 6\nlong_name = x + 10  ==> 16\n```\n";
    assert_eq!(active_text(&h), done);

    // Both end at the same place, also after a resize.
    let edge = |h: &mut Harness<'static, App>| {
        let ends = ["==> 6\n", "==> 16\n"].map(|result| {
            let at = done.find(result).unwrap() + result.trim_end().len();
            let ctx = h.ctx.clone();
            let font = h.state_mut().editor_font(&ctx);
            let width = text_box(h, 0).width();
            let gaps = view::result_gaps(&h.ctx, done, &font, width);
            let mut job = view::highlight(done, None, &gaps, &[], &font, &Theme::Sky.palette());
            job.wrap.max_width = width;
            let galley = h.ctx.fonts_mut(|f| f.layout_job(job));
            let place = galley.pos_from_cursor(cursor_at(done, at));
            (place.center().x, place.center().y, width)
        });
        assert!((ends[0].0 - ends[1].0).abs() < 1.0, "{ends:?}");
        assert!(ends[0].2 - ends[0].0 < 8.0, "{ends:?}");
        assert!(ends[0].1 < ends[1].1);
    };
    edge(&mut h);
    h.set_size(egui::vec2(800.0, 600.0));
    h.run_steps(3);
    edge(&mut h);

    // End goes to the end of the formula, and the result stays behind what is typed.
    let place = |h: &mut Harness<'static, App>| {
        press(h, Modifiers::COMMAND | Modifiers::CTRL, Key::Home);
        press(h, Modifiers::NONE, Key::ArrowDown);
        press(h, Modifiers::NONE, Key::End);
    };
    place(&mut h);
    type_slowly(&mut h, " + 1");
    assert!(active_text(&h).contains("x = 2 * 3 + 1  ==> 6\n"));
    press(&mut h, Modifiers::NONE, Key::F9);
    assert!(active_text(&h).contains("x = 2 * 3 + 1  ==> 7\nlong_name = x + 10  ==> 17\n"));
    // Enter starts a line below the result, and Backspace takes it back.
    press(&mut h, Modifiers::NONE, Key::Enter);
    type_text(&mut h, "y = 1");
    assert!(active_text(&h).contains("==> 7\ny = 1\nlong"));
    // Right goes to the next line, and Left comes back to the formula.
    place(&mut h);
    press(&mut h, Modifiers::NONE, Key::ArrowRight);
    type_text(&mut h, "z");
    assert!(
        active_text(&h).contains("==> 7\nzy = 1"),
        "{}",
        active_text(&h)
    );
    press(&mut h, Modifiers::NONE, Key::Backspace);
    press(&mut h, Modifiers::NONE, Key::ArrowLeft);
    type_text(&mut h, "0");
    assert!(active_text(&h).contains("x = 2 * 3 + 10  ==> 7\ny = 1"));
    // Delete removes the whole result, and Backspace joins lines without it.
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert!(active_text(&h).contains("x = 2 * 3 + 10\ny = 1"));
    press(&mut h, Modifiers::NONE, Key::F9);
    press(&mut h, Modifiers::NONE, Key::ArrowRight);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert!(active_text(&h).contains("x = 2 * 3 + 10y = 1\n"));
}

#[test]
fn variables_set_in_the_text_are_suggested_and_calculated() {
    let mut h = harness();
    type_text(&mut h, "Use {set thk = 8} mm, {set area = ");
    type_slowly(&mut h, "th");
    assert_eq!(suggested(&h), ["thk"]);
    press(&mut h, Modifiers::NONE, Key::Enter);
    type_slowly(&mut h, " * 20} and {ar");
    assert_eq!(suggested(&h), ["area"]);
    press(&mut h, Modifiers::NONE, Key::Tab);
    press(&mut h, Modifiers::NONE, Key::F9);
    let done = "Use {set thk = 8} mm, {set area = thk * 20 ==> 160} and {area = 160}";
    assert_eq!(active_text(&h), done);
    assert_eq!(notice(&h), "Calc: 2 values updated");
}

#[test]
fn ctrl_semicolon_writes_the_date() {
    let mut h = harness();
    type_text(&mut h, "Due  soon");
    for _ in 0..5 {
        press(&mut h, Modifiers::NONE, Key::ArrowLeft);
    }
    press(&mut h, Modifiers::COMMAND, Key::Semicolon);
    let date = today();
    assert!(date.len() == 10 && date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-');
    assert_eq!(active_text(&h), format!("Due {date} soon"));
    type_text(&mut h, "!");
    assert_eq!(active_text(&h), format!("Due {date}! soon"));
    press(&mut h, Modifiers::COMMAND, Key::A);
    press(&mut h, Modifiers::COMMAND, Key::Semicolon);
    assert_eq!(active_text(&h), date);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), format!("Due {date}! soon"));
}

#[test]
fn undefined_names_are_shown_and_results_can_be_cleared() {
    let text = "```table\nx = efort + 2\n```\n{x} mm";
    let vault = Vault::new("calc-zero", &[("a.md", text)]);
    let mut h = vault.open(&["a.md"]);
    let done = "```table\nx = efort + 2  ==> 2\n```\n{x = 2} mm";
    assert_eq!(active_text(&h), done);
    // Also when it opens, as a typing mistake would give wrong results.
    assert_eq!(notice(&h), "Calc in a.md: Not defined, so 0: efort");
    press(&mut h, Modifiers::NONE, Key::F9);
    assert_eq!(notice(&h), "Calc: up to date. Not defined, so 0: efort");

    click(&mut h, "Menu");
    click(&mut h, "Clear results");
    assert_eq!(active_text(&h), text);
    assert_eq!(notice(&h), "Calc: 2 results cleared");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), done);
}

fn pane<'a>(h: &'a Harness<'static, App>) -> &'a history::VersionsPane {
    h.state().versions.as_ref().unwrap()
}

fn save_version(h: &mut Harness<'static, App>, name: &str) {
    click(h, "Save version");
    type_text(h, name);
    press(h, Modifiers::NONE, Key::Enter);
    assert_eq!(notice(h), format!("Saved as {name}"));
}

#[test]
fn versions_are_saved_compared_and_continued() {
    let vault = Vault::new("versions", &[("essay.md", "The harbour was very quiet.\n")]);
    let mut h = vault.open(&["essay.md"]);
    press(&mut h, Modifiers::NONE, Key::F6);
    assert!(!vault.0.join(".versions").exists());
    save_version(&mut h, "Base");
    h.get_by_label("No changes");

    // The comparison follows the typing.
    type_text(&mut h, "Listen! ");
    h.get_by_label("1 change");
    h.get_by_label(" +1 ");
    save_version(&mut h, "Flow A");
    h.get_by_label("No changes");
    click(&mut h, "Base");
    h.get_by_label("1 change");

    // The text is in a version, so there is no question. It is one undo step.
    click(&mut h, "Continue from here");
    assert!(h.state().dialog.is_none());
    assert_eq!(active_text(&h), "The harbour was very quiet.\n");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(active_text(&h), "Listen! The harbour was very quiet.\n");
    press(&mut h, Modifiers::COMMAND, Key::Y);

    // Text that would be lost is asked about, and saved as a branch.
    type_text(&mut h, "New ");
    let new = active_text(&h);
    click(&mut h, "Flow A");
    click(&mut h, "Continue from here");
    click(&mut h, "Cancel");
    assert_eq!(active_text(&h), new);
    click(&mut h, "Continue from here");
    click(&mut h, "Save version first");
    assert_eq!(active_text(&h), "Listen! The harbour was very quiet.\n");
    let Some(Ok(history)) = &pane(&h).history else {
        panic!()
    };
    assert_eq!(history.text(3).unwrap(), new);
    assert_eq!(history.get(3).unwrap().parent, Some(1));
    assert_eq!((history.current(), pane(&h).selected), (Some(2), Some(2)));
    // The file itself is only written by saving.
    let file = std::fs::read_to_string(vault.0.join("essay.md")).unwrap();
    assert_eq!(file, "The harbour was very quiet.\n");
}

#[test]
fn two_versions_are_compared_renamed_and_deleted() {
    let vault = Vault::new(
        "versions-two",
        &[("a.md", "one two three\n"), ("b.md", "other")],
    );
    let mut h = vault.open(&["a.md", "b.md"]);
    click(&mut h, "a.md");
    press(&mut h, Modifiers::NONE, Key::F6);
    save_version(&mut h, "First");
    type_text(&mut h, "zero ");
    save_version(&mut h, "Second");
    type_text(&mut h, "more ");
    click(&mut h, "First");
    click(&mut h, "Compare with…");
    h.get_by_label("Choose another version to compare it with First.");
    // With the arrow keys, after a click in the tree.
    click(&mut h, "First");
    press(&mut h, Modifiers::NONE, Key::ArrowDown);
    assert_eq!((pane(&h).base, pane(&h).selected), (Some(1), Some(2)));
    h.get_by_label("First → Second");
    h.get_by_label("1 change");
    press(&mut h, Modifiers::NONE, Key::F8);
    click(&mut h, "Compare with…");
    h.get_by_label(" +1 ");

    click(&mut h, "Rename version");
    type_text(&mut h, "Better");
    click(&mut h, "Save");
    h.get_by_label("Better");
    click(&mut h, "Delete version");
    click(&mut h, "Cancel");
    h.get_by_label("Better");
    click(&mut h, "Delete version");
    click(&mut h, "Delete");
    assert!(h.query_by_label("Better").is_none());
    assert_eq!(pane(&h).selected, Some(1));

    // Each note has its own, also after it was renamed.
    click(&mut h, "b.md");
    assert!(pane(&h).selected.is_none());
    h.get_by_label_contains("Save a version when you like");
    click(&mut h, "a.md*");
    h.state_mut().docs[0].text_changed();
    h.state_mut().run(
        Command::Rename,
        &egui::Context::default(),
        Instant::now(),
        None,
    );
    h.run_steps(3);
    type_text(&mut h, "c");
    press(&mut h, Modifiers::NONE, Key::Enter);
    h.run_steps(3);
    assert!(vault.0.join(".versions/c.md/versions.json").is_file());
    assert_eq!(pane(&h).selected, Some(1));
    // Esc closes it. A note without a file has no versions.
    click(&mut h, "New tab");
    h.get_by_label("Save this note first to keep versions of it.");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().versions.is_none());
    press(&mut h, Modifiers::NONE, Key::F8);
    assert!(notice(&h).starts_with("Press F6"));
}

#[test]
fn note_and_version_scroll_together() {
    let line = |i: usize| format!("Line number {i} of this note.\n");
    let old: String = (0..200).map(line).collect();
    let vault = Vault::new("versions-scroll", &[("a.md", &old)]);
    let mut h = vault.open(&["a.md"]);
    press(&mut h, Modifiers::NONE, Key::F6);
    save_version(&mut h, "Base");
    // Thirty lines are added at the start of the note, and one is changed further down.
    let added: String = (0..30).map(|i| format!("Added {i}\n")).collect();
    type_text(&mut h, &added);
    let text = active_text(&h).replace("number 150 of", "number 150 in");
    h.state_mut().docs[0].text = text;
    h.state_mut().docs[0].text_changed();
    h.run_steps(5);
    h.get_by_label("2 changes");

    // How many rows the note is above the version, for the same height on screen.
    let ahead = |h: &Harness<'static, App>| {
        let top = |label| h.get_by_label(label).rect().top();
        let row = h.get_by_label("Text editor").rect().height() / 231.0;
        (top("Version text") - top("Text editor")) / row
    };
    let start = ahead(&h);
    press(&mut h, Modifiers::NONE, Key::F8);
    h.run_steps(20);
    // The note has thirty more lines above, and the version starts a little lower.
    let at_change = ahead(&h);
    assert!((at_change - 30.0).abs() < 8.0, "{start} {at_change}");
    // Nothing moves by itself.
    for _ in 0..5 {
        h.step();
        assert!((ahead(&h) - at_change).abs() < 0.1);
    }

    // The wheel over the version moves the note too.
    let top = |h: &Harness<'static, App>| h.get_by_label("Text editor").rect().top();
    let before = top(&h);
    let over = h.get_by_label("Close versions").rect().center() + egui::vec2(-100.0, 400.0);
    hover(&mut h, over);
    for _ in 0..5 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            source: egui::MouseWheelSource::Unknown,
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(20);
    assert!(top(&h) - before > 200.0, "{before} {}", top(&h));
    assert!(
        (ahead(&h) - at_change).abs() < 1.5,
        "{at_change} {}",
        ahead(&h)
    );
    // Writing makes the note the one that is followed again.
    press(&mut h, Modifiers::NONE, Key::ArrowDown);
    assert_eq!(pane(&h).leader, history::Leader::Note);
}

/// The names in the zip file next to a note, without its top folder, and a copy of it unzipped.
fn unzipped(h: &Harness<'static, App>, folder: &Path, to: &str) -> (Vec<String>, Vault) {
    let name = notice(h).strip_prefix("Saved as ").unwrap();
    let file = std::fs::File::open(folder.join(name)).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let top = format!("{}/", name.strip_suffix(".zip").unwrap());
    let names = zip
        .file_names()
        .map(|n| n.unwrap().strip_prefix(&top).unwrap().to_owned());
    let mut names: Vec<_> = names.collect();
    names.sort();
    let copy = Vault(temp(to));
    let _ = std::fs::remove_dir_all(&copy.0);
    zip.extract(&copy.0).unwrap();
    std::fs::rename(copy.0.join(top), copy.0.join("top")).unwrap();
    (names, copy)
}

#[test]
fn a_note_is_zipped_with_what_it_needs() {
    let main = "![[wide.png]] ![x](../small%20photo.jpg) [[Costs]] [[work/other|see]] [[gone]]\n\
                ![[lost.png]] {[[Costs]].total}\n";
    let vault = image_vault("zip", "unused");
    for (name, text) in [
        ("work/main.md", main),
        ("work/other.md", "![[late.png]] [[far]]"),
        ("Costs.md", "```table\ntotal = [[Prices]].a * 2\n```\n"),
        ("deep/Prices.md", "```table\na = 4\n```\n"),
        ("far.md", "not needed"),
    ] {
        let path = vault.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::copy(
        vault.0.join("files/wide.png"),
        vault.0.join("files/late.png"),
    )
    .unwrap();
    let mut h = vault.open(&["work/main.md"]);
    press(&mut h, Modifiers::NONE, Key::F6);
    save_version(&mut h, "Base");
    type_text(&mut h, "New ");
    let text = active_text(&h);

    click(&mut h, "Menu");
    click(&mut h, "Zip it…");
    h.get_by_label_contains("ote \"gone\" not found");
    h.get_by_label_contains("mage \"lost.png\" not found");
    click(&mut h, "Save and zip");
    let (names, copy) = unzipped(&h, &vault.0.join("work"), "zip-copy");
    let expected = [
        ".obsidian/",
        "Costs.md",
        "deep/Prices.md",
        "files/late.png",
        "files/wide.png",
        "small photo.jpg",
        "work/main.md",
        "work/other.md",
    ];
    println!("{names:?}");
    for name in expected {
        assert!(names.iter().any(|n| n == name), "{name} {names:?}");
    }
    assert!(
        !names
            .iter()
            .any(|n| n == "far.md" || n.contains(".versions"))
    );
    // The note was saved, and all links work in the copy.
    let copied = |name: &str| std::fs::read(copy.0.join("top").join(name)).unwrap();
    assert_eq!(
        String::from_utf8(copied("work/main.md"))
            .unwrap()
            .replace("\r\n", "\n"),
        text
    );
    assert_eq!(
        copied("files/wide.png"),
        std::fs::read(vault.0.join("files/wide.png")).unwrap()
    );
    let note = copy.0.join("top/work/main.md");
    let mut finder = Finder::default();
    for link in ["[[Costs]]", "[[work/other|see]]"] {
        finder.find(Some(&note), link).unwrap();
    }
    for link in ["[[wide.png]]", "![x](../small%20photo.jpg)"] {
        finder.find_image(Some(&note), link).unwrap();
    }

    // Only the note and its versions.
    click(&mut h, "Menu");
    click(&mut h, "Zip it…");
    for part in ["Images", "Linked notes", "Versions"] {
        let boxes = h.get_all_by_label(part);
        boxes.last().unwrap().click();
        h.run_steps(3);
    }
    click(&mut h, "Zip it");
    let (names, _copy) = unzipped(&h, &vault.0.join("work"), "zip-copy-2");
    let kept: Vec<_> = names
        .iter()
        .filter(|n| n.contains(".versions/main.md/"))
        .collect();
    assert_eq!(kept.len(), 2, "{names:?}");
    assert!(names.iter().any(|n| n == "work/main.md") && !names.iter().any(|n| n.ends_with("png")));
}

#[test]
fn zipping_can_be_cancelled_and_needs_a_file() {
    let vault = Vault::new("zip-cancel", &[("a.md", "text")]);
    let mut h = vault.open(&["a.md"]);
    click(&mut h, "Menu");
    click(&mut h, "Zip it…");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().dialog.is_none() && h.state().zipping.is_none());
    let zips = || {
        let files = std::fs::read_dir(&vault.0).unwrap().flatten();
        files
            .filter(|f| f.path().extension().is_some_and(|e| e == "zip"))
            .count()
    };
    assert_eq!(zips(), 0);
    // A second one in the same second gets another name.
    for count in 1..=2 {
        click(&mut h, "Menu");
        click(&mut h, "Zip it…");
        click(&mut h, "Zip it");
        assert_eq!(zips(), count);
    }
    click(&mut h, "New tab");
    click(&mut h, "Menu");
    click(&mut h, "Zip it…");
    assert_eq!(notice(&h), "Save this note first to zip it");
}
