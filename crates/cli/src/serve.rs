//! Embedded static HTTP server + LAN URL/QR + optional shared document file.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{self, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use angstrom_engine::{Document, Template};

const INDEX_HTML: &str = include_str!("../../../web/index.html");
const STYLES_CSS: &str = include_str!("../../../web/styles.css");
const APP_JS: &str = include_str!("../../../web/app.js");
const WASM_JS: &str = include_str!("../../../web/pkg/angstrom_wasm.js");
const WASM_BIN: &[u8] = include_bytes!("../../../web/pkg/angstrom_wasm_bg.wasm");

use crate::workspace::Workspace;

use crate::fonts::{
    SANS_REGULAR, SANS_SEMIBOLD, SERIF_ITALIC, SERIF_REGULAR, SERIF_SEMIBOLD, SERIF_SEMIBOLD_ITALIC,
};

const TEMPLATES: [(&str, &str); 25] = [
    (
        "/templates/proposal.template",
        include_str!("../../../templates/proposal.template"),
    ),
    (
        "/templates/engineering-report.template",
        include_str!("../../../templates/engineering-report.template"),
    ),
    (
        "/templates/essay.template",
        include_str!("../../../templates/essay.template"),
    ),
    (
        "/templates/notes.template",
        include_str!("../../../templates/notes.template"),
    ),
    (
        "/templates/apa-paper.template",
        include_str!("../../../templates/apa-paper.template"),
    ),
    (
        "/templates/mla-paper.template",
        include_str!("../../../templates/mla-paper.template"),
    ),
    (
        "/templates/ieee-paper.template",
        include_str!("../../../templates/ieee-paper.template"),
    ),
    (
        "/templates/exam-paper.template",
        include_str!("../../../templates/exam-paper.template"),
    ),
    (
        "/templates/assignment.template",
        include_str!("../../../templates/assignment.template"),
    ),
    (
        "/templates/formal-letter.template",
        include_str!("../../../templates/formal-letter.template"),
    ),
    (
        "/templates/din-5008-letter.template",
        include_str!("../../../templates/din-5008-letter.template"),
    ),
    (
        "/templates/memo.template",
        include_str!("../../../templates/memo.template"),
    ),
    (
        "/templates/software-doc.template",
        include_str!("../../../templates/software-doc.template"),
    ),
    (
        "/templates/resume.template",
        include_str!("../../../templates/resume.template"),
    ),
    (
        "/templates/meeting-minutes.template",
        include_str!("../../../templates/meeting-minutes.template"),
    ),
    (
        "/templates/invoice.template",
        include_str!("../../../templates/invoice.template"),
    ),
    (
        "/templates/press-release.template",
        include_str!("../../../templates/press-release.template"),
    ),
    (
        "/templates/sop.template",
        include_str!("../../../templates/sop.template"),
    ),
    (
        "/templates/lab-report.template",
        include_str!("../../../templates/lab-report.template"),
    ),
    (
        "/templates/thesis-chapter.template",
        include_str!("../../../templates/thesis-chapter.template"),
    ),
    (
        "/templates/policy-brief.template",
        include_str!("../../../templates/policy-brief.template"),
    ),
    (
        "/templates/grant-application.template",
        include_str!("../../../templates/grant-application.template"),
    ),
    (
        "/templates/recipe.template",
        include_str!("../../../templates/recipe.template"),
    ),
    (
        "/templates/planner.template",
        include_str!("../../../templates/planner.template"),
    ),
    (
        "/templates/newsletter.template",
        include_str!("../../../templates/newsletter.template"),
    ),
];

struct ServerState {
    file: Option<PathBuf>,
    file_guard: Mutex<()>,
    workspace: Option<Workspace>,
    /// LAN address without the access key, e.g. `http://192.168.1.4:3000/`.
    lan_url: Option<String>,
    qr_svg: Option<String>,
    /// Per-run secret other devices must present (link/QR, then a cookie).
    access_key: String,
    /// Host name given with `--host`, accepted in the Host header.
    bound_host: String,
}

/// Request-handling threads; extra connections wait in a bounded queue.
const WORKERS: usize = 16;
/// Connections allowed to wait for a worker before new ones get a 503.
const QUEUE: usize = 64;
/// Total time a client gets to send its request headers and body.
const REQUEST_DEADLINE: Duration = Duration::from_secs(15);
const KEY_COOKIE: &str = "angstrom_key";

