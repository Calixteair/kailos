//! `kailos-lab` binary. Commands are wired in [`kailos_lab::cli`].

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = kailos_lab::cli::run(&args);
    outcome.emit();
    ExitCode::from(outcome.exit_code())
}
