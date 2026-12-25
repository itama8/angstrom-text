//! Angstrom Text — single native binary.
//!
//! Headless commands mirror the browser operations exactly by calling the same
//! `angstrom-engine` functions. Output files are never overwritten.
//!
//! Output contract: stdout carries the result (`wrote path`, the document
//! JSON for `read`, the listing for `outline`); stderr carries human
//! diagnostics (migration reports, warnings). With `--json`, mutating
//! commands print one JSON object on stdout (`ok`, `output`, `changes`,
//! `warnings`) and leave stderr clean.
//!
//! Exit codes: 0 success, 1 content/validation error, 2 usage error,
//! 3 refused by `--strict` (nothing written).

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::process::ExitCode;
use std::time::Instant;

mod fonts;
mod serve;
mod workspace;

use angstrom_engine::figure::split_uri;
use angstrom_engine::{
    apply_grid, apply_template_with_report, dual_view_mismatch, export_angst, export_docx,
    insert_figure, insert_paragraph, insert_table, number_blocks, parse_grid_op_json, read_angst,
    read_table_clipboard, reflow, replace_range, set_cell_with_report, set_page,
    set_paragraph_text_with_report, style_block, Block, CellEditReport, Document, Figure,
    FlowSource, FlowState, Freeze, Keep, MarkPoint, MeasuredBlock, PageSetup, Paragraph, Template,
    TemplateMigration, DEFAULT_TEMPLATE, DOCUMENT_VERSION,
};
use serde_json::{json, Value};

/// Write one line to stdout; exit quietly when the reader closed the pipe
/// (for example `angstrom outline big.angst | head -5`).
fn out_line(arguments: std::fmt::Arguments<'_>) {
    use std::io::Write as _;
    let mut stdout = std::io::stdout().lock();
    if writeln!(stdout, "{arguments}").is_err() {
        std::process::exit(0);
    }
}

macro_rules! outln {
    () => {
        out_line(format_args!(""))
    };
    ($($arg:tt)*) => {
        out_line(format_args!($($arg)*))
    };
}

#[derive(Debug)]
struct CliError {
    message: String,
    code: u8,
    details: Option<Value>,
}

impl CliError {
    fn new(message: impl Into<String>, code: u8) -> Self {
        Self {
            message: message.into(),
            code,
            details: None,
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self::new(message, 2)
    }

    fn refused(message: impl Into<String>) -> Self {
        Self::new(message, 3)
    }

    fn kind(&self) -> &'static str {
        match self.code {
            2 => "usage",
            3 => "refused",
            _ => "error",
        }
    }
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        Self::new(message, 1)
    }
}

type CliResult = Result<(), CliError>;

const BUILD: &str = env!("ANGSTROM_BUILD");

/// Commands that accept `--strict`: refuse (exit 3) instead of writing when
/// the input's Word view disagrees with its embedded document, when a
/// template switch would lose role/page assignments, or when an edit would
/// drop inline marks.
const STRICT_COMMANDS: &[&str] = &[
    "read",
    "numbers",
    "outline",
    "table",
    "edit",
    "replace",
    "style",
    "style-block",
    "page",
    "insert-paragraph",
    "insert-figure",
    "insert-table",
    "set-cell",
    "grid",
    "apply",
    "template",
    "export-docx",
    "export-angst",
];

const COMMANDS: &[&str] = &[
    "new",
    "read",
    "numbers",
    "outline",
    "table",
    "edit",
    "replace",
    "style",
    "style-block",
    "page",
    "insert-paragraph",
    "insert-figure",
    "insert-table",
    "set-cell",
    "grid",
    "apply",
    "template",
    "export-docx",
    "export-angst",
    "bench",
    "launch",
    "serve",
];

fn wants_json(args: &[String]) -> bool {
    args.iter()
        .take_while(|arg| arg.as_str() != "--")
        .any(|arg| arg == "--json")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = wants_json(&args);
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            if json {
                let mut payload = json!({
                    "ok": false,
                    "error": {"code": err.kind(), "message": err.message},
                });
                if let Some(details) = &err.details {
                    payload["details"] = details.clone();
                }
                outln!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                eprintln!("angstrom: {}", err.message);
            }
            ExitCode::from(err.code)
        }
    }
}

fn run(args: &[String]) -> CliResult {
    let Some(first) = args.first().map(String::as_str) else {
        // A bare `angstrom` (or a double-clicked binary) opens the editor.
        return serve::serve(&[]).map_err(CliError::from);
    };
    match first {
        "-h" | "--help" => {
            print_help();
            return Ok(());
        }
        "version" | "--version" => {
            if wants_json(&args[1..]) {
                outln!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": true,
                        "version": env!("CARGO_PKG_VERSION"),
                        "schema": DOCUMENT_VERSION,
                        "build": BUILD,
                        "warnings": [],
                    }))
                    .unwrap_or_default()
                );
            } else {
                outln!(
                    "angstrom {} (.angst v{}, build {})",
                    env!("CARGO_PKG_VERSION"),
                    DOCUMENT_VERSION,
                    BUILD
                );
            }
            return Ok(());
        }
        "serve" => return serve::serve(&args[1..]).map_err(CliError::from),
        "launch" => return serve::launch(&args[1..]).map_err(CliError::from),
        _ => {}
    }
    if !COMMANDS.contains(&first) {
        return Err(CliError::usage(format!(
            "unknown command '{first}' (run 'angstrom --help')"
        )));
    }
    if args[1..]
        .iter()
        .take_while(|arg| arg.as_str() != "--")
        .any(|arg| arg == "-h" || arg == "--help")
    {
        print_command_help(first);
        return Ok(());
    }
    let inv = Invocation::parse(&args[1..]);
    // Never accept a flag that has no effect on this command.
    if inv.strict && !STRICT_COMMANDS.contains(&first) {
        return Err(CliError::usage(format!(
            "--strict is not supported by '{first}'"
        )));
    }
    if (inv.html || inv.tsv) && first != "insert-table" {
        return Err(CliError::usage(format!(
            "--html/--tsv are only supported by 'insert-table', not '{first}'"
        )));
    }
    if inv.html && inv.tsv {
        return Err(CliError::usage("--html and --tsv cannot be combined"));
    }
    match first {
        "new" => cmd_new(&inv),
        "read" => cmd_read(&inv),
        "numbers" => cmd_numbers(&inv),
        "outline" => cmd_outline(&inv),
        "table" => cmd_table(&inv),
        "edit" => cmd_edit(&inv),
        "replace" => cmd_replace(&inv),
        "style" => cmd_style(&inv),
        "style-block" => cmd_style_block(&inv),
        "page" => cmd_page(&inv),
        "insert-paragraph" => cmd_insert_paragraph(&inv),
        "insert-figure" => cmd_insert_figure(&inv),
        "insert-table" => cmd_insert_table(&inv),
        "set-cell" => cmd_set_cell(&inv),
        "grid" => cmd_grid(&inv),
        "apply" => cmd_apply(&inv),
        "template" => cmd_template(&inv),
        "export-docx" => cmd_export_docx(&inv),
        "export-angst" => cmd_export_angst(&inv),
        "bench" => cmd_bench(&inv),
        _ => unreachable!("command list and match stay in sync"),
    }
}

/// Parsed command line: positionals plus the global flags. `--` ends flag
/// parsing so text that begins with `--` can still be passed as an argument.
struct Invocation {
    positionals: Vec<String>,
    json: bool,
    strict: bool,
    html: bool,
    tsv: bool,
}

impl Invocation {
    fn parse(args: &[String]) -> Self {
        let mut inv = Self {
            positionals: Vec::new(),
            json: false,
            strict: false,
            html: false,
            tsv: false,
        };
        let mut flags = true;
        for arg in args {
            if flags && arg == "--" {
                flags = false;
                continue;
            }
            if flags {
                match arg.as_str() {
                    "--json" => {
                        inv.json = true;
                        continue;
                    }
                    "--strict" => {
                        inv.strict = true;
                        continue;
                    }
                    "--html" => {
                        inv.html = true;
                        continue;
                    }
                    "--tsv" => {
                        inv.tsv = true;
                        continue;
                    }
                    _ => {}
                }
            }
            inv.positionals.push(arg.clone());
        }
        inv
    }

    fn args(&self) -> &[String] {
        &self.positionals
    }
}

