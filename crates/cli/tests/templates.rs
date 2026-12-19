//! Starter templates must parse and share the core role contract so template
//! swaps keep working.

use angstrom_engine::{number_blocks, Keep, Template};

const TEMPLATES: [(&str, &str); 25] = [
    (
        "proposal",
        include_str!("../../../templates/proposal.template"),
    ),
    (
        "engineering-report",
        include_str!("../../../templates/engineering-report.template"),
    ),
    ("essay", include_str!("../../../templates/essay.template")),
    ("notes", include_str!("../../../templates/notes.template")),
    (
        "apa-paper",
        include_str!("../../../templates/apa-paper.template"),
    ),
    (
        "mla-paper",
        include_str!("../../../templates/mla-paper.template"),
    ),
    (
        "ieee-paper",
        include_str!("../../../templates/ieee-paper.template"),
    ),
    (
        "exam-paper",
        include_str!("../../../templates/exam-paper.template"),
    ),
    (
        "assignment",
        include_str!("../../../templates/assignment.template"),
    ),
    (
        "formal-letter",
        include_str!("../../../templates/formal-letter.template"),
    ),
    (
        "din-5008-letter",
        include_str!("../../../templates/din-5008-letter.template"),
    ),
    ("memo", include_str!("../../../templates/memo.template")),
    (
        "software-doc",
        include_str!("../../../templates/software-doc.template"),
    ),
    ("resume", include_str!("../../../templates/resume.template")),
    (
        "meeting-minutes",
        include_str!("../../../templates/meeting-minutes.template"),
    ),
    (
        "invoice",
        include_str!("../../../templates/invoice.template"),
    ),
    (
        "press-release",
        include_str!("../../../templates/press-release.template"),
    ),
    ("sop", include_str!("../../../templates/sop.template")),
    (
        "lab-report",
        include_str!("../../../templates/lab-report.template"),
    ),
    (
        "thesis-chapter",
        include_str!("../../../templates/thesis-chapter.template"),
    ),
    (
        "policy-brief",
        include_str!("../../../templates/policy-brief.template"),
    ),
    (
        "grant-application",
        include_str!("../../../templates/grant-application.template"),
    ),
    ("recipe", include_str!("../../../templates/recipe.template")),
    (
        "planner",
        include_str!("../../../templates/planner.template"),
    ),
    (
        "newsletter",
        include_str!("../../../templates/newsletter.template"),
    ),
];

const CORE_ROLES: [&str; 15] = [
    "Title",
    "Subtitle",
    "Meta",
    "Heading",
    "Heading2",
    "Heading3",
    "Body",
    "Point",
    "Callout",
    "Finding",
    "Quote",
    "Caption",
    "TableCaption",
    "FigureCaption",
    "Note",
];

fn template(name: &str) -> Template {
    let (_, source) = TEMPLATES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .unwrap_or_else(|| panic!("unknown template {name}"));
    Template::parse(source).unwrap_or_else(|err| panic!("{name}: {err}"))
}

#[test]
fn starter_templates_parse_and_share_core_roles() {
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap_or_else(|err| panic!("{name}: {err}"));
        for role in CORE_ROLES {
            assert!(
                template.has_role(role),
                "{name} template is missing core role {role}"
            );
        }
        assert!(template.has_named_page("Landscape"), "{name}");
        let expected = match name {
            "apa-paper" | "mla-paper" | "ieee-paper" | "grant-application" => "Letterportrait",
            "recipe" | "planner" => "A5portrait",
            _ => "A4portrait",
        };
        assert_eq!(template.page.sheet(0, None).name, expected, "{name}");
    }
}