fn static_file(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        "/styles.css" => ("text/css; charset=utf-8", STYLES_CSS.as_bytes()),
        "/starter.json" => (
            "application/json",
            include_bytes!("../../../web/starter.json"),
        ),
        "/app.js" => ("text/javascript; charset=utf-8", APP_JS.as_bytes()),
        "/pkg/angstrom_wasm.js" => ("text/javascript; charset=utf-8", WASM_JS.as_bytes()),
        "/pkg/angstrom_wasm_bg.wasm" => ("application/wasm", WASM_BIN),
        "/fonts/SourceSerif4-Regular.ttf" => ("font/ttf", SERIF_REGULAR),
        "/fonts/SourceSerif4-It.ttf" => ("font/ttf", SERIF_ITALIC),
        "/fonts/SourceSerif4-Semibold.ttf" => ("font/ttf", SERIF_SEMIBOLD),
        "/fonts/SourceSerif4-SemiboldIt.ttf" => ("font/ttf", SERIF_SEMIBOLD_ITALIC),
        "/fonts/SourceSans3-Regular.ttf" => ("font/ttf", SANS_REGULAR),
        "/fonts/SourceSans3-Semibold.ttf" => ("font/ttf", SANS_SEMIBOLD),
        _ if TEMPLATES.iter().any(|(route, _)| *route == path) => {
            let (_, source) = TEMPLATES
                .iter()
                .find(|(route, _)| *route == path)
                .expect("matched above");
            ("text/plain; charset=utf-8", source.as_bytes())
        }
        _ => return None,
    })
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn escape_json(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn validate_document_json(source: &str) -> Result<(), String> {
    let doc = Document::from_json(source).map_err(|err| err.to_string())?;
    let template = Template::parse(&doc.template).map_err(|err| err.to_string())?;
    doc.validate(&template).map_err(|err| err.to_string())
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write_response_headers(stream, status, content_type, body, "")
}

fn write_response_headers(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    headers: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        303 => "See Other",
        403 => "Forbidden",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{headers}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    if !body.is_empty() {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn file_tag(content: Option<&[u8]>) -> String {
    let mut hash = DefaultHasher::new();
    content.hash(&mut hash);
    format!("\"{:016x}\"", hash.finish())
}

fn header<'a>(header_text: &'a str, name: &str) -> Option<&'a str> {
    header_text
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .find_map(|(key, value)| key.trim().eq_ignore_ascii_case(name).then(|| value.trim()))
}

/// Host name part of a Host header or URL authority (`[::1]:3000` → `::1`).
fn authority_host(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    }
}

/// DNS-rebinding guard: a page on another site can only reach this server
/// under its own domain name, so the Host header must name an IP address,
/// `localhost`, or the host the server was started with.
fn host_allowed(host_header: Option<&str>, bound_host: &str) -> bool {
    let Some(authority) = host_header.filter(|value| !value.is_empty()) else {
        return false;
    };
    let host = authority_host(authority);
    host.parse::<IpAddr>().is_ok()
        || host.eq_ignore_ascii_case("localhost")
        || host.eq_ignore_ascii_case(bound_host)
}

/// Cross-site guard: when the browser says where a request came from, it
/// must be this same origin.
fn origin_allowed(origin: Option<&str>, host_header: Option<&str>) -> bool {
    match origin {
        None => true,
        Some(origin) => {
            let authority = origin
                .strip_prefix("http://")
                .or_else(|| origin.strip_prefix("https://"));
            matches!((authority, host_header), (Some(a), Some(h)) if a.eq_ignore_ascii_case(h))
        }
    }
}

fn keys_match(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

fn query_key(target: &str) -> Option<&str> {
    target
        .split_once('?')?
        .1
        .split('&')
        .find_map(|pair| pair.strip_prefix("key="))
}

fn cookie_key(header_text: &str) -> Option<&str> {
    header_text
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("cookie"))
        .flat_map(|(_, value)| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(KEY_COOKIE)?.strip_prefix('='))
}

/// The request target with any `key=` parameter removed.
fn without_key(target: &str) -> String {
    let Some((path, query)) = target.split_once('?') else {
        return target.to_string();
    };
    let rest: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("key="))
        .collect();
    if rest.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", rest.join("&"))
    }
}