fn print_help() {
    outln!("angstrom — sub-millisecond typesetting engine");
    outln!();
    outln!("Usage: angstrom [COMMAND] [--json] [ARGS]");
    outln!();
    outln!("With no command, starts the editor and opens it in your browser (same as 'serve').");
    outln!();
    outln!("Commands:");
    outln!(
        "  version                                       Print engine, schema and build versions"
    );
    outln!("  new OUTPUT [TEMPLATE_FILE]                    Create a new .angst v2 document");
    outln!("  read INPUT                                    Validate and print a document as JSON");
    outln!("  numbers INPUT                                 Print derived markers (id<TAB>marker<TAB>text)");
    outln!(
        "  outline INPUT                                 List blocks: id, role, marker, page, text"
    );
    outln!("  table INPUT TABLE_ID                          Inspect one table cell by cell");
    outln!("  edit INPUT OUTPUT PARAGRAPH_ID TEXT           Replace a paragraph's text (marks follow or drop)");
    outln!("  replace INPUT OUTPUT PARAGRAPH_ID FROM TO TEXT");
    outln!("                                                Replace a UTF-16 text range in one paragraph");
    outln!("  style INPUT OUTPUT PARAGRAPH_NUMBER ROLE      Restyle the Nth top-level paragraph (1-based)");
    outln!("  style-block INPUT OUTPUT PARAGRAPH_ID ROLE    Restyle one paragraph by id");
    outln!(
        "  page INPUT OUTPUT FIRST_ID LAST_ID [NAME]     Set or clear named page for a block range"
    );
    outln!("  insert-paragraph INPUT OUTPUT AFTER_ID ROLE TEXT");
    outln!("                                                Insert a top-level paragraph after a block");
    outln!(
        "  insert-figure INPUT OUTPUT AFTER_ID FILE [--png FILE] [--width PERCENT] [--alt TEXT]"
    );
    outln!("                                                Insert a PNG, JPEG or SVG picture after a block");
    outln!("  insert-table INPUT OUTPUT AFTER_ID FILE [--html|--tsv]");
    outln!(
        "                                                Insert a table from clipboard HTML/TSV"
    );
    outln!("  set-cell INPUT OUTPUT TABLE_ID ROW COLUMN TEXT");
    outln!(
        "                                                Replace cell text (1-based row/column)"
    );
    outln!("  grid INPUT OUTPUT TABLE_ID OP_JSON            Apply a grid op (see 'grid --help')");
    outln!("  apply INPUT OUTPUT OPS.json                   Apply a batch of ops atomically (see 'apply --help')");
    outln!("  template INPUT OUTPUT RULES_FILE [--strict]   Apply a new template, reporting unstyled roles/pages");
    outln!("  export-docx INPUT OUTPUT.docx                 Export as a Word file (named styles, embedded fonts)");
    outln!("  export-angst INPUT OUTPUT.angst               Save a dual-format .angst (opens in Word, reopens here)");
    outln!("  bench [PARAGRAPHS]                            Measure edit + markers + reflow (default 1000)");
    outln!("  launch [--port N] [--no-open]                  Open a shared workspace with a starter report");
    outln!("  serve [--port N] [--host H] [--workspace DIR | --file FILE] [--no-open]");
    outln!("                                                Editor in your browser + LAN URL/QR for phones");
    outln!();
    outln!("Options:");
    outln!("  --json      Print one JSON object on stdout and keep stderr clean. Every command");
    outln!(
        "              that accepts it returns {{\"ok\":true, <data>, \"warnings\":[...]}}; errors"
    );
    outln!("              return {{\"ok\":false, \"error\":{{\"code\",\"message\"}}, \"details\"?:...}}.");
    outln!(
        "              `read --json` returns {{\"ok\",\"document\",\"warnings\"}}; `read` without"
    );
    outln!("              --json prints the document JSON alone (warnings on stderr).");
    outln!(
        "  --strict    Refuse (exit 3, nothing written) instead of warning when the input's Word"
    );
    outln!("              view disagrees with its embedded document, a template switch would lose");
    outln!("              roles/pages, or an edit would drop inline marks. Supported by every");
    outln!("              command that reads an .angst file; rejected where it has no effect.");
    outln!("  --          End option parsing (for text arguments that start with '-')");
    outln!("  Run 'angstrom <COMMAND> --help' for usage and an example.");
    outln!();
    outln!(
        "Output files must not already exist. Paragraph numbers and table coordinates are 1-based."
    );
    outln!("Exit codes: 0 ok, 1 content error, 2 usage error, 3 refused by --strict.");
}

