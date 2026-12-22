//! Command line parsing (hand written: no dependency).

use std::path::PathBuf;

use crate::check;
use crate::error::{Error, Result};

/// Usage text, printed for `--help` and on usage errors.
pub const USAGE: &str = "\
usage: kailos-spec [--root <dir>] <command>

commands:
  check [--base <rev>] [--pr <event.json>] [--strict]
                         repository rules: specs, EARS criteria, verification rows,
                         test citations, ADRs, principle IDs. With --base: also the
                         diff rules (drift, principles) against the merge base of
                         <rev> and HEAD. With --pr (needs --base): also the pull
                         request rules (Spec: field, approval label). Without
                         --strict, drift is only a warning.
  matrix [--check]       regenerate docs/traceability.md; --check fails if it differs
  metrics --data <dir>   write docs/process/metrics.md from <dir>/pulls.json
  new <slug>             create the next specs/NNNN-<slug>/ from specs/_template/

options:
  --root <dir>           repository root (default: git top level of the current directory)
  -h, --help             print this text

exit codes: 0 clean, 1 findings, 2 usage or I/O error";

/// A parsed command.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `check`.
    Check(check::Options),
    /// `matrix [--check]`.
    Matrix {
        /// Compare instead of writing.
        check: bool,
    },
    /// `metrics --data <dir>`.
    Metrics {
        /// Directory holding `pulls.json`.
        data: PathBuf,
    },
    /// `new <slug>`.
    New {
        /// Slug of the new spec.
        slug: String,
    },
    /// `--help`.
    Help,
}

/// Parsed command line.
#[derive(Debug, PartialEq, Eq)]
pub struct Cli {
    /// `--root`, if given.
    pub root: Option<PathBuf>,
    /// The command.
    pub command: Command,
}

fn usage(msg: impl std::fmt::Display) -> Error {
    Error::Usage(format!("{msg}\n{USAGE}"))
}

/// Options that belong to one command, collected before the command is known.
#[derive(Default)]
struct Extras {
    base: Option<String>,
    pr: Option<PathBuf>,
    strict: bool,
    data: Option<PathBuf>,
}

/// The value after an option.
fn value<'a>(
    iter: &mut impl Iterator<Item = &'a str>,
    option: &str,
    what: &str,
) -> Result<&'a str> {
    iter.next()
        .ok_or_else(|| usage(format!("{option} needs {what}")))
}

/// Parse the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Cli> {
    let mut root = None;
    let mut extras = Extras::default();
    let mut rest: Vec<&str> = Vec::new();
    let mut iter = args.iter().map(String::as_str);
    while let Some(arg) = iter.next() {
        match arg {
            "--root" => root = Some(PathBuf::from(value(&mut iter, arg, "a directory")?)),
            "--base" => extras.base = Some(value(&mut iter, arg, "a revision")?.to_owned()),
            "--pr" => extras.pr = Some(PathBuf::from(value(&mut iter, arg, "an event file")?)),
            "--data" => extras.data = Some(PathBuf::from(value(&mut iter, arg, "a directory")?)),
            "--strict" => extras.strict = true,
            "-h" | "--help" => {
                return Ok(Cli {
                    root,
                    command: Command::Help,
                });
            }
            other => rest.push(other),
        }
    }
    let command = parse_command(&rest, extras)?;
    Ok(Cli { root, command })
}

/// Options that `command` does not take are usage errors, never ignored.
fn reject_extras(command: &str, extras: &Extras, allowed: &[&str]) -> Result<()> {
    let given = [
        ("--base", extras.base.is_some()),
        ("--pr", extras.pr.is_some()),
        ("--strict", extras.strict),
        ("--data", extras.data.is_some()),
    ];
    match given
        .iter()
        .find(|(name, set)| *set && !allowed.contains(name))
    {
        Some((name, _)) => Err(usage(format!("{name} is not an option of `{command}`"))),
        None => Ok(()),
    }
}

fn check_command(extras: Extras) -> Result<Command> {
    reject_extras("check", &extras, &["--base", "--pr", "--strict"])?;
    if extras.base.is_none() && (extras.pr.is_some() || extras.strict) {
        return Err(usage("--pr and --strict need --base <rev>"));
    }
    Ok(Command::Check(check::Options {
        base: extras.base,
        pr: extras.pr,
        strict: extras.strict,
    }))
}

fn parse_command(rest: &[&str], extras: Extras) -> Result<Command> {
    match rest {
        ["check"] => check_command(extras),
        ["metrics"] => {
            reject_extras("metrics", &extras, &["--data"])?;
            let data = extras
                .data
                .ok_or_else(|| usage("metrics needs --data <dir>"))?;
            Ok(Command::Metrics { data })
        }
        ["matrix"] => {
            reject_extras("matrix", &extras, &[]).map(|()| Command::Matrix { check: false })
        }
        ["matrix", "--check"] => {
            reject_extras("matrix", &extras, &[]).map(|()| Command::Matrix { check: true })
        }
        ["new", slug] if !slug.starts_with('-') => {
            reject_extras("new", &extras, &[])?;
            Ok(Command::New {
                slug: (*slug).to_owned(),
            })
        }
        [] => Err(usage("missing command")),
        _ => Err(usage(format!(
            "unknown command or arguments: `{}`",
            rest.join(" ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    // verifies: internal — command line plumbing; behaviour is covered by the integration tests
    #[test]
    fn parses_commands_and_root() {
        let cli = parse(&args(&["--root", "/x", "matrix", "--check"])).unwrap();
        assert_eq!(cli.root, Some(PathBuf::from("/x")));
        assert_eq!(cli.command, Command::Matrix { check: true });
        assert_eq!(
            parse(&args(&["new", "a-b"])).unwrap().command,
            Command::New { slug: "a-b".into() }
        );
    }

    // verifies: internal — command line plumbing; behaviour is covered by the integration tests
    #[test]
    fn check_and_metrics_options() {
        let cli = parse(&args(&[
            "check",
            "--base",
            "origin/main",
            "--pr",
            "e.json",
            "--strict",
        ]))
        .unwrap();
        assert_eq!(
            cli.command,
            Command::Check(check::Options {
                base: Some("origin/main".into()),
                pr: Some(PathBuf::from("e.json")),
                strict: true,
            })
        );
        assert_eq!(
            parse(&args(&["metrics", "--data", "d"])).unwrap().command,
            Command::Metrics {
                data: PathBuf::from("d")
            }
        );
    }

    // verifies: internal — command line plumbing; behaviour is covered by the integration tests
    #[test]
    fn bad_usage_is_an_error() {
        for bad in [
            &[][..],
            &["nope"],
            &["new"],
            &["new", "a", "b"],
            &["--root"],
            &["check", "--base"],
            &["check", "--pr", "e.json"],
            &["check", "--strict"],
            &["check", "--data", "d"],
            &["metrics"],
            &["metrics", "--base", "x", "--data", "d"],
            &["matrix", "--strict", "--base", "x"],
        ] {
            assert!(matches!(parse(&args(bad)), Err(Error::Usage(_))), "{bad:?}");
        }
    }
}
