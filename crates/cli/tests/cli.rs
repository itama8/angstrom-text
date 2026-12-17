//! End-to-end headless CLI workflow tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use angstrom_engine::Document;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "angstrom-cli-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_angstrom"))
        .args(args)
        .output()
        .expect("run angstrom")
}

fn ok(args: &[&str]) -> String {
    let output = run(args);
    assert!(
        output.status.success(),
        "command failed: {args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn path_str(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn read_doc(path: &Path) -> Document {
    Document::from_json(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn version_and_help_work() {
    let version = ok(&["version"]);
    assert!(version.contains("angstrom "));
    assert!(version.contains(".angst v2"));
    let help = ok(&["--help"]);
    assert!(help.contains("insert-table"));
    assert!(help.contains("bench"));
}

#[test]
fn end_to_end_headless_workflow() {
    let dir = temp_dir("workflow");
    let p = |name: &str| dir.join(name);
    let doc1 = p("1.omakase");
    let doc2 = p("2.omakase");
    let doc3 = p("3.omakase");
    let doc4 = p("4.omakase");
    let doc5 = p("5.omakase");
    let doc6 = p("6.omakase");
    let doc7 = p("7.omakase");
    let doc8 = p("8.omakase");
    let tsv = p("table.tsv");
    let template_file = p("custom.template");

    ok(&["new", path_str(&doc1)]);
    let created = read_doc(&doc1);
    assert_eq!(created.blocks.len(), 1);
    assert_eq!(created.version, 2);

    ok(&[
        "edit",
        path_str(&doc1),
        path_str(&doc2),
        "p1",
        "Water Supply Proposal",
    ]);
    let edited_text = read_doc(&doc2).to_json().unwrap();
    assert!(edited_text.contains("Water Supply Proposal"));

    ok(&[
        "style-block",
        path_str(&doc2),
        path_str(&doc3),
        "p1",
        "Title",
    ]);
    // Restyling the same role still validates and produces an equal document.
    assert_eq!(read_doc(&doc3).blocks, read_doc(&doc2).blocks);

    fs::write(&tsv, "Stage\tFlow (MLD)\nIntake\t2.50\nFiltration\t5.00\n").unwrap();
    ok(&[
        "insert-table",
        path_str(&doc3),
        path_str(&doc4),
        "p1",
        path_str(&tsv),
    ]);
    let inserted = read_doc(&doc4);
    assert_eq!(inserted.blocks.len(), 2);
    let table_id = match &inserted.blocks[1] {
        angstrom_engine::Block::Table(table) => table.id.clone(),
        _ => panic!("expected table block"),
    };
    assert_eq!(table_id, "t1");

    ok(&[
        "page",
        path_str(&doc4),
        path_str(&doc5),
        "t1",
        "t1",
        "Landscape",
    ]);
    let paged = read_doc(&doc5);
    let angstrom_engine::Block::Table(table) = &paged.blocks[1] else {
        panic!("expected table");
    };
    assert_eq!(table.page.as_deref(), Some("Landscape"));

    ok(&[
        "set-cell",
        path_str(&doc5),
        path_str(&doc6),
        "t1",
        "2",
        "2",
        "2.75",
    ]);
    let edited = read_doc(&doc6);
    let angstrom_engine::Block::Table(table) = &edited.blocks[1] else {
        panic!("expected table");
    };
    let cell = table.rows[1][1].as_ref().unwrap();
    assert_eq!(cell.paragraphs[0].text, "2.75");
    assert_eq!(cell.value, None);

    ok(&[
        "grid",
        path_str(&doc6),
        path_str(&doc7),
        "t1",
        r#"{"type":"insert","axis":"row","index":2,"count":1}"#,
    ]);
    let gridded = read_doc(&doc7);
    let angstrom_engine::Block::Table(table) = &gridded.blocks[1] else {
        panic!("expected table");
    };
    assert_eq!(table.rows.len(), 4);

    fs::write(
        &template_file,
        "Body { font-size: 12pt; }\nTitle { marker: \"1.\"; next: Body; }\nPage Landscape { orientation: landscape; }\n",
    )
    .unwrap();
    let before_template = read_doc(&doc7);
    ok(&[
        "template",
        path_str(&doc7),
        path_str(&doc8),
        path_str(&template_file),
    ]);
    let retemplated = read_doc(&doc8);
    assert!(retemplated.template.contains("marker: \"1.\""));
    assert_eq!(retemplated.blocks, before_template.blocks);
    let numbers = ok(&["numbers", path_str(&doc8)]);
    assert_eq!(numbers.trim(), "p1\t1.\tWater Supply Proposal");

    let rendered = ok(&["read", path_str(&doc8)]);
    assert!(rendered.contains("\"version\": 2"));
    assert!(rendered.contains("\"type\": \"table\""));

    // Existing outputs are never overwritten.
    let failed = run(&["new", path_str(&doc1)]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("already exists"));
    assert_eq!(read_doc(&doc1), created);
}

#[test]
fn commands_reject_invalid_requests_without_creating_outputs() {
    let dir = temp_dir("errors");
    let p = |name: &str| dir.join(name);
    let doc1 = p("1.omakase");
    let out = p("out.omakase");
    ok(&["new", path_str(&doc1)]);

    for args in [
        vec!["read", path_str(&p("missing.omakase"))],
        vec![
            "style-block",
            path_str(&doc1),
            path_str(&out),
            "p1",
            "Missing",
        ],
        vec![
            "page",
            path_str(&doc1),
            path_str(&out),
            "p1",
            "p1",
            "Missing",
        ],
        vec![
            "set-cell",
            path_str(&doc1),
            path_str(&out),
            "t1",
            "1",
            "1",
            "x",
        ],
        vec!["edit", path_str(&doc1), path_str(&out), "missing", "x"],
        vec!["edit", path_str(&doc1), path_str(&out), "p1", "a\nb"],
        vec!["style", path_str(&doc1), path_str(&out), "9", "Body"],
    ] {
        let output = run(&args);
        assert!(!output.status.success(), "{args:?} should fail");
        assert!(!out.exists(), "{args:?} must not create output");
    }

    // Invalid template file leaves output absent.
    let bad_template = p("bad.template");
    fs::write(&bad_template, "Title {}").unwrap();
    let output = run(&[
        "template",
        path_str(&doc1),
        path_str(&out),
        path_str(&bad_template),
    ]);
    assert!(!output.status.success());
    assert!(!out.exists());

    // Style by 1-based paragraph number.
    let styled = p("styled.omakase");
    ok(&["style", path_str(&doc1), path_str(&styled), "1", "Body"]);
    assert_eq!(
        match &read_doc(&styled).blocks[0] {
            angstrom_engine::Block::Paragraph(paragraph) => paragraph.role.clone(),
            _ => panic!("expected paragraph"),
        },
        "Body"
    );
}

#[test]
fn bench_command_reports_timings() {
    let output = ok(&["bench", "100"]);
    assert!(
        output.contains("angstrom bench: 100 paragraphs"),
        "{output}"
    );
    assert!(
        output.contains("edit + marker recount + reflow"),
        "{output}"
    );
}

#[test]
fn serve_embeds_web_and_shares_document_file() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    let dir = temp_dir("serve");
    let doc_path = dir.join("shared.omakase");
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_angstrom"))
        .args([
            "serve",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--file",
            path_str(&doc_path),
            "--no-open",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn serve");

    fn request(port: u16, method: &str, path: &str, body: &str) -> (u16, Vec<u8>) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let split = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|index| index + 4)
            .unwrap_or(response.len());
        let head = String::from_utf8_lossy(&response[..split]);
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        (status, response[split..].to_vec())
    }
    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).to_string()
    }

    let mut ready = false;
    for _ in 0..40 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(ready, "serve did not start");

    let (status, index) = request(port, "GET", "/", "");
    assert_eq!(status, 200);
    assert!(text(&index).contains("Angstrom"));
    let (status, wasm) = request(port, "GET", "/pkg/angstrom_wasm_bg.wasm", "");
    assert_eq!(status, 200);
    assert!(wasm.len() > 1000);
    let (status, _) = request(port, "GET", "/api/doc", "");
    assert_eq!(status, 204);

    let doc_json = r#"{"version":2,"template":"Body {}","blocks":[{"type":"paragraph","id":"p1","role":"Body","text":"Shared"}],"marks":[]}"#;
    let (status, _) = request(port, "PUT", "/api/doc", doc_json);
    assert_eq!(status, 200);
    let (status, saved) = request(port, "GET", "/api/doc", "");
    assert_eq!(status, 200);
    assert_eq!(text(&saved), doc_json);
    let (status, _) = request(port, "PUT", "/api/doc", "{\"bad\":1}");
    assert_eq!(status, 400);

    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn export_docx_writes_a_word_package_with_embedded_fonts() {
    let dir = temp_dir("export-docx");
    let source = dir.join("source.omakase");
    let doc = dir.join("doc.omakase");
    let out = dir.join("doc.docx");
    let template =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/engineering-report.template");

    ok(&["new", path_str(&source), path_str(&template)]);
    ok(&[
        "edit",
        path_str(&source),
        path_str(&doc),
        "p1",
        "Pump Station P-3 Condition Assessment",
    ]);
    ok(&["export-docx", path_str(&doc), path_str(&out)]);

    let bytes = fs::read(&out).unwrap();
    assert!(
        bytes.len() > 500_000,
        "embedded fonts make the file sizable"
    );
    assert_eq!(&bytes[..2], b"PK", "a DOCX is a zip archive");

    for name in ["word/document.xml", "word/styles.xml", "word/fontTable.xml"] {
        assert!(bytes
            .windows(name.len())
            .any(|entry| entry == name.as_bytes()));
    }
    assert!(bytes.windows(6).any(|entry| entry == b".odttf"));
    let duplicate = run(&["export-docx", path_str(&doc), path_str(&out)]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already exists"));
    assert_eq!(fs::read(&out).unwrap(), bytes);
}

// --- Agent-facing CLI behaviours -----------------------------------------

fn stored_zip(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in parts {
        let offset = out.len() as u32;
        let name = name.as_bytes();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        directory.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name);
    }
    let directory_offset = out.len() as u32;
    out.extend_from_slice(&directory);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&directory_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn template_reports_migrations_and_strict_refuses_to_write() {
    let dir = temp_dir("migrate");
    let p = |name: &str| dir.join(name);
    let source = p("source.angst");
    let templated = p("out.angst");
    let strict = p("strict.angst");
    let source_template = p("old.template");
    let new_template = p("new.template");

    fs::write(
        &source_template,
        "Body {}\nTitle {}\nKicker {}\nAssessment {}\nPage Wide { orientation: landscape; }\n",
    )
    .unwrap();
    fs::write(&new_template, "Body {}\nTitle {}\n").unwrap();
    ok(&["new", path_str(&source), path_str(&source_template)]);
    // Style p1 as Kicker, add a table, and give the table a page.
    ok(&[
        "style-block",
        path_str(&source),
        path_str(&p("a.angst")),
        "p1",
        "Kicker",
    ]);
    let tsv = p("t.tsv");
    fs::write(&tsv, "A\tB\n1\t2\n").unwrap();
    ok(&[
        "insert-table",
        path_str(&p("a.angst")),
        path_str(&p("b.angst")),
        "p1",
        path_str(&tsv),
    ]);
    ok(&[
        "style-block",
        path_str(&p("b.angst")),
        path_str(&p("c.angst")),
        "p2",
        "Assessment",
    ]);
    ok(&[
        "page",
        path_str(&p("c.angst")),
        path_str(&p("d.angst")),
        "t1",
        "t1",
        "Wide",
    ]);

    let output = run(&[
        "template",
        path_str(&p("d.angst")),
        path_str(&templated),
        path_str(&new_template),
    ]);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("role 'Kicker' -> 'Body': 1 paragraph(s)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("role 'Assessment' -> 'Body': 0 paragraph(s), 1 cell paragraph(s)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("page 'Wide' -> default: 1 block(s)"),
        "{stderr}"
    );
    // stdout stays the terse write line
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("wrote {}", path_str(&templated))
    );

    // --strict refuses with exit code 3 and leaves no output behind.
    let refused = run(&[
        "template",
        "--strict",
        path_str(&p("d.angst")),
        path_str(&strict),
        path_str(&new_template),
    ]);
    assert_eq!(refused.status.code(), Some(3));
    assert!(!strict.exists(), "--strict must not write output");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--strict"));

    // --json reports the same migration and keeps stderr clean.
    let json_out = run(&[
        "template",
        "--json",
        path_str(&p("d.angst")),
        path_str(&p("json.angst")),
        path_str(&new_template),
    ]);
    assert!(json_out.status.success());
    assert!(json_out.stderr.is_empty());
    let payload: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(payload["ok"], true);
    let fallbacks = payload["changes"]["fallback_roles"].as_array().unwrap();
    assert!(fallbacks
        .iter()
        .any(|entry| entry["from"] == "Kicker" && entry["paragraphs"] == 1));
    assert!(fallbacks
        .iter()
        .any(|entry| entry["from"] == "Assessment" && entry["cells"] == 1));
    assert_eq!(payload["changes"]["reset_pages"][0]["from"], "Wide");

    // --strict with --json reports the refusal as JSON with details.
    let refused_json = run(&[
        "template",
        "--json",
        "--strict",
        path_str(&p("d.angst")),
        path_str(&p("nope.angst")),
        path_str(&new_template),
    ]);
    assert_eq!(refused_json.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&refused_json.stdout).unwrap();
    assert_eq!(payload["ok"], false);
    assert_eq!(payload["error"]["code"], "refused");
    assert!(!p("nope.angst").exists());
}

fn marked_document(dir: &Path) -> PathBuf {
    let path = dir.join("marked.angst");
    let template = "Body {}\nTitle {}\n";
    let json = serde_json::json!({
        "version": 2,
        "template": template,
        "blocks": [
            {"type": "paragraph", "id": "p1", "role": "Title", "text": "Design basis"},
            {"type": "paragraph", "id": "p2", "role": "Body", "text": "Second"}
        ],
        "marks": [{
            "kind": "bold",
            "from": {"id": "p1", "offset": 0},
            "to": {"id": "p1", "offset": 6}
        }]
    });
    fs::write(&path, json.to_string()).unwrap();
    path
}

#[test]
fn edit_moves_marks_with_surviving_text_and_warns_when_dropping() {
    let dir = temp_dir("marks");
    let source = marked_document(&dir);
    let prefixed = dir.join("prefixed.angst");
    let rewritten = dir.join("rewritten.angst");

    let output = run(&[
        "edit",
        path_str(&source),
        path_str(&prefixed),
        "p1",
        "Revised Design basis",
    ]);
    assert!(output.status.success());
    let doc = read_doc(&prefixed);
    assert_eq!(doc.marks[0].from.offset, 8);
    assert_eq!(doc.marks[0].to.offset, 14);

    let output = run(&[
        "edit",
        "--json",
        path_str(&source),
        path_str(&rewritten),
        "p1",
        "Completely new heading",
    ]);
    assert!(output.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["changes"]["marks_dropped"], 1);
    assert_eq!(payload["warnings"].as_array().unwrap().len(), 1);
    assert!(read_doc(&rewritten).marks.is_empty());
}

#[test]
fn read_warns_when_the_word_view_disagrees_with_embedded_json() {
    let dir = temp_dir("dual");
    let source = dir.join("source.angst");
    let dual = dir.join("dual.angst");
    let tampered = dir.join("tampered.angst");
    ok(&["new", path_str(&source)]);
    ok(&[
        "edit",
        path_str(&source),
        path_str(&dir.join("b.angst")),
        "p1",
        "Original phrase here",
    ]);
    ok(&[
        "export-angst",
        path_str(&dir.join("b.angst")),
        path_str(&dual),
    ]);

    // A fresh dual package reads without a warning.
    let clean = run(&["read", path_str(&dual)]);
    assert!(clean.status.success());
    assert!(!String::from_utf8_lossy(&clean.stderr).contains("word/document.xml"));

    // Rewrite the Word view with a changed phrase while keeping the JSON.
    let native = ok(&["read", path_str(&dual)]);
    let xml = "<w:document xmlns:w=\"w\"><w:body><w:p><w:r><w:t>Changed phrase here</w:t></w:r></w:p></w:body></w:document>";
    let bytes = stored_zip(&[
        ("word/document.xml", xml.as_bytes()),
        ("angst/document.json", native.as_bytes()),
    ]);
    fs::write(&tampered, bytes).unwrap();
    let output = run(&["read", path_str(&tampered)]);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("word/document.xml differs from the embedded Angstrom document"),
        "{stderr}"
    );
    // stdout is still the untouched embedded document
    assert!(String::from_utf8_lossy(&output.stdout).contains("Original phrase here"));
}