#[test]
fn starter_templates_number_their_hierarchies() {
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        let markers = number_blocks(&["Heading", "Heading2", "Heading", "Heading2"], &template);
        match name {
            "proposal" | "engineering-report" | "notes" | "memo" | "meeting-minutes"
            | "ieee-paper" | "sop" | "policy-brief" => {
                assert_eq!(markers[0].as_deref(), Some("1."), "{name}");
                assert_eq!(markers[1].as_deref(), Some("1.1."), "{name}");
                assert_eq!(markers[2].as_deref(), Some("2."), "{name}");
                assert_eq!(markers[3].as_deref(), Some("2.1."), "{name}");
            }
            "exam-paper" => {
                assert_eq!(markers[0].as_deref(), Some("Section 1"), "{name}");
                assert_eq!(markers[1], None, "{name}");
                assert_eq!(markers[2].as_deref(), Some("Section 2"), "{name}");
                assert_eq!(markers[3], None, "{name}");
            }
            "thesis-chapter" => {
                // Chapters are numbered separately; sections nest inside them.
                let markers = number_blocks(
                    &["Chapter", "Heading", "Heading2", "Chapter", "Heading"],
                    &template,
                );
                assert_eq!(
                    markers,
                    vec![
                        Some("Chapter 1".to_string()),
                        Some("1.1.".to_string()),
                        Some("1.1.1.".to_string()),
                        Some("Chapter 2".to_string()),
                        Some("2.1.".to_string()),
                    ],
                    "{name}"
                );
                assert!(markers[0].is_some());
            }
            _ => {
                // Essay, APA, MLA, letters, software docs, resume and invoice
                // leave section headings unnumbered.
                assert!(markers.iter().all(Option::is_none), "{name}");
            }
        }
    }
}

#[test]
fn new_templates_number_their_domain_roles() {
    let exam = template("exam-paper");
    let markers = number_blocks(&["Question", "Part", "Part", "Question", "Part"], &exam);
    assert_eq!(
        markers,
        vec![
            Some("Question 1".to_string()),
            Some("(1)".to_string()),
            Some("(2)".to_string()),
            Some("Question 2".to_string()),
            Some("(3)".to_string()),
        ]
    );

    let assignment = template("assignment");
    let markers = number_blocks(&["Question", "Part", "Question"], &assignment);
    assert_eq!(
        markers,
        vec![
            Some("Question 1".to_string()),
            Some("(1)".to_string()),
            Some("Question 2".to_string()),
        ]
    );

    let minutes = template("meeting-minutes");
    let markers = number_blocks(&["Action", "Decision", "Action"], &minutes);
    assert_eq!(
        markers,
        vec![
            Some("☐".to_string()),
            Some("→".to_string()),
            Some("☐".to_string()),
        ]
    );

    let apa = template("apa-paper");
    let markers = number_blocks(&["TableCaption", "FigureCaption", "TableCaption"], &apa);
    assert_eq!(
        markers,
        vec![
            Some("Table 1".to_string()),
            Some("Figure 1".to_string()),
            Some("Table 2".to_string()),
        ]
    );

    let ieee = template("ieee-paper");
    let markers = number_blocks(&["TableCaption", "FigureCaption", "Reference"], &ieee);
    assert_eq!(
        markers,
        vec![
            Some("TABLE 1".to_string()),
            Some("Fig. 1.".to_string()),
            Some("[1]".to_string()),
        ]
    );

    let brief = template("policy-brief");
    let markers = number_blocks(&["Finding", "Finding"], &brief);
    assert_eq!(
        markers,
        vec![
            Some("Key message 1:".to_string()),
            Some("Key message 2:".to_string()),
        ]
    );

    let release = template("press-release");
    let markers = number_blocks(&["EndMark"], &release);
    assert_eq!(markers, vec![Some("###".to_string())]);

    let sop = template("sop");
    let markers = number_blocks(&["Step", "Step"], &sop);
    assert_eq!(
        markers,
        vec![Some("1.".to_string()), Some("2.".to_string())]
    );

    let planner = template("planner");
    let markers = number_blocks(&["Action", "Decision"], &planner);
    assert_eq!(markers, vec![Some("☐".to_string()), Some("→".to_string())]);
}