fn print_command_help(command: &str) {
    match command {
        "new" => outln!(
            "angstrom new [--json] OUTPUT [TEMPLATE_FILE]\n  Create a new .angst v2 document with one empty Title paragraph (p1).\n\nExample:\n  angstrom new report.angst\n  angstrom new report.angst templates/essay.template"
        ),
        "read" => outln!(
            "angstrom read [--json] [--strict] INPUT\n  Validate INPUT and print the document as JSON on stdout. Reads plain JSON\n  .angst files and dual-format packages; the embedded JSON is authoritative.\n  A warning goes to stderr when word/document.xml disagrees with it.\n  Without --json stdout is the document JSON alone (so it can be saved or\n  compared); with --json stdout is {{ok, document, warnings}} and stderr stays\n  clean. --strict refuses with exit 3 on divergence.\n\nExample:\n  angstrom read report.angst > report.json\n  angstrom read --json report.angst"
        ),
        "numbers" => outln!(
            "angstrom numbers [--json] [--strict] INPUT\n  Print derived markers for top-level paragraphs that have one:\n  id<TAB>marker<TAB>text. Paragraphs without a marker are omitted.\n  --json returns {{ok, markers:[{{id, marker, text}}], warnings}}.\n\nExample:\n  angstrom numbers report.angst"
        ),
        "outline" => outln!(
            "angstrom outline [--json] [--strict] INPUT\n  List top-level blocks with stable IDs, role, derived marker, page and a\n  short text preview. Tables show their dimensions instead of cells.\n  Human output is compact TSV with a header row. --json returns\n  {{ok, blocks:[...], warnings}}.\n\nExample:\n  angstrom outline report.angst\n  angstrom outline --json report.angst"
        ),
        "table" => outln!(
            "angstrom table [--json] [--strict] INPUT TABLE_ID\n  Inspect one table without reading the whole report. Human output is TSV\n  (one line per cell paragraph, 1-based row/column, spans, paragraph ID,\n  role, text); the summary goes to stderr. --json returns\n  {{ok, table:{{...}}, warnings}}.\n\nExample:\n  angstrom table report.angst t1\n  angstrom table --json report.angst t1"
        ),
        "edit" => outln!(
            "angstrom edit [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID TEXT\n  Replace a whole paragraph's text. If the old text survives once in the new\n  text (prefix/suffix insertion), inline marks move with it; otherwise marks\n  anchored in the paragraph are dropped with a warning (and --strict refuses).\n  To change only part of a paragraph and keep emphasis, use 'angstrom replace'.\n\nExample:\n  angstrom edit report.angst next.angst p1 \"Design basis\""
        ),
        "replace" => outln!(
            "angstrom replace [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID FROM TO TEXT\n  Replace the UTF-16 half-open range [FROM, TO) inside one paragraph with\n  TEXT. Offsets use the same units as inline marks; a range with FROM == TO\n  inserts. Marks outside the range stay put; marks overlapping it adjust as\n  if the text were retyped. Use this for small edits that must keep bold or\n  italic on the untouched words.\n\nExample:\n  # change 'Design basis' to 'Design criteria' and keep 'Design' bold\n  angstrom replace report.angst next.angst p1 7 12 criteria"
        ),
        "style" => outln!(
            "angstrom style [--json] [--strict] INPUT OUTPUT PARAGRAPH_NUMBER ROLE\n  Restyle the Nth top-level paragraph (1-based).\n\nExample:\n  angstrom style report.angst next.angst 2 Heading"
        ),
        "style-block" => outln!(
            "angstrom style-block [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID ROLE\n  Restyle one paragraph (top-level or in a table cell) by ID.\n\nExample:\n  angstrom style-block report.angst next.angst p4 Finding"
        ),
        "page" => outln!(
            "angstrom page [--json] [--strict] INPUT OUTPUT FIRST_ID LAST_ID [NAME]\n  Put a contiguous run of top-level blocks on a named page; omit NAME to\n  return them to the default page.\n\nExample:\n  angstrom page report.angst next.angst t1 t1 Landscape"
        ),
        "insert-figure" => outln!(
            "angstrom insert-figure [--json] [--strict] INPUT OUTPUT AFTER_ID FILE [--png FILE] [--width PERCENT] [--alt TEXT]\n  Store a PNG, JPEG or SVG picture in the document after the block AFTER_ID.\n  The figure inherits AFTER_ID's page and gets the first free figN ID,\n  reported in --json changes.id. It prints at its own size, or at --width\n  (10 to 100 percent of the text width), and always fits the page.\n  --png gives an SVG the PNG copy that Word versions without SVG show.\n  Add the caption with insert-paragraph (role FigureCaption).\n\nExample:\n  angstrom insert-figure report.angst next.angst p4 plan.svg --png plan.png --width 80 --alt \"Site plan\""
        ),
        "insert-paragraph" => outln!(
            "angstrom insert-paragraph [--json] [--strict] INPUT OUTPUT AFTER_ID ROLE TEXT\n  Insert a new top-level paragraph after the block AFTER_ID. The new\n  paragraph inherits AFTER_ID's page and gets the first free pN ID, which\n  is reported in --json changes.id.\n\nExample:\n  angstrom insert-paragraph report.angst next.angst p1 Body \"Design basis\""
        ),
        "insert-table" => outln!(
            "angstrom insert-table [--json] [--strict] INPUT OUTPUT AFTER_ID FILE [--html|--tsv]\n  Insert a table after the top-level block AFTER_ID from clipboard HTML or\n  TSV. The format is auto-detected unless --html or --tsv is given.\n\nExample:\n  printf 'Parameter\\tValue\\nFlow\\t50 m3/d\\n' > t.tsv\n  angstrom insert-table report.angst next.angst p1 t.tsv"
        ),
        "set-cell" => outln!(
            "angstrom set-cell [--json] [--strict] INPUT OUTPUT TABLE_ID ROW COLUMN TEXT\n  Replace a cell's text (1-based row/column). The cell is rewritten as a\n  whole: paragraphs in TEXT are split on newlines and matched by position,\n  so a one-line TEXT removes any extra paragraphs (the report counts them\n  and lists their IDs in removed_paragraph_ids). Inline marks on surviving\n  text move with it when the old paragraph text appears exactly once in\n  the new text (for example 'Flow' -> 'Peak Flow' keeps 'Flow' bold);\n  marks on rewritten or removed paragraphs are dropped and reported with\n  their paragraph IDs. --strict refuses (exit 3, nothing written) instead\n  of dropping marks. Unchanged text is a no-op. To edit part of a cell\n  paragraph and keep every paragraph and mark, use 'angstrom replace'.\n\nExample:\n  angstrom set-cell report.angst next.angst t1 2 2 \"75 m3/d\"\n  # keep all nine paragraphs of a cell: edit one range instead\n  angstrom replace report.angst next.angst p0075 0 0 \"Revised \""
        ),
        "grid" => outln!(
            "angstrom grid [--json] [--strict] INPUT OUTPUT TABLE_ID OP_JSON\n  Apply one table grid operation. OP_JSON is an object with a \"type\" key.\n  Coordinates are 1-based.\n\n  insert   {{\"type\":\"insert\",\"axis\":\"row|column\",\"index\":2,\"count\":1}}\n  delete   {{\"type\":\"delete\",\"axis\":\"row|column\",\"index\":2,\"count\":1}}\n  move     {{\"type\":\"move\",\"axis\":\"row|column\",\"index\":2,\"delta\":-1}}\n  merge    {{\"type\":\"merge\",\"row\":1,\"column\":1,\"bottom\":1,\"right\":2}}\n  split    {{\"type\":\"split\",\"row\":1,\"column\":1}}\n  clear    {{\"type\":\"clear\",\"cells\":[[2,1],[2,2]]}}\n  widths   {{\"type\":\"widths\",\"widths\":[120,200]}}  (null restores automatic)\n  freeze   {{\"type\":\"freeze\",\"rows\":1}} or {{\"type\":\"freeze\",\"freeze\":{{\"rows\":1,\"columns\":0}}}}\n           (null or {{}} clears the freeze)\n\nExamples:\n  angstrom grid a.angst b.angst t1 '{{\"type\":\"freeze\",\"rows\":1}}'\n  angstrom grid b.angst c.angst t1 '{{\"type\":\"insert\",\"axis\":\"row\",\"index\":2}}'\n  angstrom grid c.angst d.angst t1 '{{\"type\":\"merge\",\"row\":1,\"column\":1,\"bottom\":1,\"right\":2}}'"
        ),
        "apply" => outln!(
            "angstrom apply [--json] [--strict] INPUT OUTPUT OPS.json\n  Apply a JSON array of operations atomically. Operations run in order on\n  an in-memory copy; if operation N fails, its index and target are reported\n  and OUTPUT is not written. Use '-' to read the operations from stdin.\n\n  {{\"op\":\"edit\",\"id\":\"p1\",\"text\":\"...\"}}\n  {{\"op\":\"replace\",\"id\":\"p1\",\"from\":7,\"to\":12,\"text\":\"criteria\"}}\n  {{\"op\":\"style\",\"id\":\"p1\",\"role\":\"Heading\"}}\n  {{\"op\":\"insert-paragraph\",\"after\":\"p1\",\"role\":\"Body\",\"text\":\"...\",\"as\":\"basis\"}}\n  {{\"op\":\"page\",\"first\":\"t1\",\"last\":\"t1\",\"name\":\"Landscape\"}}  (omit or null name to clear)\n  {{\"op\":\"insert-table\",\"after\":\"$basis\",\"file\":\"t.tsv\",\"as\":\"tbl\"}}  (or \"content\":\"...\", optional \"format\":\"tsv|html\")\n  {{\"op\":\"insert-figure\",\"after\":\"$basis\",\"file\":\"plan.svg\",\"png\":\"plan.png\",\"width\":80,\"alt\":\"...\"}}  (only file is required)\n  {{\"op\":\"set-cell\",\"table\":\"$tbl\",\"row\":2,\"column\":2,\"text\":\"...\"}}\n  {{\"op\":\"grid\",\"table\":\"$tbl\",\"grid\":{{\"type\":\"freeze\",\"rows\":1}}}}\n  {{\"op\":\"template\",\"file\":\"templates/essay.template\",\"strict\":false}}  (or \"content\":\"...\")\n\n  Aliases: insert-paragraph, insert-figure and insert-table may carry \"as\":\"name\". Later\n  operations refer to that ID as \"$name\" in id, after, first, last, table\n  or target fields, so a section can be built in reading order.\n\n  Strictness: the command-level --strict applies to every operation in the\n  batch (template migrations and edits that would drop marks). A per-op\n  \"strict\" must be a JSON boolean; any other type is an error. A refusal\n  exits 3, writes nothing, and keeps the operation index and target in\n  the structured error details.\n\nExample:\n  angstrom apply report.angst next.angst ops.json\n  cat ops.json | angstrom apply --json report.angst next.angst -"
        ),
        "template" => outln!(
            "angstrom template [--json] [--strict] INPUT OUTPUT RULES_FILE\n  Apply a new template. Roles and named pages are kept on the document;\n  roles the new template does not style render as Body and named pages it\n  does not define render on the default page, so switching back restores\n  them. A report of unstyled names goes to stderr (or into --json changes).\n  --strict refuses to write (exit code 3) when any role or named page is\n  not styled by the new template, or the input's Word view disagrees with\n  its embedded document.\n\nExample:\n  angstrom template report.angst eng.angst templates/engineering-report.template\n  angstrom template --strict report.angst eng.angst templates/engineering-report.template"
        ),
        "export-docx" => outln!(
            "angstrom export-docx [--json] [--strict] INPUT OUTPUT.docx\n  Export a Word file with named styles, tables and embedded fonts. Fidelity\n  warnings (for example frozen-header continuation labels) go to stderr.\n\nExample:\n  angstrom export-docx report.angst report.docx"
        ),
        "export-angst" => outln!(
            "angstrom export-angst [--json] [--strict] INPUT OUTPUT.angst\n  Save a dual-format .angst: a Word package that also embeds the native\n  Angstrom JSON. The embedded JSON is authoritative when reopened here.\n\nExample:\n  angstrom export-angst report.angst saved.angst"
        ),
        "bench" => outln!(
            "angstrom bench [PARAGRAPHS]\n  Measure edit + marker recount + reflow (default 1000 paragraphs).\n\nExample:\n  angstrom bench 1000"
        ),
        _ => print_help(),
    }
}

fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("cannot read {path}: {err}"))
}

