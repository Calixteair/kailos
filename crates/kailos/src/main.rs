//! `kailos`: the kailOS command-line interface. The commands live in
//! [`kailos::i18n::run`]; this binary only reads the real environment.

use std::io;
use std::process::ExitCode;

use kailos::i18n::run::{Env, run_os};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let code = run_os(
        &args,
        &Env::from_process(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    ExitCode::from(code)
}
