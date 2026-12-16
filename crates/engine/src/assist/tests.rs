use super::*;

fn apply(source: &str, from: usize, to: usize, insert: &str) -> String {
    format!("{}{}{}", &source[..from], insert, &source[to..])
}

/// Text with `|` marking the caret.
fn at(text: &str) -> (String, usize) {
    let pos = text.find('|').expect("caret");
    (text.replacen('|', "", 1), pos)
}

fn shown(source: &str, edit: &Edit) -> String {
    let mut out = apply(source, edit.from, edit.to, &edit.insert);
    out.insert(edit.head, '|');
    out
}

fn key(text: &str, key_name: &str) -> String {
    let (source, pos) = at(text);
    let edit =
        press(&source, pos, pos, key_name).unwrap_or_else(|| panic!("{key_name} on {text:?}"));
    shown(&source, &edit)
}

fn tab(text: &str) -> Option<(String, Offer)> {
    let (source, pos) = at(text);
    let offer = complete(&source, pos)?;
    let mut out = apply(&source, offer.from, offer.to, &offer.insert);
    out.insert(offer.head, '|');
    Some((out, offer))
}

const SHEET: &str = "Body {\n  font-family: \"Source Serif 4\", serif;\n  font-size: 11pt;\n  color: #1f2933;\n}\nHeading {\n  font-size: 16pt;\n  font-weight: 600;\n  padding-top: 8pt;\n  next: Body;\n}\nCaption {\n  font-size: 9pt;\n  next: Body;\n}\n";

#[test]
fn enter_reprints_the_rule_and_opens_a_line() {
    assert_eq!(
        key("Body {\n  font-size 13|\n}", "Enter"),
        "Body {\n  font-size: 13pt;\n  |\n}"
    );
    assert_eq!(
        key("Shout { font-family: Georgia|", "Enter"),
        "Shout {\n  font-family: Georgia;\n  |\n}"
    );
    assert_eq!(
        key("Body {\n  color 333;\n  |\n}", "Enter"),
        "Body {\n  color: #333;\n}\n|"
    );
    assert_eq!(
        key("Body {}\nFinding|", "Enter"),
        "Body {}\nFinding {\n  |\n}"
    );
    assert_eq!(
        key("Body {}\nTable caption|", "Enter"),
        "Body {}\nTableCaption {\n  |\n}"
    );
    assert_eq!(
        key("Body {\n  marker 1.|\n}", "Enter"),
        "Body {\n  marker: \"1.\";\n  |\n}"
    );
    // A setting is never cut in two.
    assert_eq!(
        key("Body {\n  font-si|ze: 12pt;\n}", "Enter"),
        "Body {\n  font-size: 12pt;\n  |\n}"
    );
}

#[test]
fn brackets_and_quotes_pair_step_over_and_erase() {
    assert_eq!(key("Shout|", "{"), "Shout {|}");
    assert_eq!(
        key("Body {\n  font-family: |\n}", "\""),
        "Body {\n  font-family: \"|\"\n}"
    );
    assert_eq!(
        key("Body {\n  font-family: \"Serif|\"\n}", "\""),
        "Body {\n  font-family: \"Serif\"|\n}"
    );
    assert_eq!(
        key("Body {\n  font-family: \"|\"\n}", "Backspace"),
        "Body {\n  font-family: |\n}"
    );
    assert_eq!(
        key("Body {\n  color: red;\n  |\n}", "Backspace"),
        "Body {\n  color: red;|\n}"
    );
    assert_eq!(
        key("Body {\n  color: red;|\n}", "}"),
        "Body {\n  color: red;\n}|"
    );
    let (source, pos) = at("It|s");
    assert!(
        press(&source, pos, pos, "'").is_none(),
        "no pair before a word"
    );
}

#[test]
fn settings_complete_by_prefix_initials_part_and_letters() {
    let cases = [
        ("Body {\n  font-f|\n}", "font-family: "),
        ("Body {\n  fs|\n}", "font-size: "),
        ("Body {\n  bottom|\n}", "padding-bottom: "),
        ("Body {\n  pdl|\n}", "padding-left: "),
        ("Body {\n  col|\n}", "color: "),
    ];
    for (text, expected) in cases {
        let (out, _) = tab(text).unwrap_or_else(|| panic!("{text}"));
        assert!(out.contains(&format!("  {expected}|")), "{text} -> {out}");
    }
}

