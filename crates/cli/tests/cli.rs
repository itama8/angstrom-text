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

    // DNS rebinding and cross-site writes are refused.
    let raw = |head: &str, body: &str| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let request = format!(
            "{head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    };
    let rebound = raw(
        "PUT /api/doc HTTP/1.1\r\nHost: evil.example:80\r\n",
        doc_json,
    );
    assert!(rebound.starts_with("HTTP/1.1 403"), "{rebound}");
    let cross_site = raw(
        "PUT /api/doc HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\n",
        doc_json,
    );
    assert!(cross_site.starts_with("HTTP/1.1 403"), "{cross_site}");
    let same_origin = raw(
        "PUT /api/doc HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1\r\n",
        doc_json,
    );
    assert!(same_origin.starts_with("HTTP/1.1 200"), "{same_origin}");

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
        stderr.contains("role 'Kicker' is not styled by this template (rendered as 'Body', kept): 1 paragraph(s)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("role 'Assessment' is not styled by this template (rendered as 'Body', kept): 0 paragraph(s), 1 cell paragraph(s)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("page 'Wide' is not defined by this template (rendered on the default page, kept): 1 block(s)"),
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
    assert_eq!(outline_json["ok"], true);
    let table_entry = outline_json["blocks"]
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
    assert_eq!(table_json["ok"], true);
    assert_eq!(table_json["table"]["id"], "t1");
    assert_eq!(table_json["table"]["freeze"]["rows"], 1);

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

#[test]
fn replace_edits_a_range_and_keeps_marks_outside_it() {
    let dir = temp_dir("replace");
    let source = marked_document(&dir);
    let out = dir.join("out.angst");
    let output = run(&[
        "replace",
        "--json",
        path_str(&source),
        path_str(&out),
        "p1",
        "7",
        "12",
        "criteria",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let doc = read_doc_ok(&out);
    assert_eq!(doc.marks.len(), 1);
    assert_eq!((doc.marks[0].from.offset, doc.marks[0].to.offset), (0, 6));
    let json = doc.to_json().unwrap();
    assert!(json.contains("Design criteria"), "{json}");

    // Bad offsets are reported by the engine without writing output.
    let bad = run(&[
        "replace",
        path_str(&source),
        path_str(&dir.join("bad.angst")),
        "p1",
        "99",
        "100",
        "x",
    ]);
    assert!(!bad.status.success());
    assert!(!dir.join("bad.angst").exists());

    // The same range edit works inside a batch, and --strict refuses edits
    // that would drop marks.
    let ops = dir.join("ops.json");
    fs::write(
        &ops,
        r#"[{"op":"replace","id":"p1","from":7,"to":12,"text":"criteria"}]"#,
    )
    .unwrap();
    ok(&[
        "apply",
        path_str(&source),
        path_str(&dir.join("batch.angst")),
        path_str(&ops),
    ]);
    assert!(read_doc(&dir.join("batch.angst"))
        .to_json()
        .unwrap()
        .contains("Design criteria"));

    let drop_ops = dir.join("drop.json");
    fs::write(
        &drop_ops,
        r#"[{"op":"edit","id":"p1","text":"Totally rewritten"}]"#,
    )
    .unwrap();
    let refused = run(&[
        "apply",
        "--strict",
        "--json",
        path_str(&source),
        path_str(&dir.join("refused.angst")),
        path_str(&drop_ops),
    ]);
    assert_eq!(refused.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "refused");
    assert_eq!(payload["details"]["operation"], 1);
    assert_eq!(payload["details"]["target"], "p1");
    assert!(!dir.join("refused.angst").exists());

    // Standalone edit --strict also refuses a mark-dropping rewrite.
    let standalone = run(&[
        "edit",
        "--strict",
        path_str(&source),
        path_str(&dir.join("standalone.angst")),
        "p1",
        "Totally rewritten",
    ]);
    assert_eq!(standalone.status.code(), Some(3));
    assert!(!dir.join("standalone.angst").exists());
}

fn read_doc_ok(path: &Path) -> Document {
    read_doc(path)
}

#[test]
fn apply_strict_enforces_the_command_flag_and_validates_op_types() {
    let dir = temp_dir("apply-strict");
    let p = |name: &str| dir.join(name);
    fs::write(
        p("source.angst"),
        r#"{"version":2,"template":"Page { size: A4; }\nBody { font-size: 11pt; }\nAssessment { font-size: 12pt; }\n","blocks":[{"type":"paragraph","id":"p1","role":"Assessment","text":"Check pump duty."}],"marks":[]}"#,
    )
    .unwrap();
    let target =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/engineering-report.template");
    fs::write(
        p("ops.json"),
        r#"[{"op":"template","file":"target.template"}]"#,
    )
    .unwrap();
    // The template path in ops.json is relative to the working directory, so
    // run from the temp dir with a copied template.
    fs::copy(&target, p("target.template")).unwrap();

    let run_in_dir = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_angstrom"))
            .current_dir(&dir)
            .args(args)
            .output()
            .expect("run angstrom")
    };

    // Standalone template --strict refuses with exit 3.
    let standalone = run_in_dir(&[
        "template",
        "--strict",
        "source.angst",
        "rejected.angst",
        "target.template",
    ]);
    assert_eq!(standalone.status.code(), Some(3));
    assert!(!p("rejected.angst").exists());

    // apply --strict enforces strictness on the template operation too.
    let batch = run_in_dir(&[
        "apply",
        "--strict",
        "--json",
        "source.angst",
        "written.angst",
        "ops.json",
    ]);
    assert_eq!(batch.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&batch.stdout).unwrap();
    assert_eq!(payload["ok"], false);
    assert_eq!(payload["error"]["code"], "refused");
    let message = payload["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("operation 1 of 1 (template target.template):"),
        "{message}"
    );
    assert!(message.contains("--strict"), "{message}");
    assert_eq!(payload["details"]["operation"], 1);
    assert_eq!(payload["details"]["target"], "target.template");
    assert_eq!(
        payload["details"]["details"]["fallback_roles"][0]["from"],
        "Assessment"
    );
    assert!(!p("written.angst").exists());
    assert!(!String::from_utf8_lossy(&batch.stderr).contains("warning"));

    // A non-boolean per-op strict is rejected instead of silently allowing.
    fs::write(
        p("string-strict.json"),
        r#"[{"op":"template","file":"target.template","strict":"true"}]"#,
    )
    .unwrap();
    let bad = run_in_dir(&[
        "apply",
        "--json",
        "source.angst",
        "notwritten.angst",
        "string-strict.json",
    ]);
    assert_eq!(bad.status.code(), Some(1));
    let payload: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
    assert!(payload["error"]["message"]
        .as_str()
        .unwrap()
        .contains("'strict' must be true or false"));
    assert!(!p("notwritten.angst").exists());

    // A boolean per-op strict keeps the refusal code, index and target.
    fs::write(
        p("bool-strict.json"),
        r#"[{"op":"template","file":"target.template","strict":true}]"#,
    )
    .unwrap();
    let refused = run_in_dir(&[
        "apply",
        "--json",
        "source.angst",
        "still-not.angst",
        "bool-strict.json",
    ]);
    assert_eq!(refused.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "refused");
    assert_eq!(payload["details"]["operation"], 1);
    assert_eq!(payload["details"]["target"], "target.template");
    assert!(!p("still-not.angst").exists());
}

#[test]
fn apply_aliases_let_insertions_read_in_order() {
    let dir = temp_dir("aliases");
    let p = |name: &str| dir.join(name);
    ok(&["new", path_str(&p("a.angst"))]);
    fs::write(
        p("ops.json"),
        r#"[
            {"op":"edit","id":"p1","text":"Report"},
            {"op":"insert-paragraph","after":"p1","role":"Body","text":"First","as":"one"},
            {"op":"insert-paragraph","after":"$one","role":"Body","text":"Second","as":"two"},
            {"op":"insert-table","after":"$two","content":"A\tB\n1\t2\n","format":"tsv","as":"tbl"},
            {"op":"set-cell","table":"$tbl","row":2,"column":2,"text":"9"},
            {"op":"page","first":"$tbl","last":"$tbl","name":"Landscape"}
        ]"#,
    )
    .unwrap();
    let output = run(&[
        "apply",
        "--json",
        path_str(&p("a.angst")),
        path_str(&p("b.angst")),
        path_str(&p("ops.json")),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["changes"]["aliases"]["one"], "p2");
    assert_eq!(payload["changes"]["aliases"]["two"], "p3");
    assert_eq!(payload["changes"]["aliases"]["tbl"], "t1");
    let doc = read_doc(&p("b.angst"));
    let texts: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            angstrom_engine::Block::Paragraph(paragraph) => Some(paragraph.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["Report", "First", "Second"]);

    // Unknown aliases are a clear error and write nothing.
    fs::write(
        p("bad.json"),
        r#"[{"op":"insert-paragraph","after":"$nope","role":"Body","text":"x"}]"#,
    )
    .unwrap();
    let bad = run(&[
        "apply",
        path_str(&p("a.angst")),
        path_str(&p("c.angst")),
        path_str(&p("bad.json")),
    ]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown alias '$nope'"));
    assert!(!p("c.angst").exists());
}

#[test]
fn every_command_warns_on_a_divergent_word_view_and_strict_refuses() {
    let dir = temp_dir("divergent");
    let p = |name: &str| dir.join(name);
    ok(&["new", path_str(&p("a.angst"))]);
    ok(&[
        "edit",
        path_str(&p("a.angst")),
        path_str(&p("b.angst")),
        "p1",
        "Original phrase here",
    ]);
    ok(&[
        "export-angst",
        path_str(&p("b.angst")),
        path_str(&p("dual.angst")),
    ]);

    // Negative control: the untouched dual package produces no warnings.
    let clean = run(&[
        "insert-paragraph",
        "--json",
        path_str(&p("dual.angst")),
        path_str(&p("clean.angst")),
        "p1",
        "Body",
        "Reviewed.",
    ]);
    assert!(clean.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&clean.stdout).unwrap();
    assert_eq!(payload["warnings"].as_array().unwrap().len(), 0);

    let native = ok(&["read", path_str(&p("dual.angst"))]);
    let xml = "<w:document xmlns:w=\"w\"><w:body><w:p><w:r><w:t>Changed phrase here</w:t></w:r></w:p></w:body></w:document>";
    fs::write(
        p("changed.angst"),
        stored_zip(&[
            ("word/document.xml", xml.as_bytes()),
            ("angst/document.json", native.as_bytes()),
        ]),
    )
    .unwrap();

    // read --json reports the warning inside the envelope.
    let read = run(&["read", "--json", path_str(&p("changed.angst"))]);
    assert!(read.status.success());
    assert!(read.stderr.is_empty());
    let payload: serde_json::Value = serde_json::from_slice(&read.stdout).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["warnings"].as_array().unwrap().len(), 1);
    assert!(payload["document"]["blocks"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Original phrase here"));

    // Mutating commands surface the same warning in --json warnings.
    let insert = run(&[
        "insert-paragraph",
        "--json",
        path_str(&p("changed.angst")),
        path_str(&p("revised.angst")),
        "p1",
        "Body",
        "Reviewed.",
    ]);
    assert!(insert.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&insert.stdout).unwrap();
    assert_eq!(payload["warnings"].as_array().unwrap().len(), 1);
    assert!(payload["warnings"][0]
        .as_str()
        .unwrap()
        .contains("word/document.xml differs"));

    let edit = run(&[
        "edit",
        path_str(&p("changed.angst")),
        path_str(&p("edited.angst")),
        "p1",
        "Edited phrase here",
    ]);
    assert!(edit.status.success());
    assert!(String::from_utf8_lossy(&edit.stderr).contains("word/document.xml differs"));

    let export = run(&[
        "export-docx",
        path_str(&p("changed.angst")),
        path_str(&p("out.docx")),
    ]);
    assert!(export.status.success());
    assert!(String::from_utf8_lossy(&export.stderr).contains("word/document.xml differs"));

    // --strict stops before writing.
    let refused = run(&[
        "insert-paragraph",
        "--strict",
        "--json",
        path_str(&p("changed.angst")),
        path_str(&p("stopped.angst")),
        "p1",
        "Body",
        "Reviewed.",
    ]);
    assert_eq!(refused.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "refused");
    assert!(!p("stopped.angst").exists());
}

#[test]
fn unsupported_flags_are_rejected_and_version_reports_a_build_id() {
    let dir = temp_dir("flags");
    let p = |name: &str| dir.join(name);
    ok(&["new", path_str(&p("a.angst"))]);

    let strict_new = run(&["new", "--strict", path_str(&p("b.angst"))]);
    assert_eq!(strict_new.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&strict_new.stderr).contains("--strict is not supported by 'new'")
    );
    assert!(!p("b.angst").exists());

    let html_edit = run(&[
        "edit",
        "--html",
        path_str(&p("a.angst")),
        path_str(&p("c.angst")),
        "p1",
        "x",
    ]);
    assert_eq!(html_edit.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&html_edit.stderr).contains("--html/--tsv"));

    let both = run(&[
        "insert-table",
        "--html",
        "--tsv",
        path_str(&p("a.angst")),
        path_str(&p("d.angst")),
        "p1",
        "t.tsv",
    ]);
    assert_eq!(both.status.code(), Some(2));

    let version = ok(&["version"]);
    assert!(version.contains("build "), "{version}");
    let version_json: serde_json::Value =
        serde_json::from_str(&ok(&["version", "--json"])).unwrap();
    assert_eq!(version_json["ok"], true);
    assert_eq!(version_json["schema"], 2);
    assert!(version_json["build"].as_str().unwrap().len() >= 3);

    let bench: serde_json::Value = serde_json::from_str(&ok(&["bench", "--json", "20"])).unwrap();
    assert_eq!(bench["ok"], true);
    assert_eq!(bench["paragraphs"], 20);
    assert!(bench["avg_ms"].is_number());
}

#[test]
fn set_cell_moves_surviving_marks_and_strict_refuses_mark_loss() {
    let dir = temp_dir("cell-marks");
    let p = |name: &str| dir.join(name);
    ok(&["new", path_str(&p("a.angst"))]);
    fs::write(p("flow.tsv"), "Parameter\tValue\nFlow\t50 m3/d\n").unwrap();
    ok(&[
        "insert-table",
        path_str(&p("a.angst")),
        path_str(&p("b.angst")),
        "p1",
        path_str(&p("flow.tsv")),
    ]);
    let mut doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(p("b.angst")).unwrap()).unwrap();
    let cell_paragraph = &doc["blocks"][1]["rows"][1][0]["paragraphs"][0];
    assert_eq!(cell_paragraph["id"], "p4");
    assert_eq!(cell_paragraph["text"], "Flow");
    doc["marks"] = serde_json::json!([{
        "kind": "bold",
        "from": {"id": "p4", "offset": 0},
        "to": {"id": "p4", "offset": 4}
    }]);
    fs::write(p("marked.angst"), doc.to_string()).unwrap();

    // "Peak Flow": the bold word survives at offset 5 and the mark moves.
    let moved = run(&[
        "set-cell",
        "--strict",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("moved.angst")),
        "t1",
        "2",
        "1",
        "Peak Flow",
    ]);
    assert!(
        moved.status.success(),
        "{}",
        String::from_utf8_lossy(&moved.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&moved.stdout).unwrap();
    assert_eq!(payload["changes"]["marks_moved"], 1);
    assert_eq!(payload["changes"]["marks_dropped"], 0);
    assert_eq!(payload["warnings"].as_array().unwrap().len(), 0);
    let doc = read_doc(&p("moved.angst"));
    assert_eq!(doc.marks.len(), 1);
    assert_eq!((doc.marks[0].from.offset, doc.marks[0].to.offset), (5, 9));

    // "Peak flow": the mark would be lost, so --strict refuses and writes nothing.
    let refused = run(&[
        "set-cell",
        "--strict",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("refused.angst")),
        "t1",
        "2",
        "1",
        "Peak flow",
    ]);
    assert_eq!(refused.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "refused");
    assert!(payload["error"]["message"]
        .as_str()
        .unwrap()
        .contains("would drop 1 inline mark(s) anchored in 'p4'"));
    assert_eq!(payload["details"]["table"], "t1");
    assert_eq!(payload["details"]["dropped_mark_paragraph_ids"][0], "p4");
    assert!(!p("refused.angst").exists());

    // Without --strict the same write succeeds and reports the lost mark.
    let warned = run(&[
        "set-cell",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("warned.angst")),
        "t1",
        "2",
        "1",
        "Peak flow",
    ]);
    assert!(warned.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&warned.stdout).unwrap();
    assert_eq!(payload["changes"]["marks_dropped"], 1);
    let warnings = payload["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("p4"));
    assert!(read_doc(&p("warned.angst")).marks.is_empty());

    // Unchanged text is still a no-op that keeps the mark.
    let same = run(&[
        "set-cell",
        "--strict",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("same.angst")),
        "t1",
        "2",
        "1",
        "Flow",
    ]);
    assert!(same.status.success());
    assert_eq!(read_doc(&p("same.angst")).marks.len(), 1);

    // replace keeps the mark and the same paragraph.
    ok(&[
        "replace",
        "--strict",
        path_str(&p("marked.angst")),
        path_str(&p("kept.angst")),
        "p4",
        "0",
        "0",
        "Peak ",
    ]);
    let doc = read_doc(&p("kept.angst"));
    assert_eq!((doc.marks[0].from.offset, doc.marks[0].to.offset), (5, 9));

    // apply --strict enforces the same refusal with operation details.
    let ops = p("ops.json");
    fs::write(
        &ops,
        r#"[{"op":"set-cell","table":"t1","row":2,"column":1,"text":"Peak flow"}]"#,
    )
    .unwrap();
    let batch = run(&[
        "apply",
        "--strict",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("batch.angst")),
        path_str(&ops),
    ]);
    assert_eq!(batch.status.code(), Some(3));
    let payload: serde_json::Value = serde_json::from_slice(&batch.stdout).unwrap();
    assert_eq!(payload["error"]["code"], "refused");
    assert!(payload["error"]["message"]
        .as_str()
        .unwrap()
        .starts_with("operation 1 of 1 (set-cell t1):"));
    assert_eq!(payload["details"]["operation"], 1);
    assert_eq!(payload["details"]["target"], "t1");
    assert_eq!(payload["details"]["details"]["marks_dropped"], 1);
    assert!(!p("batch.angst").exists());

    // Non-strict apply reports the lost mark in warnings.
    let warned_batch = run(&[
        "apply",
        "--json",
        path_str(&p("marked.angst")),
        path_str(&p("batch-warned.angst")),
        path_str(&ops),
    ]);
    assert!(warned_batch.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&warned_batch.stdout).unwrap();
    assert!(payload["warnings"][0].as_str().unwrap().contains("p4"));
}

