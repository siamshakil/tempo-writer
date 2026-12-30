use super::*;

/// Calculates the first note. The others can be linked to.
fn run(notes: &[(&str, &str)]) -> Result<(String, Outcome), Vec<String>> {
    let mut fetch = |_: &Path, link: &str| {
        let note = notes.iter().find(|(name, _)| *name == link);
        note.map(|(name, text)| (PathBuf::from(format!("{name}.md")), (*text).to_owned()))
            .ok_or_else(|| format!("note \"{link}\" not found"))
    };
    let text = notes[0].1;
    let key = PathBuf::from(format!("{}.md", notes[0].0));
    calculate(&key, text, &mut fetch).map(|outcome| (apply(text, &outcome.edits), outcome))
}

fn calc(text: &str) -> String {
    let result = run(&[("main", text)]).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    // A second run changes nothing.
    let again = run(&[("main", &result.0)]).unwrap();
    assert_eq!(again.1.edits, [], "{}", result.0);
    result.0
}

fn errors(text: &str) -> Vec<String> {
    run(&[("main", text)]).expect_err(text)
}

fn table(lines: &str) -> String {
    format!("```table\n{lines}\n```\n")
}

/// The result of one formula.
fn value(formula: &str) -> String {
    let out = calc(&table(&format!("x = {formula}")));
    let line = out.lines().nth(1).unwrap();
    line.split_once("  ==> ").expect(line).1.to_owned()
}

fn error(formula: &str) -> String {
    let errors = errors(&table(&format!("x = {formula}")));
    assert_eq!(errors.len(), 1, "{errors:?}");
    errors[0].strip_prefix("Line 2: ").unwrap().to_owned()
}

#[test]
fn t1_t2_t3_results_in_the_table_and_the_text() {
    let text = "```table\nvar = 56\nvar2 = var * 5%\n```\nIt is {var2}.\n";
    let out = calc(text);
    assert_eq!(
        out,
        "```table\nvar = 56\nvar2 = var * 5%  ==> 2.8\n```\nIt is {var2 = 2.8}.\n"
    );
    let out = calc(&out.replace("56", "100"));
    assert!(out.contains("5%  ==> 5\n") && out.contains("{var2 = 5}"));
}

#[test]
fn the_example_in_the_prd() {
    let main = "```table\n# plate\nvar = 10\nvar2 = var * 5\nthk = [[motor-plate]].thickness\n```\n\n\
        We need {var2} hours. The plate is {thk} mm, the motor side \
        {[[motor-plate]].thickness} mm.\n";
    let other = table("thickness = 6");
    let (out, outcome) = run(&[("main", main), ("motor-plate", &other)]).unwrap();
    assert_eq!(
        out,
        "```table\n# plate\nvar = 10\nvar2 = var * 5  ==> 50\nthk = [[motor-plate]].thickness  ==> 6\n\
        ```\n\nWe need {var2 = 50} hours. The plate is {thk = 6} mm, the motor side \
        {[[motor-plate]].thickness = 6} mm.\n"
    );
    assert_eq!((outcome.edits.len(), outcome.warnings), (5, 0));
}

#[test]
fn formulas() {
    for (formula, expected) in [
        ("1 + 2 * 3", "7"),
        ("(1 + 2) * 3", "9"),
        ("10 - 4 - 3", "3"),
        ("100 / 10 / 5", "2"),
        ("2 ^ 3 ^ 2", "512"),
        ("-2^2", "-4"),
        ("2^-1", "0.5"),
        ("3 * -2", "-6"),
        ("--2", "2"),
        ("5%", "0.05"),
        ("10 + 5%", "10.05"),
        ("(20 + 30)%", "0.5"),
        ("sqrt(16) + abs(-3)", "7"),
        ("min(3, 1, 2) + max(3, 1, 2)", "4"),
        ("round(2.5) + floor(2.9) + ceil(2.1)", "8"),
        ("sin(rad(30))", "0.5"),
        ("sin(pi) + cos(rad(90)) + tan(pi)", "0"),
        ("sin(1e-20) * 1e20", "1"),
        ("tan(rad(45))", "1"),
        (".5 + 1.", "1.5"),
        ("sum(1, 2, 3) + sum(4)", "10"),
        ("diff(5, 7)", "-2"),
        ("multi(2, 3, 4)", "24"),
        ("div(9, 2)", "4.5"),
        ("avg(1, 2, 6)", "3"),
        ("1.5e3 * 1", "1500"),
    ] {
        assert_eq!(value(formula), expected, "{formula}");
    }
}