#[test]
fn settings_the_rule_has_are_not_offered() {
    let (out, _) = tab("Body {\n  font-size: 11pt;\n  font-s|\n}").unwrap();
    assert!(out.contains("font-style: |"), "{out}");
}

#[test]
fn no_offer_in_the_middle_of_existing_text() {
    // The screenshot: caret inside "padding-top" must not offer anything.
    assert!(tab("Heading3 {\n  paddin|g-top: 8pt;\n}").is_none());
    assert!(tab("Body {\n  font-size: 1|1pt;\n}").is_none());
    assert!(tab("Body {\n  color: red; fo|nt-size\n}").is_none());
}

#[test]
fn values_come_from_other_rules_first() {
    let (out, offer) = tab(&format!("{SHEET}Shout {{\n  font-family: |\n}}")).unwrap();
    assert!(
        out.contains("font-family: \"Source Serif 4\", serif;|"),
        "{out}"
    );
    assert_eq!(offer.ghost, "\"Source Serif 4\", serif");
    let (out, offer) = tab(&format!("{SHEET}Shout {{\n  next: H|\n}}")).unwrap();
    assert!(out.contains("next: Heading;|"), "{out}");
    assert_eq!(offer.ghost, "eading");
    let (out, _) = tab(&format!("{SHEET}Shout {{\n  text-align: c|\n}}")).unwrap();
    assert!(out.contains("text-align: center;|"), "{out}");
    let (out, offer) = tab(&format!("{SHEET}Shout {{\n  font-size: 13|\n}}")).unwrap();
    assert!(out.contains("font-size: 13pt;|"), "{out}");
    assert_eq!(offer.ghost, "pt");
    // A finished value needs nothing.
    assert!(tab(&format!("{SHEET}Shout {{\n  text-align: center|\n}}")).is_none());
}

#[test]
fn attached_values_and_words_bring_their_setting() {
    for (typed, expected) in [
        ("fs13", "font-size: 13pt;"),
        ("pb8", "padding-bottom: 8pt;"),
        ("c#333", "color: #333;"),
        ("fw6", "font-weight: 600;"),
        ("lh1.5", "line-height: 1.5;"),
        ("center", "text-align: center;"),
        ("italic", "font-style: italic;"),
        ("upper", "text-transform: uppercase;"),
    ] {
        let (out, offer) =
            tab(&format!("Body {{\n  {typed}|\n}}")).unwrap_or_else(|| panic!("{typed}"));
        assert!(out.contains(&format!("  {expected}|")), "{typed} -> {out}");
        assert!(offer.swap, "{typed}");
    }
}

#[test]
fn semicolons_and_waiting_quotes_are_reused() {
    let (out, _) = tab("Body {}\nShout {\n  text-align: c|;\n}").unwrap();
    assert_eq!(out, "Body {}\nShout {\n  text-align: center;|\n}");
    let (out, _) = tab(&format!("{SHEET}Shout {{\n  marker: \"T|\"\n}}")).unwrap();
    assert!(out.contains("marker: \"Table 1:\";|"), "{out}");
}

#[test]
fn new_rules_copy_the_rule_their_name_points_to() {
    let (out, offer) = tab(&format!("{SHEET}FigureCaption|")).unwrap();
    assert!(
        out.ends_with(
            "FigureCaption {\n  font-size: |9pt|;\n  next: Body;\n}"
                .replacen('|', "", 1)
                .as_str()
        ) || out.contains("FigureCaption {\n  font-size: 9pt|;"),
        "{out}"
    );
    assert_eq!(offer.options[1], "new style, like Caption");
    let (out, _) = tab(&format!("{SHEET}Heading2|")).unwrap();
    assert!(out.contains("Heading2 {\n  font-size: 16pt"), "{out}");
    let (out, _) = tab(&format!("{SHEET}Finding|")).unwrap();
    assert!(out.ends_with("Finding {\n  |\n  next: Body;\n}"), "{out}");
    let (out, offer) = tab(&format!("{SHEET}Page Plate|")).unwrap();
    assert!(
        out.replace('|', "")
            .contains("Page Plate {\n  size: A4;\n  orientation: landscape;\n}"),
        "{out}"
    );
    assert_eq!(offer.options[1], "new kind of page");
    // A taken name is numbered.
    let (out, _) = tab(&format!("{SHEET}Heading|")).unwrap();
    assert!(out.contains("Heading2 {"), "{out}");
}

