//! `kailos-spec`: the checker of kailOS's spec-driven method (SPEC-0002).
//! A development tool: it reads the repository and git, never the network,
//! and is never packaged. One module per rule family; every rule reports
//! [`report::Finding`]s.

pub mod adr;
pub mod check;
pub mod citations;
pub mod cli;
pub mod date;
pub mod diff;
pub mod ears;
pub mod error;
pub mod glob;
pub mod header;
pub mod markdown;
pub mod matrix;
pub mod metrics;
pub mod new;
pub mod pr;
pub mod principles;
pub mod repo;
pub mod report;
pub mod rustlex;
pub mod spec;
pub mod spec_check;

use std::io::Write;

use cli::Command;
use error::{Error, Result};
use repo::Repo;
use report::Finding;

fn say(out: &mut dyn Write, line: &str) -> Result<()> {
    writeln!(out, "{line}").map_err(|e| Error::io("cannot write to standard output", e))
}

/// Print warnings, findings, notes and the summary; the exit code is 1 when
/// there are findings (warnings and notes never change it).
fn finish(outcome: &check::Outcome, out: &mut dyn Write) -> Result<u8> {
    for finding in outcome.warnings.iter().chain(&outcome.findings) {
        say(out, &finding.to_string())?;
    }
    for note in &outcome.notes {
        say(out, &format!("kailos-spec: note: {}", report::clean(note)))?;
    }
    say(
        out,
        &report::summary(&outcome.findings, outcome.warnings.len()),
    )?;
    Ok(u8::from(!outcome.findings.is_empty()))
}

/// An outcome made of findings only.
fn findings_only(findings: Vec<Finding>) -> check::Outcome {
    check::Outcome {
        findings,
        ..check::Outcome::default()
    }
}

/// Run the tool with the arguments after the program name; returns the exit code.
pub fn run(args: &[String], out: &mut dyn Write) -> Result<u8> {
    let cli = cli::parse(args)?;
    if cli.command == Command::Help {
        say(out, cli::USAGE)?;
        return Ok(0);
    }
    let repo = Repo::open(cli.root.as_deref())?;
    match cli.command {
        Command::Check(opts) => finish(&check::run(&repo, &opts)?, out),
        Command::Matrix { check: true } => {
            let findings: Vec<Finding> = matrix::check(&repo)?.into_iter().collect();
            finish(&findings_only(findings), out)
        }
        Command::Help => Ok(0),
        other => generate(&repo, other, out),
    }
}

/// The commands that write files and say what they wrote.
fn generate(repo: &Repo, command: Command, out: &mut dyn Write) -> Result<u8> {
    match command {
        Command::Matrix { .. } => {
            matrix::write(repo)?;
            say(out, &format!("wrote {}", matrix::MATRIX_PATH))?;
        }
        Command::Metrics { data } => {
            metrics::write(repo, &data)?;
            say(out, &format!("wrote {}", metrics::METRICS_PATH))?;
        }
        Command::New { slug } => {
            let dir = new::create(repo, &slug)?;
            say(out, &format!("created {dir}/ (spec.md, plan.md, tasks.md)"))?;
        }
        Command::Check(_) | Command::Help => {}
    }
    Ok(0)
}