#[test]
fn numbers_are_short_but_keep_their_size() {
    for (number, expected) in [
        (0.1 + 0.2, "0.3"),
        (1.0 / 3.0, "0.333"),
        (15.1234, "15.123"),
        (15.1236, "15.124"),
        (25.45, "25.45"),
        (1_234_567.0, "1234567"),
        (1_234_567.891_2, "1234567.891"),
        (999.999_9, "1000"),
        (-0.0, "0"),
        (-0.000_1, "0"),
        (-2.50, "-2.5"),
        (0.000_4, "0"),
        (0.000_500_1, "0.001"),
        (3.000_000_000_000_000_4, "3"),
        (1e15, "1000000000000000"),
    ] {
        assert_eq!(format_number(number), expected);
    }
}

#[test]
fn t5_order_does_not_matter_even_between_tables() {
    let out = calc("```table\nb = a * 2\n```\n{a} {b}\n```table\na = 3\n```");
    assert!(out.contains("b = a * 2  ==> 6\n") && out.contains("{a = 3} {b = 6}"));
}

#[test]
fn t6_circles_are_reported_once() {
    assert_eq!(
        errors(&table("a = b\nb = a\nc = a + b\nd = d")),
        ["Line 2: circular: a > b > a", "Line 5: circular: d > d"]
    );
}

#[test]
fn t7_all_errors_are_listed() {
    let text = "```table\nvar = 5\nx = nope * 2\ny = 3 *\nz = 1 / 0\nvar = 6\nw = y + 1\nwhat\n2b = 3\n\
        ```\n{var} {gone = 5} {[[no]].x}\n";
    assert_eq!(
        errors(text),
        [
            "Line 3: \"nope\" is not defined",
            "Line 4: expected a value after \"*\"",
            "Line 5: division by zero",
            "Line 6: \"var\" is already defined on line 2",
            "Line 8: expected \"name = expression\"",
            "Line 9: \"2b\" can't be used as a name",
            "Line 11: \"gone\" is not defined",
            "Line 11: note \"no\" not found",
        ]
    );
}

#[test]
fn formulas_that_cannot_be_read() {
    for (formula, expected) in [
        ("2 * (3 + 4", "expected \")\" after \"4\""),
        ("2 3", "expected an operator before \"3\""),
        ("10 % 3", "expected an operator before \"3\""),
        ("2)", "unexpected \")\""),
        ("2 & 3", "unexpected \"&\""),
        ("foo(3)", "there is no function \"foo\""),
        ("sqrt(1, 2)", "\"sqrt\" takes one value"),
        ("diff(1)", "\"diff\" takes two values"),
        ("div(1, 2, 3)", "\"div\" takes two values"),
        ("div(1, 0)", "division by zero"),
        ("min()", "expected a value after \"(\""),
        ("[[a]] + 1", "expected \".\" after \"[[a]]\""),
        ("sqrt(-1)", "the result is not a finite number"),
        ("tan(rad(90))", "the result is not a finite number"),
        ("10^400", "the result is not a finite number"),
        ("1 / (2 - 2)", "division by zero"),
    ] {
        assert_eq!(error(formula), expected, "{formula}");
    }
    let deep = "(".repeat(100_000);
    assert!(error(&deep).starts_with("too many brackets"));
    assert_eq!(value(&vec!["1"; 50_000].join("+")), "50000");
}

#[test]
fn thousands_of_variables_in_a_row() {
    let lines: Vec<_> = (0..20_000)
        .map(|i| format!("v{i} = v{} + 1", i + 1))
        .collect();
    let text = table(&format!("{}\nv20000 = 0", lines.join("\n")));
    let (out, _) = run(&[("main", &text)]).unwrap();
    assert!(out.contains("v0 = v1 + 1  ==> 20000\n"));
}