#[test]
fn proposal_template_numbering_matches_the_spec_doc() {
    let template = template("proposal");
    let roles = [
        "Heading",
        "Point",
        "Point",
        "Heading",
        "Heading2",
        "Finding",
        "Heading2",
        "TableCaption",
        "Finding",
        "Heading",
        "Heading2",
        "FigureCaption",
        "TableCaption",
    ];
    let markers = number_blocks(&roles, &template);
    let expected = [
        "1.",
        "•",
        "•",
        "2.",
        "2.1.",
        "Finding 1:",
        "2.2.",
        "Table 1:",
        "Finding 2:",
        "3.",
        "3.1.",
        "Figure 1:",
        "Table 2:",
    ];
    for (index, want) in expected.iter().enumerate() {
        assert_eq!(
            markers[index].as_deref(),
            Some(*want),
            "role {}",
            roles[index]
        );
    }
}

#[test]
fn starter_templates_keep_headings_and_captions_with_their_content() {
    let next_together = Keep {
        next: true,
        together: true,
        ..Keep::NONE
    };
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        let keep = |role: &str| template.style(role).unwrap().keep;
        for heading in ["Heading", "Heading2", "Heading3"] {
            assert_eq!(keep(heading), next_together, "{name} {heading}");
        }
        assert!(
            keep("TableCaption").next,
            "{name}: table captions sit above"
        );
        if name == "apa-paper" {
            assert!(
                keep("FigureCaption").next,
                "{name}: APA figure titles sit above"
            );
        } else {
            assert!(
                keep("FigureCaption").previous,
                "{name}: figure captions sit below"
            );
        }
        assert_eq!(keep("Body"), Keep::NONE, "{name}");
        assert_eq!(
            keep("Point"),
            Keep::NONE,
            "{name}: next alone no longer keeps"
        );
    }
}

#[test]
fn starter_templates_style_tables_with_tabular_lining_figures() {
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        assert!(template.table.is_some(), "{name} has a Table rule");
        let table = template.table_settings();
        assert_eq!(
            table["font-variant-numeric"], "lining-nums tabular-nums",
            "{name}"
        );
        assert_eq!(table["numeric-align"], "right", "{name}");
        assert_eq!(table["continued"], "\"(continued)\"", "{name}");
        assert_ne!(table["rule-top"], "none", "{name}: booktabs top rule");
    }
    let essay = template("essay");
    assert_eq!(
        essay.style("Body").unwrap().prop("font-variant-numeric"),
        Some("oldstyle-nums proportional-nums")
    );
}

#[test]
fn starter_templates_print_a_folio_and_can_suppress_a_cover() {
    let unnumbered = [
        "ieee-paper",
        "formal-letter",
        "din-5008-letter",
        "resume",
        "invoice",
        "grant-application",
        "recipe",
    ];
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        let first = template.page.sheet(0, None);
        let second = template.page.sheet(1, None);
        if unnumbered.contains(&name) {
            assert_eq_no_folio(name, &first, &second);
            continue;
        }
        assert!(first.folio_text(1, 9).is_some(), "{name} prints a folio");
        assert_eq!(
            second.folio_text(2, 9).map(|text| text.contains('2')),
            Some(true),
            "{name} folio counts pages"
        );
        // A cover page can turn the folio off.
        let covered = Template::parse(&format!("{source}\nPage 1 {{ folio: none; }}")).unwrap();
        assert_eq!(covered.page.sheet(0, None).folio_text(1, 9), None, "{name}");
        assert!(
            covered.page.sheet(1, None).folio_text(2, 9).is_some(),
            "{name}"
        );
    }
    let report = template("engineering-report");
    assert_eq!(
        report.page.sheet(2, None).folio_text(3, 12).as_deref(),
        Some("Page 3 of 12")
    );
}

fn assert_eq_no_folio(name: &str, first: &angstrom_engine::Sheet, second: &angstrom_engine::Sheet) {
    assert_eq!(first.folio_text(1, 9), None, "{name} has no folio");
    assert_eq!(second.folio_text(2, 9), None, "{name} has no folio");
}
