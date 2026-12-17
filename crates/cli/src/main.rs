//! Angstrom Text — single native binary.
//!
//! Headless commands mirror the browser operations exactly by calling the same
//! `angstrom-engine` functions. Output files are never overwritten.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;

mod fonts;
mod serve;
mod workspace;

use angstrom_engine::{
    apply_grid, apply_template, export_angst, export_docx, insert_table, number_blocks,
    parse_grid_op_json, read_angst, read_table_clipboard, reflow, set_cell, set_page,
    set_paragraph_text, style_block, Block, Document, FlowSource, FlowState, Keep, MeasuredBlock,
    PageSetup, Paragraph, Template, DEFAULT_TEMPLATE, DOCUMENT_VERSION,
};

type CliResult = Result<(), String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("angstrom: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(args: &[String]) -> CliResult {
    match args.first().map(String::as_str) {
        // A bare `angstrom` (or a double-clicked binary) opens the editor.
        None => serve::serve(&[]),
        Some("-h") | Some("--help") => {
            print_help();
            Ok(())
        }
        Some("version") | Some("--version") => {
            println!(
                "angstrom {} (.angst v{})",
                env!("CARGO_PKG_VERSION"),
                DOCUMENT_VERSION
            );
            Ok(())
        }
        Some("new") => cmd_new(&args[1..]),
        Some("read") => cmd_read(&args[1..]),
        Some("numbers") => cmd_numbers(&args[1..]),
        Some("edit") => cmd_edit(&args[1..]),
        Some("style") => cmd_style(&args[1..]),
        Some("style-block") => cmd_style_block(&args[1..]),
        Some("page") => cmd_page(&args[1..]),
        Some("insert-table") => cmd_insert_table(&args[1..]),
        Some("set-cell") => cmd_set_cell(&args[1..]),
        Some("grid") => cmd_grid(&args[1..]),
        Some("template") => cmd_template(&args[1..]),
        Some("export-docx") => cmd_export_docx(&args[1..]),
        Some("export-angst") => cmd_export_angst(&args[1..]),
        Some("bench") => cmd_bench(&args[1..]),
        Some("launch") => serve::launch(&args[1..]),
        Some("serve") => serve::serve(&args[1..]),
        Some(command) => Err(format!(
            "unknown command '{command}' (run 'angstrom --help')"
        )),
    }
}

fn print_help() {
    println!("angstrom — sub-millisecond typesetting engine");
    println!();
    println!("Usage: angstrom [COMMAND] [ARGS]");
    println!();
    println!("With no command, starts the editor and opens it in your browser (same as 'serve').");
    println!();
    println!("Commands:");
    println!("  version                                       Print engine and schema versions");
    println!("  new OUTPUT [TEMPLATE_FILE]                    Create a new .angst v2 document");
    println!(
        "  read INPUT                                    Validate and print a document as JSON"
    );
    println!("  numbers INPUT                                 Print derived markers (id<TAB>marker<TAB>text)");
    println!("  edit INPUT OUTPUT PARAGRAPH_ID TEXT           Replace a paragraph's text");
    println!("  style INPUT OUTPUT PARAGRAPH_NUMBER ROLE      Restyle the Nth top-level paragraph (1-based)");
    println!("  style-block INPUT OUTPUT PARAGRAPH_ID ROLE    Restyle one paragraph by id");
    println!(
        "  page INPUT OUTPUT FIRST_ID LAST_ID [NAME]     Set or clear named page for a block range"
    );
    println!("  insert-table INPUT OUTPUT AFTER_ID FILE [--html|--tsv]");
    println!(
        "                                                Insert a table from clipboard HTML/TSV"
    );
    println!("  set-cell INPUT OUTPUT TABLE_ID ROW COLUMN TEXT");
    println!(
        "                                                Replace cell text (1-based row/column)"
    );
    println!("  grid INPUT OUTPUT TABLE_ID OP_JSON            Apply a grid op (insert/delete/move/merge/split/clear/widths/freeze)");
    println!("  template INPUT OUTPUT RULES_FILE              Apply a new template, migrating roles/pages");
    println!("  export-docx INPUT OUTPUT.docx                 Export as a Word file (named styles, embedded fonts)");
    println!("  export-angst INPUT OUTPUT.angst               Save a dual-format .angst (opens in Word, reopens here)");
    println!("  bench [PARAGRAPHS]                            Measure edit + markers + reflow (default 1000)");
    println!("  launch [--port N] [--no-open]                  Open a shared workspace with a starter report");
    println!("  serve [--port N] [--host H] [--workspace DIR | --file FILE] [--no-open]");
    println!("                                                Editor in your browser + LAN URL/QR for phones");
    println!();
    println!(
        "Output files must not already exist. Paragraph numbers and table coordinates are 1-based."
    );
}

fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("cannot read {path}: {err}"))
}

fn load_doc(path: &str) -> Result<(Document, Template), String> {
    let bytes = fs::read(path).map_err(|err| format!("cannot read {path}: {err}"))?;
    let source = read_angst(&bytes).map_err(|err| format!("{path}: {err}"))?;
    let doc = Document::from_json(&source).map_err(|err| format!("{path}: {err}"))?;
    let template = Template::parse(&doc.template).map_err(|err| format!("{path}: {err}"))?;
    doc.validate(&template)
        .map_err(|err| format!("{path}: {err}"))?;
    Ok((doc, template))
}

fn write_new(path: &str, contents: &[u8]) -> CliResult {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                format!("{path} already exists")
            } else {
                format!("cannot write {path}: {err}")
            }
        })?;
    file.write_all(contents)
        .map_err(|err| format!("cannot write {path}: {err}"))
}

fn save_doc(path: &str, doc: &Document) -> CliResult {
    let mut json = doc.to_json_pretty().map_err(|err| err.to_string())?;
    json.push('\n');
    write_new(path, json.as_bytes())?;
    println!("wrote {path}");
    Ok(())
}

fn require_args(args: &[String], min: usize, max: usize, usage: &str) -> CliResult {
    if args.len() < min || args.len() > max {
        Err(format!("usage: {usage}"))
    } else {
        Ok(())
    }
}

fn parse_index(value: &str, label: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|&number| number > 0)
        .ok_or_else(|| format!("{label} must be a positive integer, got '{value}'"))
}

fn cmd_new(args: &[String]) -> CliResult {
    require_args(args, 1, 2, "angstrom new OUTPUT [TEMPLATE_FILE]")?;
    let output = &args[0];
    let template_source = match args.get(1) {
        Some(path) => read_text(path)?,
        None => DEFAULT_TEMPLATE.to_string(),
    };
    let template = Template::parse(&template_source).map_err(|err| err.to_string())?;
    let role = if template.has_role("Title") {
        "Title"
    } else {
        "Body"
    };
    let doc = Document::new(
        template_source,
        vec![Block::Paragraph(Paragraph {
            id: "p1".to_string(),
            role: role.to_string(),
            text: String::new(),
            page: None,
        })],
        vec![],
    );
    doc.validate(&template).map_err(|err| err.to_string())?;
    save_doc(output, &doc)
}

fn cmd_read(args: &[String]) -> CliResult {
    require_args(args, 1, 1, "angstrom read INPUT")?;
    let (doc, _) = load_doc(&args[0])?;
    let json = doc.to_json_pretty().map_err(|err| err.to_string())?;
    println!("{json}");
    Ok(())
}

fn cmd_numbers(args: &[String]) -> CliResult {
    require_args(args, 1, 1, "angstrom numbers INPUT")?;
    let (doc, template) = load_doc(&args[0])?;
    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, &template);
    let mut marker_index = 0usize;
    for block in &doc.blocks {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if let Some(marker) = markers.get(marker_index).cloned().flatten() {
            println!("{}\t{}\t{}", paragraph.id, marker, paragraph.text);
        }
        marker_index += 1;
    }
    Ok(())
}