#[test]
fn results_are_after_their_formulas() {
    for (lines, expected) in [
        ("x = 2*3", "x = 2*3  ==> 6"),
        ("x = 2*3 ==>5", "x = 2*3 ==>6"),
        ("x = 2*3  ==>", "x = 2*3  ==> 6"),
        ("x = 2*3  # http://a.b", "x = 2*3  # http://a.b  ==> 6"),
        ("x = 2*3  # six  ==> 5", "x = 2*3  # six  ==> 6"),
        ("x = 2*3  ==> 5  # six", "x = 2*3  # six  ==> 6"),
        ("x = 2*3  # a ==> b", "x = 2*3  # a ==> b  ==> 6"),
        ("x = 10", "x = 10"),
        ("x = -10", "x = -10"),
        // Results that lost their formula.
        ("x = 10  ==> 6", "x = 10"),
        ("x = 10  # c  ==> 6", "x = 10  # c"),
        // From version 0.9.3, on the line below.
        ("x = 2*3\n==> 5", "x = 2*3  ==> 6"),
        ("x = 2*3\n==>", "x = 2*3  ==> 6"),
        ("x = 2*3\n  ==>5  # c", "x = 2*3  ==> 6\n# c"),
        ("x = 10\n==> 6", "x = 10"),
        (
            "==> 6\nx = 2*3\n==> 6\n==> 6\ny = 1",
            "x = 2*3  ==> 6\ny = 1",
        ),
        // From version 0.9.1.
        ("x = 2*3    //5", "x = 2*3  ==> 6"),
        ("x = 2*3//", "x = 2*3  ==> 6"),
        ("x = 2*3    //6  # six", "x = 2*3  # six  ==> 6"),
        ("x = 10    //9  # c", "x = 10  # c"),
        ("x = 10 // my note", "x = 10 // my note"),
        ("  # only // text ==> 5", "  # only // text ==> 5"),
        ("", ""),
    ] {
        let expected = table(expected).replace("\n\n```", "\n```");
        let out = calc(&table(lines)).replace("\n\n```", "\n```");
        assert_eq!(out, expected, "{lines}");
    }
    assert_eq!(
        errors(&table("x = 2*3  ==> six\n==> six\ny = nope")),
        [
            "Line 2: Use # for comments",
            "Line 3: Use # for comments",
            "Line 4: \"nope\" is not defined"
        ]
    );
}

#[test]
fn finds_results_to_show_at_the_right() {
    let text =
        "```table\nx = 2*3   ==> 6\ny = 1  # c ==> 5 \n# ==> 1\nz = 1 ==>\n==> 6\n```\n==> 7\n";
    let found = results(text);
    let parts = found.iter().map(|r| {
        let before = &text[r.line..r.formula_end];
        (before, &text[r.arrow..r.end])
    });
    let expected = [("x = 2*3 ", "==> 6"), ("y = 1  # c", "==> 5 ")];
    assert_eq!(parts.collect::<Vec<_>>(), expected);
}

#[test]
fn only_new_values_are_counted() {
    let count = |lines: &str| {
        let outcome = run(&[("main", &table(lines))]).unwrap().1;
        (outcome.values, outcome.edits.len())
    };
    assert_eq!(count("x = 2*3    //6"), (1, 2));
    assert_eq!(count("x = 2  ==> 6"), (0, 1));
}

#[test]
fn t13_other_text_after_slashes_is_kept() {
    assert_eq!(error("2 * 3 // my note"), "Use # for comments");
}

#[test]
fn t12_code_and_math_are_left_alone() {
    let table = "```table\nx = 1 + 1  ==> 2\n```\n";
    for text in [
        "`{x}` and ``a ` {x}``",
        "$a {x} b$ and $$\n{x}\n\n{x}$$",
        "```\n{x}\n```",
        "~~~rust\n{x}\n```\n{x}\n~~~",
        "````markdown\n```table\nx = 5\n```\n{x}\n````",
        "> ```\n> {x}\n> ```",
        "{x y} {x = five} {} {1} {x-1}",
        "```\n{x}",
    ] {
        let text = format!("{table}{text}");
        assert_eq!(calc(&text), text);
    }
    // These only look like code or math.
    for text in [
        "costs $5, {x}, $6",
        "a ` b {x}",
        r"\$a {x} b$",
        "`a\n\n{x} `",
        "> ```\n{x}",
    ] {
        let out = calc(&format!("{table}{text}"));
        assert!(out.ends_with(&text.replace("{x}", "{x = 2}")), "{out}");
    }
}