struct Loaded {
    doc: Document,
    template: Template,
    /// Diagnostics about the input itself (for example a dual-format package
    /// whose Word view disagrees with its embedded document).
    warnings: Vec<String>,
}

impl Loaded {
    /// Under `--strict`, refuse to continue when the input carries warnings
    /// (currently: the Word view disagrees with the embedded document).
    fn checked(self, inv: &Invocation) -> Result<Self, CliError> {
        if inv.strict && !self.warnings.is_empty() {
            let mut err = CliError::refused(format!(
                "--strict: {}; refusing to continue",
                self.warnings.join("; ")
            ));
            err.details = Some(json!({"warnings": self.warnings}));
            return Err(err);
        }
        Ok(self)
    }
}

fn load_doc(path: &str) -> Result<Loaded, String> {
    let bytes = fs::read(path).map_err(|err| format!("cannot read {path}: {err}"))?;
    let source = read_angst(&bytes).map_err(|err| format!("{path}: {err}"))?;
    let doc = Document::from_json(&source).map_err(|err| format!("{path}: {err}"))?;
    let template = Template::parse(&doc.template).map_err(|err| format!("{path}: {err}"))?;
    doc.validate(&template)
        .map_err(|err| format!("{path}: {err}"))?;
    let mut warnings = Vec::new();
    if dual_view_mismatch(&bytes).map_err(|err| format!("{path}: {err}"))? {
        warnings.push(format!(
            "input '{path}': word/document.xml differs from the embedded Angstrom document; Angstrom uses the embedded copy, so Word-side edits are ignored"
        ));
    }
    Ok(Loaded {
        doc,
        template,
        warnings,
    })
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
        .map_err(|err| format!("cannot write {path}: {err}"))?;
    Ok(())
}

/// Write a document to a new path and report the result.
fn finish_doc(
    inv: &Invocation,
    path: &str,
    doc: &Document,
    changes: Value,
    notes: &[String],
    warnings: &[String],
) -> CliResult {
    let mut json = doc.to_json_pretty().map_err(|err| err.to_string())?;
    json.push('\n');
    write_new(path, json.as_bytes())?;
    report_result(inv, path, changes, notes, warnings)
}

fn report_result(
    inv: &Invocation,
    path: &str,
    changes: Value,
    notes: &[String],
    warnings: &[String],
) -> CliResult {
    if inv.json {
        let payload = json!({
            "ok": true,
            "output": path,
            "changes": changes,
            "warnings": warnings,
        });
        outln!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())?
        );
    } else {
        for note in notes {
            eprintln!("angstrom: {note}");
        }
        for warning in warnings {
            eprintln!("angstrom: warning: {warning}");
        }
        outln!("wrote {path}");
    }
    Ok(())
}

fn require_args(args: &[String], min: usize, max: usize, usage: &str) -> CliResult {
    if args.len() < min || args.len() > max {
        Err(CliError::usage(format!("usage: {usage}")))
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

fn block_ids(doc: &Document) -> Vec<String> {
    doc.blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) => paragraph.id.clone(),
            Block::Table(table) => table.id.clone(),
            Block::Generated(generated) => generated.id.clone(),
            Block::Figure(figure) => figure.id.clone(),
        })
        .collect()
}

fn migration_notes(report: &TemplateMigration) -> Vec<String> {
    let mut notes = Vec::new();
    for entry in &report.fallback_roles {
        notes.push(format!(
            "role '{}' is not styled by this template (rendered as '{}', kept): {} paragraph(s), {} cell paragraph(s) (e.g. {})",
            entry.from,
            entry.to,
            entry.paragraphs,
            entry.cells,
            entry.sample_ids.join(", ")
        ));
    }
    for entry in &report.renamed_roles {
        notes.push(format!(
            "renamed role '{}' -> '{}': {} paragraph(s), {} cell paragraph(s) (e.g. {})",
            entry.from,
            entry.to,
            entry.paragraphs,
            entry.cells,
            entry.sample_ids.join(", ")
        ));
    }
    for entry in &report.reset_pages {
        notes.push(format!(
            "page '{}' is not defined by this template (rendered on the default page, kept): {} block(s) (e.g. {})",
            entry.from,
            entry.blocks,
            entry.sample_ids.join(", ")
        ));
    }
    for entry in &report.renamed_pages {
        notes.push(format!(
            "renamed page '{}' -> '{}': {} block(s) (e.g. {})",
            entry.from,
            entry.to,
            entry.blocks,
            entry.sample_ids.join(", ")
        ));
    }
    notes
}

fn strict_summary(report: &TemplateMigration) -> String {
    let mut parts = Vec::new();
    for entry in &report.fallback_roles {
        parts.push(format!(
            "role '{}' rendered as '{}' ({} paragraph(s), {} cell paragraph(s))",
            entry.from, entry.to, entry.paragraphs, entry.cells
        ));
    }
    for entry in &report.reset_pages {
        parts.push(format!(
            "page '{}' rendered on the default page ({} block(s))",
            entry.from, entry.blocks
        ));
    }
    parts.join("; ")
}

fn cmd_new(inv: &Invocation) -> CliResult {
    let args = inv.args();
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
    finish_doc(inv, output, &doc, json!({"id": "p1"}), &[], &[])
}

fn cmd_read(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 1, 1, "angstrom read INPUT")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    if !inv.json {
        for warning in &loaded.warnings {
            eprintln!("angstrom: warning: {warning}");
        }
    }
    let json = loaded.doc.to_json_pretty().map_err(|err| err.to_string())?;
    if inv.json {
        let document: Value = serde_json::from_str(&json).map_err(|err| err.to_string())?;
        print_json(&json!({
            "ok": true,
            "document": document,
            "warnings": loaded.warnings,
        }))?;
    } else {
        outln!("{json}");
    }
    Ok(())
}

fn cmd_numbers(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 1, 1, "angstrom numbers INPUT")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (doc, template) = (loaded.doc, loaded.template);
    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, &template);
    let mut marker_index = 0usize;
    let mut entries = Vec::new();
    for block in &doc.blocks {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if let Some(marker) = markers.get(marker_index).cloned().flatten() {
            if inv.json {
                entries.push(json!({"id": paragraph.id, "marker": marker, "text": paragraph.text}));
            } else {
                outln!("{}\t{}\t{}", paragraph.id, marker, paragraph.text);
            }
        }
        marker_index += 1;
    }
    if inv.json {
        print_json(&json!({
            "ok": true,
            "markers": entries,
            "warnings": loaded.warnings,
        }))?;
    } else {
        for warning in &loaded.warnings {
            eprintln!("angstrom: warning: {warning}");
        }
    }
    Ok(())
}

fn print_json(value: &Value) -> CliResult {
    outln!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|err| err.to_string())?
    );
    Ok(())
}

fn preview_text(text: &str, max_chars: usize) -> String {
    let cleaned: String = text
        .chars()
        .map(|character| match character {
            '\t' | '\n' | '\r' => ' ',
            other => other,
        })
        .collect();
    if cleaned.chars().count() <= max_chars {
        cleaned
    } else {
        let mut short: String = cleaned.chars().take(max_chars.saturating_sub(1)).collect();
        short.push('…');
        short
    }
}

fn image_type(figure: &Figure) -> &'static str {
    split_uri(&figure.image).map_or("unknown", |(kind, _)| kind.extension())
}