#[test]
fn outline_table_and_insert_paragraph_work_for_agents() {
    let dir = temp_dir("outline");
    let p = |name: &str| dir.join(name);
    let source = p("a.angst");
    let with_para = p("b.angst");
    let with_table = p("c.angst");
    let frozen = p("d.angst");
    ok(&["new", path_str(&source)]);
    ok(&[
        "edit",
        path_str(&source),
        path_str(&with_para),
        "p1",
        "Report title",
    ]);
    let inserted = run(&[
        "insert-paragraph",
        "--json",
        path_str(&with_para),
        path_str(&p("b2.angst")),
        "p1",
        "Body",
        "Intro paragraph",
    ]);
    assert!(inserted.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&inserted.stdout).unwrap();
    assert_eq!(payload["changes"]["id"], "p2");

    let tsv = p("t.tsv");
    fs::write(&tsv, "Parameter\tValue\nFlow\t50 m3/d\n").unwrap();
    ok(&[
        "insert-table",
        path_str(&p("b2.angst")),
        path_str(&with_table),
        "p2",
        path_str(&tsv),
    ]);

    // Flat freeze form now sets the freeze instead of silently clearing it.
    ok(&[
        "grid",
        path_str(&with_table),
        path_str(&frozen),
        "t1",
        r#"{"type":"freeze","rows":1}"#,
    ]);
    let doc = read_doc(&frozen);
    let angstrom_engine::Block::Table(table) = &doc.blocks[2] else {
        panic!("expected table");
    };
    assert_eq!(table.freeze.as_ref().map(|f| f.rows), Some(1));

    let outline = ok(&["outline", path_str(&frozen)]);
    let lines: Vec<&str> = outline.lines().collect();
    assert_eq!(lines[0], "ID\tROLE\tMARKER\tPAGE\tTEXT");
    assert!(lines
        .iter()
        .any(|line| line.starts_with("p1\tTitle\t") && line.contains("Report title")));
    assert!(lines.iter().any(|line| line.starts_with("t1\ttable 2x2\t")));

    let outline_json: serde_json::Value =
        serde_json::from_str(&ok(&["outline", "--json", path_str(&frozen)])).unwrap();
    let table_entry = outline_json
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "t1")
        .unwrap();
    assert_eq!(table_entry["kind"], "table");
    assert_eq!(table_entry["rows"], 2);
    assert_eq!(table_entry["columns"], 2);
    assert_eq!(table_entry["freeze"]["rows"], 1);

    let table_out = ok(&["table", path_str(&frozen), "t1"]);
    assert!(table_out.lines().next().unwrap().starts_with("ROW\tCOLUMN"));
    assert!(table_out.contains("50 m3/d"));

    let table_json: serde_json::Value =
        serde_json::from_str(&ok(&["table", "--json", path_str(&frozen), "t1"])).unwrap();
    assert_eq!(table_json["id"], "t1");
    assert_eq!(table_json["freeze"]["rows"], 1);

    // Cell errors name the table, its dimensions and the requested cell.
    let error = run(&[
        "set-cell",
        path_str(&frozen),
        path_str(&p("e.angst")),
        "t1",
        "3",
        "1",
        "x",
    ]);
    assert!(!error.status.success());
    let stderr = String::from_utf8_lossy(&error.stderr);
    assert!(
        stderr.contains("table 't1' has 2 rows x 2 columns"),
        "{stderr}"
    );
    assert!(
        stderr.contains("cell (row 3, column 1) is out of range"),
        "{stderr}"
    );
    assert!(!p("e.angst").exists());
}

