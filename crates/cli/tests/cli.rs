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