#[test]
fn only_the_value_in_the_text_changes() {
    let table = "```table\nx = 1 + 1  ==> 2\n```\n";
    for (old, new) in [
        ("{x=5}", "{x=2}"),
        ("{x =   -5.5 }", "{x =   2 }"),
        ("{x = }", "{x = 2}"),
        ("{x=}", "{x= 2}"),
        ("{ x }", "{ x = 2}"),
    ] {
        assert_eq!(calc(&format!("{table}{old}")), format!("{table}{new}"));
    }
}

#[test]
fn pi_works_in_the_text_and_in_formulas() {
    let out = calc(&(table("area = pi * 10^2") + "{pi} {pi = 3} {area}"));
    assert!(out.contains("10^2  ==> 314.159\n"), "{out}");
    assert!(out.ends_with("{pi = 3.142} {pi = 3.142} {area = 314.159}"));
    assert_eq!(
        errors(&table("pi = 3")),
        ["Line 2: \"pi\" already has a value"]
    );
}

#[test]
fn unknown_names_may_be_ordinary_text() {
    let text = table("x = 1 + 1  ==> 2") + "{who} and {what}";
    let (out, outcome) = run(&[("main", &text)]).unwrap();
    assert_eq!((out, outcome.warnings), (text, 2));
}

#[test]
fn an_unfinished_table_is_one_error() {
    assert_eq!(
        errors("{x = 1}\n```table\nx = 5\n\nMore text.\nAnd more."),
        ["Line 2: this table block has no end (```)"]
    );
}

#[test]
fn names_in_other_scripts() {
    // With a vowel sign and a conjunct, whose marks are not letters.
    let out =
        calc(&(table("দৈর্ঘ্য = 4\nক্ষেত্র = দৈর্ঘ্য ^ 2\nVar = 1\nvar = 2") + "মোট {ক্ষেত্র} মিমি {Var}"));
    assert!(out.contains("^ 2  ==> 16\n"));
    assert!(out.ends_with("মোট {ক্ষেত্র = 16} মিমি {Var = 1}"));
}

#[test]
fn t8_t9_values_through_several_notes() {
    let a = table("x = [[b]].y * 2");
    let b =
        table("y = [[c]].z + own  ==> 999\nown = 1\nbad = 1 / 0\nbad2 = = 3\ntwice = 1\ntwice = 2");
    let c = table("z = 10 / 4  ==> 111\nback = [[main]].x");
    let (out, _) = run(&[("main", &a), ("b", &b), ("c", &c)]).unwrap();
    assert!(out.contains("==> 7\n"), "{out}");
}

#[test]
fn errors_in_other_notes() {
    let b = table("bad = 1 / 0\ntwice = 1\ntwice = 2\nloop = [[main]].l\nok = 1");
    let main = table(
        "a = [[b]].bad\nb = [[b]].twice\nc = [[b]].nope\nd = [[gone]].x\nl = [[b]].loop\ne = [[b]].ok",
    );
    assert_eq!(
        run(&[("main", &main), ("b", &b)]).unwrap_err(),
        [
            "Line 4: \"nope\" is not defined in b.md",
            "Line 5: note \"gone\" not found",
            "Line 6: circular: l > [[b]].loop > l",
            "b.md, line 2: division by zero",
            "b.md, line 4: \"twice\" is already defined on line 3",
        ]
    );
}

#[test]
fn only_notes_with_calc_content_are_processed() {
    for (text, needed) in [
        ("plain {x} {y = 5} [[note]]", false),
        ("```rust\nlet x = 5;\n```", false),
        ("````md\n```table\nx = 5\n```\n````", false),
        ("`{[[note]].x}`", false),
        ("see {[[note]].x}", true),
        ("see {[[note]].x = 5}", true),
        ("```table\n```", true),
    ] {
        assert_eq!(is_needed(text), needed, "{text}");
    }
}