fn cmd_outline(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 1, 1, "angstrom outline INPUT")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (doc, template) = (loaded.doc, loaded.template);
    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, &template);
    let mut marker_index = 0usize;
    if inv.json {
        let mut entries = Vec::new();
        for block in &doc.blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    let marker = markers.get(marker_index).cloned().flatten();
                    marker_index += 1;
                    entries.push(json!({
                        "id": paragraph.id,
                        "kind": "paragraph",
                        "role": paragraph.role,
                        "marker": marker,
                        "page": paragraph.page,
                        "text": paragraph.text,
                    }));
                }
                Block::Table(table) => {
                    let rows = table.rows.len();
                    let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
                    entries.push(json!({
                        "id": table.id,
                        "kind": "table",
                        "rows": rows,
                        "columns": columns,
                        "freeze": table.freeze.as_ref().map(|freeze| json!({"rows": freeze.rows, "columns": freeze.columns})),
                        "page": table.page,
                        "widths": table.widths,
                    }));
                }
                Block::Generated(generated) => {
                    entries.push(json!({
                        "id": generated.id,
                        "kind": "generated",
                        "generatedKind": generated.kind,
                        "title": generated.title,
                        "page": generated.page,
                    }));
                }
                Block::Figure(figure) => {
                    entries.push(json!({
                        "id": figure.id,
                        "kind": "figure",
                        "image": image_type(figure),
                        "size": figure.size,
                        "width": figure.width,
                        "alt": figure.alt,
                        "page": figure.page,
                    }));
                }
            }
        }
        return print_json(&json!({
            "ok": true,
            "blocks": entries,
            "warnings": loaded.warnings,
        }));
    }
    for warning in &loaded.warnings {
        eprintln!("angstrom: warning: {warning}");
    }
    outln!("ID\tROLE\tMARKER\tPAGE\tTEXT");
    for block in &doc.blocks {
        match block {
            Block::Paragraph(paragraph) => {
                let marker = markers
                    .get(marker_index)
                    .cloned()
                    .flatten()
                    .unwrap_or_else(|| "-".to_string());
                marker_index += 1;
                outln!(
                    "{}\t{}\t{}\t{}\t{}",
                    paragraph.id,
                    paragraph.role,
                    marker,
                    paragraph.page.as_deref().unwrap_or("-"),
                    preview_text(&paragraph.text, 60)
                );
            }
            Block::Table(table) => {
                let rows = table.rows.len();
                let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
                let freeze = match &table.freeze {
                    Some(Freeze { rows, columns }) => {
                        format!("freeze rows={rows} columns={columns}")
                    }
                    None => "-".to_string(),
                };
                outln!(
                    "{}\ttable {}x{}\t-\t{}\t{}",
                    table.id,
                    rows,
                    columns,
                    table.page.as_deref().unwrap_or("-"),
                    freeze
                );
            }
            Block::Generated(generated) => {
                let kind = match generated.kind {
                    angstrom_engine::GeneratedKind::Toc => "toc",
                    angstrom_engine::GeneratedKind::Lot => "lot",
                    angstrom_engine::GeneratedKind::Lof => "lof",
                };
                outln!(
                    "{}\tgenerated {}\t-\t{}\t{}",
                    generated.id,
                    kind,
                    generated.page.as_deref().unwrap_or("-"),
                    generated.title.as_deref().unwrap_or("-")
                );
            }
            Block::Figure(figure) => {
                outln!(
                    "{}\tfigure {}\t-\t{}\t{}",
                    figure.id,
                    image_type(figure),
                    figure.page.as_deref().unwrap_or("-"),
                    preview_text(figure.alt.as_deref().unwrap_or("-"), 60)
                );
            }
        }
    }
    Ok(())
}

fn cmd_table(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 2, 2, "angstrom table INPUT TABLE_ID")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let doc = loaded.doc;
    let table_id = &args[1];
    let block = doc
        .blocks
        .iter()
        .find(|block| matches!(block, Block::Table(table) if table.id == *table_id))
        .ok_or_else(|| format!("unknown table id '{table_id}'"))?;
    let Block::Table(table) = block else {
        unreachable!()
    };
    if inv.json {
        return print_json(&json!({
            "ok": true,
            "table": block,
            "warnings": loaded.warnings,
        }));
    }
    for warning in &loaded.warnings {
        eprintln!("angstrom: warning: {warning}");
    }
    let rows = table.rows.len();
    let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
    let freeze = match &table.freeze {
        Some(Freeze { rows, columns }) => format!("freeze rows={rows} columns={columns}"),
        None => "no freeze".to_string(),
    };
    eprintln!(
        "angstrom: table '{}': {} row(s) x {} column(s), {}, page {}",
        table.id,
        rows,
        columns,
        freeze,
        table.page.as_deref().unwrap_or("default")
    );
    outln!("ROW\tCOLUMN\tROW_SPAN\tCOL_SPAN\tPARAGRAPH_ID\tROLE\tTEXT");
    for (row_index, row) in table.rows.iter().enumerate() {
        for (column_index, slot) in row.iter().enumerate() {
            let Some(cell) = slot else {
                continue;
            };
            for paragraph in &cell.paragraphs {
                outln!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    row_index + 1,
                    column_index + 1,
                    cell.row_span,
                    cell.col_span,
                    paragraph.id,
                    paragraph.role,
                    paragraph.text.replace('\t', " ")
                );
            }
        }
    }
    Ok(())
}

fn cmd_edit(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 4, 4, "angstrom edit INPUT OUTPUT PARAGRAPH_ID TEXT")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (doc, template) = (loaded.doc, loaded.template);
    let mut warnings = loaded.warnings;
    let (next, report) = set_paragraph_text_with_report(&doc, &template, &args[2], &args[3])
        .map_err(|err| err.to_string())?;
    let mut notes = Vec::new();
    if report.marks_moved > 0 {
        notes.push(format!(
            "moved {} inline mark(s) by {} UTF-16 unit(s) to follow the surviving text",
            report.marks_moved, report.mark_shift
        ));
    }
    if report.marks_dropped > 0 {
        if inv.strict {
            let mut err = CliError::refused(format!(
                "--strict: edit of '{}' would drop {} inline mark(s); nothing written (use 'angstrom replace' to edit part of the paragraph)",
                args[2], report.marks_dropped
            ));
            err.details = Some(json!({
                "paragraph": args[2],
                "marks_dropped": report.marks_dropped,
            }));
            return Err(err);
        }
        warnings.push(format!(
            "dropped {} inline mark(s) anchored in '{}' because the old text was rewritten; use 'angstrom replace' or the apply 'replace' op to edit part of the paragraph and keep emphasis",
            report.marks_dropped, args[2]
        ));
    }
    let changes = serde_json::to_value(&report).map_err(|err| err.to_string())?;
    finish_doc(inv, &args[1], &next, changes, &notes, &warnings)
}

fn parse_offset(value: &str, label: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .map_err(|_| format!("{label} must be a non-negative UTF-16 offset, got '{value}'"))
}

fn cmd_replace(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        6,
        6,
        "angstrom replace INPUT OUTPUT PARAGRAPH_ID FROM TO TEXT",
    )?;
    let from = parse_offset(&args[3], "from")?;
    let to = parse_offset(&args[4], "to")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let point = |offset: usize| MarkPoint {
        id: args[2].clone(),
        offset,
    };
    let next = replace_range(
        &loaded.doc,
        &loaded.template,
        &point(from),
        &point(to),
        &args[5],
    )
    .map_err(|err| err.to_string())?;
    let note = format!(
        "replaced [{from},{to}) in '{}' with {} UTF-16 unit(s) of text",
        args[2],
        args[5].encode_utf16().count()
    );
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"id": args[2], "from": from, "to": to}),
        &[note],
        &loaded.warnings,
    )
}

fn cmd_style(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        4,
        4,
        "angstrom style INPUT OUTPUT PARAGRAPH_NUMBER ROLE",
    )?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (doc, template) = (loaded.doc, loaded.template);
    let number = parse_index(&args[2], "paragraph number")?;
    let id = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.id.as_str()),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .nth(number - 1)
        .map(str::to_string);
    let Some(id) = id else {
        return Err(CliError::from(format!(
            "paragraph number {number} is out of range"
        )));
    };
    let next = style_block(&doc, &template, &id, &args[3]).map_err(|err| err.to_string())?;
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"id": id, "role": args[3]}),
        &[],
        &loaded.warnings,
    )
}

fn cmd_style_block(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        4,
        4,
        "angstrom style-block INPUT OUTPUT PARAGRAPH_ID ROLE",
    )?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let next = style_block(&loaded.doc, &loaded.template, &args[2], &args[3])
        .map_err(|err| err.to_string())?;
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"id": args[2], "role": args[3]}),
        &[],
        &loaded.warnings,
    )
}

fn cmd_page(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        4,
        5,
        "angstrom page INPUT OUTPUT FIRST_ID LAST_ID [NAME]",
    )?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let page = args.get(4).map(String::as_str);
    let next = set_page(&loaded.doc, &loaded.template, &args[2], &args[3], page)
        .map_err(|err| err.to_string())?;
    let note = match page {
        Some(name) => format!("put blocks {}..{} on page '{name}'", args[2], args[3]),
        None => format!(
            "returned blocks {}..{} to the default page",
            args[2], args[3]
        ),
    };
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"first": args[2], "last": args[3], "page": page}),
        &[note],
        &loaded.warnings,
    )
}

fn cmd_insert_paragraph(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        5,
        5,
        "angstrom insert-paragraph INPUT OUTPUT AFTER_ID ROLE TEXT",
    )?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (next, id) = insert_paragraph(&loaded.doc, &loaded.template, &args[2], &args[3], &args[4])
        .map_err(|err| err.to_string())?;
    let note = format!("inserted '{}' after '{}'", id, args[2]);
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"id": id, "after": args[2], "role": args[3]}),
        &[note],
        &loaded.warnings,
    )
}