/// 128-bit hex key; the OS random source where there is one, otherwise
/// std's randomly keyed SipHash.
fn random_key() -> String {
    let mut bytes = [0u8; 16];
    let from_os = fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .is_ok();
    if !from_os {
        use std::hash::BuildHasher;
        let state = std::collections::hash_map::RandomState::new();
        for (index, chunk) in bytes.chunks_mut(8).enumerate() {
            let word = state.hash_one((index, std::time::SystemTime::now()));
            chunk.copy_from_slice(&word.to_le_bytes());
        }
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_loopback(stream: &TcpStream) -> bool {
    stream.peer_addr().is_ok_and(|address| match address.ip() {
        IpAddr::V6(ip) => ip.to_canonical().is_loopback(),
        ip => ip.is_loopback(),
    })
}

const LOCKED_PAGE: &[u8] = b"<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Angstrom Text</title><p style=\"font:16px system-ui;margin:2em\">This Angstrom Text server needs its access link. Scan the QR code or open the LAN link shown where the server is running.</p>";

fn handle_connection(mut stream: TcpStream, state: &ServerState) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let started = Instant::now();
    let mut buffer = Vec::new();
    let mut temp = [0u8; 8192];
    let header_end = loop {
        let read = stream.read(&mut temp)?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&temp[..read]);
        if let Some(position) = find_bytes(&buffer, b"\r\n\r\n") {
            break position + 4;
        }
        if buffer.len() > 128 * 1024 {
            return write_response(&mut stream, 413, "text/plain", b"request too large");
        }
        if started.elapsed() > REQUEST_DEADLINE {
            return Ok(());
        }
    };

    let header_text = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = header_text.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");
    let content_length = lines
        .filter_map(|line| line.split_once(':'))
        .find_map(|(key, value)| {
            key.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    if content_length > 64 * 1024 * 1024 {
        return write_response(&mut stream, 413, "text/plain", b"request too large");
    }
    let mut body = buffer[header_end..].to_vec();
    if body.len() > content_length {
        body.truncate(content_length);
    }
    while body.len() < content_length {
        let read = stream.read(&mut temp)?;
        if read == 0 {
            break;
        }
        let remaining = content_length - body.len();
        let take = read.min(remaining);
        body.extend_from_slice(&temp[..take]);
        if started.elapsed() > REQUEST_DEADLINE {
            return Ok(());
        }
    }

    let host = header(&header_text, "host");
    if !host_allowed(host, &state.bound_host)
        || !origin_allowed(header(&header_text, "origin"), host)
    {
        return write_response(&mut stream, 403, "text/plain", b"forbidden host or origin");
    }
    // Other devices on the network must present the per-run access key:
    // once through the LAN link or QR code, which turns it into a cookie.
    if !is_loopback(&stream) {
        let from_link = query_key(target).filter(|key| keys_match(key, &state.access_key));
        if method == "GET" && from_link.is_some() {
            let headers = format!(
                "Location: {}\r\nSet-Cookie: {KEY_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000\r\n",
                without_key(target),
                state.access_key
            );
            return write_response_headers(&mut stream, 303, "text/plain", b"", &headers);
        }
        if !cookie_key(&header_text).is_some_and(|key| keys_match(key, &state.access_key)) {
            return if path.starts_with("/api/") {
                write_response(
                    &mut stream,
                    403,
                    "application/json",
                    br#"{"error":"access key required"}"#,
                )
            } else {
                write_response(&mut stream, 403, "text/html; charset=utf-8", LOCKED_PAGE)
            };
        }
    }

    if path == "/api/workspace" || path.starts_with("/api/workspace/") {
        let (status, data) = match &state.workspace {
            Some(workspace) => workspace.handle(method, path, &body),
            None => (404, serde_json::json!({"error":"No shared workspace"})),
        };
        return write_response(
            &mut stream,
            status,
            "application/json",
            data.to_string().as_bytes(),
        );
    }

    match (method, path) {
        ("GET", "/api/health") => {
            write_response(&mut stream, 200, "application/json", br#"{"ok":true}"#)
        }
        ("GET", "/api/network") => {
            let link = state.lan_url.as_ref().map(|url| {
                let url = format!("{url}?key={}", state.access_key);
                target
                    .split_once("?doc=")
                    .map(|(_, id)| id)
                    .filter(|id| state.workspace.is_some() && crate::workspace::valid_id(id))
                    .map_or_else(|| url.clone(), |id| format!("{url}&doc={id}"))
            });
            let qr = if target.contains("?doc=") {
                link.as_deref().and_then(qr_svg)
            } else {
                state.qr_svg.clone()
            };
            let body = match (link.as_ref(), qr.as_ref()) {
                (Some(url), Some(qr)) => format!(
                    r#"{{"url":"{}","qr":"{}"}}"#,
                    escape_json(url),
                    escape_json(qr)
                ),
                _ => r#"{"url":"","qr":""}"#.to_string(),
            };
            write_response(&mut stream, 200, "application/json", body.as_bytes())
        }
        ("GET" | "PUT", "/api/doc") => {
            let Some(file) = &state.file else {
                return if method == "GET" {
                    write_response(&mut stream, 204, "application/json", b"")
                } else {
                    write_response(
                        &mut stream,
                        400,
                        "application/json",
                        br#"{"error":"start serve with --file to save a document"}"#,
                    )
                };
            };
            let _guard = state
                .file_guard
                .lock()
                .map_err(|_| std::io::Error::other("file save lock failed"))?;
            let previous = match fs::read(file) {
                Ok(bytes) => Some(bytes),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
                Err(_) => {
                    return write_response(
                        &mut stream,
                        500,
                        "application/json",
                        br#"{"error":"could not read the shared file"}"#,
                    )
                }
            };
            let etag = file_tag(previous.as_deref());
            let headers = format!("X-Angstrom-File: 1\r\nETag: {etag}\r\n");
            // A dual-format .angst file (a Word package with the native JSON
            // inside) is served as its native JSON; saves keep the file dual.
            let dual = previous
                .as_deref()
                .is_some_and(|bytes| bytes.starts_with(&[0x50, 0x4B, 0x03, 0x04]));
            if method == "GET" {
                let served = match previous.as_deref() {
                    Some(bytes) => match angstrom_engine::read_angst(bytes) {
                        Ok(native) => native.into_bytes(),
                        Err(err) => {
                            let message = serde_json::json!({"error":err.to_string()}).to_string();
                            return write_response(
                                &mut stream,
                                500,
                                "application/json",
                                message.as_bytes(),
                            );
                        }
                    },
                    None => Vec::new(),
                };
                return write_response_headers(
                    &mut stream,
                    if previous.is_some() { 200 } else { 204 },
                    "application/json",
                    &served,
                    &headers,
                );
            }
            if let Some(expected) = header_text
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find_map(|(key, value)| key.eq_ignore_ascii_case("If-Match").then(|| value.trim()))
            {
                if expected != etag && previous.as_deref() != Some(body.as_slice()) {
                    return write_response(
                        &mut stream,
                        409,
                        "application/json",
                        br#"{"error":"a newer version already exists"}"#,
                    );
                }
            }
            let text = String::from_utf8_lossy(&body);
            if let Err(message) = validate_document_json(&text) {
                let message = serde_json::json!({"error":message}).to_string();
                return write_response(&mut stream, 400, "application/json", message.as_bytes());
            }
            let stored = if dual {
                match angstrom_engine::export_angst(&text, &crate::fonts::docx_faces()) {
                    Ok(export) => export.bytes,
                    Err(err) => {
                        let message = serde_json::json!({"error":err.to_string()}).to_string();
                        return write_response(
                            &mut stream,
                            500,
                            "application/json",
                            message.as_bytes(),
                        );
                    }
                }
            } else {
                body.clone()
            };
            if let Err(err) = crate::workspace::atomic_write(file, &stored) {
                let message = serde_json::json!({"error":err.to_string()}).to_string();
                return write_response(&mut stream, 500, "application/json", message.as_bytes());
            }
            write_response_headers(
                &mut stream,
                200,
                "application/json",
                br#"{"ok":true}"#,
                &format!("ETag: {}\r\n", file_tag(Some(&stored))),
            )
        }
        ("GET", _) => {
            if let Some((content_type, bytes)) = static_file(path) {
                write_response(&mut stream, 200, content_type, bytes)
            } else if path == "/favicon.ico" {
                write_response(&mut stream, 204, "image/x-icon", b"")
            } else {
                write_response(&mut stream, 404, "text/plain; charset=utf-8", b"not found")
            }
        }
        _ => write_response(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            b"method not allowed",
        ),
    }
}

fn lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip().to_string();
    if ip == "0.0.0.0" {
        None
    } else {
        Some(ip)
    }
}

pub fn launch(args: &[String]) -> Result<(), String> {
    if args == ["--help"] || args == ["-h"] {
        println!("Usage: angstrom launch [--no-open] [--port N]");
        println!("Opens the shared Angstrom Text folder in your home directory. Use on trusted Wi-Fi only.");
        return Ok(());
    }
    let mut options = Vec::new();
    let mut port_set = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--no-open" => options.push(arg.clone()),
            "--port" if !port_set => {
                options.push(arg.clone());
                options.push(args.next().ok_or("--port needs a value")?.clone());
                port_set = true;
            }
            _ => {
                return Err(format!(
                    "unknown launch option '{arg}' (see angstrom launch --help)"
                ))
            }
        }
    }
    if !port_set {
        options.extend(["--port".into(), DEFAULT_PORT.to_string()]);
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or("Could not find your home folder")?;
    run_server(&options, Some(home.join("Angstrom Text")))
}

pub fn serve(args: &[String]) -> Result<(), String> {
    run_server(args, None)
}

fn run_server(args: &[String], launch_path: Option<PathBuf>) -> Result<(), String> {
    let mut host = "0.0.0.0".to_string();
    let mut port: Option<u16> = None;
    let mut file: Option<PathBuf> = None;
    let guided = launch_path.is_some();
    let mut workspace_path = launch_path;
    let mut open = true;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--port" => {
                index += 1;
                let value = args.get(index).ok_or("--port needs a value")?;
                port = Some(
                    value
                        .parse::<u16>()
                        .map_err(|_| format!("invalid port '{value}'"))?,
                );
            }
            "--no-open" => open = false,
            "--host" => {
                index += 1;
                host = args.get(index).cloned().ok_or("--host needs a value")?;
            }
            "--workspace" => {
                index += 1;
                workspace_path = Some(PathBuf::from(
                    args.get(index).ok_or("--workspace needs a directory")?,
                ));
            }
            "--file" => {
                index += 1;
                file = Some(PathBuf::from(args.get(index).ok_or("--file needs a path")?));
            }
            "-h" | "--help" => {
                println!(
                    "Usage: angstrom serve [--port 3000] [--host 0.0.0.0] [--workspace DIRECTORY | --file report.angst] [--no-open]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown serve option '{other}'")),
        }
        index += 1;
    }

    if file.is_some() && workspace_path.is_some() {
        return Err("Use --workspace or --file, not both".into());
    }
    let listener = bind(&host, port)?;
    let workspace = workspace_path
        .as_ref()
        .map(|path| Workspace::open(path.clone()))
        .transpose()
        .map_err(|err| format!("Cannot open workspace: {err}"))?;
    if guided {
        if let Some(workspace) = &workspace {
            workspace.seed_sample(
                TEMPLATES
                    .iter()
                    .find(|(route, _)| *route == "/templates/proposal.template")
                    .map(|(_, source)| *source)
                    .expect("proposal template is embedded"),
            )?;
        }
        println!("Keep this window open while you write. Only use on a trusted network.");
    }
    let actual_port = listener
        .local_addr()
        .map(|address| address.port())
        .unwrap_or(port.unwrap_or(DEFAULT_PORT));
    let lan_host = if host == "0.0.0.0" || host == "::" {
        lan_ip()
    } else if host == "127.0.0.1" || host == "localhost" {
        None
    } else {
        Some(host.clone())
    };
    let lan_url = lan_host.map(|ip| format!("http://{ip}:{actual_port}/"));
    let access_key = random_key();
    let lan_link = lan_url
        .as_ref()
        .map(|url| format!("{url}?key={access_key}"));
    let qr_svg = lan_link.as_deref().and_then(qr_svg);
    let state = Arc::new(ServerState {
        file,
        file_guard: Mutex::new(()),
        workspace,
        lan_url,
        qr_svg,
        access_key,
        bound_host: host.clone(),
    });

    let local_url = format!("http://127.0.0.1:{actual_port}/");
    println!("Angstrom Text server");
    println!("  Local:  {local_url}");
    if let Some(url) = &lan_link {
        println!("  LAN:    {url}");
        println!("  Scan the QR code with a phone on the same network:");
        let_ok_qr(url);
    }
    if let Some(path) = workspace_path {
        println!("  Shared workspace: {}", path.display());
    }
    if let Some(file) = &state.file {
        println!("  Shared document file: {}", file.display());
    }
    if open && !open_browser(&local_url) {
        println!("  Open {local_url} in your browser.");
    }
    println!("  Press Ctrl+C to stop.");

    // A fixed pool of workers behind a bounded queue: a flood of
    // connections waits or is turned away with 503 instead of spawning
    // a thread each.
    let (sender, receiver) = mpsc::sync_channel::<TcpStream>(QUEUE);
    let receiver = Arc::new(Mutex::new(receiver));
    for _ in 0..WORKERS {
        let receiver = Arc::clone(&receiver);
        let state = Arc::clone(&state);
        thread::spawn(move || loop {
            let next = match receiver.lock() {
                Ok(queue) => queue.recv(),
                Err(_) => return,
            };
            match next {
                Ok(stream) => {
                    let _ = handle_connection(stream, &state);
                }
                Err(_) => return,
            }
        });
    }
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => match sender.try_send(stream) {
                Ok(()) => {}
                Err(TrySendError::Full(mut stream)) => {
                    stream.set_write_timeout(Some(Duration::from_secs(1))).ok();
                    let _ = write_response(&mut stream, 503, "text/plain", b"server busy");
                }
                Err(TrySendError::Disconnected(_)) => break,
            },
            Err(err) => eprintln!("connection error: {err}"),
        }
    }
    Ok(())
}

