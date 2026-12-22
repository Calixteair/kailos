//! `kailos-spec` binary: a thin wrapper around [`kailos_spec::run`].

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match kailos_spec::run(&args, &mut std::io::stdout().lock()) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("kailos-spec: {err}");
            ExitCode::from(2)
        }
    }
}