/// Read the picture (and the optional PNG copy of an SVG) and insert it.
fn insert_figure_files(
    doc: &Document,
    template: &Template,
    after: &str,
    file: &str,
    png: Option<&str>,
    width: Option<f64>,
    alt: Option<&str>,
) -> Result<(Document, String), CliError> {
    let read = |path: &str| fs::read(path).map_err(|err| format!("cannot read {path}: {err}"));
    let image = read(file)?;
    let fallback = png.map(read).transpose()?;
    insert_figure(
        doc,
        template,
        after,
        &image,
        fallback.as_deref(),
        width,
        alt.map(String::from),
    )
    .map_err(|err| CliError::from(format!("{file}: {err}")))
}

fn cmd_insert_figure(inv: &Invocation) -> CliResult {
    const USAGE: &str = "angstrom insert-figure INPUT OUTPUT AFTER_ID FILE [--png FILE] [--width PERCENT] [--alt TEXT]";
    let mut args = Vec::new();
    let (mut png, mut width, mut alt) = (None, None, None);
    let mut rest = inv.args().iter();
    while let Some(arg) = rest.next() {
        let slot = match arg.as_str() {
            "--png" => &mut png,
            "--width" => &mut width,
            "--alt" => &mut alt,
            _ => {
                args.push(arg.clone());
                continue;
            }
        };
        *slot = Some(
            rest.next()
                .ok_or_else(|| CliError::usage(format!("{arg} needs a value")))?
                .as_str(),
        );
    }
    require_args(&args, 4, 4, USAGE)?;
    let width = width
        .map(|value| {
            value.parse::<f64>().map_err(|_| {
                CliError::usage(format!(
                    "--width must be a number of percent, got '{value}'"
                ))
            })
        })
        .transpose()?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (next, id) = insert_figure_files(
        &loaded.doc,
        &loaded.template,
        &args[2],
        &args[3],
        png,
        width,
        alt,
    )?;
    let note = format!("inserted figure '{}' after '{}'", id, args[2]);
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"id": id, "after": args[2]}),
        &[note],
        &loaded.warnings,
    )
}

fn cmd_insert_table(inv: &Invocation) -> CliResult {
    let args = inv.args();
    if args.len() < 4 {
        return Err(CliError::usage(
            "usage: angstrom insert-table INPUT OUTPUT AFTER_ID FILE [--html|--tsv]",
        ));
    }
    if args.len() > 4 {
        return Err(CliError::usage(
            "usage: angstrom insert-table INPUT OUTPUT AFTER_ID FILE [--html|--tsv]",
        ));
    }
    let format = if inv.html {
        Some("html")
    } else if inv.tsv {
        Some("tsv")
    } else {
        None
    };
    let source = read_text(&args[3])?;
    let grid = {
        let html_mode = match format {
            Some("html") => true,
            Some(_) => false,
            None => source.to_ascii_lowercase().contains("<table"),
        };
        let (text, html) = if html_mode {
            ("", source.as_str())
        } else {
            (source.as_str(), "")
        };
        read_table_clipboard(text, html).map_err(|err| err.to_string())?
    };
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let before = block_ids(&loaded.doc);
    let next = insert_table(&loaded.doc, &loaded.template, &args[2], &grid)
        .map_err(|err| err.to_string())?;
    let new_id = block_ids(&next)
        .into_iter()
        .find(|id| !before.contains(id))
        .unwrap_or_default();
    let note = format!("inserted table '{}' after '{}'", new_id, args[2]);
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"table": new_id, "after": args[2]}),
        &[note],
        &loaded.warnings,
    )
}

fn cell_edit_warnings(report: &CellEditReport, suggestion: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    if report.paragraphs_removed > 0 {
        warnings.push(format!(
            "removed {} paragraph(s) from the cell: {} (the cell now has {} paragraph(s))",
            report.paragraphs_removed,
            report.removed_paragraph_ids.join(", "),
            report.paragraphs_after
        ));
    }
    if report.marks_dropped > 0 {
        warnings.push(format!(
            "dropped {} inline mark(s) anchored in {} because the cell text was rewritten; {suggestion}",
            report.marks_dropped,
            report
                .dropped_mark_paragraph_ids
                .iter()
                .map(|id| format!("'{id}'"))
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    warnings
}

fn cell_edit_notes(report: &CellEditReport) -> Vec<String> {
    let mut notes = Vec::new();
    if report.marks_moved > 0 {
        notes.push(format!(
            "moved {} inline mark(s) to follow surviving cell text",
            report.marks_moved
        ));
    }
    notes
}

fn cmd_set_cell(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        6,
        6,
        "angstrom set-cell INPUT OUTPUT TABLE_ID ROW COLUMN TEXT",
    )?;
    let row = parse_index(&args[3], "row")?;
    let column = parse_index(&args[4], "column")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (next, report) = set_cell_with_report(
        &loaded.doc,
        &loaded.template,
        &args[2],
        row - 1,
        column - 1,
        &args[5],
    )
    .map_err(|err| err.to_string())?;
    if inv.strict && report.loses_marks() {
        let mut err = CliError::refused(format!(
            "--strict: set-cell on '{}' (row {row}, column {column}) would drop {} inline mark(s) anchored in {}; nothing written (use 'angstrom replace' to edit part of the cell paragraph)",
            args[2],
            report.marks_dropped,
            report
                .dropped_mark_paragraph_ids
                .iter()
                .map(|id| format!("'{id}'"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        err.details = Some(json!({
            "table": args[2],
            "row": row,
            "column": column,
            "marks_dropped": report.marks_dropped,
            "dropped_mark_paragraph_ids": report.dropped_mark_paragraph_ids,
            "paragraphs_removed": report.paragraphs_removed,
            "removed_paragraph_ids": report.removed_paragraph_ids,
        }));
        return Err(err);
    }
    let mut notes = cell_edit_notes(&report);
    notes.insert(
        0,
        format!(
            "set cell (row {row}, column {column}) in table '{}'",
            args[2]
        ),
    );
    let mut warnings = loaded.warnings;
    warnings.extend(cell_edit_warnings(
        &report,
        "use 'angstrom replace' or the apply 'replace' op to edit part of the paragraph and keep emphasis",
    ));
    let mut changes = serde_json::to_value(&report).map_err(|err| err.to_string())?;
    if let Some(object) = changes.as_object_mut() {
        object.insert("table".to_string(), json!(args[2]));
        object.insert("row".to_string(), json!(row));
        object.insert("column".to_string(), json!(column));
    }
    finish_doc(inv, &args[1], &next, changes, &notes, &warnings)
}

fn cmd_grid(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        4,
        4,
        "angstrom grid INPUT OUTPUT TABLE_ID OP_JSON (see 'angstrom grid --help')",
    )?;
    let op = parse_grid_op_json(&args[3]).map_err(|err| err.to_string())?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let next =
        apply_grid(&loaded.doc, &loaded.template, &args[2], &op).map_err(|err| err.to_string())?;
    let op_value: Value = serde_json::from_str(&args[3]).unwrap_or(Value::Null);
    let kind = op_value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("grid")
        .to_string();
    let note = format!("applied {kind} to table '{}'", args[2]);
    finish_doc(
        inv,
        &args[1],
        &next,
        json!({"table": args[2], "op": kind}),
        &[note],
        &loaded.warnings,
    )
}

fn cmd_template(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(
        args,
        3,
        3,
        "angstrom template [--strict] INPUT OUTPUT RULES_FILE",
    )?;
    let new_source = read_text(&args[2])?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let (next, report) =
        apply_template_with_report(&loaded.doc, &new_source).map_err(|err| err.to_string())?;
    let notes = migration_notes(&report);
    if inv.strict && report.is_lossy() {
        if !inv.json {
            for note in &notes {
                eprintln!("angstrom: {note}");
            }
        }
        let mut err = CliError::refused(format!(
            "--strict: template leaves assignments unstyled ({}); nothing written",
            strict_summary(&report)
        ));
        err.details = Some(serde_json::to_value(&report).map_err(|err| err.to_string())?);
        return Err(err);
    }
    let changes = serde_json::to_value(&report).map_err(|err| err.to_string())?;
    finish_doc(inv, &args[1], &next, changes, &notes, &loaded.warnings)
}

fn report_export(inv: &Invocation, path: &str, bytes: &[u8], warnings: &[String]) -> CliResult {
    if inv.json {
        let payload = json!({
            "ok": true,
            "output": path,
            "changes": {"bytes": bytes.len()},
            "warnings": warnings,
        });
        outln!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())?
        );
    } else {
        for warning in warnings {
            eprintln!("angstrom: warning: {warning}");
        }
        outln!(
            "wrote {} ({} KiB, {} warning{})",
            path,
            bytes.len() / 1024,
            warnings.len(),
            if warnings.len() == 1 { "" } else { "s" }
        );
    }
    Ok(())
}

fn cmd_export_docx(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 2, 2, "angstrom export-docx INPUT OUTPUT.docx")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let export = export_docx(&loaded.doc, &fonts::docx_faces()).map_err(|err| err.to_string())?;
    write_new(&args[1], &export.bytes)?;
    let mut warnings = loaded.warnings;
    warnings.extend(export.warnings);
    report_export(inv, &args[1], &export.bytes, &warnings)
}

fn cmd_export_angst(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 2, 2, "angstrom export-angst INPUT OUTPUT.angst")?;
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let json = loaded.doc.to_json().map_err(|err| err.to_string())?;
    let export = export_angst(&json, &fonts::docx_faces()).map_err(|err| err.to_string())?;
    write_new(&args[1], &export.bytes)?;
    let mut warnings = loaded.warnings;
    warnings.extend(export.warnings);
    report_export(inv, &args[1], &export.bytes, &warnings)
}

// --- Batch apply -----------------------------------------------------------

struct BatchState {
    doc: Document,
    notes: Vec<String>,
    warnings: Vec<String>,
    inserted: Vec<Value>,
    migrations: Vec<Value>,
    aliases: HashMap<String, String>,
    strict: bool,
}

fn op_field<'a>(op: &'a Value, name: &str, key: &str) -> Result<&'a Value, CliError> {
    op.get(key)
        .ok_or_else(|| CliError::from(format!("{name}: missing '{key}'")))
}