#[test]
fn places_move_with_the_text() {
    let text = "ab 12345 cd";
    let edits = [
        Edit {
            range: 2..2,
            text: "XX".to_owned(),
        },
        Edit {
            range: 3..8,
            text: "7".to_owned(),
        },
    ];
    assert_eq!(apply(text, &edits), "abXX 7 cd");
    let places = [0, 2, 3, 4, 6, 8, 9, 11].map(|at| moved(at, &edits));
    assert_eq!(places, [0, 2, 5, 6, 6, 6, 7, 9]);
}

/// `|` is the cursor.
fn typing(text: &str) -> Option<Typing> {
    let at = text.find('|').unwrap();
    typing_at(&text.replacen('|', "", 1), at)
}

#[test]
fn knows_what_is_being_typed() {
    let variable = |link: Option<&str>| Wanted::Variable(link.map(str::to_owned));
    for (text, wanted, typed, ending) in [
        // In the text.
        ("a {th|", variable(None), "th", "}"),
        ("a {|", variable(None), "", "}"),
        ("a {|}", variable(None), "", ""),
        ("a {t|h = 5} b", variable(None), "th", ""),
        ("a {[[my note]].t|", variable(Some("my note")), "t", "}"),
        ("a {[[my no|", Wanted::Note, "my no", "]]."),
        ("a [[my no|", Wanted::Note, "my no", "]]"),
        ("a [[my no|]]", Wanted::Note, "my no", ""),
        // In a table that has no end yet.
        ("```table\na = 1\nb = 2 * a|", variable(None), "a", ""),
        ("```table\nb = [[n]].|", variable(Some("n")), "", ""),
        ("```table\nb = 2 + [[|\n```\n", Wanted::Note, "", "]]."),
        (
            "```table\nক্ষেত্র = sqrt(দৈর্ঘ্|\n```",
            variable(None),
            "দৈর্ঘ্",
            "",
        ),
    ] {
        let found = typing(text).unwrap_or_else(|| panic!("nothing in {text}"));
        let text = text.replacen('|', "", 1);
        let result = (found.wanted, &text[found.range], found.ending);
        assert_eq!(result, (wanted, typed, ending), "{text}");
    }
    for text in [
        "a word|",
        "x = wor|",
        "`{th|`",
        "```rust\nlet a = b|\n```",
        "$a {th|}$",
        "```table\nna|",
        "```table\na = 2 * |",
        "```table\na = 2e|",
        "```table\na = 2  # th|",
        "```table\n# [[no|",
        "```table\na = 2 * 3  ==> th|",
    ] {
        assert_eq!(typing(text), None, "{text}");
    }
    assert_eq!(typing_at("[[note|label]]", 9), None);
}

#[test]
fn names_of_an_unfinished_table() {
    let text = "```table\na = 1\nb = a *  ==> 5\n# c = 1\n```\nd = 1\n```table\ne = 2\na = 3\n";
    assert_eq!(variable_names(text), ["a", "b", "e"]);
}

#[test]
fn variables_can_be_set_in_the_text() {
    let text = "Use {set thk = 8} mm, so {set area = thk * width}.\n\n```table\nwidth = 20\n\
        double = area * 2\n```\n{area} and { set  half=area/2 } and {pi}\n";
    let out = "Use {set thk = 8} mm, so {set area = thk * width ==> 160}.\n\n```table\n\
        width = 20\ndouble = area * 2  ==> 320\n```\n{area = 160} and { set  half=area/2 ==> 80 } \
        and {pi = 3.142}\n";
    assert_eq!(calc(text), out);
    // A new value updates everything, and a plain number loses its result.
    let out = calc(&out.replace("thk = 8", "thk = 10").replace("area/2", "7"));
    assert!(
        out.contains("width ==> 200}") && out.contains("half=7 }"),
        "{out}"
    );
    // Other notes can use it.
    let notes = [("main", "{[[b]].x}"), ("b", "{set x = 2 + 3}")];
    assert_eq!(run(&notes).unwrap().0, "{[[b]].x = 5}");
    assert!(is_needed("{set x = 1 + 1}") && !is_needed("{set} {x}"));
    let words = "a {set x = 2 * 3 ==> 6} b {x = 6}";
    assert_eq!(for_counting(words, 0..words.len()), "a x b x");
    let names = variable_names("{set a = 1}\n```table\nb = 2\n```\n{set c = a}");
    assert_eq!(names, ["a", "b", "c"]);
}

