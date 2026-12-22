//! `kailos`: the kailOS command-line interface.
//!
//! Only `--version` exists for now; the other commands arrive with later lots.

use std::process::ExitCode;

/// Synopsis printed on any invocation other than `--version`.
const SYNOPSIS: &str = "kailos --version";

/// Exit code for a usage error.
const EXIT_USAGE: u8 = 2;

/// Returns the line printed by `--version`: the program name and its version.
pub fn version_line() -> String {
    format!("kailos {}", env!("CARGO_PKG_VERSION"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--version" || flag == "-V" => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{SYNOPSIS}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}