#[test]
fn set_cell_reports_removed_paragraphs_for_whole_cell_writes() {
    let dir = temp_dir("cell-paragraphs");
    let p = |name: &str| dir.join(name);
    ok(&["new", path_str(&p("a.angst"))]);
    fs::write(p("t.tsv"), "A\tB\n1\t2\n").unwrap();
    ok(&[
        "insert-table",
        path_str(&p("a.angst")),
        path_str(&p("b.angst")),
        "p1",
        path_str(&p("t.tsv")),
    ]);
    let mut doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(p("b.angst")).unwrap()).unwrap();
    let first_id = doc["blocks"][1]["rows"][1][0]["paragraphs"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    doc["blocks"][1]["rows"][1][0]["paragraphs"] = serde_json::json!([
        {"type": "paragraph", "id": first_id, "role": "Body", "text": "one"},
        {"type": "paragraph", "id": "cell-b", "role": "Body", "text": "two"},
        {"type": "paragraph", "id": "cell-c", "role": "Body", "text": "three"}
    ]);
    doc["marks"] = serde_json::json!([{
        "kind": "bold",
        "from": {"id": first_id, "offset": 0},
        "to": {"id": first_id, "offset": 3}
    }]);
    fs::write(p("multi.angst"), doc.to_string()).unwrap();

    // Whole-cell write: two paragraphs removed and one mark dropped, all reported.
    let whole = run(&[
        "set-cell",
        "--json",
        path_str(&p("multi.angst")),
        path_str(&p("whole.angst")),
        "t1",
        "2",
        "1",
        "Revised",
    ]);
    assert!(
        whole.status.success(),
        "{}",
        String::from_utf8_lossy(&whole.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&whole.stdout).unwrap();
    assert_eq!(payload["changes"]["paragraphs_before"], 3);
    assert_eq!(payload["changes"]["paragraphs_after"], 1);
    assert_eq!(payload["changes"]["paragraphs_removed"], 2);
    assert_eq!(
        payload["changes"]["removed_paragraph_ids"],
        serde_json::json!(["cell-b", "cell-c"])
    );
    assert_eq!(payload["changes"]["marks_dropped"], 1);
    assert_eq!(
        payload["changes"]["dropped_mark_paragraph_ids"],
        serde_json::json!([first_id])
    );
    let warnings = payload["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .contains("removed 2 paragraph(s) from the cell: cell-b, cell-c"));
    assert!(warnings[1].as_str().unwrap().contains(&first_id));

    // Human mode reports the removed paragraphs on stderr.
    let human = run(&[
        "set-cell",
        path_str(&p("multi.angst")),
        path_str(&p("human.angst")),
        "t1",
        "2",
        "1",
        "Revised",
    ]);
    assert!(human.status.success());
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains("removed 2 paragraph(s) from the cell: cell-b, cell-c"),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!("anchored in '{first_id}'")),
        "{stderr}"
    );

    // Multi-paragraph replacement keeps the other paragraphs and the mark.
    let kept = run(&[
        "set-cell",
        "--strict",
        "--json",
        path_str(&p("multi.angst")),
        path_str(&p("kept.angst")),
        "t1",
        "2",
        "1",
        "revised one\ntwo\nthree",
    ]);
    assert!(
        kept.status.success(),
        "{}",
        String::from_utf8_lossy(&kept.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&kept.stdout).unwrap();
    assert_eq!(payload["changes"]["paragraphs_removed"], 0);
    assert_eq!(payload["changes"]["marks_moved"], 1);
    let doc = read_doc(&p("kept.angst"));
    assert_eq!(doc.marks.len(), 1);
    assert_eq!((doc.marks[0].from.offset, doc.marks[0].to.offset), (8, 11));
}

#[test]
fn figures_insert_alone_and_in_a_batch() {
    let dir = temp_dir("figure");
    let p = |name: &str| dir.join(name);
    assert!(run(&["new", path_str(&p("a.angst"))]).status.success());
    fs::write(p("plan.svg"), "<svg width=\"200\" height=\"100\"/>").unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend([0, 0, 0, 200, 0, 0, 0, 100]);
    fs::write(p("plan.png"), png).unwrap();
    let insert = |output: &str, extra: &[&str]| {
        let (input, output, file) = (p("a.angst"), p(output), p("plan.svg"));
        let mut args = vec![
            "insert-figure",
            "--json",
            path_str(&input),
            path_str(&output),
            "p1",
        ];
        args.push(path_str(&file));
        args.extend(extra);
        run(&args)
    };
    let png = p("plan.png");
    let made = insert(
        "b.angst",
        &[
            "--png",
            path_str(&png),
            "--width",
            "80",
            "--alt",
            "Site plan",
        ],
    );
    assert!(made.status.success(), "{made:?}");
    let payload: serde_json::Value = serde_json::from_slice(&made.stdout).unwrap();
    assert_eq!(payload["changes"]["id"], "fig1");
    assert_eq!(
        insert("c.angst", &["--width", "wide"]).status.code(),
        Some(2)
    );
    assert_eq!(insert("c.angst", &["--width", "5"]).status.code(), Some(1));
    assert!(!p("c.angst").exists());

    // The outline names the picture without printing its data.
    let outline = run(&["outline", path_str(&p("b.angst"))]);
    let text = String::from_utf8_lossy(&outline.stdout).to_string();
    assert!(text.contains("fig1\tfigure svg\t-\t-\tSite plan"), "{text}");
    assert!(!text.contains("base64"));

    // The Word view of a dual-format file still matches its document.
    let both = p("both.angst");
    let saved = run(&["export-angst", path_str(&p("b.angst")), path_str(&both)]);
    assert!(saved.status.success(), "{saved:?}");
    let strict = run(&["read", "--strict", path_str(&both)]);
    assert!(strict.status.success(), "{strict:?}");

    let ops = serde_json::json!([
        {"op": "insert-figure", "after": "p1", "file": path_str(&p("plan.svg")), "as": "plan"},
        {"op": "insert-paragraph", "after": "$plan", "role": "Body", "text": "Below"},
    ]);
    fs::write(p("ops.json"), ops.to_string()).unwrap();
    let batch = run(&[
        "apply",
        path_str(&p("a.angst")),
        path_str(&p("d.angst")),
        path_str(&p("ops.json")),
    ]);
    assert!(batch.status.success(), "{batch:?}");
    let doc = read_doc(&p("d.angst"));
    assert!(matches!(&doc.blocks[1], angstrom_engine::Block::Figure(f) if f.id == "fig1"));
    assert_eq!(doc.blocks.len(), 3);
}
