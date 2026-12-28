//! CLI smoke tests for the `kailos` binary and its usage text.

mod common;

use std::io;
use std::process::Command;

use common::{kailos, repo_locale};
use kailos::i18n::Lang;

// verifies: SPEC-0003/AC-8
#[test]
fn version_flags_print_name_and_version() -> io::Result<()> {
    let expected = format!("kailos {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let out = Command::new(env!("CARGO_BIN_EXE_kailos"))
            .arg(flag)
            .output()?;
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
        let in_process = kailos(&repo_locale(), Lang::En, &[flag]);
        assert_eq!((in_process.code, in_process.stdout), (0, expected.clone()));
    }
    Ok(())
}

// verifies: SPEC-0003/AC-8
// verifies: SPEC-0007/AC-3
#[test]
fn other_invocations_print_synopsis_and_exit_2() {
    for args in [&[][..], &["--bogus"][..], &["--version", "x"][..]] {
        let out = kailos(&repo_locale(), Lang::En, args);
        assert_eq!(out.code, 2);
        assert!(out.stdout.is_empty());
        assert!(
            out.stderr.starts_with("Usage: kailos --version\n"),
            "{}",
            out.stderr
        );
        assert!(out.stderr.contains("kailos msg <id>"), "{}", out.stderr);
    }
}

// verifies: SPEC-0007/AC-2
#[test]
fn synopsis_follows_the_language() {
    let out = kailos(&repo_locale(), Lang::Fr, &["--bogus"]);
    assert!(out.stderr.starts_with("Utilisation : kailos --version\n"));
}