const DEFAULT_PORT: u16 = 3000;

/// Binds the requested port, or, when none was given, the first free port
/// from 3000 up, so a busy 3000 never stops the editor from starting.
fn bind(host: &str, port: Option<u16>) -> Result<TcpListener, String> {
    if let Some(port) = port {
        return TcpListener::bind((host, port))
            .map_err(|err| format!("cannot bind {host}:{port}: {err}"));
    }
    let mut last_error = None;
    for candidate in DEFAULT_PORT..DEFAULT_PORT + 20 {
        match TcpListener::bind((host, candidate)) {
            Ok(listener) => return Ok(listener),
            Err(err) => last_error = Some(err),
        }
    }
    let err = last_error.map(|err| err.to_string()).unwrap_or_default();
    Err(format!(
        "cannot bind {host}:{DEFAULT_PORT}-{}: {err}",
        DEFAULT_PORT + 19
    ))
}

/// Opens the URL in the default browser without waiting for it; returns
/// false when no opener could be started (e.g. a headless machine).
fn open_browser(url: &str) -> bool {
    use std::process::{Command, Stdio};
    let mut command = if cfg!(target_os = "macos") {
        let mut command = Command::new("open");
        command.arg(url);
        command
    } else if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg(url);
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

fn qr_svg(url: &str) -> Option<String> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let width = code.width();
    let quiet = 4;
    let size = width + quiet * 2;
    let colors = code.to_colors();
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if colors[y * width + x] == qrcode::Color::Dark {
                use std::fmt::Write as _;
                let _ = write!(path, "M{},{}h1v1h-1z", x + quiet, y + quiet);
            }
        }
    }
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" shape-rendering="crispEdges" role="img" aria-label="QR code"><rect width="{size}" height="{size}" fill="#fff"/><path d="{path}" fill="#000"/></svg>"##
    ))
}