fn cmd_edit(args: &[String]) -> CliResult {
    require_args(args, 4, 4, "angstrom edit INPUT OUTPUT PARAGRAPH_ID TEXT")?;
    let (doc, template) = load_doc(&args[0])?;
    let next =
        set_paragraph_text(&doc, &template, &args[2], &args[3]).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_style(args: &[String]) -> CliResult {
    require_args(
        args,
        4,
        4,
        "angstrom style INPUT OUTPUT PARAGRAPH_NUMBER ROLE",
    )?;
    let (doc, template) = load_doc(&args[0])?;
    let number = parse_index(&args[2], "paragraph number")?;
    let id = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.id.as_str()),
            Block::Table(_) => None,
        })
        .nth(number - 1)
        .map(str::to_string);
    let Some(id) = id else {
        return Err(format!("paragraph number {number} is out of range"));
    };
    let next = style_block(&doc, &template, &id, &args[3]).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_style_block(args: &[String]) -> CliResult {
    require_args(
        args,
        4,
        4,
        "angstrom style-block INPUT OUTPUT PARAGRAPH_ID ROLE",
    )?;
    let (doc, template) = load_doc(&args[0])?;
    let next = style_block(&doc, &template, &args[2], &args[3]).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_page(args: &[String]) -> CliResult {
    require_args(
        args,
        4,
        5,
        "angstrom page INPUT OUTPUT FIRST_ID LAST_ID [NAME]",
    )?;
    let (doc, template) = load_doc(&args[0])?;
    let page = args.get(4).map(String::as_str);
    let next =
        set_page(&doc, &template, &args[2], &args[3], page).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_insert_table(args: &[String]) -> CliResult {
    if args.len() < 4 {
        return Err(
            "usage: angstrom insert-table INPUT OUTPUT AFTER_ID FILE [--html|--tsv]".to_string(),
        );
    }
    let mut mode: Option<bool> = None;
    for flag in &args[4..] {
        match flag.as_str() {
            "--html" => mode = Some(true),
            "--tsv" => mode = Some(false),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    let source = read_text(&args[3])?;
    let html_mode = mode.unwrap_or_else(|| source.to_ascii_lowercase().contains("<table"));
    let (text, html) = if html_mode {
        ("", source.as_str())
    } else {
        (source.as_str(), "")
    };
    let grid = read_table_clipboard(text, html).map_err(|err| err.to_string())?;
    let (doc, template) = load_doc(&args[0])?;
    let next = insert_table(&doc, &template, &args[2], &grid).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_set_cell(args: &[String]) -> CliResult {
    require_args(
        args,
        6,
        6,
        "angstrom set-cell INPUT OUTPUT TABLE_ID ROW COLUMN TEXT",
    )?;
    let row = parse_index(&args[3], "row")?;
    let column = parse_index(&args[4], "column")?;
    let (doc, template) = load_doc(&args[0])?;
    let next = set_cell(&doc, &template, &args[2], row - 1, column - 1, &args[5])
        .map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_grid(args: &[String]) -> CliResult {
    require_args(args, 4, 4, "angstrom grid INPUT OUTPUT TABLE_ID OP_JSON")?;
    let op = parse_grid_op_json(&args[3]).map_err(|err| err.to_string())?;
    let (doc, template) = load_doc(&args[0])?;
    let next = apply_grid(&doc, &template, &args[2], &op).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

fn cmd_export_docx(args: &[String]) -> CliResult {
    require_args(args, 2, 2, "angstrom export-docx INPUT OUTPUT.docx")?;
    let (doc, _) = load_doc(&args[0])?;
    let export = export_docx(&doc, &fonts::docx_faces()).map_err(|err| err.to_string())?;
    for warning in &export.warnings {
        eprintln!("angstrom: warning: {warning}");
    }
    write_new(&args[1], &export.bytes)?;
    println!(
        "wrote {} ({} KiB, {} warning{})",
        args[1],
        export.bytes.len() / 1024,
        export.warnings.len(),
        if export.warnings.len() == 1 { "" } else { "s" }
    );
    Ok(())
}

fn cmd_export_angst(args: &[String]) -> CliResult {
    require_args(args, 2, 2, "angstrom export-angst INPUT OUTPUT.angst")?;
    let (doc, _) = load_doc(&args[0])?;
    let json = doc.to_json().map_err(|err| err.to_string())?;
    let export = export_angst(&json, &fonts::docx_faces()).map_err(|err| err.to_string())?;
    for warning in &export.warnings {
        eprintln!("angstrom: warning: {warning}");
    }
    write_new(&args[1], &export.bytes)?;
    println!(
        "wrote {} ({} KiB, {} warning{})",
        args[1],
        export.bytes.len() / 1024,
        export.warnings.len(),
        if export.warnings.len() == 1 { "" } else { "s" }
    );
    Ok(())
}

fn cmd_template(args: &[String]) -> CliResult {
    require_args(args, 3, 3, "angstrom template INPUT OUTPUT RULES_FILE")?;
    let new_source = read_text(&args[2])?;
    let (doc, _) = load_doc(&args[0])?;
    let next = apply_template(&doc, &new_source).map_err(|err| err.to_string())?;
    save_doc(&args[1], &next)
}

struct BenchBlock {
    page: Option<String>,
    keep: Keep,
    measure: MeasuredBlock,
}

struct BenchSource {
    setup: PageSetup,
    blocks: Vec<BenchBlock>,
}

impl FlowSource for BenchSource {
    fn count(&self) -> usize {
        self.blocks.len()
    }

    fn setup(&self) -> &PageSetup {
        &self.setup
    }

    fn page(&self, block: usize) -> Option<&str> {
        self.blocks
            .get(block)
            .and_then(|entry| entry.page.as_deref())
    }

    fn keep(&self, block: usize) -> Keep {
        self.blocks
            .get(block)
            .map_or(Keep::NONE, |entry| entry.keep)
    }

    fn measure(&self, block: usize, _width: f64, _from: usize) -> MeasuredBlock {
        self.blocks[block].measure.clone()
    }
}

fn bench_once(
    doc: &Document,
    template: &Template,
    source: &BenchSource,
    count: usize,
) -> (Document, Vec<Option<String>>, FlowState) {
    let edited = style_block(doc, template, "p1", "Heading").expect("bench edit");
    let roles: Vec<&str> = edited
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, template);
    let state = reflow(source, None, 0, count, None);
    (edited, markers, state)
}

fn cmd_bench(args: &[String]) -> CliResult {
    require_args(args, 0, 1, "angstrom bench [PARAGRAPHS]")?;
    let count = match args.first() {
        Some(value) => parse_index(value, "paragraph count")?,
        None => 1000,
    };
    let template_source = "Page { size: A4; orientation: portrait; }\nHeading { marker: \"1.\"; next: Body; }\nBody {}\n";
    let template = Template::parse(template_source).map_err(|err| err.to_string())?;
    let blocks: Vec<Block> = (1..=count)
        .map(|index| {
            let role = if index % 10 == 0 { "Heading" } else { "Body" };
            Block::Paragraph(Paragraph {
                id: format!("p{index}"),
                role: role.to_string(),
                text: format!(
                    "Paragraph {index} with a representative line of body text for layout measurement."
                ),
                page: None,
            })
        })
        .collect();
    let doc = Document::new(template_source, blocks, vec![]);
    doc.validate(&template).map_err(|err| err.to_string())?;

    let bench_blocks: Vec<BenchBlock> = doc
        .blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) => {
                let lines = 1 + paragraph.text.len() / 80;
                BenchBlock {
                    page: None,
                    keep: template
                        .style(&paragraph.role)
                        .map_or(Keep::NONE, |style| style.keep),
                    measure: MeasuredBlock {
                        before: 0.0,
                        space: 0.0,
                        after: 6.0,
                        tail: 0.0,
                        ends: (0..=lines).map(|line| line as f64 * 16.0).collect(),
                        starts: (0..=lines).collect(),
                        least: 2,
                        rest: 2,
                        breaks: None,
                        head: 0.0,
                    },
                }
            }
            Block::Table(_) => unreachable!("bench document is prose only"),
        })
        .collect();
    let source = BenchSource {
        setup: template.page.clone(),
        blocks: bench_blocks,
    };

    let iterations = 25usize;
    std::hint::black_box(bench_once(&doc, &template, &source, count));
    let mut total = 0.0f64;
    let mut best = f64::INFINITY;
    for _ in 0..iterations {
        let start = Instant::now();
        let result = bench_once(&doc, &template, &source, count);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        std::hint::black_box(result);
        total += elapsed_ms;
        if elapsed_ms < best {
            best = elapsed_ms;
        }
    }
    let average = total / iterations as f64;
    let verdict = if average < 1.0 { "PASS" } else { "MISS" };
    println!("angstrom bench: {count} paragraphs, {iterations} runs");
    println!(
        "  edit + marker recount + reflow: avg {average:.3} ms, min {best:.3} ms (target < 1.000 ms) {verdict}"
    );
    Ok(())
}
