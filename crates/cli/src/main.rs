//! Angstrom Text — single native binary.
//!
//! Planned subcommands: `new`, `read`, `numbers`, `edit`, `style`,
//! `style-block`, `page`, `insert-table`, `set-cell`, `template`, `bench`,
//! and `serve` (embeds the web editor + WASM, prints LAN URL + QR code).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("-h") | Some("--help") => print_help(),
        Some("version") | Some("--version") => {
            println!(
                "angstrom {} (.omakase v{})",
                env!("CARGO_PKG_VERSION"),
                angstrom_engine::DOCUMENT_VERSION
            );
        }
        Some(cmd) => {
            eprintln!("angstrom: '{cmd}' is not implemented yet (scaffold)");
            std::process::exit(2);
        }
    }
}

fn print_help() {
    println!("angstrom — sub-millisecond typesetting engine (scaffold)");
    println!();
    println!("Usage: angstrom <COMMAND>");
    println!();
    println!("Commands:");
    println!("  version   Print engine and schema versions");
    println!("  serve     [todo] Zero-install LAN editor (URL + QR in terminal)");
}