fn op_str<'a>(op: &'a Value, name: &str, key: &str) -> Result<&'a str, CliError> {
    op_field(op, name, key)?
        .as_str()
        .ok_or_else(|| CliError::from(format!("{name}: '{key}' must be a string")))
}

fn op_usize(op: &Value, name: &str, key: &str) -> Result<usize, CliError> {
    let value = op_field(op, name, key)?;
    value
        .as_u64()
        .filter(|&number| number >= 1)
        .map(|number| number as usize)
        .ok_or_else(|| CliError::from(format!("{name}: '{key}' must be a positive integer")))
}

fn op_offset(op: &Value, name: &str, key: &str) -> Result<usize, CliError> {
    let value = op_field(op, name, key)?;
    value
        .as_u64()
        .map(|number| number as usize)
        .ok_or_else(|| CliError::from(format!("{name}: '{key}' must be a non-negative integer")))
}

/// Resolve `"$alias"` references against IDs created earlier in the batch.
fn resolve_ref(
    raw: &str,
    aliases: &HashMap<String, String>,
    name: &str,
) -> Result<String, CliError> {
    match raw.strip_prefix('$') {
        Some(alias) => aliases.get(alias).cloned().ok_or_else(|| {
            CliError::from(format!(
                "{name}: unknown alias '${alias}' (define it with \"as\" on an earlier insert-paragraph, insert-figure or insert-table)"
            ))
        }),
        None => Ok(raw.to_string()),
    }
}

fn op_ref(
    op: &Value,
    name: &str,
    key: &str,
    aliases: &HashMap<String, String>,
) -> Result<String, CliError> {
    let raw = op_str(op, name, key)?;
    resolve_ref(raw, aliases, name)
}

fn op_alias(op: &Value, name: &str) -> Result<Option<String>, CliError> {
    match op.get("as") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(alias)) if !alias.is_empty() && !alias.starts_with('$') => {
            Ok(Some(alias.clone()))
        }
        Some(_) => Err(CliError::from(format!(
            "{name}: 'as' must be a non-empty name without a leading '$'"
        ))),
    }
}

fn register_alias(
    state: &mut BatchState,
    op: &Value,
    name: &str,
    id: &str,
) -> Result<(), CliError> {
    let Some(alias) = op_alias(op, name)? else {
        return Ok(());
    };
    if state.aliases.contains_key(&alias) {
        return Err(CliError::from(format!(
            "{name}: alias '{alias}' is already defined"
        )));
    }
    state.aliases.insert(alias, id.to_string());
    Ok(())
}

fn op_target(op: &Value, op_name: &str) -> String {
    let key = match op_name {
        "edit" | "replace" | "style" => "id",
        "insert-paragraph" | "insert-figure" | "insert-table" => "after",
        "page" => "first",
        "set-cell" | "grid" => "table",
        "template" => "file",
        _ => return String::new(),
    };
    match op.get(key).and_then(Value::as_str) {
        Some(target) if op_name == "page" => match op.get("last").and_then(Value::as_str) {
            Some(last) if last != target => format!(" {target}..{last}"),
            _ => format!(" {target}"),
        },
        Some(target) => format!(" {target}"),
        None => String::new(),
    }
}

fn op_content(op: &Value, name: &str) -> Result<String, CliError> {
    if let Some(content) = op.get("content") {
        return content
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| CliError::from(format!("{name}: 'content' must be a string")));
    }
    let file = op_str(op, name, "file")?;
    read_text(file).map_err(CliError::from)
}

