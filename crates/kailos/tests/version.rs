//! CLI smoke tests for the `kailos` binary.

use std::io;
use std::process::{Command, Output};

fn kailos(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_kailos"))
        .args(args)
        .output()
}

// verifies: internal — CLI smoke test; packaged output is verified by SPEC-0003/AC-8
#[test]
fn version_flags_print_name_and_version() -> io::Result<()> {
    let expected = format!("kailos {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let out = kailos(&[flag])?;
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    }
    Ok(())
}

// verifies: internal — CLI smoke test; packaged output is verified by SPEC-0003/AC-8
#[test]
fn other_invocations_print_synopsis_and_exit_2() -> io::Result<()> {
    for args in [&[][..], &["--bogus"][..], &["--version", "x"][..]] {
        let out = kailos(args)?;
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert_eq!(String::from_utf8_lossy(&out.stderr), "kailos --version\n");
    }
    Ok(())
}