#[test]
fn only_real_settings_in_the_text_count() {
    // Ordinary text, code and math.
    for text in [
        "{set of parts = many}",
        "{set}",
        "{set x}",
        "{reset x = 1 + 1}",
        "`{set x = 1 + 1}`",
        "```\n{set x = 1 + 1}\n```",
        "$${set x = 1 + 1}$$",
    ] {
        assert_eq!(calc(text), text);
    }
    // A variable that is called "set".
    let named_set = table("set = 5") + "{set = 1}";
    assert_eq!(calc(&named_set), table("set = 5") + "{set = 5}");
    let bad_name = errors("a\n{set 2x = 1}");
    assert_eq!(bad_name, ["Line 2: \"2x\" can't be used as a name"]);
    assert_eq!(errors("{set x = x + 1}").len(), 1);
    assert_eq!(errors("{set x = 1}\n```table\nx = 2\n```").len(), 1);
    assert_eq!(errors("{set pi = 3}").len(), 1);
}

#[test]
fn suggests_in_a_setting() {
    let found = typing("a {set area = 2 * th|}").unwrap();
    assert_eq!((found.wanted, found.ending), (Wanted::Variable(None), ""));
    assert_eq!(found.defines.as_deref(), Some("area"));
    let found = typing("{set a = [[mo|").unwrap();
    assert_eq!((found.wanted, found.ending), (Wanted::Note, "]]."));
    for text in [
        "{set th|",
        "{set a = 2 ==> 5th|",
        "{set a = 2} th|",
        "`{set a = th|`",
    ] {
        assert_eq!(typing(text), None, "{text}");
    }
}

#[test]
fn what_is_not_defined_is_zero() {
    let text = table("a =\nb = nope + 2  # c\nc = inf + nope\nd = [[main]].gone * 5\ne = a + 1")
        + "{old = 7} {who} {[[b]].x} {set f = }\n";
    let notes = [("main", text.as_str()), ("b", "nothing")];
    let (out, outcome) = run(&notes).unwrap();
    let expected = table(
        "a =  ==> 0\nb = nope + 2  # c  ==> 2\nc = inf + nope  ==> 0\nd = [[main]].gone * 5  ==> 0\n\
         e = a + 1  ==> 1",
    ) + "{old = 0} {who} {[[b]].x = 0} {set f = ==> 0 }\n";
    assert_eq!(out, expected);
    assert_eq!(outcome.undefined, ["nope", "inf", "gone", "old", "x"]);
    assert_eq!(outcome.warnings, 1);
    // A second run changes nothing, and a value replaces the 0.
    let again = run(&[("main", &out), ("b", "")]).unwrap().1;
    assert_eq!(again.edits, []);
    let out = calc(&table("a = 4  ==> 0\ne = a + 1  ==> 1"));
    assert_eq!(out, table("a = 4\ne = a + 1  ==> 5"));
    // With another problem, it is in the list.
    assert_eq!(
        errors(&table("a = nope\nb = 1 / nope")),
        [
            "Line 2: \"nope\" is not defined",
            "Line 3: \"nope\" is not defined",
            "Line 3: division by zero"
        ]
    );
}

#[test]
fn clearing_leaves_what_was_written() {
    let text =
        table("w = 2\nx = 2*3  # six\ny =\nz = [[main]].x / 4") + "{x} {pi} {set k = x * 2} {who}";
    let out = calc(&text);
    assert!(out.contains("==> 6") && out.contains("==> 12"));
    assert_eq!(apply(&out, &clear(&out)), text);
    assert_eq!(clear(&text), []);
    // Results in older formats, and in a note with errors.
    let old = "```table\nx = 2*3    //6  # six\ny = 1 +\n==> 7\n```\n`{x = 5}` {x = 6}";
    let new = "```table\nx = 2*3  # six\ny = 1 +\n```\n`{x = 5}` {x}";
    assert_eq!(apply(old, &clear(old)), new);
    // Not in a note without Calc.
    assert_eq!(clear("{a = 5} ==> 6"), []);
}
