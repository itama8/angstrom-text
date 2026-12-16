//! Starter templates must parse and share the core role contract so template
//! swaps keep working.

use angstrom_engine::{number_blocks, Keep, Template};

const TEMPLATES: [(&str, &str); 4] = [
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
        assert_eq!(template.page.sheet(0, None).name, "A4portrait", "{name}");
    }
}

#[test]
fn starter_templates_number_their_hierarchies() {
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        let markers = number_blocks(&["Heading", "Heading2", "Heading", "Heading2"], &template);
        if template.style("Heading").unwrap().marker.is_some() {
            assert_eq!(markers[0].as_deref(), Some("1."), "{name}");
            assert_eq!(markers[1].as_deref(), Some("1.1."), "{name}");
            assert_eq!(markers[2].as_deref(), Some("2."), "{name}");
            assert_eq!(markers[3].as_deref(), Some("2.1."), "{name}");
        } else {
            // The essay template leaves headings unnumbered.
            assert_eq!(name, "essay");
            assert!(markers.iter().all(Option::is_none), "{name}");
        }
    }
}

#[test]
fn proposal_template_numbering_matches_the_spec_doc() {
    let template = Template::parse(TEMPLATES[0].1).unwrap();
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
        assert!(
            keep("FigureCaption").previous,
            "{name}: figure captions sit below"
        );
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
    let essay = Template::parse(TEMPLATES[2].1).unwrap();
    assert_eq!(
        essay.style("Body").unwrap().prop("font-variant-numeric"),
        Some("oldstyle-nums proportional-nums")
    );
}

#[test]
fn starter_templates_print_a_folio_and_can_suppress_a_cover() {
    for (name, source) in TEMPLATES {
        let template = Template::parse(source).unwrap();
        let first = template.page.sheet(0, None);
        let second = template.page.sheet(1, None);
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
    let report = Template::parse(TEMPLATES[1].1).unwrap();
    assert_eq!(
        report.page.sheet(2, None).folio_text(3, 12).as_deref(),
        Some("Page 3 of 12")
    );
}