fn let_ok_qr(url: &str) -> bool {
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => {
            let image = code
                .render::<qrcode::render::unicode::Dense1x2>()
                .quiet_zone(true)
                .build();
            println!("{image}");
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_header_must_name_an_address_or_the_bound_host() {
        for ok in [
            "127.0.0.1:3000",
            "localhost:3000",
            "[::1]:3000",
            "192.168.1.4",
            "Studio.lan:3000",
        ] {
            assert!(host_allowed(Some(ok), "studio.lan"), "{ok}");
        }
        for bad in [
            "evil.example",
            "evil.example:3000",
            "localhost.evil.example",
            "",
        ] {
            assert!(!host_allowed(Some(bad), "0.0.0.0"), "{bad}");
        }
        assert!(!host_allowed(None, "0.0.0.0"));
    }

    #[test]
    fn origin_must_match_host_when_present() {
        let host = Some("192.168.1.4:3000");
        assert!(origin_allowed(None, host));
        assert!(origin_allowed(Some("http://192.168.1.4:3000"), host));
        assert!(!origin_allowed(Some("http://evil.example"), host));
        assert!(!origin_allowed(Some("null"), host));
    }

    #[test]
    fn access_key_is_read_from_link_and_cookie_and_stripped() {
        assert_eq!(query_key("/?doc=a1&key=abc"), Some("abc"));
        assert_eq!(query_key("/?doc=a1"), None);
        assert_eq!(without_key("/?key=abc&doc=a1"), "/?doc=a1");
        assert_eq!(without_key("/?key=abc"), "/");
        let headers = "GET / HTTP/1.1\r\nCookie: theme=dark; angstrom_key=abc\r\n\r\n";
        assert_eq!(cookie_key(headers), Some("abc"));
        assert!(keys_match("abc", "abc"));
        assert!(!keys_match("abd", "abc"));
        assert!(!keys_match("ab", "abc"));
        let key = random_key();
        assert_eq!(key.len(), 32);
        assert_ne!(key, random_key());
    }
}