#[test]
fn page_rules_offer_page_settings_only() {
    let (out, _) = tab("Body {}\nPage {\n  ori|\n}").unwrap();
    assert!(out.contains("orientation: |"), "{out}");
    let (out, _) = tab("Body {}\nPage {\n  size: a|\n}").unwrap();
    assert!(out.contains("size: A4;|"), "{out}");
    assert!(tab("Body {}\nPage {\n  font-f|\n}").is_none());
}

#[test]
fn problems_sit_on_their_text() {
    let source = "Body {\n  colro: red;\n  font-weight: 500;\n  next: Missing;\n}\nweird {\n  f\n}\n+ loose!";
    let look = check(source);
    let messages: Vec<(&str, &str)> = look
        .problems
        .iter()
        .map(|p| (&source[p.from..p.to], p.message.as_str()))
        .collect();
    assert!(
        messages
            .iter()
            .any(|(t, m)| *t == "colro" && m.contains("Did you mean color")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|(t, m)| *t == "500" && m.contains("400 or 600")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|(t, m)| *t == "Missing" && m.contains("no style called")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|(t, m)| *t == "f" && m.contains("name: value")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|(_, m)| m.contains("outside a rule")),
        "{messages:?}"
    );
    assert!(check(SHEET).problems.is_empty());
    assert!(check("Heading { font-size: 12pt; }")
        .problems
        .iter()
        .any(|p| p.message.contains("Body")));
}

#[test]
fn tidy_prints_the_canonical_template() {
    let source =
        "Body { font-size 12; color 333 }\n\n\nTitle {\n  font-weight: 600\n  next: body\n}";
    assert_eq!(
        tidy(source),
        "Body {\n  font-size: 12pt;\n  color: #333;\n}\n\nTitle {\n  font-weight: 600;\n  next: Body;\n}"
    );
    crate::template::Template::parse(&tidy(source)).unwrap();
}

#[test]
fn tab_walks_to_the_next_value() {
    let source = "Body {\n  font-size: 12pt;\n  color: red;\n}";
    let (from, to) = next_value(source, 0).unwrap();
    assert_eq!(&source[from..to], "12pt");
    let (from, to) = next_value(source, from).unwrap();
    assert_eq!(&source[from..to], "red");
}

#[test]
fn keep_completes_and_checks() {
    // The name completes to the setting, and a word brings it along.
    let (out, _) = tab(&format!("{SHEET}Shout {{\n  kee|\n}}")).unwrap();
    assert!(out.contains("keep: |"), "{out}");
    let (out, offer) = tab(&format!("{SHEET}Shout {{\n  keep: p|\n}}")).unwrap();
    assert!(out.contains("keep: previous;|"), "{out}");
    assert_eq!(offer.options, vec!["previous".to_string()]);
    let (out, _) = tab(&format!("{SHEET}Shout {{\n  toge|\n}}")).unwrap();
    assert!(out.contains("keep: together;|"), "{out}");
    let (out, offer) = tab(&format!("{SHEET}Shout {{\n  keep: n|\n}}")).unwrap();
    assert!(out.contains("keep: next;|"), "{out}");
    assert!(offer.options.contains(&"next together".to_string()));
    // Values are checked where they are written.
    let source = format!("{SHEET}Shout {{\n  keep: sideways;\n}}\n");
    let look = check(&source);
    let problem = look.problems.first().expect("a keep problem");
    assert_eq!(&source[problem.from..problem.to], "sideways");
    assert!(problem.message.contains("next, previous, together or none"));
    assert!(
        check(&format!("{SHEET}Shout {{\n  keep: next together;\n}}\n"))
            .problems
            .is_empty()
    );
}