fn apply_one(state: &mut BatchState, op: &Value, name: &str) -> Result<(), CliError> {
    if op.get("as").is_some()
        && !matches!(name, "insert-paragraph" | "insert-figure" | "insert-table")
    {
        return Err(CliError::from(format!(
            "{name}: 'as' is only supported by insert-paragraph, insert-figure and insert-table"
        )));
    }
    let doc = state.doc.clone();
    let template = Template::parse(&doc.template).map_err(|err| err.to_string())?;
    match name {
        "edit" => {
            let id = op_ref(op, name, "id", &state.aliases)?;
            let text = op_str(op, name, "text")?;
            let (next, report) = set_paragraph_text_with_report(&doc, &template, &id, text)
                .map_err(|err| err.to_string())?;
            if report.marks_moved > 0 {
                state.notes.push(format!(
                    "moved {} inline mark(s) by {} UTF-16 unit(s) to follow the surviving text",
                    report.marks_moved, report.mark_shift
                ));
            }
            if report.marks_dropped > 0 {
                if state.strict {
                    let mut err = CliError::refused(format!(
                        "--strict: edit of '{id}' would drop {} inline mark(s); nothing written (use the 'replace' op to edit part of the paragraph)",
                        report.marks_dropped
                    ));
                    err.details = Some(json!({
                        "paragraph": id,
                        "marks_dropped": report.marks_dropped,
                    }));
                    return Err(err);
                }
                state.warnings.push(format!(
                    "dropped {} inline mark(s) anchored in '{id}' because the old text was rewritten",
                    report.marks_dropped
                ));
            }
            state.doc = next;
        }
        "replace" => {
            let id = op_ref(op, name, "id", &state.aliases)?;
            let from = op_offset(op, name, "from")?;
            let to = op_offset(op, name, "to")?;
            let text = op_str(op, name, "text")?;
            let point = |offset: usize| MarkPoint {
                id: id.clone(),
                offset,
            };
            state.doc = replace_range(&doc, &template, &point(from), &point(to), text)
                .map_err(|err| err.to_string())?;
            state.notes.push(format!(
                "replaced [{from},{to}) in '{id}' with {} UTF-16 unit(s) of text",
                text.encode_utf16().count()
            ));
        }
        "style" => {
            let id = op_ref(op, name, "id", &state.aliases)?;
            let role = op_str(op, name, "role")?;
            state.doc = style_block(&doc, &template, &id, role).map_err(|err| err.to_string())?;
        }
        "insert-paragraph" => {
            let after = op_ref(op, name, "after", &state.aliases)?;
            let role = op_str(op, name, "role")?;
            let text = op_str(op, name, "text")?;
            let (next, id) = insert_paragraph(&doc, &template, &after, role, text)
                .map_err(|err| err.to_string())?;
            state.notes.push(format!("inserted '{id}' after '{after}'"));
            register_alias(state, op, name, &id)?;
            state.inserted.push(json!({"op": name, "id": id}));
            state.doc = next;
        }
        "insert-figure" => {
            let after = op_ref(op, name, "after", &state.aliases)?;
            let file = op_str(op, name, "file")?;
            let text = |key: &str| {
                op.get(key)
                    .filter(|value| !value.is_null())
                    .map(|_| op_str(op, name, key))
                    .transpose()
            };
            let width = match op.get("width") {
                None | Some(Value::Null) => None,
                Some(value) => Some(value.as_f64().ok_or_else(|| {
                    CliError::from(format!("{name}: 'width' must be a number of percent"))
                })?),
            };
            let (next, id) = insert_figure_files(
                &doc,
                &template,
                &after,
                file,
                text("png")?,
                width,
                text("alt")?,
            )?;
            state
                .notes
                .push(format!("inserted figure '{id}' after '{after}'"));
            register_alias(state, op, name, &id)?;
            state.inserted.push(json!({"op": name, "id": id}));
            state.doc = next;
        }
        "page" => {
            let first = op_ref(op, name, "first", &state.aliases)?;
            let last = op_ref(op, name, "last", &state.aliases)?;
            let page = match op.get("name") {
                None | Some(Value::Null) => None,
                Some(value) => Some(value.as_str().ok_or_else(|| {
                    CliError::from(format!("{name}: 'name' must be a string or null"))
                })?),
            };
            state.doc =
                set_page(&doc, &template, &first, &last, page).map_err(|err| err.to_string())?;
        }
        "insert-table" => {
            let after = op_ref(op, name, "after", &state.aliases)?;
            let source = op_content(op, name)?;
            let format =
                match op.get("format") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_str().ok_or_else(|| {
                        CliError::from(format!("{name}: 'format' must be a string"))
                    })?),
                };
            let html_mode = match format {
                Some("html") => true,
                Some("tsv") | Some("text") => false,
                Some(other) => {
                    return Err(CliError::from(format!(
                        "{name}: unknown format '{other}' (use html or tsv)"
                    )))
                }
                None => source.to_ascii_lowercase().contains("<table"),
            };
            let (text, html) = if html_mode {
                ("", source.as_str())
            } else {
                (source.as_str(), "")
            };
            let grid = read_table_clipboard(text, html).map_err(|err| err.to_string())?;
            let before = block_ids(&doc);
            let next =
                insert_table(&doc, &template, &after, &grid).map_err(|err| err.to_string())?;
            let new_id = block_ids(&next)
                .into_iter()
                .find(|id| !before.contains(id))
                .unwrap_or_default();
            state
                .notes
                .push(format!("inserted table '{new_id}' after '{after}'"));
            register_alias(state, op, name, &new_id)?;
            state.inserted.push(json!({"op": name, "id": new_id}));
            state.doc = next;
        }
        "set-cell" => {
            let table = op_ref(op, name, "table", &state.aliases)?;
            let row = op_usize(op, name, "row")?;
            let column = op_usize(op, name, "column")?;
            let text = op_str(op, name, "text")?;
            let (next, report) =
                set_cell_with_report(&doc, &template, &table, row - 1, column - 1, text)
                    .map_err(|err| err.to_string())?;
            if report.loses_marks() && state.strict {
                let mut err = CliError::refused(format!(
                    "--strict: set-cell on '{table}' (row {row}, column {column}) would drop {} inline mark(s) anchored in {}; nothing written (use the 'replace' op to edit part of the cell paragraph)",
                    report.marks_dropped,
                    report
                        .dropped_mark_paragraph_ids
                        .iter()
                        .map(|id| format!("'{id}'"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                err.details = Some(json!({
                    "table": table,
                    "row": row,
                    "column": column,
                    "marks_dropped": report.marks_dropped,
                    "dropped_mark_paragraph_ids": report.dropped_mark_paragraph_ids,
                    "paragraphs_removed": report.paragraphs_removed,
                    "removed_paragraph_ids": report.removed_paragraph_ids,
                }));
                return Err(err);
            }
            state.notes.extend(cell_edit_notes(&report));
            state.warnings.extend(cell_edit_warnings(
                &report,
                "use the 'replace' op to edit part of the paragraph and keep emphasis",
            ));
            state.doc = next;
        }
        "grid" => {
            let table = op_ref(op, name, "table", &state.aliases)?;
            let grid_op = op_field(op, name, "grid")?;
            let parsed = parse_grid_op_json(&grid_op.to_string()).map_err(|err| err.to_string())?;
            state.doc =
                apply_grid(&doc, &template, &table, &parsed).map_err(|err| err.to_string())?;
        }
        "template" => {
            let source = op_content(op, name)?;
            let op_strict = match op.get("strict") {
                None => None,
                Some(Value::Bool(value)) => Some(*value),
                Some(_) => {
                    return Err(CliError::from(format!(
                        "{name}: 'strict' must be true or false"
                    )))
                }
            };
            // The command-level --strict flag applies to every template op.
            let strict = state.strict || op_strict.unwrap_or(false);
            let (next, report) =
                apply_template_with_report(&doc, &source).map_err(|err| err.to_string())?;
            if strict && report.is_lossy() {
                let mut err = CliError::refused(format!(
                    "--strict: template leaves assignments unstyled ({}); nothing written",
                    strict_summary(&report)
                ));
                err.details = Some(serde_json::to_value(&report).map_err(|err| err.to_string())?);
                return Err(err);
            }
            state.notes.extend(migration_notes(&report));
            state
                .migrations
                .push(serde_json::to_value(&report).map_err(|err| err.to_string())?);
            state.doc = next;
        }
        other => {
            return Err(CliError::from(format!("unknown operation '{other}'")));
        }
    }
    Ok(())
}

fn cmd_apply(inv: &Invocation) -> CliResult {
    let args = inv.args();
    require_args(args, 3, 3, "angstrom apply INPUT OUTPUT OPS.json")?;
    let source = if args[2] == "-" {
        let mut buffer = String::new();
        std::io::stdin()
            .read_to_string(&mut buffer)
            .map_err(|err| format!("cannot read operations from stdin: {err}"))?;
        buffer
    } else {
        read_text(&args[2])?
    };
    let parsed: Value =
        serde_json::from_str(&source).map_err(|err| format!("{}: {err}", args[2]))?;
    let Value::Array(ops) = parsed else {
        return Err(CliError::usage(
            "apply: operations file must be a JSON array",
        ));
    };
    let loaded = load_doc(&args[0])?.checked(inv)?;
    let mut state = BatchState {
        doc: loaded.doc,
        notes: Vec::new(),
        warnings: loaded.warnings,
        inserted: Vec::new(),
        migrations: Vec::new(),
        aliases: HashMap::new(),
        strict: inv.strict,
    };
    let total = ops.len();
    for (index, op) in ops.iter().enumerate() {
        let op_name = op
            .get("op")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                CliError::from(format!("operation {} of {total}: missing 'op'", index + 1))
            })?
            .to_string();
        let target = op_target(op, &op_name);
        let label = format!("operation {} of {total} ({op_name}{target})", index + 1);
        if let Err(err) = apply_one(&mut state, op, &op_name) {
            let code = err.code;
            let mut details = serde_json::Map::new();
            details.insert("operation".to_string(), json!(index + 1));
            details.insert("of".to_string(), json!(total));
            details.insert("op".to_string(), json!(op_name));
            details.insert("target".to_string(), json!(target.trim()));
            if let Some(inner) = err.details {
                details.insert("details".to_string(), inner);
            }
            let mut wrapped = CliError::new(format!("{label}: {}", err.message), code);
            wrapped.details = Some(Value::Object(details));
            return Err(wrapped);
        }
    }
    let changes = json!({
        "operations": total,
        "inserted": state.inserted,
        "migrations": state.migrations,
        "aliases": state.aliases,
    });
    finish_doc(
        inv,
        &args[1],
        &state.doc,
        changes,
        &state.notes,
        &state.warnings,
    )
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
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, template);
    let state = reflow(source, None, 0, count, None);
    (edited, markers, state)
}

fn cmd_bench(inv: &Invocation) -> CliResult {
    let args = inv.args();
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
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => {
                unreachable!("bench document is prose only")
            }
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
    if inv.json {
        return print_json(&json!({
            "ok": true,
            "paragraphs": count,
            "runs": iterations,
            "avg_ms": average,
            "min_ms": best,
            "target_ms": 1.0,
            "pass": average < 1.0,
            "warnings": [],
        }));
    }
    outln!("angstrom bench: {count} paragraphs, {iterations} runs");
    outln!(
        "  edit + marker recount + reflow: avg {average:.3} ms, min {best:.3} ms (target < 1.000 ms) {verdict}"
    );
    Ok(())
}