#[test]
fn apply_batch_is_atomic_and_reports_failing_operation() {
    let dir = temp_dir("apply");
    let p = |name: &str| dir.join(name);
    let source = p("a.angst");
    ok(&["new", path_str(&source)]);
    let good_ops = p("good.json");
    fs::write(
        &good_ops,
        r#"[
            {"op":"edit","id":"p1","text":"Batch title"},
            {"op":"insert-paragraph","after":"p1","role":"Body","text":"Second paragraph"},
            {"op":"insert-table","after":"p2","content":"A\tB\n1\t2\n","format":"tsv"},
            {"op":"set-cell","table":"t1","row":2,"column":2,"text":"9"},
            {"op":"grid","table":"t1","grid":{"type":"freeze","rows":1}}
        ]"#,
    )
    .unwrap();
    let good_out = p("good.angst");
    let output = run(&[
        "apply",
        "--json",
        path_str(&source),
        path_str(&good_out),
        path_str(&good_ops),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["changes"]["operations"], 5);
    let doc = read_doc(&good_out);
    assert_eq!(doc.blocks.len(), 3);
    let angstrom_engine::Block::Table(table) = &doc.blocks[2] else {
        panic!("expected table");
    };
    assert_eq!(table.freeze.as_ref().map(|f| f.rows), Some(1));
    assert_eq!(table.rows[1][1].as_ref().unwrap().paragraphs[0].text, "9");

    // A failure part-way through reports the operation index and target and
    // writes nothing.
    let bad_ops = p("bad.json");
    fs::write(
        &bad_ops,
        r#"[
            {"op":"edit","id":"p1","text":"Should not persist"},
            {"op":"set-cell","table":"t1","row":9,"column":1,"text":"x"}
        ]"#,
    )
    .unwrap();
    let bad_out = p("bad.angst");
    let output = run(&[
        "apply",
        path_str(&source),
        path_str(&bad_out),
        path_str(&bad_ops),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("operation 2 of 2 (set-cell t1)"),
        "{stderr}"
    );
    assert!(stderr.contains("unknown table id 't1'"), "{stderr}");
    assert!(!bad_out.exists());

    // Operations can also arrive on stdin.
    let mut child = Command::new(env!("CARGO_BIN_EXE_angstrom"))
        .args(["apply", path_str(&source), path_str(&p("stdin.angst")), "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write as _;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"[{"op":"edit","id":"p1","text":"From stdin"}]"#)
        .unwrap();
    assert!(child.wait().unwrap().success());
    assert!(read_doc(&p("stdin.angst"))
        .to_json()
        .unwrap()
        .contains("From stdin"));
}

#[test]
fn per_command_help_and_json_errors_are_structured() {
    let dir = temp_dir("help");
    let p = |name: &str| dir.join(name);
    let grid_help = run(&["grid", "--help"]);
    assert!(grid_help.status.success());
    let text = String::from_utf8_lossy(&grid_help.stdout);
    assert!(text.contains("\"type\":\"freeze\""), "{text}");
    assert!(text.contains("\"type\":\"merge\""), "{text}");

    let outline_help = run(&["outline", "--help"]);
    assert!(outline_help.status.success());
    assert!(String::from_utf8_lossy(&outline_help.stdout).contains("angstrom outline"));

    // Usage errors exit 2; with --json they print a structured error on stdout.
    let bad = run(&["grid", "--json", "only-one-arg"]);
    assert_eq!(bad.status.code(), Some(2));
    let payload: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
    assert_eq!(payload["ok"], false);
    assert_eq!(payload["error"]["code"], "usage");

    // Content errors exit 1 and keep the message intact.
    let missing = run(&["read", "--json", path_str(&p("missing.angst"))]);
    assert_eq!(missing.status.code(), Some(1));
    let payload: serde_json::Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "error");
    assert!(payload["error"]["message"]
        .as_str()
        .unwrap()
        .contains("cannot read"));
}