#[test]
fn table_rule_completes_and_checks_its_own_settings() {
    // Typing the name offers the starter Table rule.
    let (out, offer) = tab(&format!("{SHEET}Tab|")).unwrap();
    assert!(out.contains("Table {\n  font-family:"), "{out}");
    assert!(out.contains("rule-top: 1pt #4b5563;"), "{out}");
    assert_eq!(offer.options, vec!["Table".to_string()]);
    // Inside it, table settings complete; paragraph-only ones do not.
    let (out, _) = tab(&format!("{SHEET}Table {{\n  rule-h|\n}}")).unwrap();
    assert!(out.contains("rule-header: |"), "{out}");
    let (out, _) = tab(&format!("{SHEET}Table {{\n  numeric-align: l|\n}}")).unwrap();
    assert!(out.contains("numeric-align: left;|"), "{out}");
    assert!(tab(&format!("{SHEET}Table {{\n  marke|\n}}")).is_none());
    // Problems sit on the text they concern.
    let source = format!("{SHEET}Table {{\n  rule-top: thick;\n  marker: \"1.\";\n}}\n");
    let look = check(&source);
    let spots: Vec<&str> = look
        .problems
        .iter()
        .map(|p| &source[p.from..p.to])
        .collect();
    assert_eq!(spots, vec!["thick", "marker"], "{:?}", look.problems);
    // A Table rule is not a style a paragraph can name.
    let source = format!("{SHEET}Table {{}}\nShout {{\n  next: Table;\n}}\n");
    assert!(check(&source)
        .problems
        .iter()
        .any(|p| p.message.contains("no style called Table")));
    assert!(check(&format!(
        "{SHEET}Table {{\n  rule-rows: none;\n  width: auto;\n}}\n"
    ))
    .problems
    .is_empty());
}

#[test]
fn numerals_complete_for_styles() {
    let (out, offer) = tab(&format!(
        "{SHEET}Shout {{\n  font-variant-numeric: old|\n}}"
    ))
    .unwrap();
    assert!(
        out.contains("font-variant-numeric: oldstyle-nums proportional-nums;|"),
        "{out}"
    );
    assert!(offer.options.contains(&"oldstyle-nums".to_string()));
    let source =
        format!("{SHEET}Shout {{\n  font-variant-numeric: lining-nums oldstyle-nums;\n}}\n");
    assert!(check(&source).problems[0].message.contains("takes one of"));
}

#[test]
fn folio_completes_and_checks_on_page_rules() {
    let base = "Body {}\nPage {\n  size: A4;\n  orientation: portrait;\n}\n";
    let (out, _) = tab(&format!("{base}Page 1 {{\n  fol|\n}}")).unwrap();
    assert!(out.contains("folio: |"), "{out}");
    let (out, offer) = tab(&format!("{base}Page {{\n  folio: \"Page 1 o|\n}}")).unwrap();
    assert!(out.contains("folio: \"Page 1 of 1\";|"), "{out}");
    assert!(offer.options.contains(&"\"Page 1 of 1\"".to_string()));
    let (out, _) = tab(&format!("{base}Page 1 {{\n  folio: n|\n}}")).unwrap();
    assert!(out.contains("folio: none;|"), "{out}");
    let (out, _) = tab(&format!("{base}Page {{\n  folio-position: bottom-r|\n}}")).unwrap();
    assert!(out.contains("folio-position: bottom-right;|"), "{out}");
    // A bare pattern is quoted like a marker; a good one checks clean.
    let tidied = tidy(&format!("{base}Page 1 {{\n  folio: Page 1 of 1;\n}}"));
    assert!(tidied.contains("folio: \"Page 1 of 1\";"), "{tidied}");
    let source =
        "Body {}\nPage {\n  folio: \"Page 12\";\n  folio-position: middle;\n}\n".to_string();
    let look = check(&source);
    let spots: Vec<&str> = look
        .problems
        .iter()
        .map(|p| &source[p.from..p.to])
        .collect();
    assert_eq!(spots, vec!["\"Page 12\"", "middle"], "{:?}", look.problems);
    assert!(check(
        "Body {}\nPage {\n  folio: \"Page 1 of 1\";\n  folio-position: bottom-center;\n}\nPage 1 {\n  folio: none;\n}\n"
    )
    .problems
    .is_empty());
}
